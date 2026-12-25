use chrono::{Duration, Utc};
use flowlist_core::command::{Command, NewBoard, NewProject, NewTask};
use flowlist_core::db::Db;
use flowlist_core::ids::{BoardId, ColumnId};
use flowlist_core::ledger::{LedgerEvent, LedgerEventKind, LedgerFile};
use flowlist_core::model::{BoardColumn, CardPlacement, CardPosition, ReportPeriod, Task};
use flowlist_core::paths::DataPaths;
use flowlist_core::query::report::{flow_cumulative, flow_cycle, flow_report};
use flowlist_core::store::Store;
use flowlist_core::time::now;
use tempfile::TempDir;

fn setup() -> (TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    (dir, paths)
}

#[test]
fn board_moves_emit_ledger_events_and_feed_flow_reports() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let project = store
        .execute(Command::CreateProject(NewProject::new("Work")))
        .unwrap()
        .created[0]
        .clone();
    let project = store.db().resolve_project(&project).unwrap();
    let mut task = NewTask::new("Ship flow");
    task.project = Some(project);
    let task_id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
    let task_id = store.db().resolve_task(&task_id).unwrap();
    let mut new_board = NewBoard::new("Sprint");
    let backlog = BoardColumn::new("Backlog");
    let doing = BoardColumn::new("Doing");
    let done = BoardColumn::done("Done");
    new_board.columns = vec![backlog.clone(), doing.clone(), done.clone()];
    let board_id = BoardId::from(
        store
            .execute(Command::CreateBoard(new_board))
            .unwrap()
            .created[0]
            .clone(),
    );
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: task_id.clone(),
            column: doing.id.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: task_id.clone(),
            column: done.id.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    let board_events = store
        .ledger()
        .events
        .iter()
        .filter(|event| event.kind == LedgerEventKind::BoardMoved)
        .count();
    assert!(
        board_events >= 2,
        "board moves should be recorded: {board_events}"
    );
    let flow = flow_report(
        store.db(),
        store.ledger(),
        now(),
        Some(&board_id),
        ReportPeriod::Day,
        7,
    )
    .expect("flow report");
    assert_eq!(flow.cycle.count, 1);
    assert!(flow.aging[2].count == 1);
    assert!(flow.cumulative.last().unwrap().total >= 1);
}

#[test]
fn flow_metrics_compute_cycles_aging_and_cumulative_counts() {
    let t0 = Utc::now() - Duration::hours(10);
    let t1 = t0 + Duration::hours(2);
    let t2 = t0 + Duration::hours(5);
    let mut db = Db::new();
    let mut task = Task::new("Flow task");
    task.created_at = t0;
    let task_id = task.id.clone();
    db.tasks.insert(task_id.clone(), task);

    let backlog = BoardColumn::new("Backlog");
    let doing = BoardColumn::new("Doing");
    let done = BoardColumn::done("Done");
    let mut board = flowlist_core::model::Board::new("Flow board");
    board.columns = vec![backlog.clone(), doing.clone(), done.clone()];
    board.placements.insert(
        task_id.clone(),
        CardPlacement {
            column: done.id.clone(),
            rank: 1.0,
            entered_at: t2,
            previous: None,
            color: None,
            manual: false,
        },
    );
    let board_id = board.id.clone();
    db.boards.insert(board_id.clone(), board);

    let event = |at, column: Option<ColumnId>| LedgerEvent {
        at,
        revision: 1,
        kind: LedgerEventKind::BoardMoved,
        task: task_id.clone(),
        board: Some(board_id.clone()),
        column,
    };
    let mut ledger = LedgerFile::default();
    ledger.events = vec![
        event(t0, Some(backlog.id.clone())),
        event(t1, Some(doing.id.clone())),
        event(t2, Some(done.id.clone())),
    ];

    let board = db.boards.get(&board_id).unwrap();
    let cycle = flow_cycle(&db, &ledger, board, t2 + Duration::hours(1));
    assert_eq!(cycle.count, 1);
    assert_eq!(cycle.completed[0].cycle_hours, 5.0);
    assert_eq!(cycle.avg_hours, Some(5.0));
    assert_eq!(cycle.median_hours, Some(5.0));
    assert_eq!(cycle.p90_hours, Some(5.0));

    let aging =
        flowlist_core::query::report::flow_aging(&db, &ledger, board, t2 + Duration::hours(1));
    assert_eq!(aging[2].count, 1);
    assert_eq!(aging[2].cards[0].age_hours, 1.0);

    let (columns, points) = flow_cumulative(
        &db,
        &ledger,
        board,
        t2 + Duration::hours(1),
        ReportPeriod::Day,
        1,
    );
    assert_eq!(columns.len(), 3);
    assert_eq!(points.last().unwrap().counts, vec![0, 0, 1]);
    assert_eq!(points.last().unwrap().total, 1);
}
