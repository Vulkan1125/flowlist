//! Ordering of query rows. All comparators are stable: when two rows compare
//! equal the incoming manual order is preserved.

use std::cmp::Ordering;

use crate::db::Db;
use crate::ids::ProjectId;
use crate::model::{Priority, SortBy};
use crate::query::TaskRow;

pub fn sort_rows(db: &Db, rows: &mut [TaskRow], sort: SortBy) {
    match sort {
        SortBy::Manual => {}
        SortBy::Due => {
            rows.sort_by_cached_key(|row| db.effective_due(&row.id).map(|stamp| stamp.instant()))
        }
        SortBy::Defer => {
            rows.sort_by_cached_key(|row| db.effective_defer(&row.id).map(|stamp| stamp.instant()))
        }
        SortBy::Planned => rows
            .sort_by_cached_key(|row| db.effective_planned(&row.id).map(|stamp| stamp.instant())),
        SortBy::Name => rows.sort_by_cached_key(|row| {
            db.tasks
                .get(&row.id)
                .map(|task| task.title.to_lowercase())
                .unwrap_or_default()
        }),
        SortBy::Priority => rows.sort_by_cached_key(|row| {
            db.tasks
                .get(&row.id)
                .and_then(|task| task.priority)
                .map(|priority| match priority {
                    Priority::High => 0u8,
                    Priority::Medium => 1,
                    Priority::Low => 2,
                })
                .unwrap_or(3)
        }),
        SortBy::Flagged => {
            rows.sort_by_cached_key(|row| !db.tasks.get(&row.id).is_some_and(|task| task.flagged))
        }
        SortBy::Estimate => rows.sort_by_cached_key(|row| {
            db.tasks
                .get(&row.id)
                .and_then(|task| task.estimate_min)
                .unwrap_or(u32::MAX)
        }),
        SortBy::Created => {
            rows.sort_by_cached_key(|row| db.tasks.get(&row.id).map(|task| task.created_at))
        }
        SortBy::CompletedAt => {
            rows.sort_by_cached_key(|row| db.tasks.get(&row.id).and_then(|task| task.completed_at))
        }
        SortBy::DueFlagged => rows.sort_by_cached_key(|row| {
            let task = db.tasks.get(&row.id);
            let flagged = task.is_some_and(|task| task.flagged);
            let due = db.effective_due(&row.id);
            let rank = match (flagged, due.is_some()) {
                (true, true) => 0u8,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => 3,
            };
            (rank, due.map(|stamp| stamp.instant()))
        }),
        SortBy::Tag => rows.sort_by_cached_key(|row| {
            let mut names: Vec<String> = db
                .tasks
                .get(&row.id)
                .map(|task| crate::query::perspective::effective_tags(db, task))
                .unwrap_or_default()
                .into_iter()
                .filter_map(|id| db.tags.get(&id).map(|tag| tag.name.to_lowercase()))
                .collect();
            names.sort();
            names.join(" · ")
        }),
        SortBy::AddedDate => rows.sort_by_cached_key(|row| {
            std::cmp::Reverse(db.tasks.get(&row.id).map(|task| task.created_at))
        }),
        SortBy::ChangedDate => rows.sort_by_cached_key(|row| {
            std::cmp::Reverse(db.tasks.get(&row.id).map(|task| task.modified_at))
        }),
        SortBy::DroppedDate => rows.sort_by_cached_key(|row| {
            let dropped = db
                .tasks
                .get(&row.id)
                .and_then(|task| task.trashed_at)
                .or_else(|| {
                    row.project
                        .as_ref()
                        .and_then(|id| db.projects.get(id))
                        .filter(|project| project.status == crate::model::ProjectStatus::Dropped)
                        .and_then(|project| project.dropped_at)
                });
            std::cmp::Reverse(dropped)
        }),
        SortBy::NextReview => rows.sort_by_cached_key(|row| {
            db.effective_project(&row.id)
                .and_then(|id| db.projects.get(&id))
                .map(|project| project.next_review)
        }),
        SortBy::LatestStart => rows.sort_by_cached_key(|row| {
            db.effective_latest_start(&row.id)
                .map(|stamp| stamp.instant())
        }),
        SortBy::Urgency => {
            let at = crate::time::now();
            let blockers: std::collections::BTreeSet<crate::ids::TaskId> =
                crate::query::availability::blocking_map(db)
                    .into_keys()
                    .collect();
            let scores: std::collections::BTreeMap<crate::ids::TaskId, f64> = rows
                .iter()
                .map(|row| {
                    let score = db
                        .tasks
                        .get(&row.id)
                        .map(|task| {
                            crate::urgency::score_with_blocking(
                                db,
                                task,
                                at,
                                blockers.contains(&task.id),
                            )
                        })
                        .unwrap_or(f64::NEG_INFINITY);
                    (row.id.clone(), score)
                })
                .collect();
            rows.sort_by(|a, b| {
                let left = scores.get(&a.id).copied().unwrap_or(f64::NEG_INFINITY);
                let right = scores.get(&b.id).copied().unwrap_or(f64::NEG_INFINITY);
                right
                    .total_cmp(&left)
                    .then_with(|| {
                        let left_due = db.effective_due(&a.id).map(|stamp| stamp.instant());
                        let right_due = db.effective_due(&b.id).map(|stamp| stamp.instant());
                        match (left_due, right_due) {
                            (Some(x), Some(y)) => x.cmp(&y),
                            (Some(_), None) => Ordering::Less,
                            (None, Some(_)) => Ordering::Greater,
                            (None, None) => Ordering::Equal,
                        }
                    })
                    .then_with(|| {
                        let rank = |id: &crate::ids::TaskId| {
                            db.tasks
                                .get(id)
                                .and_then(|task| task.priority)
                                .map(|priority| match priority {
                                    Priority::High => 0u8,
                                    Priority::Medium => 1,
                                    Priority::Low => 2,
                                })
                                .unwrap_or(3)
                        };
                        rank(&a.id).cmp(&rank(&b.id))
                    })
                    .then_with(|| {
                        let left = db.tasks.get(&a.id).is_some_and(|task| task.flagged);
                        let right = db.tasks.get(&b.id).is_some_and(|task| task.flagged);
                        right.cmp(&left)
                    })
                    .then_with(|| {
                        db.tasks
                            .get(&a.id)
                            .map(|task| task.created_at)
                            .cmp(&db.tasks.get(&b.id).map(|task| task.created_at))
                    })
                    .then_with(|| a.id.as_str().cmp(b.id.as_str()))
            });
        }
    }
}
/// Order project rows. Task-only sort keys fall back to library order.
pub fn sort_projects(db: &Db, projects: &mut [ProjectId], sort: SortBy) {
    match sort {
        SortBy::Manual => {}
        SortBy::Name => projects.sort_by_cached_key(|id| {
            db.projects
                .get(id)
                .map(|project| project.name.to_lowercase())
                .unwrap_or_default()
        }),
        SortBy::Due => projects.sort_by_cached_key(|id| {
            db.projects
                .get(id)
                .and_then(|project| project.due)
                .map(|stamp| stamp.instant())
        }),
        SortBy::Defer => projects.sort_by_cached_key(|id| {
            db.projects
                .get(id)
                .and_then(|project| project.defer)
                .map(|stamp| stamp.instant())
        }),
        SortBy::Planned => projects.sort_by_cached_key(|id| {
            db.projects
                .get(id)
                .and_then(|project| project.planned)
                .map(|stamp| stamp.instant())
        }),
        SortBy::Created => {
            projects.sort_by_cached_key(|id| db.projects.get(id).map(|project| project.created_at))
        }
        SortBy::AddedDate => projects.sort_by_cached_key(|id| {
            std::cmp::Reverse(db.projects.get(id).map(|project| project.created_at))
        }),
        SortBy::ChangedDate => projects.sort_by_cached_key(|id| {
            std::cmp::Reverse(db.projects.get(id).map(|project| project.modified_at))
        }),
        SortBy::DroppedDate => projects.sort_by_cached_key(|id| {
            std::cmp::Reverse(db.projects.get(id).and_then(|project| project.dropped_at))
        }),
        SortBy::NextReview => {
            projects.sort_by_cached_key(|id| db.projects.get(id).map(|project| project.next_review))
        }
        SortBy::LatestStart
        | SortBy::Priority
        | SortBy::Flagged
        | SortBy::Estimate
        | SortBy::CompletedAt
        | SortBy::DueFlagged
        | SortBy::Tag
        | SortBy::Urgency => {}
    }
}

fn option_cmp<T: Ord>(left: Option<T>, right: Option<T>) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}
