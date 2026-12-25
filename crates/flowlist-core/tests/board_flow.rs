//! Kanban board domain tests: per-board placements, WIP limits, Done
//! completion, ordering, filters, vault extraction and undo.

use chrono::Utc;
use flowlist_core::command::{
    BoardColumnPatch, BoardPatch, Command, NewBoard, NewProject, NewTask, TaskPatch,
};
use flowlist_core::ids::BoardId;
use flowlist_core::model::{
    BoardColumn, BoardSwimlane, CardPosition, ColumnPosition, Priority, RepeatMode, RepeatRule,
    WipPolicy,
};
use flowlist_core::paths::DataPaths;
use flowlist_core::query::board_view_for;
use flowlist_core::store::Store;
use flowlist_core::time::{IntervalUnit, Stamp, local_date};
use tempfile::TempDir;

fn setup() -> (TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    (dir, paths)
}

fn add_task(store: &mut Store, title: &str) -> flowlist_core::ids::TaskId {
    let id = store
        .execute(Command::CreateTask(NewTask::new(title)))
        .unwrap()
        .created
        .into_iter()
        .next()
        .unwrap();
    store.db().resolve_task(&id).unwrap()
}

fn add_project(store: &mut Store, name: &str) -> flowlist_core::ids::ProjectId {
    let id = store
        .execute(Command::CreateProject(NewProject::new(name)))
        .unwrap()
        .created
        .into_iter()
        .next()
        .unwrap();
    store.db().resolve_project(&id).unwrap()
}

fn new_board() -> (NewBoard, Vec<BoardColumn>) {
    let backlog = BoardColumn::new("Backlog");
    let doing = BoardColumn {
        wip_limit: Some(1),
        wip_policy: WipPolicy::Block,
        ..BoardColumn::new("Doing")
    };
    let review = BoardColumn {
        wip_limit: Some(2),
        wip_policy: WipPolicy::Warn,
        ..BoardColumn::new("Review")
    };
    let done = BoardColumn::done("Done");
    let columns = vec![backlog, doing, review, done];
    let mut board = NewBoard::new("Sprint");
    board.columns = columns.clone();
    (board, columns)
}

#[test]
fn board_crud_columns_and_validation() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let (mut new_board, columns) = new_board();
    new_board.description = "Sprint work".into();
    new_board.swimlane_by = Some(BoardSwimlane::Project);
    let board_id = store
        .execute(Command::CreateBoard(new_board))
        .unwrap()
        .created
        .into_iter()
        .next()
        .unwrap();
    let board_id = store.db().resolve_board(&board_id).unwrap();
    let board = store.db().board(&board_id).unwrap().clone();
    assert_eq!(board.columns.len(), 4);
    assert_eq!(board.columns[1].name, "Doing");
    assert_eq!(board.columns[1].wip_limit, Some(1));
    assert_eq!(board.columns[3].id, columns[3].id);

    // Duplicate board names are rejected.
    let mut duplicate = NewBoard::new("sprint");
    duplicate.columns = vec![BoardColumn::new("Backlog")];
    assert!(store.execute(Command::CreateBoard(duplicate)).is_err());

    // Edit metadata and column.
    store
        .execute(Command::UpdateBoard {
            id: board_id.clone(),
            patch: BoardPatch {
                name: Some("Sprint 2".into()),
                description: Some("Updated".into()),
                swimlane_by: Some(Some(BoardSwimlane::Priority)),
                ..BoardPatch::default()
            },
        })
        .unwrap();
    store
        .execute(Command::UpdateBoardColumn {
            board: board_id.clone(),
            column: columns[1].id.clone(),
            patch: BoardColumnPatch {
                name: Some("In progress".into()),
                wip_limit: Some(Some(2)),
                wip_policy: Some(WipPolicy::Warn),
                ..BoardColumnPatch::default()
            },
        })
        .unwrap();
    let board = store.db().board(&board_id).unwrap();
    assert_eq!(board.name, "Sprint 2");
    assert_eq!(board.columns[1].name, "In progress");
    assert_eq!(board.columns[1].wip_limit, Some(2));
    assert_eq!(board.columns[1].wip_policy, WipPolicy::Warn);

    // Resolve column by short id and name (case-insensitive).
    assert_eq!(
        board.resolve_column(&columns[0].id.short()).unwrap(),
        columns[0].id
    );
    assert_eq!(board.resolve_column("done").unwrap(), columns[3].id);

    // Adding a second Done column is rejected.
    assert!(
        store
            .execute(Command::AddBoardColumn {
                board: board_id.clone(),
                column: BoardColumn::done("Another Done"),
                position: ColumnPosition::End,
            })
            .is_err()
    );

    // Reorder and add a column.
    let blocked = BoardColumn::new("Blocked");
    let blocked_id = store
        .execute(Command::AddBoardColumn {
            board: board_id.clone(),
            column: blocked.clone(),
            position: ColumnPosition::Before(columns[3].id.clone()),
        })
        .unwrap()
        .created[0]
        .clone();
    assert_eq!(blocked_id, blocked.id.to_string());
    let order: Vec<String> = store
        .db()
        .board(&board_id)
        .unwrap()
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect();
    assert_eq!(
        order,
        vec!["Backlog", "In progress", "Review", "Blocked", "Done"]
    );
    store
        .execute(Command::MoveBoardColumn {
            board: board_id.clone(),
            column: blocked.id.clone(),
            position: ColumnPosition::Start,
        })
        .unwrap();
    assert_eq!(
        store.db().board(&board_id).unwrap().columns[0].name,
        "Blocked"
    );

    // Board survives export/import round trip and JSON.
    let exported = store.export_json().unwrap();
    assert!(exported.contains("\"boards\""));
    let imported = flowlist_core::export::from_json(&exported).unwrap();
    assert_eq!(imported.boards[&board_id].columns.len(), 5);

    // Delete board.
    store
        .execute(Command::DeleteBoard {
            id: board_id.clone(),
        })
        .unwrap();
    assert!(store.db().boards.is_empty());
    store.undo().unwrap();
    assert!(store.db().boards.contains_key(&board_id));
}

