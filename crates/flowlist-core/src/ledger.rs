//! Append-only task lifecycle ledger, used by history and burndown reports.
//!
//! Events carry only timestamps, task ids and a transition kind — never task
//! titles or notes. `Store` appends events inside the same locked transaction
//! as `data.json`, including corrective events when undo/redo changes state.
//! A library that predates the ledger is bootstrapped from the current task
//! timestamps (`created_at`, `completed_at`, `trashed_at`) on first read.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::ids::TaskId;
use crate::model::Task;

pub const LEDGER_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerEventKind {
    Created,
    Completed,
    Reopened,
    Trashed,
    Restored,
    Deleted,
    Started,
    Stopped,
}

impl LedgerEventKind {
    pub fn slug(self) -> &'static str {
        match self {
            LedgerEventKind::Created => "created",
            LedgerEventKind::Completed => "completed",
            LedgerEventKind::Reopened => "reopened",
            LedgerEventKind::Trashed => "trashed",
            LedgerEventKind::Restored => "restored",
            LedgerEventKind::Deleted => "deleted",
            LedgerEventKind::Started => "started",
            LedgerEventKind::Stopped => "stopped",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEvent {
    pub at: DateTime<Utc>,
    #[serde(default)]
    pub revision: u64,
    pub kind: LedgerEventKind,
    pub task: TaskId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerFile {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub events: Vec<LedgerEvent>,
}

fn schema_version() -> u32 {
    LEDGER_SCHEMA_VERSION
}

impl Default for LedgerFile {
    fn default() -> Self {
        Self {
            schema_version: LEDGER_SCHEMA_VERSION,
            events: Vec::new(),
        }
    }
}

impl LedgerFile {
    /// Seed an empty ledger from the task timestamps already in a library.
    /// This cannot recover reopens or earlier due dates, but keeps first-run
    /// history/burndown charts meaningful for pre-ledger libraries.
    pub fn ensure_bootstrapped(&mut self, db: &Db) {
        if !self.events.is_empty() {
            return;
        }
        self.events = bootstrap_events(db);
    }

    pub fn append(&mut self, mut events: Vec<LedgerEvent>) {
        self.events.append(&mut events);
    }
}

fn bootstrap_events(db: &Db) -> Vec<LedgerEvent> {
    let mut events = Vec::new();
    for task in db.tasks.values() {
        let created = task.created_at;
        events.push(LedgerEvent {
            at: created,
            revision: 0,
            kind: LedgerEventKind::Created,
            task: task.id.clone(),
        });
        if task.completed {
            events.push(LedgerEvent {
                at: task.completed_at.unwrap_or(created).max(created),
                revision: 0,
                kind: LedgerEventKind::Completed,
                task: task.id.clone(),
            });
        }
        if let Some(trashed_at) = task.trashed_at {
            events.push(LedgerEvent {
                at: trashed_at.max(created),
                revision: 0,
                kind: LedgerEventKind::Trashed,
                task: task.id.clone(),
            });
        }
        if !task.completed
            && !task.is_trashed()
            && let Some(started_at) = task.started_at
        {
            events.push(LedgerEvent {
                at: started_at.max(created),
                revision: 0,
                kind: LedgerEventKind::Started,
                task: task.id.clone(),
            });
        }
    }
    events.sort_by_key(|event| event.at);
    events
}

/// Compare tasks before and after one mutation and describe the lifecycle
/// transitions. Events are returned in a deterministic order suitable for
/// replay (creation before completion, etc.).
pub fn diff_events(
    before: &BTreeMap<TaskId, Task>,
    after: &BTreeMap<TaskId, Task>,
    at: DateTime<Utc>,
    revision: u64,
) -> Vec<LedgerEvent> {
    let mut events = Vec::new();
    let push = |events: &mut Vec<LedgerEvent>, kind, task: &TaskId, timestamp: DateTime<Utc>| {
        events.push(LedgerEvent {
            at: timestamp,
            revision,
            kind,
            task: task.clone(),
        });
    };

    for (id, task) in after {
        match before.get(id) {
            None => {
                // A new task is created and possibly completed in the same
                // command (`add --completed`). Both events use the mutation
                // time so a later undo/redo cannot reorder them.
                let created = task.created_at.min(at);
                push(&mut events, LedgerEventKind::Created, id, created);
                if task.completed {
                    push(&mut events, LedgerEventKind::Completed, id, at.max(created));
                }
                if task.is_trashed() {
                    push(&mut events, LedgerEventKind::Trashed, id, at.max(created));
                }
                if !task.completed && !task.is_trashed() && task.started_at.is_some() {
                    push(&mut events, LedgerEventKind::Started, id, at.max(created));
                }
            }
            Some(old) => {
                // Lifecycle transitions are recorded at the moment they were
                // applied, not at a task timestamp that undo/redo can revive.
                if !old.completed && task.completed {
                    push(&mut events, LedgerEventKind::Completed, id, at);
                } else if old.completed && !task.completed {
                    push(&mut events, LedgerEventKind::Reopened, id, at);
                }
                match (old.is_trashed(), task.is_trashed()) {
                    (false, true) => {
                        push(&mut events, LedgerEventKind::Trashed, id, at);
                    }
                    (true, false) => {
                        push(&mut events, LedgerEventKind::Restored, id, at);
                    }
                    _ => {}
                }
                if old.completed == task.completed && old.is_trashed() == task.is_trashed() {
                    match (old.started_at.is_some(), task.started_at.is_some()) {
                        (false, true) if !task.completed && !task.is_trashed() => {
                            push(&mut events, LedgerEventKind::Started, id, at);
                        }
                        (true, false) if !task.completed && !task.is_trashed() => {
                            push(&mut events, LedgerEventKind::Stopped, id, at);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    for (id, old) in before {
        if !after.contains_key(id) {
            push(&mut events, LedgerEventKind::Deleted, id, at);
        }
    }
    // Stable ordering by time keeps same-instant Created/Completed pairs in
    // the order they were emitted above.
    events.sort_by_key(|event| event.at);
    events
}
