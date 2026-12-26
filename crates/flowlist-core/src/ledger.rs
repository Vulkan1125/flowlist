//! Append-only task lifecycle ledger, used by history and burndown reports.
//!
//! Events carry only timestamps, task ids and a transition kind — never task
//! titles or notes. `Store` appends events inside the same locked transaction
//! as `data.json`, including corrective events when undo/redo changes state.
//! A library that predates the ledger is bootstrapped from the current task
//! timestamps (`created_at`, `completed_at`, `trashed_at`) on first read.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::ids::{BoardId, ColumnId, TaskId};
use crate::model::{Board, BoardColumnKind, Task};
use crate::time::local_date;

pub const LEDGER_SCHEMA_VERSION: u32 = 2;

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
    /// A card entered, changed column on, or left a board.
    BoardMoved,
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
            LedgerEventKind::BoardMoved => "board_moved",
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
    /// Board for `board_moved` events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<BoardId>,
    /// Destination column for `board_moved`; `None` means the card left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<ColumnId>,
}

/// Replay flags for one task, used by history/burndown and carried across
/// ledger compaction so later raw events continue from the same state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerTaskState {
    #[serde(default)]
    pub exists: bool,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub trashed: bool,
    #[serde(default)]
    pub started: bool,
}

impl LedgerTaskState {
    pub fn is_open(self) -> bool {
        self.exists && !self.completed && !self.trashed
    }

    pub fn is_started(self) -> bool {
        self.is_open() && self.started
    }

    pub fn is_done(self) -> bool {
        self.exists && self.completed && !self.trashed
    }

    pub fn apply(&mut self, event: &LedgerEvent) {
        match event.kind {
            LedgerEventKind::Created => {
                *self = LedgerTaskState {
                    exists: true,
                    ..LedgerTaskState::default()
                };
            }
            LedgerEventKind::Completed => {
                if self.exists {
                    self.completed = true;
                    self.started = false;
                }
            }
            LedgerEventKind::Reopened => {
                if self.exists {
                    self.completed = false;
                    self.started = false;
                }
            }
            LedgerEventKind::Trashed => {
                if self.exists {
                    self.trashed = true;
                    self.started = false;
                }
            }
            LedgerEventKind::Restored => {
                if self.exists {
                    self.trashed = false;
                    self.started = false;
                }
            }
            LedgerEventKind::Deleted => {
                *self = LedgerTaskState::default();
            }
            LedgerEventKind::Started => {
                if self.exists && !self.completed && !self.trashed {
                    self.started = true;
                }
            }
            LedgerEventKind::Stopped => {
                self.started = false;
            }
            LedgerEventKind::BoardMoved => {}
        }
    }
}

/// Per-day totals for raw events folded by compaction. Event counts feed
/// history; the end-of-day `open`/`pending`/`active`/`done` counters keep
/// burndown and open-state replay exact across the compacted boundary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerRollup {
    pub date: NaiveDate,
    #[serde(default)]
    pub created: u32,
    #[serde(default)]
    pub completed: u32,
    #[serde(default)]
    pub reopened: u32,
    #[serde(default)]
    pub trashed: u32,
    #[serde(default)]
    pub restored: u32,
    #[serde(default)]
    pub deleted: u32,
    #[serde(default)]
    pub started: u32,
    #[serde(default)]
    pub stopped: u32,
    #[serde(default)]
    pub board_moved: u32,
    #[serde(default)]
    pub open: u32,
    #[serde(default)]
    pub pending: u32,
    #[serde(default)]
    pub active: u32,
    #[serde(default)]
    pub done: u32,
    /// End-of-day card counts per board and column, used by cumulative flow.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub board_counts: BTreeMap<BoardId, BTreeMap<ColumnId, u32>>,
}

impl LedgerRollup {
    fn new(date: NaiveDate) -> Self {
        Self {
            date,
            created: 0,
            completed: 0,
            reopened: 0,
            trashed: 0,
            restored: 0,
            deleted: 0,
            started: 0,
            stopped: 0,
            board_moved: 0,
            open: 0,
            pending: 0,
            active: 0,
            done: 0,
            board_counts: BTreeMap::new(),
        }
    }

