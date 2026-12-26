//! Computed urgency, matching Taskwarrior's polynomial model.
//!
//! Every term is a normalized measure multiplied by a documented weight stored
//! in library settings, so `next`, `ready`, sorting, filters and reports agree
//! across the GUI, CLI, MCP server and Android.

use std::cmp::Ordering;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::ids::TaskId;
use crate::model::{Priority, Task};
use crate::query::availability;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UrgencyWeights {
    pub due: f64,
    pub planned: f64,
    pub priority_high: f64,
    pub priority_medium: f64,
    pub priority_low: f64,
    pub flagged: f64,
    pub blocking: f64,
    pub blocked: f64,
    pub waiting: f64,
    pub active: f64,
    pub age: f64,
    pub age_max_days: f64,
    pub tags: f64,
    pub project: f64,
    pub annotations: f64,
    pub next: f64,
}

impl Default for UrgencyWeights {
    fn default() -> Self {
        Self {
            due: 12.0,
            planned: 5.0,
            priority_high: 6.0,
            priority_medium: 3.9,
            priority_low: 1.8,
            flagged: 2.0,
            blocking: 8.0,
            blocked: -5.0,
            waiting: -3.0,
            active: 4.0,
            age: 2.0,
            age_max_days: 365.0,
            tags: 1.0,
            project: 1.0,
            annotations: 1.0,
            next: 15.0,
        }
    }
}

impl UrgencyWeights {
    /// Set one weight by its CLI/settings key, returning false for an unknown key.
    pub fn set_key(&mut self, key: &str, value: f64) -> bool {
        match key.trim().to_ascii_lowercase().as_str() {
            "due" => self.due = value,
            "planned" | "scheduled" => self.planned = value,
            "priority_high" | "high" => self.priority_high = value,
            "priority_medium" | "medium" => self.priority_medium = value,
            "priority_low" | "low" => self.priority_low = value,
            "flagged" | "flag" => self.flagged = value,
            "blocking" => self.blocking = value,
            "blocked" => self.blocked = value,
            "waiting" | "deferred" => self.waiting = value,
            "active" | "started" => self.active = value,
            "age" => self.age = value,
            "age_max_days" => self.age_max_days = value.max(1.0),
            "tags" => self.tags = value,
            "project" => self.project = value,
            "annotations" => self.annotations = value,
            "next" => self.next = value,
            _ => return false,
        }
        true
    }

