//! Read-only summary reports. The first report is `summary`, grouping open and
//! recently completed tasks by project, folder or tag. It uses the same
//! `FilterNode`, urgency score and local-date rules as every other query.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Datelike, Duration, Months, Utc};

use crate::db::Db;
use crate::ids::{BoardId, ColumnId, TagId, TaskId};
use crate::ledger::{LedgerEvent, LedgerEventKind, LedgerFile, LedgerTaskState};
use crate::model::{Board, BoardColumnKind, FilterNode, Task};
pub use crate::model::{ReportPeriod, SummaryBy};
use crate::query::perspective;
use crate::time::local_date;
use crate::urgency;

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
    let blockers: BTreeSet<TaskId> = crate::query::availability::blocking_map(db)
        .into_keys()
        .collect();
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
            urgency::score_with_blocking(db, task, at, blockers.contains(&task.id))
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

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryPoint {
    pub start: chrono::NaiveDate,
    pub end: chrono::NaiveDate,
    pub created: usize,
    pub completed: usize,
    pub reopened: usize,
    pub trashed: usize,
    pub restored: usize,
    pub deleted: usize,
    /// Open (created, not completed, not trashed) tasks at the end of the bucket.
    pub open: usize,
}

/// Status counts at the end of a burndown bucket.
#[derive(Clone, Debug, PartialEq)]
pub struct BurndownPoint {
    pub start: chrono::NaiveDate,
    pub end: chrono::NaiveDate,
    /// Open tasks not currently started.
    pub pending: usize,
    /// Open tasks marked active/started at the end of the bucket.
    pub started: usize,
    /// Tasks completed and not trashed/deleted at the end of the bucket.
    pub done: usize,
    /// Total open work (pending + started).
    pub open: usize,
}

fn week_bounds_for(
    today: chrono::NaiveDate,
    week_start: chrono::Weekday,
) -> (chrono::NaiveDate, chrono::NaiveDate) {
    let current = today.weekday().num_days_from_monday() as i64;
    let start_index = week_start.num_days_from_monday() as i64;
    let offset = (current - start_index).rem_euclid(7);
    let start = today - Duration::days(offset);
    (start, start + Duration::days(6))
}

fn bucket_start(
    period: ReportPeriod,
    date: chrono::NaiveDate,
    week_start: chrono::Weekday,
) -> chrono::NaiveDate {
    match period {
        ReportPeriod::Day => date,
        ReportPeriod::Week => week_bounds_for(date, week_start).0,
        ReportPeriod::Month => {
            chrono::NaiveDate::from_ymd_opt(date.year(), date.month(), 1).unwrap_or(date)
        }
        ReportPeriod::Year => chrono::NaiveDate::from_ymd_opt(date.year(), 1, 1).unwrap_or(date),
    }
}

fn bucket_end(period: ReportPeriod, start: chrono::NaiveDate) -> chrono::NaiveDate {
    match period {
        ReportPeriod::Day => start,
        ReportPeriod::Week => start + Duration::days(6),
        ReportPeriod::Month => start
            .checked_add_months(Months::new(1))
            .map(|next| next - Duration::days(1))
            .unwrap_or(start),
        ReportPeriod::Year => chrono::NaiveDate::from_ymd_opt(start.year() + 1, 1, 1)
            .map(|next| next - Duration::days(1))
            .unwrap_or(start),
    }
}

fn shift_bucket(
    period: ReportPeriod,
    start: chrono::NaiveDate,
    steps_back: u32,
) -> chrono::NaiveDate {
    match period {
        ReportPeriod::Day => start - Duration::days(steps_back as i64),
        ReportPeriod::Week => start - Duration::days(steps_back as i64 * 7),
        ReportPeriod::Month => start
            .checked_sub_months(Months::new(steps_back))
            .unwrap_or(start),
        ReportPeriod::Year => {
            chrono::NaiveDate::from_ymd_opt(start.year() - steps_back as i32, 1, 1).unwrap_or(start)
        }
    }
}