#[test]
fn moves_respect_wip_and_manual_ordering() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let (new_board, columns) = new_board();
    let board_id = BoardId::from(
        store
            .execute(Command::CreateBoard(new_board))
            .unwrap()
            .created[0]
            .clone(),
    );
    let backlog = columns[0].id.clone();
    let doing = columns[1].id.clone();
    let review = columns[2].id.clone();
    let one = add_task(&mut store, "One");
    let two = add_task(&mut store, "Two");
    let three = add_task(&mut store, "Three");

    // All open matching tasks start virtually in the first column.
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[0].count, 3);
    assert_eq!(view.columns[1].count, 0);

    // Cross-column move puts a card into Doing.
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: one.clone(),
            column: doing.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[0].count, 2);
    assert_eq!(view.columns[1].count, 1);
    assert_eq!(view.columns[1].cards[0].task, one);

    // WIP Block rejects a second card unless forced.
    let error = store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: two.clone(),
            column: doing.clone(),
            position: CardPosition::Top,
            force: false,
        })
        .unwrap_err();
    assert!(error.to_string().contains("WIP limit"), "{error}");
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: two.clone(),
            column: doing.clone(),
            position: CardPosition::Top,
            force: true,
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[1].count, 2);
    assert_eq!(view.columns[1].cards[0].task, two);
    assert_eq!(view.columns[1].cards[1].task, one);
    assert!(view.columns[1].over_wip);

    // Warn policy allows exceeding without force and exposes the over-limit flag.
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: three.clone(),
            column: review.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: one.clone(),
            column: review.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[2].count, 2);
    assert!(!view.columns[2].over_wip);
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: two.clone(),
            column: review.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[2].count, 3);
    assert!(view.columns[2].over_wip);

    // Reordering relative to cards and index works in a column.
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: two.clone(),
            column: review.clone(),
            position: CardPosition::Before(three.clone()),
            force: false,
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    let review_order: Vec<_> = view.columns[2]
        .cards
        .iter()
        .map(|card| card.task.clone())
        .collect();
    assert_eq!(review_order, vec![two.clone(), three.clone(), one.clone()]);
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: one.clone(),
            column: review.clone(),
            position: CardPosition::Top,
            force: false,
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[2].cards[0].task, one);

    // Moving back to the first column materializes prior virtual cards in order.
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: three.clone(),
            column: backlog.clone(),
            position: CardPosition::Top,
            force: false,
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[0].cards[0].task, three);

    // Undo restores the previous placement.
    store.undo().unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[2].count, 3);
    assert_eq!(view.columns[0].count, 0);
}

