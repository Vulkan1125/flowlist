//! Archive and Completed cleanup rules.
//!
//! Done projects are already archived as soon as their status closes. The
//! automation here is the optional cleanup that follows: after a number of
//! days, old archived projects and completed tasks move to Trash, where undo
//! or the Trash view can bring them back.

use chrono::{DateTime, Duration, Utc};

use crate::db::Db;
use crate::ids::{ProjectId, TaskId};
use crate::query;

/// What the cleanup rules would move if they ran now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArchiveCleanupPlan {
    pub projects: Vec<ProjectId>,
    pub tasks: Vec<TaskId>,
}

impl ArchiveCleanupPlan {
    pub fn is_empty(&self) -> bool {
        self.projects.is_empty() && self.tasks.is_empty()
    }
}

/// Build the cleanup plan. `project_days` and `task_days` are independent
/// switches; `None` means that rule is off.
pub fn plan(
    db: &Db,
    now: DateTime<Utc>,
    project_days: Option<u32>,
    task_days: Option<u32>,
) -> ArchiveCleanupPlan {
    let projects = project_days
        .map(|days| {
            let cutoff = now - Duration::days(days as i64);
            query::archived_projects(db)
                .into_iter()
                .filter(|id| {
                    db.projects.get(id).is_some_and(|project| {
                        project.modified_at < cutoff && !crate::lock::project_is_locked(db, id)
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let tasks = task_days
        .map(|days| {
            let cutoff = now - Duration::days(days as i64);
            db.tasks
                .values()
                .filter(|task| {
                    task.completed
                        && !task.is_trashed()
                        && task.completed_at.is_some_and(|at| at < cutoff)
                        && !crate::lock::task_is_locked(db, &task.id)
                })
                .map(|task| task.id.clone())
                .collect()
        })
        .unwrap_or_default();
    ArchiveCleanupPlan { projects, tasks }
}