    fn add_event(&mut self, kind: LedgerEventKind) {
        match kind {
            LedgerEventKind::Created => self.created += 1,
            LedgerEventKind::Completed => self.completed += 1,
            LedgerEventKind::Reopened => self.reopened += 1,
            LedgerEventKind::Trashed => self.trashed += 1,
            LedgerEventKind::Restored => self.restored += 1,
            LedgerEventKind::Deleted => self.deleted += 1,
            LedgerEventKind::Started => self.started += 1,
            LedgerEventKind::Stopped => self.stopped += 1,
            LedgerEventKind::BoardMoved => self.board_moved += 1,
        }
    }
}

/// Latest board-move details carried across compaction for flow aging.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerBoardMoveState {
    pub at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<ColumnId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_entered_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_entered_column: Option<ColumnId>,
}

/// Board state carried across compaction: active placements feed cumulative
/// flow, cycle entries feed cycle time, and last moves feed aging fallbacks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerBoardState {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub active: BTreeMap<TaskId, ColumnId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub first_entry: BTreeMap<TaskId, DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub done_entry: BTreeMap<TaskId, DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub last_moves: BTreeMap<TaskId, LedgerBoardMoveState>,
}

impl LedgerBoardState {
    fn is_empty(&self) -> bool {
        self.active.is_empty()
            && self.first_entry.is_empty()
            && self.done_entry.is_empty()
            && self.last_moves.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerCompaction {
    /// Local date before which events were folded into rollups.
    pub cutoff: NaiveDate,
    pub compacted_through: Option<NaiveDate>,
    pub removed_events: usize,
    pub kept_events: usize,
    pub rollup_days: usize,
    pub new_rollup_days: usize,
    pub changed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerSummary {
    pub schema_version: u32,
    pub events: usize,
    pub rollups: usize,
    pub compacted_through: Option<NaiveDate>,
    pub oldest_event: Option<DateTime<Utc>>,
    pub newest_event: Option<DateTime<Utc>>,
    pub task_states: usize,
    pub boards: usize,
    pub active_board_cards: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerFile {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub events: Vec<LedgerEvent>,
    /// Daily totals for events older than the raw retention window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rollups: Vec<LedgerRollup>,
    /// Last local date folded into `rollups` and carried state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compacted_through: Option<NaiveDate>,
    /// Replay state at the start of the raw event window.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub task_states: BTreeMap<TaskId, LedgerTaskState>,
    /// Board flow state at the start of the raw event window.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub boards: BTreeMap<BoardId, LedgerBoardState>,
}

fn schema_version() -> u32 {
    LEDGER_SCHEMA_VERSION
}

impl Default for LedgerFile {
    fn default() -> Self {
        Self {
            schema_version: LEDGER_SCHEMA_VERSION,
            events: Vec::new(),
            rollups: Vec::new(),
            compacted_through: None,
            task_states: BTreeMap::new(),
            boards: BTreeMap::new(),
        }
    }
}

impl LedgerFile {
    fn has_history(&self) -> bool {
        !self.events.is_empty()
            || !self.rollups.is_empty()
            || self.compacted_through.is_some()
            || !self.task_states.is_empty()
            || !self.boards.is_empty()
    }

    /// Seed an empty ledger from the task timestamps already in a library.
    /// This cannot recover reopens or earlier due dates, but keeps first-run
    /// history/burndown charts meaningful for pre-ledger libraries.
    pub fn ensure_bootstrapped(&mut self, db: &Db) {
        if self.has_history() {
            return;
        }
        self.events = bootstrap_events(db);
    }

    pub fn append(&mut self, mut events: Vec<LedgerEvent>) {
        self.events.append(&mut events);
    }

    pub fn summary(&self) -> LedgerSummary {
        let mut oldest_event: Option<DateTime<Utc>> = None;
        let mut newest_event: Option<DateTime<Utc>> = None;
        for event in &self.events {
            oldest_event = Some(match oldest_event {
                Some(current) => current.min(event.at),
                None => event.at,
            });
            newest_event = Some(match newest_event {
                Some(current) => current.max(event.at),
                None => event.at,
            });
        }
        LedgerSummary {
            schema_version: self.schema_version,
            events: self.events.len(),
            rollups: self.rollups.len(),
            compacted_through: self.compacted_through,
            oldest_event,
            newest_event,
            task_states: self.task_states.len(),
            boards: self.boards.len(),
            active_board_cards: self.boards.values().map(|board| board.active.len()).sum(),
        }
    }

    /// Fold raw events whose local date is before `cutoff` into daily
    /// rollups, retaining a compact replay/board state so newer events keep
    /// history, burndown and flow reports exact.
    pub fn compact(&mut self, db: &Db, cutoff: NaiveDate) -> LedgerCompaction {
        let events = std::mem::take(&mut self.events);
        let (mut old_events, mut kept_events): (Vec<_>, Vec<_>) = events
            .into_iter()
            .partition(|event| local_date(event.at) < cutoff);
        if old_events.is_empty() {
            self.events = kept_events;
            return LedgerCompaction {
                cutoff,
                compacted_through: self.compacted_through,
                removed_events: 0,
                kept_events: self.events.len(),
                rollup_days: self.rollups.len(),
                new_rollup_days: 0,
                changed: false,
            };
        }
        old_events.sort_by(|left, right| {
            left.at
                .cmp(&right.at)
                .then(left.revision.cmp(&right.revision))
        });
        kept_events.sort_by(|left, right| {
            left.at
                .cmp(&right.at)
                .then(left.revision.cmp(&right.revision))
        });

        let mut states: HashMap<TaskId, LedgerTaskState> = self
            .task_states
            .iter()
            .map(|(task, state)| (task.clone(), *state))
            .collect();
        let mut boards = self.boards.clone();
        let mut new_rollups: BTreeMap<NaiveDate, LedgerRollup> = BTreeMap::new();
        let mut index = 0usize;
        while index < old_events.len() {
            let date = local_date(old_events[index].at);
            let mut rollup = LedgerRollup::new(date);
            while index < old_events.len() && local_date(old_events[index].at) == date {
                let event = &old_events[index];
                rollup.add_event(event.kind);
                states.entry(event.task.clone()).or_default().apply(event);
                match event.kind {
                    LedgerEventKind::Deleted | LedgerEventKind::Trashed => {
                        for board in boards.values_mut() {
                            board.active.remove(&event.task);
                        }
                    }
                    LedgerEventKind::BoardMoved => {
                        if let Some(board_id) = &event.board {
                            let board = boards.entry(board_id.clone()).or_default();
                            match &event.column {
                                Some(column) => {
                                    board.active.insert(event.task.clone(), column.clone());
                                    board
                                        .first_entry
                                        .entry(event.task.clone())
                                        .or_insert(event.at);
                                    let is_done = db.boards.get(board_id).is_some_and(|model| {
                                        model.columns.iter().any(|item| {
                                            item.kind == BoardColumnKind::Done && &item.id == column
                                        })
                                    });
                                    if is_done {
                                        board.done_entry.insert(event.task.clone(), event.at);
                                    }
                                    let last = board
                                        .last_moves
                                        .entry(event.task.clone())
                                        .or_insert_with(|| LedgerBoardMoveState {
                                            at: event.at,
                                            column: None,
                                            last_entered_at: None,
                                            last_entered_column: None,
                                        });
                                    last.at = event.at;
                                    last.column = Some(column.clone());
                                    last.last_entered_at = Some(event.at);
                                    last.last_entered_column = Some(column.clone());
                                }
                                None => {
                                    board.active.remove(&event.task);
                                    let last = board
                                        .last_moves
                                        .entry(event.task.clone())
                                        .or_insert_with(|| LedgerBoardMoveState {
                                            at: event.at,
                                            column: None,
                                            last_entered_at: None,
                                            last_entered_column: None,
                                        });
                                    last.at = event.at;
                                    last.column = None;
                                }
                            }
                        }
                    }
                    _ => {}
                }
                index += 1;
            }
            rollup.pending = states
                .values()
                .filter(|state| state.is_open() && !state.is_started())
                .count() as u32;
            rollup.active = states.values().filter(|state| state.is_started()).count() as u32;
            rollup.open = rollup.pending + rollup.active;
            rollup.done = states.values().filter(|state| state.is_done()).count() as u32;
            rollup.board_counts = boards
                .iter()
                .filter_map(|(board_id, board)| {
                    let mut counts: BTreeMap<ColumnId, u32> = BTreeMap::new();
                    for column in board.active.values() {
                        *counts.entry(column.clone()).or_insert(0) += 1;
                    }
                    (!counts.is_empty()).then(|| (board_id.clone(), counts))
                })
                .collect();
            new_rollups.insert(date, rollup);
        }

        let new_rollup_days = new_rollups.len();
        let mut rollups: BTreeMap<NaiveDate, LedgerRollup> = self
            .rollups
            .iter()
            .cloned()
            .map(|rollup| (rollup.date, rollup))
            .collect();
        for (date, rollup) in new_rollups {
            rollups.insert(date, rollup);
        }
        self.events = kept_events;
        self.rollups = rollups.into_values().collect();
        self.task_states = states
            .into_iter()
            .filter(|(_, state)| *state != LedgerTaskState::default())
            .collect();
        self.boards = boards
            .into_iter()
            .filter(|(_, board)| !board.is_empty())
            .collect();
        let through = cutoff.pred_opt().unwrap_or(cutoff);
        self.compacted_through = Some(match self.compacted_through {
            Some(previous) if previous > through => previous,
            _ => through,
        });
        LedgerCompaction {
            cutoff,
            compacted_through: self.compacted_through,
            removed_events: old_events.len(),
            kept_events: self.events.len(),
            rollup_days: self.rollups.len(),
            new_rollup_days,
            changed: true,
        }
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
            board: None,
            column: None,
        });
        if task.completed {
            events.push(LedgerEvent {
                at: task.completed_at.unwrap_or(created).max(created),
                revision: 0,
                kind: LedgerEventKind::Completed,
                task: task.id.clone(),
                board: None,
                column: None,
            });
        }
        if let Some(trashed_at) = task.trashed_at {
            events.push(LedgerEvent {
                at: trashed_at.max(created),
                revision: 0,
                kind: LedgerEventKind::Trashed,
                task: task.id.clone(),
                board: None,
                column: None,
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
                board: None,
                column: None,
            });
        }
    }
    events.sort_by_key(|event| event.at);
    events
}

impl LedgerFile {
    /// Seed one `board_moved` event per current board card when the ledger has
    /// no board history yet, anchored at the placement's `entered_at` (or the
    /// task's creation date for filter-matched virtual cards). Returns whether
    /// any events were added.
    pub fn ensure_board_events(&mut self, db: &Db) -> bool {
        if self
            .events
            .iter()
            .any(|event| event.kind == LedgerEventKind::BoardMoved)
            || !self.boards.is_empty()
        {
            return false;
        }
        let at = crate::time::now();
        let mut added = Vec::new();
        for board in db.boards.values() {
            let view = crate::query::board_view(db, board, at);
            for column in &view.columns {
                for card in &column.cards {
                    let entered = card
                        .placement
                        .as_ref()
                        .map(|placement| placement.entered_at)
                        .or_else(|| db.tasks.get(&card.task).map(|task| task.created_at))
                        .unwrap_or(at);
                    added.push(LedgerEvent {
                        at: entered,
                        revision: 0,
                        kind: LedgerEventKind::BoardMoved,
                        task: card.task.clone(),
                        board: Some(board.id.clone()),
                        column: Some(column.column.id.clone()),
                    });
                }
            }
        }
        if added.is_empty() {
            return false;
        }
        self.events.extend(added);
        self.events.sort_by_key(|event| (event.at, event.revision));
        true
    }
}

/// Board placement changes (entering/leaving a column) for flow reports.
pub fn diff_board_events(
    before: &BTreeMap<BoardId, Board>,
    after: &BTreeMap<BoardId, Board>,
    at: DateTime<Utc>,
    revision: u64,
) -> Vec<LedgerEvent> {
    let mut events = Vec::new();
    for (board_id, board) in after {
        let previous = before.get(board_id);
        for (task, placement) in &board.placements {
            let changed = previous.is_none_or(|old| {
                old.placements
                    .get(task)
                    .is_none_or(|prior| prior.column != placement.column)
            });
            if changed {
                events.push(LedgerEvent {
                    at,
                    revision,
                    kind: LedgerEventKind::BoardMoved,
                    task: task.clone(),
                    board: Some(board_id.clone()),
                    column: Some(placement.column.clone()),
                });
            }
        }
        if let Some(old) = previous {
            for task in old.placements.keys() {
                if !board.placements.contains_key(task) {
                    events.push(LedgerEvent {
                        at,
                        revision,
                        kind: LedgerEventKind::BoardMoved,
                        task: task.clone(),
                        board: Some(board_id.clone()),
                        column: None,
                    });
                }
            }
        }
    }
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
            board: None,
            column: None,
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