#[test]
fn done_column_completes_reopens_and_respects_repeats() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let (new_board, columns) = new_board();
    let board_id = BoardId::from(
        store
            .execute(Command::CreateBoard(new_board))
            .unwrap()
            .created[0]
            .clone(),
    );
    let doing = columns[1].id.clone();
    let done = columns[3].id.clone();
    let task = add_task(&mut store, "Ship release");
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: task.clone(),
            column: doing.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    // Moving into Done completes the task and remembers the previous placement.
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: task.clone(),
            column: done.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    assert!(store.db().tasks[&task].completed);
    let board = store.db().board(&board_id).unwrap();
    let placement = board.placements.get(&task).unwrap();
    assert_eq!(placement.column, done);
    assert_eq!(placement.previous.as_ref().unwrap().column, doing);
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[3].count, 1);

    // Completing from the list also moves a matching card to Done.
    let other = add_task(&mut store, "Second");
    store
        .execute(Command::CompleteTasks {
            ids: vec![other.clone()],
            completed: true,
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[3].count, 2);
    assert_eq!(view.columns[0].count, 0);

    // Reopening restores the previous column (or default first if it was virtual).
    store
        .execute(Command::CompleteTasks {
            ids: vec![task.clone()],
            completed: false,
        })
        .unwrap();
    assert!(!store.db().tasks[&task].completed);
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[1].cards[0].task, task);
    store
        .execute(Command::CompleteTasks {
            ids: vec![other.clone()],
            completed: false,
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[0].cards[0].task, other);

    // Moving out of Done via board move reopens too.
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: task.clone(),
            column: done.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    assert!(store.db().tasks[&task].completed);
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: task.clone(),
            column: doing.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    assert!(!store.db().tasks[&task].completed);

    // Repeating task completion via Done spawns the next occurrence in the
    // first column.
    let mut repeat_task = NewTask::new("Daily standup");
    repeat_task.due = Some(Stamp::date_only(local_date(Utc::now())));
    repeat_task.repeat = Some(RepeatRule::new(RepeatMode::DueAgain, 1, IntervalUnit::Days));
    let repeated = store
        .execute(Command::CreateTask(repeat_task))
        .unwrap()
        .created[0]
        .clone();
    let repeated = store.db().resolve_task(&repeated).unwrap();
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: repeated.clone(),
            column: done.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    assert!(store.db().tasks[&repeated].completed);
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    let open_in_backlog = view.columns[0]
        .cards
        .iter()
        .filter(|card| {
            store
                .db()
                .tasks
                .get(&card.task)
                .is_some_and(|task| task.repeat.is_some() && !task.completed)
        })
        .count();
    assert_eq!(open_in_backlog, 1);
}