fn apply_event(
    states: &mut std::collections::HashMap<crate::ids::TaskId, LedgerTaskState>,
    event: &LedgerEvent,
) {
    states.entry(event.task.clone()).or_default().apply(event);
}

fn carried_states(
    ledger: &LedgerFile,
) -> std::collections::HashMap<crate::ids::TaskId, LedgerTaskState> {
    ledger
        .task_states
        .iter()
        .map(|(task, state)| (task.clone(), *state))
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowColumn {
    pub id: ColumnId,
    pub name: String,
    pub kind: BoardColumnKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowCardAge {
    pub task: TaskId,
    pub title: String,
    pub entered_at: DateTime<Utc>,
    pub age_hours: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowAgingColumn {
    pub id: ColumnId,
    pub name: String,
    pub kind: BoardColumnKind,
    pub wip_limit: Option<u32>,
    pub count: usize,
    pub over_wip: bool,
    pub avg_age_hours: Option<f64>,
    pub oldest_age_hours: Option<f64>,
    pub cards: Vec<FlowCardAge>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowCycleItem {
    pub task: TaskId,
    pub title: String,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub cycle_hours: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowCycleSummary {
    pub count: usize,
    pub avg_hours: Option<f64>,
    pub median_hours: Option<f64>,
    pub p90_hours: Option<f64>,
    pub completed: Vec<FlowCycleItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowPoint {
    pub start: chrono::NaiveDate,
    pub end: chrono::NaiveDate,
    /// Counts aligned with `FlowReport::columns`.
    pub counts: Vec<usize>,
    pub total: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlowReport {
    pub board: BoardId,
    pub name: String,
    pub columns: Vec<FlowColumn>,
    pub aging: Vec<FlowAgingColumn>,
    pub cycle: FlowCycleSummary,
    pub cumulative: Vec<FlowPoint>,
}

fn round_hours(value: f64) -> f64 {
    (value.max(0.0) * 100.0).round() / 100.0
}

fn board_event_time(
    events: &[&LedgerEvent],
    board: &BoardId,
    task: &TaskId,
    column: Option<&ColumnId>,
) -> Option<DateTime<Utc>> {
    events
        .iter()
        .rev()
        .find(|event| {
            event.kind == LedgerEventKind::BoardMoved
                && event.board.as_ref() == Some(board)
                && &event.task == task
                && match column {
                    Some(column) => event.column.as_ref() == Some(column),
                    None => event.column.is_some(),
                }
        })
        .map(|event| event.at)
}

fn carried_board_event_time(
    ledger: &LedgerFile,
    board: &BoardId,
    task: &TaskId,
    column: Option<&ColumnId>,
) -> Option<DateTime<Utc>> {
    let moved = ledger.boards.get(board)?.last_moves.get(task)?;
    match column {
        Some(column) => {
            if moved.column.as_ref() == Some(column) {
                Some(moved.at)
            } else if moved.last_entered_column.as_ref() == Some(column) {
                moved.last_entered_at
            } else {
                None
            }
        }
        None => moved.last_entered_at,
    }
}

fn sorted_board_events<'a>(ledger: &'a LedgerFile) -> Vec<&'a LedgerEvent> {
    let mut events: Vec<&LedgerEvent> = ledger
        .events
        .iter()
        .filter(|event| {
            event.kind == LedgerEventKind::BoardMoved
                || matches!(
                    event.kind,
                    LedgerEventKind::Deleted | LedgerEventKind::Trashed
                )
        })
        .collect();
    events.sort_by(|left, right| {
        left.at
            .cmp(&right.at)
            .then(left.revision.cmp(&right.revision))
    });
    events
}

/// Per-card age in each column of a board, based on placement `entered_at`
/// (falling back to the latest board-move event or task creation).
pub fn flow_aging(
    db: &Db,
    ledger: &LedgerFile,
    board: &Board,
    at: DateTime<Utc>,
) -> Vec<FlowAgingColumn> {
    let view = crate::query::board_view(db, board, at);
    let events = sorted_board_events(ledger);
    view.columns
        .iter()
        .map(|column| {
            let mut cards: Vec<FlowCardAge> = column
                .cards
                .iter()
                .map(|card| {
                    let title = db
                        .tasks
                        .get(&card.task)
                        .map(|task| task.title.clone())
                        .unwrap_or_else(|| "Deleted task".to_string());
                    let entered_at = card
                        .placement
                        .as_ref()
                        .map(|placement| placement.entered_at)
                        .or_else(|| {
                            board_event_time(
                                &events,
                                &board.id,
                                &card.task,
                                Some(&column.column.id),
                            )
                        })
                        .or_else(|| board_event_time(&events, &board.id, &card.task, None))
                        .or_else(|| {
                            carried_board_event_time(
                                ledger,
                                &board.id,
                                &card.task,
                                Some(&column.column.id),
                            )
                        })
                        .or_else(|| carried_board_event_time(ledger, &board.id, &card.task, None))
                        .or_else(|| db.tasks.get(&card.task).map(|task| task.created_at))
                        .unwrap_or(at);
                    let age_hours = (at - entered_at).num_seconds().max(0) as f64 / 3600.0;
                    FlowCardAge {
                        task: card.task.clone(),
                        title,
                        entered_at,
                        age_hours: round_hours(age_hours),
                    }
                })
                .collect();
            cards.sort_by(|left, right| {
                right
                    .age_hours
                    .total_cmp(&left.age_hours)
                    .then_with(|| left.title.cmp(&right.title))
            });
            let count = cards.len();
            let avg_age_hours = (count > 0).then(|| {
                round_hours(cards.iter().map(|card| card.age_hours).sum::<f64>() / count as f64)
            });
            let oldest_age_hours = cards
                .iter()
                .map(|card| card.age_hours)
                .max_by(|a, b| a.total_cmp(b))
                .map(round_hours);
            FlowAgingColumn {
                id: column.column.id.clone(),
                name: column.column.name.clone(),
                kind: column.column.kind,
                wip_limit: column.column.wip_limit,
                count,
                over_wip: column
                    .column
                    .wip_limit
                    .is_some_and(|limit| count > limit as usize),
                avg_age_hours,
                oldest_age_hours,
                cards,
            }
        })
        .collect()
}

/// Cycle time from first board entry to entering a Done column for completed
/// cards, with average, median and 90th-percentile hours.
pub fn flow_cycle(
    db: &Db,
    ledger: &LedgerFile,
    board: &Board,
    at: DateTime<Utc>,
) -> FlowCycleSummary {
    let done_columns: BTreeSet<ColumnId> = board
        .columns
        .iter()
        .filter(|column| column.kind == BoardColumnKind::Done)
        .map(|column| column.id.clone())
        .collect();
    let events = sorted_board_events(ledger);
    let carried = ledger.boards.get(&board.id);
    let mut first_entry: std::collections::HashMap<TaskId, DateTime<Utc>> = carried
        .map(|state| {
            state
                .first_entry
                .iter()
                .map(|(task, at)| (task.clone(), *at))
                .collect()
        })
        .unwrap_or_default();
    let mut done_entry: std::collections::HashMap<TaskId, DateTime<Utc>> = carried
        .map(|state| {
            state
                .done_entry
                .iter()
                .map(|(task, at)| (task.clone(), *at))
                .collect()
        })
        .unwrap_or_default();
    for event in &events {
        if event.kind != LedgerEventKind::BoardMoved || event.board.as_ref() != Some(&board.id) {
            continue;
        }
        if let Some(column) = &event.column {
            first_entry.entry(event.task.clone()).or_insert(event.at);
            if done_columns.contains(column) {
                done_entry.insert(event.task.clone(), event.at);
            }
        }
    }
    // Include current Done cards even when no move event was recorded.
    let view = crate::query::board_view(db, board, at);
    for column in &view.columns {
        if !done_columns.contains(&column.column.id) {
            continue;
        }
        for card in &column.cards {
            let done_at = card
                .placement
                .as_ref()
                .map(|placement| placement.entered_at)
                .or_else(|| done_entry.get(&card.task).copied())
                .unwrap_or(at);
            done_entry.entry(card.task.clone()).or_insert(done_at);
            first_entry.entry(card.task.clone()).or_insert(done_at);
        }
    }
    let mut completed: Vec<FlowCycleItem> = done_entry
        .into_iter()
        .filter_map(|(task_id, done_at)| {
            let task = db.tasks.get(&task_id)?;
            if task.is_trashed() {
                return None;
            }
            let started_at = first_entry
                .get(&task_id)
                .copied()
                .unwrap_or(task.created_at)
                .min(done_at);
            let cycle_hours = (done_at - started_at).num_seconds().max(0) as f64 / 3600.0;
            Some(FlowCycleItem {
                task: task_id,
                title: task.title.clone(),
                started_at,
                completed_at: done_at,
                cycle_hours: round_hours(cycle_hours),
            })
        })
        .collect();
    completed.sort_by(|left, right| right.completed_at.cmp(&left.completed_at));
    let count = completed.len();
    let mut hours: Vec<f64> = completed.iter().map(|item| item.cycle_hours).collect();
    hours.sort_by(|a, b| a.total_cmp(b));
    let avg_hours = (count > 0).then(|| round_hours(hours.iter().sum::<f64>() / count as f64));
    let median_hours = (count > 0).then(|| {
        if count % 2 == 0 {
            round_hours((hours[count / 2 - 1] + hours[count / 2]) / 2.0)
        } else {
            hours[count / 2]
        }
    });
    let p90_hours = (count > 0).then(|| {
        let index = ((count as f64 * 0.9).ceil() as usize).saturating_sub(1);
        hours[index.min(count - 1)]
    });
    FlowCycleSummary {
        count,
        avg_hours,
        median_hours,
        p90_hours,
        completed,
    }
}

/// End-of-bucket card counts per column by replaying board-move events.
pub fn flow_cumulative(
    db: &Db,
    ledger: &LedgerFile,
    board: &Board,
    at: DateTime<Utc>,
    period: ReportPeriod,
    periods: usize,
) -> (Vec<FlowColumn>, Vec<FlowPoint>) {
    let periods = periods.clamp(1, 520);
    let columns: Vec<FlowColumn> = board
        .columns
        .iter()
        .map(|column| FlowColumn {
            id: column.id.clone(),
            name: column.name.clone(),
            kind: column.kind,
        })
        .collect();
    let index: std::collections::HashMap<ColumnId, usize> = columns
        .iter()
        .enumerate()
        .map(|(position, column)| (column.id.clone(), position))
        .collect();
    let today = local_date(at);
    let week_start = db.settings.week_start();
    let current_start = bucket_start(period, today, week_start);
    let mut buckets: Vec<(chrono::NaiveDate, chrono::NaiveDate)> = (0..periods)
        .map(|back| {
            let start = shift_bucket(period, current_start, back as u32);
            (start, bucket_end(period, start))
        })
        .collect();
    buckets.reverse();
    let events = sorted_board_events(ledger);
    let mut states: std::collections::HashMap<TaskId, ColumnId> = ledger
        .boards
        .get(&board.id)
        .map(|state| {
            state
                .active
                .iter()
                .map(|(task, column)| (task.clone(), column.clone()))
                .collect()
        })
        .unwrap_or_default();
    let first_start = buckets.first().map(|(start, _)| *start).unwrap_or(today);
    let mut cursor = 0usize;
    let apply =
        |states: &mut std::collections::HashMap<TaskId, ColumnId>, event: &LedgerEvent| match event
            .kind
        {
            LedgerEventKind::Deleted | LedgerEventKind::Trashed => {
                states.remove(&event.task);
            }
            LedgerEventKind::BoardMoved if event.board.as_ref() == Some(&board.id) => {
                match &event.column {
                    Some(column) if index.contains_key(column) => {
                        states.insert(event.task.clone(), column.clone());
                    }
                    _ => {
                        states.remove(&event.task);
                    }
                }
            }
            _ => {}
        };
    while cursor < events.len() && local_date(events[cursor].at) < first_start {
        apply(&mut states, events[cursor]);
        cursor += 1;
    }
    let mut points = Vec::with_capacity(buckets.len());
    for (start, end) in buckets {
        while cursor < events.len() {
            if local_date(events[cursor].at) > end {
                break;
            }
            apply(&mut states, events[cursor]);
            cursor += 1;
        }
        let counts = if ledger
            .compacted_through
            .is_some_and(|through| end <= through)
        {
            let rolled =
                rollup_at(ledger, end).and_then(|rollup| rollup.board_counts.get(&board.id));
            columns
                .iter()
                .map(|column| {
                    rolled
                        .and_then(|counts| counts.get(&column.id))
                        .copied()
                        .unwrap_or(0) as usize
                })
                .collect::<Vec<_>>()
        } else {
            let mut counts = vec![0usize; columns.len()];
            for column in states.values() {
                if let Some(position) = index.get(column) {
                    counts[*position] += 1;
                }
            }
            counts
        };
        let total = counts.iter().sum();
        points.push(FlowPoint {
            start,
            end,
            counts,
            total,
        });
    }
    (columns, points)
}

pub fn flow_report(
    db: &Db,
    ledger: &LedgerFile,
    at: DateTime<Utc>,
    board_id: Option<&BoardId>,
    period: ReportPeriod,
    periods: usize,
) -> Option<FlowReport> {
    let board = match board_id {
        Some(id) => db.boards.get(id),
        None => db
            .boards
            .values()
            .filter(|board| !board.archived)
            .min_by_key(|board| (board.position, board.name.to_lowercase()))
            .or_else(|| {
                db.boards
                    .values()
                    .min_by_key(|board| (board.position, board.name.to_lowercase()))
            }),
    }?;
    let aging = flow_aging(db, ledger, board, at);
    let cycle = flow_cycle(db, ledger, board, at);
    let (columns, cumulative) = flow_cumulative(db, ledger, board, at, period, periods);
    Some(FlowReport {
        board: board.id.clone(),
        name: board.name.clone(),
        columns,
        aging,
        cycle,
        cumulative,
    })
}

fn rollup_at(ledger: &LedgerFile, date: chrono::NaiveDate) -> Option<&crate::ledger::LedgerRollup> {
    ledger
        .rollups
        .iter()
        .filter(|rollup| rollup.date <= date)
        .max_by_key(|rollup| rollup.date)
}

fn add_rollup_counts(point: &mut HistoryPoint, rollup: &crate::ledger::LedgerRollup) {
    point.created += rollup.created as usize;
    point.completed += rollup.completed as usize;
    point.reopened += rollup.reopened as usize;
    point.trashed += rollup.trashed as usize;
    point.restored += rollup.restored as usize;
    point.deleted += rollup.deleted as usize;
}

/// Bucket the ledger into history points ending with the period containing
/// `at`. Works for both history and burndown (the latter uses `open`).
pub fn history(
    db: &Db,
    ledger: &LedgerFile,
    at: DateTime<Utc>,
    period: ReportPeriod,
    periods: usize,
) -> Vec<HistoryPoint> {
    let periods = periods.clamp(1, 520);
    let today = local_date(at);
    let week_start = db.settings.week_start();
    let current_start = bucket_start(period, today, week_start);
    let mut buckets: Vec<(chrono::NaiveDate, chrono::NaiveDate)> = (0..periods)
        .map(|back| {
            let start = shift_bucket(period, current_start, back as u32);
            (start, bucket_end(period, start))
        })
        .collect();
    buckets.reverse();

    let mut events: Vec<&LedgerEvent> = ledger.events.iter().collect();
    events.sort_by(|left, right| {
        left.at
            .cmp(&right.at)
            .then(left.revision.cmp(&right.revision))
    });
    let mut states = carried_states(ledger);

    let first_start = buckets.first().map(|(start, _)| *start).unwrap_or(today);
    let mut cursor = 0usize;
    // Warm up state with events before the first bucket.
    while cursor < events.len() && local_date(events[cursor].at) < first_start {
        apply_event(&mut states, events[cursor]);
        cursor += 1;
    }

    let mut points = Vec::with_capacity(buckets.len());
    for (start, end) in buckets {
        let mut point = HistoryPoint {
            start,
            end,
            created: 0,
            completed: 0,
            reopened: 0,
            trashed: 0,
            restored: 0,
            deleted: 0,
            open: 0,
        };
        for rollup in ledger
            .rollups
            .iter()
            .filter(|rollup| rollup.date >= start && rollup.date <= end)
        {
            add_rollup_counts(&mut point, rollup);
        }
        while cursor < events.len() {
            let date = local_date(events[cursor].at);
            if date > end {
                break;
            }
            if date >= start {
                match events[cursor].kind {
                    LedgerEventKind::Created => point.created += 1,
                    LedgerEventKind::Completed => point.completed += 1,
                    LedgerEventKind::Reopened => point.reopened += 1,
                    LedgerEventKind::Trashed => point.trashed += 1,
                    LedgerEventKind::Restored => point.restored += 1,
                    LedgerEventKind::Deleted => point.deleted += 1,
                    LedgerEventKind::Started
                    | LedgerEventKind::Stopped
                    | LedgerEventKind::BoardMoved => {}
                }
            }
            apply_event(&mut states, events[cursor]);
            cursor += 1;
        }
        let rolled = ledger
            .compacted_through
            .is_some_and(|through| end <= through);
        point.open = if rolled {
            rollup_at(ledger, end)
                .map(|rollup| rollup.open as usize)
                .unwrap_or(0)
        } else {
            states.values().filter(|state| state.is_open()).count()
        };
        points.push(point);
    }
    points
}

/// Replay the ledger into end-of-bucket pending, active and completed counts
/// for a Taskwarrior-style stacked burndown chart.
pub fn burndown(
    db: &Db,
    ledger: &LedgerFile,
    at: DateTime<Utc>,
    period: ReportPeriod,
    periods: usize,
) -> Vec<BurndownPoint> {
    let periods = periods.clamp(1, 520);
    let today = local_date(at);
    let week_start = db.settings.week_start();
    let current_start = bucket_start(period, today, week_start);
    let mut buckets: Vec<(chrono::NaiveDate, chrono::NaiveDate)> = (0..periods)
        .map(|back| {
            let start = shift_bucket(period, current_start, back as u32);
            (start, bucket_end(period, start))
        })
        .collect();
    buckets.reverse();

    let mut events: Vec<&LedgerEvent> = ledger.events.iter().collect();
    events.sort_by(|left, right| {
        left.at
            .cmp(&right.at)
            .then(left.revision.cmp(&right.revision))
    });
    let mut states = carried_states(ledger);
    let first_start = buckets.first().map(|(start, _)| *start).unwrap_or(today);
    let mut cursor = 0usize;
    while cursor < events.len() && local_date(events[cursor].at) < first_start {
        apply_event(&mut states, events[cursor]);
        cursor += 1;
    }
    let mut points = Vec::with_capacity(buckets.len());
    for (start, end) in buckets {
        while cursor < events.len() {
            if local_date(events[cursor].at) > end {
                break;
            }
            apply_event(&mut states, events[cursor]);
            cursor += 1;
        }
        let rolled = ledger
            .compacted_through
            .is_some_and(|through| end <= through);
        let (pending, started, done, open) = if rolled {
            match rollup_at(ledger, end) {
                Some(rollup) => (
                    rollup.pending as usize,
                    rollup.active as usize,
                    rollup.done as usize,
                    rollup.open as usize,
                ),
                None => (0, 0, 0, 0),
            }
        } else {
            let started = states.values().filter(|state| state.is_started()).count();
            let pending = states
                .values()
                .filter(|state| state.is_open() && !state.is_started())
                .count();
            let done = states.values().filter(|state| state.is_done()).count();
            (pending, started, done, pending + started)
        };
        points.push(BurndownPoint {
            start,
            end,
            pending,
            started,
            done,
            open,
        });
    }
    points
}