    pub fn keys(&self) -> [(&'static str, f64); 16] {
        [
            ("urgency.due", self.due),
            ("urgency.planned", self.planned),
            ("urgency.priority_high", self.priority_high),
            ("urgency.priority_medium", self.priority_medium),
            ("urgency.priority_low", self.priority_low),
            ("urgency.flagged", self.flagged),
            ("urgency.blocking", self.blocking),
            ("urgency.blocked", self.blocked),
            ("urgency.waiting", self.waiting),
            ("urgency.active", self.active),
            ("urgency.age", self.age),
            ("urgency.age_max_days", self.age_max_days),
            ("urgency.tags", self.tags),
            ("urgency.project", self.project),
            ("urgency.annotations", self.annotations),
            ("urgency.next", self.next),
        ]
    }
}

/// One named contribution to an urgency score.
#[derive(Clone, Debug, PartialEq)]
pub struct UrgencyTerm {
    pub name: &'static str,
    pub value: f64,
}

/// The full breakdown behind one urgency score.
#[derive(Clone, Debug, PartialEq)]
pub struct UrgencyBreakdown {
    pub total: f64,
    pub terms: Vec<UrgencyTerm>,
}

/// The count multiplier Taskwarrior uses for tags and annotations.
fn count_factor(count: usize) -> f64 {
    match count {
        0 => 0.0,
        1 => 0.8,
        2 => 0.9,
        _ => 1.0,
    }
}

/// Taskwarrior's due ramp: a 21-day window from 14 days before due to 7 days
/// overdue maps linearly onto 0.2..=1.0, capped at both ends.
pub fn due_factor(days_overdue: f64) -> f64 {
    if days_overdue >= 7.0 {
        1.0
    } else if days_overdue >= -14.0 {
        ((days_overdue + 14.0) * 0.8 / 21.0) + 0.2
    } else {
        0.2
    }
}

fn priority_rank(task: &Task) -> u8 {
    match task.priority {
        Some(Priority::High) => 0,
        Some(Priority::Medium) => 1,
        Some(Priority::Low) => 2,
        None => 3,
    }
}

/// Compute one task's urgency terms in a fixed order. Terms with a zero
/// contribution are still present so callers can explain or serialize the
/// whole polynomial consistently.
pub fn breakdown(db: &Db, task: &Task, at: DateTime<Utc>) -> UrgencyBreakdown {
    breakdown_with_blocking(
        db,
        task,
        at,
        availability::blocking_tasks(db, &task.id).first().is_some(),
    )
}

/// Compute a breakdown when the caller already knows whether other open tasks
/// depend on this one (avoids scanning the whole library per task).
pub fn breakdown_with_blocking(
    db: &Db,
    task: &Task,
    at: DateTime<Utc>,
    blocking: bool,
) -> UrgencyBreakdown {
    let w = &db.settings.urgency;
    let open = !task.completed && !task.is_trashed();
    let mut terms = Vec::with_capacity(13);

    let priority = match task.priority {
        Some(Priority::High) => w.priority_high,
        Some(Priority::Medium) => w.priority_medium,
        Some(Priority::Low) => w.priority_low,
        None => 0.0,
    };
    terms.push(UrgencyTerm {
        name: "priority",
        value: priority,
    });

    terms.push(UrgencyTerm {
        name: "flagged",
        value: if task.flagged { w.flagged } else { 0.0 },
    });

    terms.push(UrgencyTerm {
        name: "active",
        value: if open && task.started_at.is_some() {
            w.active
        } else {
            0.0
        },
    });

    let due_value = db
        .effective_due(&task.id)
        .map(|due| {
            let days_overdue = (at - due.instant()).num_seconds() as f64 / 86_400.0;
            w.due * due_factor(days_overdue)
        })
        .unwrap_or(0.0);
    terms.push(UrgencyTerm {
        name: "due",
        value: due_value,
    });

    let planned_value = db
        .effective_planned(&task.id)
        .filter(|planned| planned.instant() <= at)
        .map(|_| w.planned)
        .unwrap_or(0.0);
    terms.push(UrgencyTerm {
        name: "planned",
        value: planned_value,
    });

    let blocking_value = if open && blocking { w.blocking } else { 0.0 };
    terms.push(UrgencyTerm {
        name: "blocking",
        value: blocking_value,
    });

    let blocked_value = if open && !availability::dependency_blockers(db, &task.id).is_empty() {
        w.blocked
    } else {
        0.0
    };
    terms.push(UrgencyTerm {
        name: "blocked",
        value: blocked_value,
    });

    let waiting_value = if open
        && db
            .effective_defer(&task.id)
            .is_some_and(|defer| defer.instant() > at)
    {
        w.waiting
    } else {
        0.0
    };
    terms.push(UrgencyTerm {
        name: "waiting",
        value: waiting_value,
    });

    let age_days = (at - task.created_at).num_days().max(0) as f64;
    let age_max = w.age_max_days.max(1.0);
    terms.push(UrgencyTerm {
        name: "age",
        value: w.age * (age_days.min(age_max) / age_max),
    });

    // Only tags attached directly to the task count here; project and parent
    // tags remain available for filtering but must not leak +15 urgency.
    let tag_count = task.tags.len();
    terms.push(UrgencyTerm {
        name: "tags",
        value: w.tags * count_factor(tag_count),
    });

    let has_next_tag = task.tags.iter().any(|id| {
        db.tag_path(id)
            .rsplit('/')
            .next()
            .is_some_and(|part| part.eq_ignore_ascii_case("next"))
    });
    terms.push(UrgencyTerm {
        name: "next",
        value: if has_next_tag { w.next } else { 0.0 },
    });

    terms.push(UrgencyTerm {
        name: "project",
        value: if db.effective_project(&task.id).is_some() {
            w.project
        } else {
            0.0
        },
    });

    terms.push(UrgencyTerm {
        name: "annotations",
        value: w.annotations * count_factor(task.annotations.len()),
    });

    let total = terms.iter().map(|term| term.value).sum();
    UrgencyBreakdown { total, terms }
}

/// Computed urgency for one task. Higher means more pressing.
pub fn score(db: &Db, task: &Task, at: DateTime<Utc>) -> f64 {
    breakdown(db, task, at).total
}

pub fn score_with_blocking(db: &Db, task: &Task, at: DateTime<Utc>, blocking: bool) -> f64 {
    breakdown_with_blocking(db, task, at, blocking).total
}

/// Deterministic ordering for equal urgency scores: earlier due dates first,
/// then priority, flag, older creation, and finally the stable task id.
pub fn compare(db: &Db, left: &Task, right: &Task, at: DateTime<Utc>) -> Ordering {
    let left_score = score(db, left, at);
    let right_score = score(db, right, at);
    right_score
        .total_cmp(&left_score)
        .then_with(|| {
            let left_due = db.effective_due(&left.id).map(|stamp| stamp.instant());
            let right_due = db.effective_due(&right.id).map(|stamp| stamp.instant());
            match (left_due, right_due) {
                (Some(a), Some(b)) => a.cmp(&b),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            }
        })
        .then_with(|| priority_rank(left).cmp(&priority_rank(right)))
        .then_with(|| right.flagged.cmp(&left.flagged))
        .then_with(|| left.created_at.cmp(&right.created_at))
        .then_with(|| left.id.as_str().cmp(right.id.as_str()))
}

/// Compare two task ids using the deterministic urgency ordering.
pub fn compare_ids(db: &Db, left: &TaskId, right: &TaskId, at: DateTime<Utc>) -> Ordering {
    match (db.tasks.get(left), db.tasks.get(right)) {
        (Some(left_task), Some(right_task)) => compare(db, left_task, right_task, at),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => left.as_str().cmp(right.as_str()),
    }
}

/// Round for display and JSON so clients do not disagree on long decimals.
pub fn rounded(score: f64) -> f64 {
    (score * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{Command, NewTask};
    use crate::store::Store;
    use crate::time::now;

    fn store_with_tasks() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::paths::DataPaths::new(dir.path().join("library"));
        std::fs::create_dir_all(&paths.root).unwrap();
        let store = Store::open(paths).unwrap();
        (dir, store)
    }

    fn add(store: &mut Store, title: &str) -> TaskId {
        let mut new_task = NewTask::new(title);
        new_task.due = None;
        let outcome = store
            .execute(Command::CreateTask(new_task))
            .expect("add task");
        crate::ids::TaskId::from(outcome.created[0].clone())
    }

    #[test]
    fn due_factor_matches_taskwarrior_ramp() {
        assert!((due_factor(14.0) - 1.0).abs() < 1e-9);
        assert!((due_factor(7.0) - 1.0).abs() < 1e-9);
        assert!((due_factor(0.0) - (0.2 + 14.0 * 0.8 / 21.0)).abs() < 1e-9);
        assert!((due_factor(-14.0) - 0.2).abs() < 1e-9);
        assert!((due_factor(-100.0) - 0.2).abs() < 1e-9);
        assert_eq!(due_factor(100.0), 1.0);
    }

    #[test]
    fn planned_term_and_breakdown_add_up() {
        let (_dir, mut store) = store_with_tasks();
        let id = add(&mut store, "Planned item");
        let planned = store
            .execute(Command::UpdateTask {
                id: id.clone(),
                patch: crate::command::TaskPatch {
                    planned: Some(Some(flowlist_core_planned_yesterday())),
                    ..Default::default()
                },
            })
            .expect("update");
        let _ = planned;
        let at = now();
        let task = store.db().tasks.get(&id).unwrap();
        let breakdown = breakdown(store.db(), task, at);
        let planned = breakdown
            .terms
            .iter()
            .find(|term| term.name == "planned")
            .unwrap();
        assert_eq!(planned.value, 5.0);
        let sum: f64 = breakdown.terms.iter().map(|term| term.value).sum();
        assert!((sum - breakdown.total).abs() < 1e-9);
        assert!((score(store.db(), task, at) - breakdown.total).abs() < 1e-9);
    }

    fn flowlist_core_planned_yesterday() -> crate::time::Stamp {
        let today = crate::time::local_date(now());
        crate::time::Stamp::date_only(today - chrono::Duration::days(1))
    }

    #[test]
    fn project_tags_do_not_leak_next_urgency() {
        use crate::command::{NewProject, NewTask};
        use crate::db::{ContainerPosition, Position};
        use crate::model::TagStatus;

        let (_dir, mut store) = store_with_tasks();
        store
            .execute(Command::CreateTag {
                name: "next".to_string(),
                parent: None,
                status: TagStatus::Available,
                location: None,
                position: Position::End,
            })
            .expect("tag");
        let tag_id = store
            .db()
            .tags
            .values()
            .find(|tag| tag.name == "next")
            .expect("next tag")
            .id
            .clone();

        let mut project = NewProject::new("Tagged Project");
        project.tags = vec![tag_id.clone()];
        project.position = ContainerPosition::End;
        let outcome = store
            .execute(Command::CreateProject(project))
            .expect("project");
        let project_id: crate::ids::ProjectId = outcome.created[0].clone().into();

        let mut filed = NewTask::in_project("Project-tagged item", project_id);
        filed.tags.clear();
        let outcome = store
            .execute(Command::CreateTask(filed))
            .expect("filed task");
        let filed_id = crate::ids::TaskId::from(outcome.created[0].clone());

        let mut direct = NewTask::new("Directly tagged item");
        direct.tags = vec![tag_id];
        let outcome = store
            .execute(Command::CreateTask(direct))
            .expect("direct task");
        let direct_id = crate::ids::TaskId::from(outcome.created[0].clone());

        let at = now();
        let db = store.db();
        let filed = db.tasks.get(&filed_id).unwrap();
        let filed_breakdown = breakdown(db, filed, at);
        let filed_next = filed_breakdown
            .terms
            .iter()
            .find(|term| term.name == "next")
            .unwrap();
        let filed_tags = filed_breakdown
            .terms
            .iter()
            .find(|term| term.name == "tags")
            .unwrap();
        assert_eq!(filed_next.value, 0.0);
        assert_eq!(filed_tags.value, 0.0);

        let direct = db.tasks.get(&direct_id).unwrap();
        let direct_breakdown = breakdown(db, direct, at);
        assert_eq!(
            direct_breakdown
                .terms
                .iter()
                .find(|term| term.name == "next")
                .unwrap()
                .value,
            15.0
        );
        assert!(
            (direct_breakdown
                .terms
                .iter()
                .find(|term| term.name == "tags")
                .unwrap()
                .value
                - 0.8)
                .abs()
                < 1e-9
        );
    }
}