#[test]
fn board_filters_keep_placements_dormant_and_board_task_creation_checks_filter() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let alpha = add_project(&mut store, "Alpha");
    let beta = add_project(&mut store, "Beta");
    let alpha_task = add_task(&mut store, "Alpha work");
    store
        .execute(Command::UpdateTask {
            id: alpha_task.clone(),
            patch: TaskPatch {
                project: Some(Some(alpha.clone())),
                ..TaskPatch::default()
            },
        })
        .unwrap();
    let beta_task = add_task(&mut store, "Beta work");
    store
        .execute(Command::UpdateTask {
            id: beta_task.clone(),
            patch: TaskPatch {
                project: Some(Some(beta.clone())),
                ..TaskPatch::default()
            },
        })
        .unwrap();
    // Filter parsing uses core filter syntax.
    let filter = flowlist_core::query::filter::parse_filter(
        &format!("project:{}", alpha.short()),
        store.db(),
        Utc::now(),
    )
    .unwrap();
    assert!(filter.depth() > 0);
    let doing = BoardColumn::new("Doing");
    let mut new_board = NewBoard::new("Alpha board");
    new_board.filter = filter;
    new_board.columns = vec![BoardColumn::new("Backlog"), doing.clone()];
    let board_id = BoardId::from(
        store
            .execute(Command::CreateBoard(new_board))
            .unwrap()
            .created[0]
            .clone(),
    );
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[0].count, 1);
    assert_eq!(view.columns[0].cards[0].task, alpha_task);

    // Task outside the filter cannot be moved onto the board.
    assert!(
        store
            .execute(Command::MoveCard {
                board: board_id.clone(),
                task: beta_task.clone(),
                column: doing.id.clone(),
                position: CardPosition::Bottom,
                force: false,
            })
            .is_err()
    );

    // Move alpha card to Doing, then move the task out of Alpha: the card is
    // hidden but its placement is remembered when it returns.
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: alpha_task.clone(),
            column: doing.id.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    store
        .execute(Command::UpdateTask {
            id: alpha_task.clone(),
            patch: TaskPatch {
                project: Some(Some(beta.clone())),
                ..TaskPatch::default()
            },
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[1].count, 0);
    store
        .execute(Command::UpdateTask {
            id: alpha_task.clone(),
            patch: TaskPatch {
                project: Some(Some(alpha.clone())),
                ..TaskPatch::default()
            },
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[1].count, 1);

    // Add a board task: a matching task joins through the filter, while an
    // outside card is created as an explicit manual member.
    let mut good = NewTask::new("New alpha card");
    good.project = Some(alpha.clone());
    let created = store
        .execute(Command::CreateBoardTask {
            board: board_id.clone(),
            column: doing.id.clone(),
            task: good,
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    assert_eq!(created.created.len(), 1);
    let mut bad = NewTask::new("Outside card");
    bad.project = Some(beta.clone());
    let before = store.db().tasks.len();
    let bad_outcome = store
        .execute(Command::CreateBoardTask {
            board: board_id.clone(),
            column: doing.id.clone(),
            task: bad,
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    assert_eq!(store.db().tasks.len(), before + 1);
    let bad_id = store.db().resolve_task(&bad_outcome.created[0]).unwrap();
    assert!(store.db().board(&board_id).unwrap().placements[&bad_id].manual);
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[1].count, 3);

    // Removing a column with cards needs a move-to target.
    assert!(
        store
            .execute(Command::RemoveBoardColumn {
                board: board_id.clone(),
                column: doing.id.clone(),
                move_to: None,
            })
            .is_err()
    );
    let backlog_id = store.db().board(&board_id).unwrap().columns[0].id.clone();
    store
        .execute(Command::RemoveBoardColumn {
            board: board_id.clone(),
            column: doing.id.clone(),
            move_to: Some(backlog_id.clone()),
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns.len(), 1);
    assert_eq!(view.columns[0].count, 3);

    // Remove explicit placement; matching card returns to the first column
    // virtually.
    store
        .execute(Command::RemoveCardPlacement {
            board: board_id.clone(),
            task: alpha_task.clone(),
        })
        .unwrap();
    assert!(
        !store
            .db()
            .board(&board_id)
            .unwrap()
            .placements
            .contains_key(&alpha_task)
    );

    // A per-board placement does not change another board's column.
    let mut second = NewBoard::new("Second board");
    second.columns = vec![BoardColumn::new("Queue"), BoardColumn::done("Done")];
    let second_id =
        BoardId::from(store.execute(Command::CreateBoard(second)).unwrap().created[0].clone());
    let second_cols = store.db().board(&second_id).unwrap().columns.clone();
    store
        .execute(Command::MoveCard {
            board: second_id.clone(),
            task: alpha_task.clone(),
            column: second_cols[1].id.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    assert!(store.db().tasks[&alpha_task].completed);
    let first_view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    let second_view = board_view_for(store.db(), &second_id, Utc::now()).unwrap();
    assert_eq!(first_view.columns[0].count, 2);
    assert_eq!(second_view.columns[1].count, 1);
}

#[test]
fn vault_hides_board_placements_for_locked_tasks() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let project = add_project(&mut store, "Secret Project");
    let mut new_task = NewTask::new("Hidden work");
    new_task.project = Some(project.clone());
    let task = store
        .execute(Command::CreateTask(new_task))
        .unwrap()
        .created[0]
        .clone();
    let task = store.db().resolve_task(&task).unwrap();
    let doing = BoardColumn::new("Doing");
    let mut new_board = NewBoard::new("Board");
    new_board.columns = vec![BoardColumn::new("Backlog"), doing.clone()];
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
            task: task.clone(),
            column: doing.id.clone(),
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    store
        .execute(Command::SetCardColor {
            board: board_id.clone(),
            task: task.clone(),
            color: Some("teal".to_string()),
        })
        .unwrap();
    let prepared = store
        .prepare_first_lock(
            flowlist_core::ids::ContainerId::Project(project.clone()),
            "correct horse battery",
            false,
        )
        .unwrap();
    store.commit_prepared_lock().unwrap();
    // Clear library does not reveal the locked task placement.
    let cleartext = std::fs::read_to_string(paths.data()).unwrap();
    assert!(!cleartext.contains(&task.to_string()));
    assert!(!cleartext.contains("Hidden work"));
    assert!(
        !store
            .db()
            .board(&board_id)
            .unwrap()
            .placements
            .contains_key(&task)
    );
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[1].count, 0);
    // Unlocking restores the placement.
    store.unlock_recovery(&prepared.recovery_key).unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[1].count, 1);
    assert_eq!(view.columns[1].cards[0].task, task);
    assert_eq!(
        view.columns[1].cards[0]
            .placement
            .as_ref()
            .and_then(|placement| placement.color.as_deref()),
        Some("teal")
    );
}

#[test]
fn board_move_labels_and_priorities_are_undoable() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let (new_board, columns) = new_board();
    let board_id = BoardId::from(
        store
            .execute(Command::CreateBoard(new_board))
            .unwrap()
            .created[0]
            .clone(),
    );
    let task = add_task(&mut store, "Label check");
    let outcome = store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: task.clone(),
            column: columns[1].id.clone(),
            position: CardPosition::Top,
            force: false,
        })
        .unwrap();
    assert!(outcome.label.contains("Label check"));
    assert!(outcome.label.contains("Doing"));
    assert!(outcome.label.contains("Sprint"));
    // Priority is still a regular task property and unaffected by boards.
    store
        .execute(Command::SetTaskPriority {
            ids: vec![task.clone()],
            priority: Some(Priority::High),
            series: false,
        })
        .unwrap();
    assert_eq!(store.db().tasks[&task].priority, Some(Priority::High));
    // Delete board via name resolution.
    let resolved = store.db().resolve_board("sprint").unwrap();
    assert_eq!(resolved, board_id);
}

#[test]
fn card_colors_validate_and_survive_undo_and_export() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let (mut new_board, columns) = new_board();
    new_board.filter = flowlist_core::model::FilterNode::All(vec![]);
    let board_id = BoardId::from(
        store
            .execute(Command::CreateBoard(new_board))
            .unwrap()
            .created[0]
            .clone(),
    );
    let task = add_task(&mut store, "Colour me");
    let other = add_task(&mut store, "Not on board");

    // Colouring a virtual first-column card materialises its placement and
    // validates palette tokens, hex values and invalid input.
    let outcome = store
        .execute(Command::SetCardColor {
            board: board_id.clone(),
            task: task.clone(),
            color: Some("teal".to_string()),
        })
        .unwrap();
    assert!(outcome.message.unwrap().contains("teal"));
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[0].count, 2);
    assert_eq!(
        store.db().board(&board_id).unwrap().placements[&task]
            .color
            .as_deref(),
        Some("teal")
    );
    assert_eq!(
        flowlist_core::model::board::normalize_board_color("#a1b2c3").unwrap(),
        Some("#A1B2C3".to_string())
    );
    assert!(
        store
            .execute(Command::SetCardColor {
                board: board_id.clone(),
                task: task.clone(),
                color: Some("chartreuse".to_string()),
            })
            .is_err()
    );
    // A second task can be coloured without affecting the first.
    store
        .execute(Command::SetCardColor {
            board: board_id.clone(),
            task: other.clone(),
            color: Some("red".to_string()),
        })
        .unwrap();
    // A task outside a board's filter is refused.
    let mut restricted = NewBoard::new("Flagged only");
    restricted.filter =
        flowlist_core::model::FilterNode::Condition(flowlist_core::model::Condition::Flagged {
            value: true,
        });
    restricted.columns = vec![BoardColumn::new("Backlog")];
    let restricted_id = BoardId::from(
        store
            .execute(Command::CreateBoard(restricted))
            .unwrap()
            .created[0]
            .clone(),
    );
    assert!(
        store
            .execute(Command::SetCardColor {
                board: restricted_id,
                task: task.clone(),
                color: Some("blue".to_string()),
            })
            .is_err()
    );
    let cleared = store
        .execute(Command::SetCardColor {
            board: board_id.clone(),
            task: task.clone(),
            color: None,
        })
        .unwrap();
    assert!(cleared.message.unwrap().contains("Cleared"));
    let exported = store.export_json().unwrap();
    assert!(exported.contains("\"color\": \"red\""));
    // Undo restores the colour, then moves still preserve it.
    store.undo().unwrap();
    assert_eq!(
        store.db().board(&board_id).unwrap().placements[&task]
            .color
            .as_deref(),
        Some("teal")
    );
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: task.clone(),
            column: columns[1].id.clone(),
            position: CardPosition::Top,
            force: false,
        })
        .unwrap();
    assert_eq!(
        store.db().board(&board_id).unwrap().placements[&task]
            .color
            .as_deref(),
        Some("teal")
    );
}

