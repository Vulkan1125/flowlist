use chrono::{Duration, NaiveTime, Utc};
use flowlist_core::command::{Command, NewTask};
use flowlist_core::db::Db;
use flowlist_core::ids::{ColumnId, TaskId};
use flowlist_core::ledger::{LedgerEvent, LedgerEventKind, LedgerFile};
use flowlist_core::model::{Board, BoardColumn, CardPlacement, ReportPeriod, Task};
use flowlist_core::paths::DataPaths;
use flowlist_core::persist;
use flowlist_core::query::report::{ReportPeriod as Period, burndown, flow_report, history};
use flowlist_core::store::Store;
use flowlist_core::time::{local_date, local_to_utc, now};
use tempfile::TempDir;

fn setup() -> (TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    (dir, paths)
}

fn day_at(date: chrono::NaiveDate) -> chrono::DateTime<Utc> {
    local_to_utc(date, NaiveTime::from_hms_opt(12, 0, 0).unwrap())
}

fn event(
    at: chrono::DateTime<Utc>,
    revision: u64,
    kind: LedgerEventKind,
    task: &TaskId,
) -> LedgerEvent {
    LedgerEvent {
        at,
        revision,
        kind,
        task: task.clone(),
        board: None,
        column: None,
    }
}

fn sample_ledger(today: chrono::NaiveDate) -> (LedgerFile, Vec<(&'static str, chrono::NaiveDate)>) {
    let date = |days_ago: i64| today - Duration::days(days_ago);
    let t1 = TaskId::new();
    let t2 = TaskId::new();
    let t3 = TaskId::new();
    let t4 = TaskId::new();
    let t5 = TaskId::new();
    let t6 = TaskId::new();
    let specs: Vec<(chrono::NaiveDate, LedgerEventKind, &TaskId)> = vec![
        (date(13), LedgerEventKind::Created, &t5),
        (date(13), LedgerEventKind::Started, &t5),
        (date(13), LedgerEventKind::Completed, &t5),
        (date(12), LedgerEventKind::Created, &t4),
        (date(12), LedgerEventKind::Created, &t6),
        (date(11), LedgerEventKind::Created, &t3),
        (date(10), LedgerEventKind::Created, &t1),
        (date(9), LedgerEventKind::Created, &t2),
        (date(9), LedgerEventKind::Started, &t1),
        (date(9), LedgerEventKind::Trashed, &t6),
        (date(8), LedgerEventKind::Completed, &t1),
        (date(7), LedgerEventKind::Trashed, &t2),
        (date(6), LedgerEventKind::Reopened, &t1),
        (date(6), LedgerEventKind::Restored, &t6),
        (date(5), LedgerEventKind::Restored, &t2),
        (date(5), LedgerEventKind::Started, &t1),
        (date(4), LedgerEventKind::Stopped, &t1),
        (date(3), LedgerEventKind::Deleted, &t3),
        (date(2), LedgerEventKind::Completed, &t2),
        (date(2), LedgerEventKind::Started, &t4),
        (date(1), LedgerEventKind::Completed, &t1),
        (date(1), LedgerEventKind::Completed, &t6),
        (date(0), LedgerEventKind::Started, &t4),
    ];
    let events = specs
        .into_iter()
        .enumerate()
        .map(|(index, (when, kind, task))| LedgerEvent {
            at: if when == today { now() } else { day_at(when) },
            revision: index as u64 + 1,
            kind,
            task: task.clone(),
            board: None,
            column: None,
        })
        .collect();
    let mut expected_dates = vec![("t1", date(10)), ("t2", date(9)), ("t3", date(11))];
    expected_dates.sort_by_key(|(_, date)| *date);
    (
        LedgerFile {
            events,
            ..LedgerFile::default()
        },
        expected_dates,
    )
}

#[test]
fn compaction_preserves_history_and_burndown_across_buckets() {
    let today = local_date(now());
    let cutoff = today - Duration::days(4);
    let (ledger, _) = sample_ledger(today);
    let db = Db::new();
    let at = now();
    let periods = [
        (ReportPeriod::Day, 14usize),
        (ReportPeriod::Week, 5),
        (ReportPeriod::Month, 4),
        (ReportPeriod::Year, 3),
    ];
    let history_before: Vec<_> = periods
        .iter()
        .map(|(period, count)| history(&db, &ledger, at, *period, *count))
        .collect();
    let burndown_before: Vec<_> = periods
        .iter()
        .map(|(period, count)| burndown(&db, &ledger, at, *period, *count))
        .collect();

    let mut compacted = ledger.clone();
    let outcome = compacted.compact(&db, cutoff);
    assert!(outcome.changed);
    assert_eq!(outcome.cutoff, cutoff);
    assert_eq!(outcome.compacted_through, Some(cutoff - Duration::days(1)));
    assert!(outcome.removed_events > 0);
    assert_eq!(outcome.removed_events, 16);
    assert_eq!(outcome.kept_events, 7);
    assert_eq!(outcome.rollup_days, 9);
    assert!(
        compacted
            .events
            .iter()
            .all(|event| local_date(event.at) >= cutoff)
    );
    assert!(!compacted.rollups.is_empty());
    assert!(compacted.task_states.values().any(|state| state.is_open()));

    for (index, (period, count)) in periods.iter().enumerate() {
        assert_eq!(
            history(&db, &compacted, at, *period, *count),
            history_before[index],
            "history changed for {} × {count}",
            period.slug()
        );
        assert_eq!(
            burndown(&db, &compacted, at, *period, *count),
            burndown_before[index],
            "burndown changed for {} × {count}",
            period.slug()
        );
    }

    // Appending new events after compaction continues from the carried state.
    let t7 = TaskId::new();
    let t8 = TaskId::new();
    let appended = vec![
        event(
            now() + Duration::seconds(1),
            100,
            LedgerEventKind::Created,
            &t7,
        ),
        event(
            now() + Duration::seconds(1),
            100,
            LedgerEventKind::Completed,
            &t7,
        ),
        event(
            now() + Duration::seconds(1),
            101,
            LedgerEventKind::Created,
            &t8,
        ),
        event(
            now() + Duration::seconds(1),
            101,
            LedgerEventKind::Started,
            &t8,
        ),
    ];
    let mut original = ledger.clone();
    original.append(appended.clone());
    compacted.append(appended);
    for (period, count) in periods {
        assert_eq!(
            history(&db, &compacted, at, period, count),
            history(&db, &original, at, period, count),
            "history diverged after append for {} × {count}",
            period.slug()
        );
        assert_eq!(
            burndown(&db, &compacted, at, period, count),
            burndown(&db, &original, at, period, count),
            "burndown diverged after append for {} × {count}",
            period.slug()
        );
    }

    // Compacting a second time folds the newer raw days into rollups too.
    let second_cutoff = today - Duration::days(1);
    let second = compacted.compact(&db, second_cutoff);
    assert!(second.changed);
    assert_eq!(second.compacted_through, Some(today - Duration::days(2)));
    for (period, count) in periods {
        assert_eq!(
            history(&db, &compacted, at, period, count),
            history(&db, &original, at, period, count),
            "history diverged after re-compaction for {} × {count}",
            period.slug()
        );
        assert_eq!(
            burndown(&db, &compacted, at, period, count),
            burndown(&db, &original, at, period, count),
            "burndown diverged after re-compaction for {} × {count}",
            period.slug()
        );
    }
    let noop = compacted.compact(&db, second_cutoff);
    assert!(!noop.changed);
    assert_eq!(noop.removed_events, 0);
}

#[test]
fn compaction_preserves_flow_cycle_aging_and_cumulative_counts() {
    let today = local_date(now());
    let date = |days_ago: i64| today - Duration::days(days_ago);
    let cutoff = date(4);
    let mut db = Db::new();
    let mut board = Board::new("Flow board");
    let backlog = BoardColumn::new("Backlog");
    let doing = BoardColumn::new("Doing");
    let done = BoardColumn::done("Done");
    board.columns = vec![backlog.clone(), doing.clone(), done.clone()];
    let board_id = board.id.clone();

    let mut tasks = Vec::new();
    for (title, created_ago) in [("T1", 12), ("T2", 12), ("T3", 12)] {
        let mut task = Task::new(title);
        task.created_at = day_at(date(created_ago));
        let id = task.id.clone();
        db.tasks.insert(id.clone(), task);
        tasks.push(id);
    }
    let (t1, t2, t3) = (tasks[0].clone(), tasks[1].clone(), tasks[2].clone());

    let place = |column: &ColumnId, entered: chrono::DateTime<Utc>| CardPlacement {
        column: column.clone(),
        rank: 1.0,
        entered_at: entered,
        previous: None,
        color: None,
        manual: false,
    };
    board
        .placements
        .insert(t1.clone(), place(&done.id, day_at(date(1))));
    board
        .placements
        .insert(t2.clone(), place(&doing.id, day_at(date(3))));
    board
        .placements
        .insert(t3.clone(), place(&done.id, day_at(date(8))));
    db.boards.insert(board_id.clone(), board);

    let board_event = |when: chrono::NaiveDate,
                       revision: u64,
                       task: &TaskId,
                       column: Option<&ColumnId>| LedgerEvent {
        at: if when == today { now() } else { day_at(when) },
        revision,
        kind: LedgerEventKind::BoardMoved,
        task: task.clone(),
        board: Some(board_id.clone()),
        column: column.cloned(),
    };
    let mut ledger = LedgerFile::default();
    ledger.events = vec![
        board_event(date(11), 1, &t1, Some(&backlog.id)),
        board_event(date(10), 2, &t2, Some(&backlog.id)),
        board_event(date(9), 3, &t1, Some(&doing.id)),
        board_event(date(9), 4, &t3, Some(&backlog.id)),
        board_event(date(8), 5, &t3, Some(&done.id)),
        board_event(date(7), 6, &t2, Some(&doing.id)),
        board_event(date(3), 7, &t2, Some(&doing.id)),
        board_event(date(1), 8, &t1, Some(&done.id)),
    ];

    let at = now();
    let periods = [
        (Period::Day, 14usize),
        (Period::Week, 5),
        (Period::Month, 4),
    ];
    let before: Vec<_> = periods
        .iter()
        .map(|(period, count)| {
            flow_report(&db, &ledger, at, Some(&board_id), *period, *count).unwrap()
        })
        .collect();

    let mut compacted = ledger.clone();
    let outcome = compacted.compact(&db, cutoff);
    assert!(outcome.changed);
    assert_eq!(outcome.removed_events, 6);
    assert!(compacted.boards.contains_key(&board_id));
    assert!(!compacted.ensure_board_events(&db));
    assert!(
        compacted
            .events
            .iter()
            .all(|event| local_date(event.at) >= cutoff)
    );

    for (index, (period, count)) in periods.iter().enumerate() {
        let after = flow_report(&db, &compacted, at, Some(&board_id), *period, *count).unwrap();
        assert_eq!(
            after,
            before[index],
            "flow report changed for {}",
            period.slug()
        );
    }

    // A newer move after compaction must produce the same flow report.
    let mut moved = ledger.clone();
    let newer = board_event(date(0), 9, &t2, Some(&done.id));
    moved.events.push(newer.clone());
    compacted.events.push(newer);
    for (period, count) in periods {
        assert_eq!(
            flow_report(&db, &compacted, at, Some(&board_id), period, count).unwrap(),
            flow_report(&db, &moved, at, Some(&board_id), period, count).unwrap(),
            "flow report diverged after newer move for {}",
            period.slug()
        );
    }
}

#[test]
fn store_compaction_is_dry_runnable_persistent_and_does_not_rebootstrap() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    store
        .execute(Command::CreateTask(NewTask::new("Today task")))
        .unwrap();
    drop(store);

    // Put an older lifecycle history beside the real today event.
    let mut ledger = persist::load_ledger(&paths);
    let old_task = TaskId::new();
    let today = local_date(now());
    let old_day = day_at(today - Duration::days(5));
    ledger
        .events
        .insert(0, event(old_day, 1, LedgerEventKind::Created, &old_task));
    ledger.events.insert(
        1,
        event(
            day_at(today - Duration::days(4)),
            2,
            LedgerEventKind::Completed,
            &old_task,
        ),
    );
    persist::save_ledger(&paths, &ledger).unwrap();

    let mut store = Store::open(paths.clone()).unwrap();
    let at = now();
    let history_before = history(store.db(), store.ledger(), at, ReportPeriod::Day, 10);
    let burndown_before = burndown(store.db(), store.ledger(), at, ReportPeriod::Day, 10);
    let cutoff = today - Duration::days(2);

    let preview = store.compact_ledger(cutoff, true).unwrap();
    assert!(preview.changed);
    assert_eq!(preview.removed_events, 2);
    assert_eq!(
        store.ledger().events.len(),
        3,
        "dry run must not mutate memory"
    );
    assert_eq!(
        persist::load_ledger(&paths).events.len(),
        3,
        "dry run must not write disk"
    );

    let outcome = store.compact_ledger(cutoff, false).unwrap();
    assert!(outcome.changed);
    assert_eq!(outcome.removed_events, 2);
    assert_eq!(store.ledger().events.len(), 1);
    assert!(!store.ledger().rollups.is_empty());
    assert_eq!(
        store.ledger().compacted_through,
        Some(cutoff - Duration::days(1))
    );
    assert_eq!(
        history(store.db(), store.ledger(), at, ReportPeriod::Day, 10),
        history_before
    );
    assert_eq!(
        burndown(store.db(), store.ledger(), at, ReportPeriod::Day, 10),
        burndown_before
    );

    drop(store);
    let mut reopened = Store::open(paths.clone()).unwrap();
    assert_eq!(
        reopened.ledger().events.len(),
        1,
        "reopening must not bootstrap events over rollups"
    );
    assert!(!reopened.ledger().rollups.is_empty());
    assert_eq!(
        history(reopened.db(), reopened.ledger(), at, ReportPeriod::Day, 10),
        history_before
    );
    reopened
        .execute(Command::CreateTask(NewTask::new("After compaction")))
        .unwrap();
    assert_eq!(reopened.ledger().events.len(), 2);
    let after_history = history(reopened.db(), reopened.ledger(), at, ReportPeriod::Day, 10);
    assert_eq!(
        after_history.last().unwrap().created,
        history_before.last().unwrap().created + 1
    );
    assert_eq!(
        after_history.last().unwrap().open,
        history_before.last().unwrap().open + 1
    );
    assert_eq!(reopened.ledger().summary().events, 2);
}
