//! Read-only summary reports. The first report is `summary`, grouping open and
//! recently completed tasks by project, folder or tag. It uses the same
//! `FilterNode`, urgency score and local-date rules as every other query.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Duration, Utc};

use crate::db::Db;
use crate::ids::TagId;
use crate::model::{FilterNode, Task};
use crate::query::perspective;
use crate::time::local_date;
use crate::urgency;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummaryBy {
    Project,
    Folder,
    Tag,
}

impl SummaryBy {
    pub fn slug(self) -> &'static str {
        match self {
            SummaryBy::Project => "project",
            SummaryBy::Folder => "folder",
            SummaryBy::Tag => "tag",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SummaryBy::Project => "Project",
            SummaryBy::Folder => "Folder",
            SummaryBy::Tag => "Tag",
        }
    }

    pub fn from_slug(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "project" | "projects" | "proj" => Some(SummaryBy::Project),
            "folder" | "folders" => Some(SummaryBy::Folder),
            "tag" | "tags" => Some(SummaryBy::Tag),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SummaryRow {
    pub name: String,
    pub open: usize,
    pub overdue: usize,
    pub due_today: usize,
    pub completed: usize,
    /// Average urgency of the open tasks in this group, when any exist.
    pub avg_urgency: Option<f64>,
}

#[derive(Default)]
struct Accumulator {
    open: usize,
    overdue: usize,
    due_today: usize,
    completed: usize,
    urgency_sum: f64,
}

/// Build a summary grouped by `by`. The completed column counts tasks whose
/// completion falls inside the last `completed_days` days (library default
/// when omitted, matching the Completed perspective window).
pub fn summary(
    db: &Db,
    at: DateTime<Utc>,
    by: SummaryBy,
    filter: &FilterNode,
    completed_days: Option<u32>,
) -> Vec<SummaryRow> {
    let today = local_date(at);
    let days = completed_days.unwrap_or(db.settings.show_completed_days.max(1)) as i64;
    let cutoff = at - Duration::days(days);
    let mut groups: BTreeMap<String, Accumulator> = BTreeMap::new();

    for task in db.tasks.values() {
        if task.is_trashed() {
            continue;
        }
        if task.completed {
            if !task
                .completed_at
                .is_some_and(|completed| completed >= cutoff)
            {
                continue;
            }
        } else if db.task_project_is_archived(&task.id) {
            continue;
        }
        if !perspective::matches(db, task, filter, at) {
            continue;
        }
        let keys = group_keys(db, task, by);
        let overdue = !task.completed
            && db
                .effective_due(&task.id)
                .is_some_and(|due| due.local_date() < today);
        let due_today = !task.completed
            && db
                .effective_due(&task.id)
                .is_some_and(|due| due.local_date() == today);
        let urgency = if task.completed {
            0.0
        } else {
            urgency::score(db, task, at)
        };
        for key in keys {
            let row = groups.entry(key).or_default();
            if task.completed {
                row.completed += 1;
            } else {
                row.open += 1;
                if overdue {
                    row.overdue += 1;
                }
                if due_today {
                    row.due_today += 1;
                }
                row.urgency_sum += urgency;
            }
        }
    }

    let mut rows: Vec<SummaryRow> = groups
        .into_iter()
        .map(|(name, group)| SummaryRow {
            name,
            open: group.open,
            overdue: group.overdue,
            due_today: group.due_today,
            completed: group.completed,
            avg_urgency: (group.open > 0)
                .then(|| (group.urgency_sum / group.open as f64 * 100.0).round() / 100.0),
        })
        .collect();
    rows.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });
    rows
}

fn group_keys(db: &Db, task: &Task, by: SummaryBy) -> Vec<String> {
    match by {
        SummaryBy::Project => vec![
            db.effective_project(&task.id)
                .map(|project| db.project_path(&project))
                .unwrap_or_else(|| "Inbox".to_string()),
        ],
        SummaryBy::Folder => {
            let folder = db
                .effective_project(&task.id)
                .and_then(|project| db.projects.get(&project))
                .and_then(|project| project.folder.clone());
            vec![
                folder
                    .map(|folder| db.folder_path(&folder))
                    .unwrap_or_else(|| "No folder".to_string()),
            ]
        }
        SummaryBy::Tag => {
            let mut tags: BTreeSet<TagId> = BTreeSet::new();
            for id in perspective::effective_tags(db, task) {
                let mut current = Some(id);
                while let Some(tag_id) = current {
                    if !tags.insert(tag_id.clone()) {
                        break;
                    }
                    current = db.tags.get(&tag_id).and_then(|tag| tag.parent.clone());
                }
            }
            if tags.is_empty() {
                vec!["(untagged)".to_string()]
            } else {
                tags.into_iter().map(|id| db.tag_path(&id)).collect()
            }
        }
    }
}