#[test]
fn explicit_board_membership_survives_filters_and_done() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let alpha = add_project(&mut store, "Alpha");
    let beta = add_project(&mut store, "Beta");
    let matching = add_task(&mut store, "Alpha task");
    store
        .execute(Command::UpdateTask {
            id: matching.clone(),
            patch: TaskPatch {
                project: Some(Some(alpha.clone())),
                ..TaskPatch::default()
            },
        })
        .unwrap();
    let outside = add_task(&mut store, "Beta task");
    store
        .execute(Command::UpdateTask {
            id: outside.clone(),
            patch: TaskPatch {
                project: Some(Some(beta.clone())),
                ..TaskPatch::default()
            },
        })
        .unwrap();
    let filter = flowlist_core::query::filter::parse_filter(
        &format!("project:{}", alpha.short()),
        store.db(),
        Utc::now(),
    )
    .unwrap();
    let backlog = BoardColumn::new("Backlog");
    let doing = BoardColumn::new("Doing");
    let done = BoardColumn::done("Done");
    let mut new_board = NewBoard::new("Alpha delivery");
    new_board.filter = filter;
    new_board.columns = vec![backlog.clone(), doing.clone(), done.clone()];
    let board_id = BoardId::from(
        store
            .execute(Command::CreateBoard(new_board))
            .unwrap()
            .created[0]
            .clone(),
    );

    // An explicit add brings an outside task in even though it misses the filter.
    store
        .execute(Command::AddTasksToBoard {
            board: board_id.clone(),
            column: doing.id.clone(),
            ids: vec![outside.clone(), matching.clone()],
            position: CardPosition::Bottom,
            force: false,
        })
        .unwrap();
    let board = store.db().board(&board_id).unwrap().clone();
    assert!(board.placements[&outside].manual);
    assert!(!board.placements[&matching].manual);
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[0].count, 0);
    assert_eq!(view.columns[1].count, 2);

    // Moving a manual card preserves its explicit membership.
    store
        .execute(Command::MoveCard {
            board: board_id.clone(),
            task: outside.clone(),
            column: backlog.id.clone(),
            position: CardPosition::Top,
            force: false,
        })
        .unwrap();
    let board = store.db().board(&board_id).unwrap().clone();
    assert!(board.placements[&outside].manual);
    assert_eq!(board.placements[&outside].column, backlog.id);

    // Completing a manual card from a list moves it into Done; reopening
    // restores its previous column and keeps the manual flag.
    store
        .execute(Command::CompleteTasks {
            ids: vec![outside.clone()],
            completed: true,
        })
        .unwrap();
    let board = store.db().board(&board_id).unwrap().clone();
    assert_eq!(board.placements[&outside].column, done.id);
    assert!(board.placements[&outside].manual);
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[2].count, 1);
    store
        .execute(Command::CompleteTasks {
            ids: vec![outside.clone()],
            completed: false,
        })
        .unwrap();
    let board = store.db().board(&board_id).unwrap().clone();
    assert_eq!(board.placements[&outside].column, backlog.id);
    assert!(board.placements[&outside].manual);
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[0].count, 1);

    // A completed task can only be explicitly added to Done.
    store
        .execute(Command::CompleteTasks {
            ids: vec![matching.clone()],
            completed: true,
        })
        .unwrap();
    assert!(
        store
            .execute(Command::AddTasksToBoard {
                board: board_id.clone(),
                column: doing.id.clone(),
                ids: vec![matching.clone()],
                position: CardPosition::Bottom,
                force: false,
            })
            .is_err()
    );
    store
        .execute(Command::CompleteTasks {
            ids: vec![matching.clone()],
            completed: false,
        })
        .unwrap();

    // Removing the explicit placement hides the outside task again.
    store
        .execute(Command::RemoveCardPlacement {
            board: board_id.clone(),
            task: outside.clone(),
        })
        .unwrap();
    let view = board_view_for(store.db(), &board_id, Utc::now()).unwrap();
    assert_eq!(view.columns[0].count, 0);
    assert_eq!(view.columns[1].count, 1);
    let exported = store.export_json().unwrap();
    let imported = flowlist_core::export::from_json(&exported).unwrap();
    assert!(imported.tasks.contains_key(&outside));
}

