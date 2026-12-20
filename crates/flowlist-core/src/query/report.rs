//! Read-only summary reports. The first report is `summary`, grouping open and
//! recently completed tasks by project, folder or tag. It uses the same
//! `FilterNode`, urgency score and local-date rules as every other query.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Datelike, Duration, Months, Utc};

use crate::db::Db;
use crate::ids::TagId;
use crate::ledger::{LedgerEvent, LedgerEventKind, LedgerFile};
use crate::model::{FilterNode, Task};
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

#[derive(Clone, Copy, Default)]
struct ReplayState {
    exists: bool,
    completed: bool,
    trashed: bool,
    started: bool,
}

impl ReplayState {
    fn is_open(self) -> bool {
        self.exists && !self.completed && !self.trashed
    }

    fn is_started(self) -> bool {
        self.is_open() && self.started
    }

    fn is_done(self) -> bool {
        self.exists && self.completed && !self.trashed
    }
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
    states: &mut std::collections::HashMap<crate::ids::TaskId, ReplayState>,
    event: &LedgerEvent,
) {
    let state = states.entry(event.task.clone()).or_default();
    match event.kind {
        LedgerEventKind::Created => {
            *state = ReplayState {
                exists: true,
                completed: false,
                trashed: false,
                started: false,
            };
        }
        LedgerEventKind::Completed => {
            if state.exists {
                state.completed = true;
                state.started = false;
            }
        }
        LedgerEventKind::Reopened => {
            if state.exists {
                state.completed = false;
                state.started = false;
            }
        }
        LedgerEventKind::Trashed => {
            if state.exists {
                state.trashed = true;
                state.started = false;
            }
        }
        LedgerEventKind::Restored => {
            if state.exists {
                state.trashed = false;
                state.started = false;
            }
        }
        LedgerEventKind::Deleted => {
            *state = ReplayState::default();
        }
        LedgerEventKind::Started => {
            if state.exists && !state.completed && !state.trashed {
                state.started = true;
            }
        }
        LedgerEventKind::Stopped => {
            state.started = false;
        }
    }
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
    let mut states: std::collections::HashMap<crate::ids::TaskId, ReplayState> =
        std::collections::HashMap::new();

    let first_start = buckets.first().map(|(start, _)| *start).unwrap_or(today);
    let last_end = buckets.last().map(|(_, end)| *end).unwrap_or(today);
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
                    LedgerEventKind::Started | LedgerEventKind::Stopped => {}
                }
            }
            apply_event(&mut states, events[cursor]);
            cursor += 1;
        }
        let _ = last_end;
        point.open = states.values().filter(|state| state.is_open()).count();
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
    let mut states: std::collections::HashMap<crate::ids::TaskId, ReplayState> =
        std::collections::HashMap::new();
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
        let started = states.values().filter(|state| state.is_started()).count();
        let pending = states
            .values()
            .filter(|state| state.is_open() && !state.is_started())
            .count();
        let done = states.values().filter(|state| state.is_done()).count();
        points.push(BurndownPoint {
            start,
            end,
            pending,
            started,
            done,
            open: pending + started,
        });
    }
    points
}