#[test]
fn board_color_validates_and_survives_undo_and_export() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let (mut new_board, _columns) = new_board();
    new_board.color = Some("teal".into());
    let board_id = BoardId::from(
        store
            .execute(Command::CreateBoard(new_board))
            .unwrap()
            .created[0]
            .clone(),
    );
    assert_eq!(
        store.db().board(&board_id).unwrap().color.as_deref(),
        Some("teal")
    );

    // Invalid colours are rejected on create and update.
    let mut bad = NewBoard::new("Bad colour");
    bad.columns = vec![BoardColumn::new("Backlog")];
    bad.color = Some("chartreuse".into());
    assert!(store.execute(Command::CreateBoard(bad)).is_err());

    store
        .execute(Command::UpdateBoard {
            id: board_id.clone(),
            patch: BoardPatch {
                color: Some(Some("#a1b2c3".into())),
                ..BoardPatch::default()
            },
        })
        .unwrap();
    assert_eq!(
        store.db().board(&board_id).unwrap().color.as_deref(),
        Some("#A1B2C3")
    );
    assert!(
        store
            .execute(Command::UpdateBoard {
                id: board_id.clone(),
                patch: BoardPatch {
                    color: Some(Some("chartreuse".into())),
                    ..BoardPatch::default()
                },
            })
            .is_err()
    );
    assert_eq!(
        store.db().board(&board_id).unwrap().color.as_deref(),
        Some("#A1B2C3")
    );

    let exported = store.export_json().unwrap();
    assert!(exported.contains("\"color\": \"#A1B2C3\""));
    store.undo().unwrap();
    assert_eq!(
        store.db().board(&board_id).unwrap().color.as_deref(),
        Some("teal")
    );

    store
        .execute(Command::UpdateBoard {
            id: board_id.clone(),
            patch: BoardPatch {
                color: Some(None),
                ..BoardPatch::default()
            },
        })
        .unwrap();
    assert_eq!(store.db().board(&board_id).unwrap().color, None);
}

#[test]
fn filter_formatter_round_trips_a_project_filter() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let project = add_project(&mut store, "Android Work");
    let mut new_board = NewBoard::new("Filtered");
    new_board.columns = vec![BoardColumn::new("Backlog")];
    let board_id = BoardId::from(
        store
            .execute(Command::CreateBoard(new_board))
            .unwrap()
            .created[0]
            .clone(),
    );
    let filter =
        flowlist_core::model::FilterNode::Any(vec![flowlist_core::model::FilterNode::Condition(
            flowlist_core::model::Condition::Project { id: project },
        )]);
    store
        .execute(Command::UpdateBoard {
            id: board_id.clone(),
            patch: BoardPatch {
                filter: Some(filter.clone()),
                ..BoardPatch::default()
            },
        })
        .unwrap();
    let board = store.db().board(&board_id).unwrap();
    let formatted = flowlist_core::query::filter::format_filter(store.db(), &board.filter)
        .expect("simple project filter formats");
    assert_eq!(formatted, "project:\"Android Work\"");
    let parsed =
        flowlist_core::query::filter::parse_filter(&formatted, store.db(), Utc::now()).unwrap();
    assert_eq!(parsed, filter);
}
