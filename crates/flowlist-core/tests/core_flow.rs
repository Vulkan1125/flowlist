//! End-to-end tests for the command, history and persistence layers.

use chrono::{Duration, NaiveTime, Utc};
use flowlist_core::command::{
    Command, ContainerPlacement, ImportMode, NewProject, NewTask, ProjectPatch, SettingsPatch,
    TaskPatch, TaskPlacement,
};
use flowlist_core::db::{ContainerPosition, Position};
use flowlist_core::ids::{FolderId, HeadingId, ProjectId, TagId, TaskId};
use flowlist_core::model::{
    Actor, AlertEvent, BuiltinPerspective, Condition, DefaultNotification, ExternalRef, FilterNode,
    GroupBy, IconSpec, Perspective, Priority, ProjectKind, ProjectStatus, RepeatMode,
    RepeatPattern, RepeatRule, SortBy, TagStatus, Task, TaskAlert,
};
use flowlist_core::paths::DataPaths;
use flowlist_core::store::Store;
use flowlist_core::time::Stamp;
use flowlist_core::time::{IntervalUnit, local_date};
use tempfile::TempDir;

fn setup() -> (TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    (dir, paths)
}

fn add(store: &mut Store, title: &str) -> String {
    store
        .execute(Command::CreateTask(NewTask::new(title)))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("command reports created id")
}

fn add_task(store: &mut Store, title: &str) -> TaskId {
    let id = add(store, title);
    store.db().resolve_task(&id).unwrap()
}

fn add_project_in(store: &mut Store, name: &str, folder: Option<&FolderId>) -> ProjectId {
    let mut project = NewProject::new(name);
    project.folder = folder.cloned();
    let id = store
        .execute(Command::CreateProject(project))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("command reports created id");
    store.db().resolve_project(&id).unwrap()
}

fn add_folder_in(store: &mut Store, name: &str, parent: Option<&FolderId>) -> FolderId {
    let id = store
        .execute(Command::CreateFolder {
            name: name.into(),
            parent: parent.cloned(),
            position: ContainerPosition::End,
            fullscreen_reminder: false,
        })
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("command reports created id");
    store.db().resolve_folder(&id).unwrap()
}

fn add_tag_in(store: &mut Store, name: &str, parent: Option<&TagId>) -> TagId {
    let id = store
        .execute(Command::CreateTag {
            name: name.into(),
            parent: parent.cloned(),
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("command reports created id");
    store.db().resolve_tag(&id).unwrap()
}

#[test]
fn a_batch_creates_a_tree_in_one_undo_step() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let parent = TaskId::new();
    let child = TaskId::new();
    let mut first = NewTask::new("Parent");
    first.id = Some(parent.clone());
    let mut second = NewTask::new("Child");
    second.id = Some(child.clone());
    second.parent = Some(parent.clone());
    let outcome = store
        .execute(Command::CreateTasks(vec![first, second]))
        .unwrap();
    assert_eq!(outcome.created.len(), 2);
    assert_eq!(
        store.db().task(&child).unwrap().parent,
        Some(parent.clone())
    );
    assert_eq!(store.db().task(&parent).unwrap().parent, None);
    store.undo().unwrap();
    assert!(store.db().tasks.is_empty());
}

#[test]
fn create_complete_undo_redo() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let id = add(&mut store, "Write the report");
    assert_eq!(store.db().tasks.len(), 1);
    let task_id = store.db().resolve_task(&id).unwrap();

    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap();
    assert!(store.db().tasks[&task_id].completed);
    assert!(store.db().tasks[&task_id].completed_at.is_some());
    assert!(store.can_undo());

    store.undo().unwrap();
    assert!(!store.db().tasks[&task_id].completed);
    assert!(store.can_redo());

    store.redo().unwrap();
    assert!(store.db().tasks[&task_id].completed);
}

#[test]
fn repeated_task_spawns_the_next_occurrence() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut new_task = NewTask::new("Water plants");
    new_task.due = Some(Stamp::date_only(local_date(Utc::now())));
    new_task.repeat = Some(RepeatRule::new(
        RepeatMode::DueAgain,
        1,
        IntervalUnit::Weeks,
    ));
    let id = store
        .execute(Command::CreateTask(new_task))
        .unwrap()
        .created[0]
        .clone();
    let task_id = store.db().resolve_task(&id).unwrap();

    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap();

    assert_eq!(store.db().tasks.len(), 2);
    let next = store
        .db()
        .tasks
        .values()
        .find(|task| task.id != task_id)
        .expect("next occurrence exists");
    assert!(!next.completed);
    assert!(next.due.is_some());
    assert_eq!(next.repeat.as_ref().unwrap().completed_count, 1);

    store.undo().unwrap();
    assert_eq!(store.db().tasks.len(), 1);
}

#[test]
fn sub_day_repeats_require_a_clock_time() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut new_task = NewTask::new("Check the oven");
    new_task.due = Some(Stamp::date_only(local_date(Utc::now())));
    new_task.repeat = Some(RepeatRule::new(
        RepeatMode::DueAgain,
        1,
        IntervalUnit::Hours,
    ));
    let error = store
        .execute(Command::CreateTask(new_task))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("Add a time to the due date first"),
        "{error}"
    );
    assert!(store.db().tasks.is_empty());

    let timed = Stamp::on(
        local_date(Utc::now()),
        NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
    );
    let mut new_task = NewTask::new("Check the oven");
    new_task.due = Some(timed);
    new_task.repeat = Some(RepeatRule::new(
        RepeatMode::DueAgain,
        30,
        IntervalUnit::Minutes,
    ));
    let id = store
        .execute(Command::CreateTask(new_task))
        .unwrap()
        .created[0]
        .clone();
    let task_id = store.db().resolve_task(&id).unwrap();

    let error = store
        .execute(Command::UpdateTask {
            id: task_id.clone(),
            patch: TaskPatch {
                due: Some(Some(Stamp::date_only(timed.local_date()))),
                ..TaskPatch::default()
            },
        })
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("Add a time to the due date first"),
        "{error}"
    );
    assert!(store.db().tasks[&task_id].due.unwrap().has_time);

    let mut deferred = NewTask::new("Check the freezer");
    deferred.due = Some(timed);
    deferred.defer = Some(Stamp::date_only(timed.local_date()));
    deferred.repeat = Some(RepeatRule::new(
        RepeatMode::DeferAnother,
        1,
        IntervalUnit::Hours,
    ));
    let error = store
        .execute(Command::CreateTask(deferred))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("Add a time to the defer date first"),
        "{error}"
    );
}

#[test]
fn completing_a_sub_day_repeat_moves_the_clock() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let due = Stamp::on(
        local_date(Utc::now()),
        NaiveTime::from_hms_opt(23, 30, 0).unwrap(),
    );
    let mut new_task = NewTask::new("Water the garden");
    new_task.due = Some(due);
    new_task.repeat = Some(RepeatRule::new(
        RepeatMode::DueAgain,
        2,
        IntervalUnit::Hours,
    ));
    let id = store
        .execute(Command::CreateTask(new_task))
        .unwrap()
        .created[0]
        .clone();
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap();

    let next = store
        .db()
        .tasks
        .values()
        .find(|task| task.id != task_id)
        .and_then(|task| task.due)
        .expect("next due exists");
    assert_eq!(
        next.local_date(),
        due.local_date() + chrono::Duration::days(1)
    );
    assert_eq!(
        next.local_time(),
        NaiveTime::from_hms_opt(1, 30, 0).unwrap()
    );
}

#[test]
fn completing_an_nth_weekday_repeat_uses_the_pattern() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let due = Stamp::date_only(chrono::NaiveDate::from_ymd_opt(2026, 11, 19).unwrap());
    let mut rule = RepeatRule::new(RepeatMode::DueAgain, 1, IntervalUnit::Months);
    rule.pattern = Some(RepeatPattern::NthWeekday { nth: 3, weekday: 4 });
    let mut new_task = NewTask::new("Board meeting");
    new_task.due = Some(due);
    new_task.repeat = Some(rule);
    let id = store
        .execute(Command::CreateTask(new_task))
        .unwrap()
        .created[0]
        .clone();
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap();

    let next = store
        .db()
        .tasks
        .values()
        .find(|task| task.id != task_id)
        .and_then(|task| task.due)
        .expect("next due exists");
    assert_eq!(
        next.local_date(),
        chrono::NaiveDate::from_ymd_opt(2026, 12, 17).unwrap()
    );
}

#[test]
fn repeat_titles_increment_on_completion() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut new_task = NewTask::new("Week 1 review");
    new_task.due = Some(Stamp::date_only(local_date(Utc::now())));
    new_task.repeat = Some(RepeatRule::new(
        RepeatMode::DueAgain,
        1,
        IntervalUnit::Weeks,
    ));
    let id = store
        .execute(Command::CreateTask(new_task))
        .unwrap()
        .created[0]
        .clone();
    let task_id = store.db().resolve_task(&id).unwrap();
    let series = store.db().tasks[&task_id].repeat_series.clone();
    assert_eq!(series, Some(task_id.clone()));

    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap();

    let next = store
        .db()
        .tasks
        .values()
        .find(|task| task.id != task_id)
        .expect("next occurrence exists");
    assert_eq!(next.title, "Week 2 review");
    assert_eq!(next.repeat_series, Some(task_id));
}

#[test]
fn deleting_a_series_trashes_every_occurrence() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut new_task = NewTask::new("Day 1");
    new_task.due = Some(Stamp::date_only(local_date(Utc::now())));
    new_task.repeat = Some(RepeatRule::new(RepeatMode::DueAgain, 1, IntervalUnit::Days));
    let id = store
        .execute(Command::CreateTask(new_task))
        .unwrap()
        .created[0]
        .clone();
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap();
    let next_id = store
        .db()
        .tasks
        .values()
        .find(|task| task.id != task_id)
        .expect("next occurrence exists")
        .id
        .clone();
    assert_eq!(store.db().series_task_ids(&next_id).len(), 2);

    store
        .execute(Command::DeleteTaskSeries {
            ids: vec![next_id.clone()],
        })
        .unwrap();
    assert_eq!(store.db().tasks.len(), 2);
    assert!(
        store
            .db()
            .tasks
            .values()
            .all(|task| task.trashed_at.is_some()),
        "every occurrence moves to Trash"
    );

    store.undo().unwrap();
    assert!(
        store
            .db()
            .tasks
            .values()
            .all(|task| task.trashed_at.is_none()),
        "one undo restores the whole series"
    );
}

#[test]
fn data_survives_reopening_and_other_stores_reload() {
    let (_dir, paths) = setup();
    let first = {
        let mut store = Store::open(paths.clone()).unwrap();
        add(&mut store, "Persisted task");
        store
    };
    assert_eq!(first.db().tasks.len(), 1);

    let mut second = Store::open(paths.clone()).unwrap();
    assert_eq!(second.db().tasks.len(), 1);

    let third = {
        let mut store = Store::open(paths.clone()).unwrap();
        add(&mut store, "From third store");
        store
    };
    assert_eq!(third.db().tasks.len(), 2);

    assert!(second.reload_if_changed().unwrap());
    assert_eq!(second.db().tasks.len(), 2);

    // Both processes' changes are preserved after another write.
    let mut fourth = Store::open(paths).unwrap();
    assert_eq!(fourth.db().tasks.len(), 2);
    add(&mut fourth, "Fourth");
    second.reload_if_changed().unwrap();
    assert_eq!(second.db().tasks.len(), 3);
}

#[test]
fn history_is_persisted_between_sessions() {
    let (_dir, paths) = setup();
    {
        let mut store = Store::open(paths.clone()).unwrap();
        add(&mut store, "One");
        add(&mut store, "Two");
    }
    let mut store = Store::open(paths).unwrap();
    assert_eq!(store.db().tasks.len(), 2);
    assert!(store.can_undo());
    store.undo().unwrap();
    assert_eq!(store.db().tasks.len(), 1);
}

#[test]
fn projects_tasks_moves_and_tags_validate() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let project = store
        .execute(Command::CreateProject(NewProject::new("Work")))
        .unwrap()
        .created[0]
        .clone();
    let project_id = store.db().resolve_project(&project).unwrap();

    let task = add(&mut store, "Draft spec");
    let task_id = store.db().resolve_task(&task).unwrap();
    store
        .execute(Command::MoveTasks {
            ids: vec![task_id.clone()],
            placement: TaskPlacement::Project {
                project: project_id.clone(),
                position: Position::End,
            },
        })
        .unwrap();
    assert_eq!(
        store.db().tasks[&task_id].project.as_ref(),
        Some(&project_id)
    );

    let child = store
        .execute(Command::CreateTask({
            let mut new_task = NewTask::new("Gather notes");
            new_task.parent = Some(task_id.clone());
            new_task
        }))
        .unwrap()
        .created[0]
        .clone();
    let child_id = store.db().resolve_task(&child).unwrap();
    assert_eq!(store.db().tasks[&child_id].parent.as_ref(), Some(&task_id));
    assert_eq!(
        store.db().tasks[&child_id].project.as_ref(),
        Some(&project_id)
    );

    let tag = store
        .execute(Command::CreateTag {
            name: "Office".into(),
            parent: None,
            status: flowlist_core::model::TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let tag_id = store.db().resolve_tag(&tag).unwrap();
    store
        .execute(Command::SetTaskTags {
            ids: vec![child_id.clone()],
            add: vec![tag_id.clone()],
            remove: Vec::new(),
        })
        .unwrap();
    assert!(store.db().tasks[&child_id].tags.contains(&tag_id));

    store
        .execute(Command::UpdateTask {
            id: child_id.clone(),
            patch: TaskPatch {
                title: Some("Gather notes and links".into()),
                due: Some(Some(Stamp::date_only(local_date(Utc::now())))),
                ..TaskPatch::default()
            },
        })
        .unwrap();
    assert_eq!(store.db().tasks[&child_id].title, "Gather notes and links");
    store.db().validate().unwrap();
}

#[test]
fn import_replace_and_merge() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    add(&mut store, "Existing");

    let mut imported = flowlist_core::db::Db::new();
    imported.add_task_to_inbox(Task::new("Imported"));
    imported.validate().unwrap();

    store
        .execute(Command::Import {
            db: imported.clone(),
            mode: ImportMode::Merge,
        })
        .unwrap();
    assert_eq!(store.db().tasks.len(), 2);

    store
        .execute(Command::Import {
            db: imported,
            mode: ImportMode::Replace,
        })
        .unwrap();
    assert_eq!(store.db().tasks.len(), 1);
    assert_eq!(store.db().tasks.values().next().unwrap().title, "Imported");
}

#[test]
fn empty_import_is_rejected_and_success_is_undoable() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    add(&mut store, "Existing");

    let error = store
        .execute(Command::Import {
            db: flowlist_core::db::Db::new(),
            mode: ImportMode::Replace,
        })
        .unwrap_err();
    assert!(error.to_string().contains("no importable items"), "{error}");
    assert_eq!(store.db().tasks.len(), 1);

    let mut imported = flowlist_core::db::Db::new();
    imported.add_task_to_inbox(Task::new("Imported"));
    store
        .execute(Command::Import {
            db: imported,
            mode: ImportMode::Replace,
        })
        .unwrap();
    assert_eq!(store.db().tasks.len(), 1);
    assert_eq!(store.db().tasks.values().next().unwrap().title, "Imported");
    store.undo().unwrap();
    assert_eq!(store.db().tasks.len(), 1);
    assert_eq!(store.db().tasks.values().next().unwrap().title, "Existing");
}

#[test]
fn parent_cycles_are_rejected_and_repaired() {
    let mut db = flowlist_core::db::Db::new();
    let a = TaskId::new();
    let b = TaskId::new();
    let mut first = Task::new("A");
    first.id = a.clone();
    first.parent = Some(b.clone());
    let mut second = Task::new("B");
    second.id = b.clone();
    second.parent = Some(a.clone());
    db.tasks.insert(a.clone(), first);
    db.tasks.insert(b.clone(), second);

    let error = db.validate().unwrap_err();
    assert!(error.to_string().contains("parent cycle"), "{error}");
    let fixes = db.repair();
    assert!(!fixes.is_empty());
    db.validate().unwrap();
    assert_eq!(db.tasks[&a].parent, None);
    assert_eq!(db.tasks[&b].parent, None);
}

#[test]
fn command_ranges_for_repeats_and_reviews_are_shared() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut too_long = NewTask::new("Repeat");
    let mut rule = RepeatRule::new(RepeatMode::DueAgain, 1, IntervalUnit::Days);
    rule.every = 1000;
    too_long.repeat = Some(rule);
    assert!(store.execute(Command::CreateTask(too_long)).is_err());

    let mut project = NewProject::new("Project");
    project.review_interval_days = Some(0);
    assert!(store.execute(Command::CreateProject(project)).is_err());

    let mut project = NewProject::new("Project");
    project.review_interval_days = Some(366);
    assert!(store.execute(Command::CreateProject(project)).is_err());
}

#[test]
fn recovery_report_names_commands_after_the_backup() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    add(&mut store, "KEEP");
    add(&mut store, "LOST");
    drop(store);

    std::fs::write(paths.data(), b"not json").unwrap();
    let store = Store::open(paths.clone()).unwrap();
    let warning = store.warning().expect("recovery warning");
    assert!(warning.contains("LOST"), "{warning}");
    assert!(warning.contains("recovered from"), "{warning}");
    let value: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(paths.data()).unwrap()).unwrap();
    assert!(value.get("recovered_from").is_some(), "{value}");
}

#[test]
fn over_deep_saved_filters_are_repaired() {
    let mut db = flowlist_core::db::Db::new();
    let mut filter = FilterNode::All(Vec::new());
    for _ in 0..70 {
        filter = FilterNode::Not(Box::new(filter));
    }
    let mut perspective = flowlist_core::model::Perspective::new("Deep");
    perspective.filter = filter;
    db.perspectives.insert(perspective.id.clone(), perspective);

    assert!(db.validate().is_err());
    let fixes = db.repair();
    assert!(fixes.iter().any(|fix| fix.contains("over-deep")));
    db.validate().unwrap();
}

#[test]
fn folder_and_tag_parent_cycles_are_repaired() {
    let mut db = flowlist_core::db::Db::new();
    let f1 = FolderId::new();
    let f2 = FolderId::new();
    let mut a = flowlist_core::model::Folder::new("A");
    a.id = f1.clone();
    a.parent = Some(f2.clone());
    a.child_order
        .push(flowlist_core::ids::ContainerId::Folder(f1.clone()));
    let mut b = flowlist_core::model::Folder::new("B");
    b.id = f2.clone();
    b.parent = Some(f1.clone());
    db.folders.insert(f1.clone(), a);
    db.folders.insert(f2.clone(), b);

    let t1 = TagId::new();
    let t2 = TagId::new();
    let mut x = flowlist_core::model::Tag::new("x");
    x.id = t1.clone();
    x.parent = Some(t2.clone());
    x.child_order.push(t1.clone());
    let mut y = flowlist_core::model::Tag::new("y");
    y.id = t2.clone();
    y.parent = Some(t1.clone());
    db.tags.insert(t1.clone(), x);
    db.tags.insert(t2.clone(), y);

    assert!(db.validate().is_err());
    let fixes = db.repair();
    assert!(fixes.iter().any(|fix| fix.contains("folder")));
    assert!(fixes.iter().any(|fix| fix.contains("tag")));
    db.validate().unwrap();
    assert_eq!(db.folders[&f1].parent, None);
    assert_eq!(db.folders[&f2].parent, None);
    assert_eq!(db.tags[&t1].parent, None);
    assert_eq!(db.tags[&t2].parent, None);
}

#[test]
fn invalid_repeat_and_review_storage_is_repaired() {
    let mut db = flowlist_core::db::Db::new();
    db.settings.default_review_days = 0;
    let project = db.add_project(flowlist_core::model::Project::new("P"));
    db.projects.get_mut(&project).unwrap().review_interval_days = 10_000;
    let mut task = Task::new("Repeat");
    let mut rule = RepeatRule::new(RepeatMode::DueAgain, 1, IntervalUnit::Days);
    rule.every = 0;
    task.repeat = Some(rule);
    task.checklist
        .push(flowlist_core::model::ChecklistItem::new("  "));
    let step = flowlist_core::model::ChecklistItem::new("Step");
    task.checklist.push(step.clone());
    task.checklist.push(step);
    db.add_task_to_inbox(task);

    assert!(db.validate().is_err());
    let fixes = db.repair();
    assert!(!fixes.is_empty());
    db.validate().unwrap();
    assert_eq!(db.projects[&project].review_interval_days, 365);
    assert_eq!(db.settings.default_review_days, 1);
    let task = db.tasks.values().next().unwrap();
    assert_eq!(task.repeat.as_ref().unwrap().every, 1);
    assert_eq!(task.checklist.len(), 1);
}

#[test]
fn pending_transaction_is_completed_on_open() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    add(&mut store, "A");

    let mut transaction = flowlist_core::persist::TransactionFile {
        schema_version: flowlist_core::persist::SCHEMA_VERSION,
        data: store.data().clone(),
        history: Some(store.history().clone()),
        archive: None,
        ledger: None,
    };
    transaction.data.db.add_task_to_inbox(Task::new("B"));
    transaction.data.db.touch();
    transaction.data.revision = transaction.data.revision.saturating_add(1);
    transaction.data.updated_at = chrono::Utc::now();
    let history = transaction.history.as_mut().unwrap();
    history.entries.push(flowlist_core::persist::HistoryEntry {
        label: "Add task B".to_string(),
        at: chrono::Utc::now(),
        revision: transaction.data.revision,
        state: transaction.data.db.clone(),
        vault: None,
        archive: None,
    });
    history.cursor = history.entries.len() - 1;
    flowlist_core::persist::save_transaction(&paths, &transaction).unwrap();
    drop(store);

    let store = Store::open(paths.clone()).unwrap();
    assert_eq!(store.db().tasks.len(), 2);
    assert!(store.db().tasks.values().any(|task| task.title == "B"));
    assert!(
        store
            .warning()
            .is_some_and(|warning| warning.contains("interrupted save"))
    );
    assert!(!paths.transaction().exists());
}

#[test]
fn time_snapshot_restores_matching_history() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    add(&mut store, "A");
    add(&mut store, "B");
    drop(store);

    for entry in std::fs::read_dir(&paths.root).unwrap().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("data.json.bak") || name.starts_with("history.json.bak") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    std::fs::write(paths.data(), b"{}").unwrap();

    let store = Store::open(paths.clone()).unwrap();
    assert!(store.warning().is_some());
    assert!(!store.db().tasks.is_empty());
    assert!(
        store.history().can_undo(),
        "matching history snapshot should preserve Undo"
    );
}

#[test]
fn wrong_shaped_json_does_not_count_as_an_empty_library() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    add(&mut store, "KEEP");
    drop(store);

    std::fs::write(paths.data(), b"{}").unwrap();
    let store = Store::open(paths.clone()).unwrap();
    let warning = store.warning().expect("recovery warning");
    assert!(warning.contains("unexpected library shape"), "{warning}");
    assert!(warning.contains("KEEP"), "{warning}");
}

#[test]
fn query_views_and_stats_agree() {
    use flowlist_core::model::BuiltinPerspective;
    use flowlist_core::query;
    use flowlist_core::stats;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let id = add(&mut store, "Flagged thing");
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::SetTaskFlag {
            ids: vec![task_id],
            flagged: true,
        })
        .unwrap();

    let at = Utc::now();
    let flagged = query::view(store.db(), BuiltinPerspective::Flagged, at);
    let ids: Vec<String> = flagged
        .iter()
        .flat_map(|group| group.rows.iter().map(|row| row.id.to_string()))
        .collect();
    assert_eq!(ids.len(), 1);

    let counts = stats::compute(store.db(), at);
    assert_eq!(counts.open_tasks, 1);
    assert_eq!(counts.flagged, 1);
    assert_eq!(counts.inbox, 1);
}

#[test]
fn inbox_holds_only_unscheduled_roots() {
    use flowlist_core::model::BuiltinPerspective;
    use flowlist_core::query;
    use flowlist_core::stats;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let plain = add_task(&mut store, "Plain thought");
    let dated = add_task(&mut store, "Dated thought");
    let deferred = add_task(&mut store, "Deferred thought");

    let at = Utc::now();
    store
        .execute(Command::UpdateTask {
            id: dated.clone(),
            patch: TaskPatch {
                due: Some(Some(Stamp::date_only(local_date(at)))),
                ..Default::default()
            },
        })
        .unwrap();
    store
        .execute(Command::UpdateTask {
            id: deferred.clone(),
            patch: TaskPatch {
                defer: Some(Some(Stamp::date_only(local_date(at)))),
                ..Default::default()
            },
        })
        .unwrap();

    let titles = |store: &Store| -> Vec<String> {
        query::view(store.db(), BuiltinPerspective::Inbox, at)
            .iter()
            .flat_map(|group| group.rows.iter())
            .filter_map(|row| store.db().tasks.get(&row.id))
            .map(|task| task.title.clone())
            .collect()
    };
    assert_eq!(titles(&store), vec!["Plain thought"]);
    assert_eq!(stats::compute(store.db(), at).inbox, 1);
    assert_eq!(
        query::view(store.db(), BuiltinPerspective::Forecast, at)
            .iter()
            .flat_map(|group| group.rows.iter().map(|row| row.id.clone()))
            .filter(|id| id == &dated || id == &deferred)
            .count(),
        2
    );

    // Clearing the schedule files the task back into the Inbox in place.
    for id in [dated, deferred] {
        store
            .execute(Command::UpdateTask {
                id,
                patch: TaskPatch {
                    due: Some(None),
                    defer: Some(None),
                    ..Default::default()
                },
            })
            .unwrap();
    }
    assert_eq!(titles(&store).len(), 3);
    assert_eq!(stats::compute(store.db(), at).inbox, 3);
    let _ = plain;
}

#[test]
fn attachments_view_lists_open_tasks_with_files() {
    use flowlist_core::model::BuiltinPerspective;
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let with_file = add(&mut store, "Send the brief");
    let with_file_id = store.db().resolve_task(&with_file).unwrap();
    store
        .execute(Command::UpdateTask {
            id: with_file_id.clone(),
            patch: TaskPatch {
                attachments: Some(vec![" /tmp/brief.pdf ".into()]),
                ..Default::default()
            },
        })
        .unwrap();
    let done = add(&mut store, "Already finished");
    let done_id = store.db().resolve_task(&done).unwrap();
    store
        .execute(Command::UpdateTask {
            id: done_id.clone(),
            patch: TaskPatch {
                attachments: Some(vec!["/tmp/final.pdf".into()]),
                ..Default::default()
            },
        })
        .unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![done_id.clone()],
            completed: true,
        })
        .unwrap();
    let trashed = add(&mut store, "Old attachment");
    let trashed_id = store.db().resolve_task(&trashed).unwrap();
    store
        .execute(Command::UpdateTask {
            id: trashed_id.clone(),
            patch: TaskPatch {
                attachments: Some(vec!["/tmp/old.pdf".into()]),
                ..Default::default()
            },
        })
        .unwrap();
    store
        .execute(Command::DeleteTasks {
            ids: vec![trashed_id],
        })
        .unwrap();
    add(&mut store, "No files");

    let groups = query::view(store.db(), BuiltinPerspective::Attachments, Utc::now());
    let ids: Vec<_> = groups
        .iter()
        .flat_map(|group| group.rows.iter().map(|row| row.id.clone()))
        .collect();
    assert_eq!(ids, vec![with_file_id]);
    assert_eq!(groups[0].title, "Tasks with attachments");
}

#[test]
fn merge_import_reuses_tags_by_path() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let errands = store
        .execute(Command::CreateTag {
            name: "Errands".into(),
            parent: None,
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let errands = store.db().resolve_tag(&errands).unwrap();
    let store_tag = store
        .execute(Command::CreateTag {
            name: "Store".into(),
            parent: Some(errands),
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let existing = store.db().resolve_tag(&store_tag).unwrap();

    let mut imported = flowlist_core::db::Db::new();
    let imported_tag = imported.ensure_tag_path("Errands/Store", true).unwrap();
    assert_ne!(existing, imported_tag);
    let mut task = Task::new("Pick up milk");
    task.tags.insert(imported_tag);
    imported.add_task_to_inbox(task);
    imported.validate().unwrap();

    store
        .execute(Command::Import {
            db: imported,
            mode: ImportMode::Merge,
        })
        .unwrap();

    let db = store.db();
    let matching: Vec<_> = db.tags.values().filter(|tag| tag.name == "Store").collect();
    assert_eq!(matching.len(), 1, "merge must not duplicate tag paths");
    let merged = db
        .tasks
        .values()
        .find(|task| task.title == "Pick up milk")
        .unwrap();
    assert!(merged.tags.contains(&existing));
}

#[test]
fn checklist_items_add_update_reorder_and_delete() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let created = add(&mut store, "Publish release");
    let task = store.db().resolve_task(&created).unwrap();

    let first = store
        .execute(Command::AddChecklistItem {
            task: task.clone(),
            title: "Run tests".into(),
            position: None,
        })
        .unwrap()
        .created[0]
        .clone();
    let second = store
        .execute(Command::AddChecklistItem {
            task: task.clone(),
            title: "Write changelog".into(),
            position: None,
        })
        .unwrap()
        .created[0]
        .clone();
    let first_id = flowlist_core::ids::ChecklistId::from_string(first);
    let second_id = flowlist_core::ids::ChecklistId::from_string(second);

    let entity = &store.db().tasks[&task];
    assert_eq!(entity.checklist.len(), 2);
    assert_eq!(entity.checklist[0].title, "Run tests");
    assert_eq!(entity.checklist_progress(), (0, 2));

    store
        .execute(Command::UpdateChecklistItem {
            task: task.clone(),
            item: first_id.clone(),
            title: "Run the full test suite".into(),
            completed: Some(true),
        })
        .unwrap();
    assert_eq!(store.db().tasks[&task].checklist_progress(), (1, 2));

    store
        .execute(Command::MoveChecklistItem {
            task: task.clone(),
            item: first_id.clone(),
            to: 1,
        })
        .unwrap();
    let entity = &store.db().tasks[&task];
    assert_eq!(entity.checklist[1].id, first_id);

    store
        .execute(Command::DeleteChecklistItem {
            task: task.clone(),
            item: second_id,
        })
        .unwrap();
    assert_eq!(store.db().tasks[&task].checklist.len(), 1);
    store.db().validate().unwrap();
}

#[test]
fn repeating_task_copies_checklist_unchecked() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let created = add(&mut store, "Weekly review");
    let task = store.db().resolve_task(&created).unwrap();
    store
        .execute(Command::AddChecklistItem {
            task: task.clone(),
            title: "Clear inbox".into(),
            position: None,
        })
        .unwrap();
    let item = store.db().tasks[&task].checklist[0].id.clone();
    store
        .execute(Command::UpdateChecklistItem {
            task: task.clone(),
            item,
            title: "Clear inbox".into(),
            completed: Some(true),
        })
        .unwrap();
    store
        .execute(Command::UpdateTask {
            id: task.clone(),
            patch: TaskPatch {
                repeat: Some(Some(RepeatRule::new(
                    RepeatMode::DeferAnother,
                    1,
                    IntervalUnit::Weeks,
                ))),
                ..TaskPatch::default()
            },
        })
        .unwrap();

    let outcome = store
        .execute(Command::CompleteTasks {
            ids: vec![task.clone()],
            completed: true,
        })
        .unwrap();
    let spawned = flowlist_core::ids::TaskId::from_string(outcome.created[0].clone());
    let next = &store.db().tasks[&spawned];
    assert_eq!(next.checklist.len(), 1);
    assert!(!next.checklist[0].completed);
}

#[test]
fn nearby_ranks_tagged_tasks_by_distance() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let here = flowlist_core::model::Geo {
        lat: 12.9716,
        lon: 77.5946,
    };
    let create_tag =
        |store: &mut Store, name: &str, location: Option<flowlist_core::model::Geo>| {
            let id = store
                .execute(Command::CreateTag {
                    name: name.into(),
                    parent: None,
                    status: TagStatus::Available,
                    location,
                    position: Position::End,
                })
                .unwrap()
                .created[0]
                .clone();
            store.db().resolve_tag(&id).unwrap()
        };
    let tag_task = |store: &mut Store, title: &str, tag: TagId| {
        let task = add(store, title);
        let task_id = store.db().resolve_task(&task).unwrap();
        store
            .execute(Command::SetTaskTags {
                ids: vec![task_id.clone()],
                add: vec![tag.clone()],
                remove: Vec::new(),
            })
            .unwrap();
        task_id
    };

    let cafe = create_tag(&mut store, "Cafe", Some(here));
    let far = create_tag(
        &mut store,
        "Far",
        Some(flowlist_core::model::Geo {
            lat: 13.5,
            lon: 78.5,
        }),
    );
    let coffee = tag_task(&mut store, "Coffee", cafe.clone());
    let _away = tag_task(&mut store, "Far away", far);

    // Nothing is nearby until the library has a current location.
    assert!(flowlist_core::query::nearby(store.db(), Utc::now()).is_empty());

    store
        .execute(Command::UpdateSettings(
            flowlist_core::command::SettingsPatch {
                current_location: Some(Some(here)),
                nearby_radius_km: Some(5.0),
                ..Default::default()
            },
        ))
        .unwrap();
    let hits = flowlist_core::query::nearby(store.db(), Utc::now());
    assert_eq!(hits.len(), 1, "the far tag is outside the radius");
    assert_eq!(hits[0].task, coffee);
    assert_eq!(hits[0].via_tag, cafe);
    assert!(hits[0].distance_km < 0.01);
}

#[test]
fn nearby_map_provider_defaults_and_persists() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let provider = flowlist_core::model::MapProvider::default();
    assert_eq!(provider, flowlist_core::model::MapProvider::Apple);
    assert_eq!(
        serde_json::to_string(&provider).unwrap(),
        "\"apple\"",
        "library JSON stores the provider slug, never a key"
    );
    store
        .execute(Command::UpdateSettings(
            flowlist_core::command::SettingsPatch {
                nearby_map_provider: Some(flowlist_core::model::MapProvider::MapTiler),
                ..Default::default()
            },
        ))
        .unwrap();
    assert_eq!(
        store.db().settings.nearby_map_provider,
        flowlist_core::model::MapProvider::MapTiler
    );
    let json = flowlist_core::export::to_json(store.db()).unwrap();
    assert!(json.contains("\"nearby_map_provider\": \"maptiler\""));
    assert!(!json.contains("api_key"));
}

#[test]
fn located_places_ignores_the_radius_and_ranks_from_an_optional_origin() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let india = flowlist_core::model::Geo {
        lat: 16.170292,
        lon: 80.227377,
    };
    let seattle = flowlist_core::model::Geo {
        lat: 47.6062,
        lon: -122.3321,
    };
    let create_tag = |store: &mut Store, name: &str, location: flowlist_core::model::Geo| {
        let id = store
            .execute(Command::CreateTag {
                name: name.into(),
                parent: None,
                status: TagStatus::Available,
                location: Some(location),
                position: Position::End,
            })
            .unwrap()
            .created[0]
            .clone();
        store.db().resolve_tag(&id).unwrap()
    };
    let tag_task = |store: &mut Store, title: &str, tag: TagId| {
        let task = add(store, title);
        let task_id = store.db().resolve_task(&task).unwrap();
        store
            .execute(Command::SetTaskTags {
                ids: vec![task_id.clone()],
                add: vec![tag.clone()],
                remove: Vec::new(),
            })
            .unwrap();
        task_id
    };

    let home = create_tag(&mut store, "Edlapadu", india);
    let office = create_tag(&mut store, "Office", seattle);
    let coffee = tag_task(&mut store, "Buy beans", home);
    let report = tag_task(&mut store, "File report", office);

    let places = flowlist_core::query::located_places(store.db(), None, Utc::now());
    assert_eq!(places.len(), 2, "no radius limits the all view");
    assert_eq!(places[0].name, "Edlapadu");
    assert_eq!(places[0].tasks, vec![coffee]);
    assert_eq!(places[1].name, "Office");
    assert_eq!(places[1].tasks, vec![report]);

    let places = flowlist_core::query::located_places(store.db(), Some(seattle), Utc::now());
    assert_eq!(places.len(), 2);
    assert_eq!(places[0].name, "Office", "the nearest place comes first");
    assert!(places[0].distance_km < 0.01);
    assert_eq!(places[1].name, "Edlapadu");
    assert!(places[1].distance_km > 1_000.0);
}

#[test]
fn nearby_uses_the_tag_that_is_inside_the_radius() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let here = flowlist_core::model::Geo {
        lat: 16.170292,
        lon: 80.227377,
    };
    let far = flowlist_core::model::Geo {
        lat: 47.6062,
        lon: -122.3321,
    };
    let add_tag = |store: &mut Store, name: &str, location| {
        let id = store
            .execute(Command::CreateTag {
                name: name.into(),
                parent: None,
                status: TagStatus::Available,
                location: Some(location),
                position: Position::End,
            })
            .unwrap()
            .created[0]
            .clone();
        store.db().resolve_tag(&id).unwrap()
    };
    let home = add_tag(&mut store, "Home", here);
    let office = add_tag(&mut store, "Office", far);
    let task = add(&mut store, "Both places");
    let task = store.db().resolve_task(&task).unwrap();
    store
        .execute(Command::SetTaskTags {
            ids: vec![task.clone()],
            add: vec![home.clone(), office],
            remove: Vec::new(),
        })
        .unwrap();
    store
        .execute(Command::UpdateSettings(
            flowlist_core::command::SettingsPatch {
                current_location: Some(Some(here)),
                nearby_radius_km: Some(10.0),
                ..Default::default()
            },
        ))
        .unwrap();
    let hits = flowlist_core::query::nearby(store.db(), Utc::now());
    assert_eq!(hits.len(), 1, "the task is inside via Home");
    assert_eq!(hits[0].via_tag, home);
    assert!(hits[0].distance_km < 0.01);
}

#[test]
fn located_places_skips_finished_trashed_and_unlocated_tasks() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let here = flowlist_core::model::Geo {
        lat: 16.170292,
        lon: 80.227377,
    };
    let far = flowlist_core::model::Geo {
        lat: 47.6062,
        lon: -122.3321,
    };
    let create_tag =
        |store: &mut Store, name: &str, location: Option<flowlist_core::model::Geo>| {
            let id = store
                .execute(Command::CreateTag {
                    name: name.into(),
                    parent: None,
                    status: TagStatus::Available,
                    location,
                    position: Position::End,
                })
                .unwrap()
                .created[0]
                .clone();
            store.db().resolve_tag(&id).unwrap()
        };
    let tag_task = |store: &mut Store, title: &str, tag: TagId| {
        let task = add(store, title);
        let task_id = store.db().resolve_task(&task).unwrap();
        store
            .execute(Command::SetTaskTags {
                ids: vec![task_id.clone()],
                add: vec![tag],
                remove: Vec::new(),
            })
            .unwrap();
        task_id
    };

    let home = create_tag(&mut store, "Home", Some(here));
    let office = create_tag(&mut store, "Office", Some(far));
    let plain = create_tag(&mut store, "Plain", None);

    let open = tag_task(&mut store, "Open here", home.clone());
    let done = tag_task(&mut store, "Done here", home.clone());
    store
        .execute(Command::CompleteTasks {
            ids: vec![done.clone()],
            completed: true,
        })
        .unwrap();
    let trashed = tag_task(&mut store, "Trashed here", home.clone());
    store
        .execute(Command::DeleteTasks {
            ids: vec![trashed.clone()],
        })
        .unwrap();
    let unlocated = tag_task(&mut store, "No location", plain);
    let both = add(&mut store, "Both tags");
    let both = store.db().resolve_task(&both).unwrap();
    store
        .execute(Command::SetTaskTags {
            ids: vec![both.clone()],
            add: vec![home.clone(), office.clone()],
            remove: Vec::new(),
        })
        .unwrap();

    let places = flowlist_core::query::located_places(store.db(), Some(here), Utc::now());
    assert_eq!(places.len(), 1, "only Home has a live task");
    assert_eq!(places[0].name, "Home");
    assert!(places[0].tasks.contains(&open));
    assert!(
        places[0].tasks.contains(&both),
        "a task with two places routes to the nearest"
    );
    assert!(!places[0].tasks.contains(&done), "completed is excluded");
    assert!(!places[0].tasks.contains(&trashed), "trashed is excluded");
    assert!(
        !places[0].tasks.contains(&unlocated),
        "a tag without a location cannot place a task"
    );
    assert!(places[0].distance_km < 0.01);
}

#[test]
fn sidebar_settings_are_quiet_by_default_and_persisted() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();

    let defaults = store.db().settings.sidebar.clone();
    assert!(defaults.show_perspectives && defaults.show_priorities && defaults.show_library);
    assert!(defaults.show_saved && defaults.show_tags);
    assert!(!defaults.counts_perspectives);
    assert!(!defaults.counts_priorities);
    assert!(defaults.counts_library);
    assert!(!defaults.counts_tags);

    // The rail can hide whole sections and choose which counts stay.
    let mut quiet = defaults.clone();
    quiet.show_priorities = false;
    quiet.counts_library = false;
    store
        .execute(Command::UpdateSettings(
            flowlist_core::command::SettingsPatch {
                sidebar: Some(quiet.clone()),
                ..Default::default()
            },
        ))
        .unwrap();
    assert_eq!(store.db().settings.sidebar, quiet);

    // GUI, CLI and MCP share the value through the data file.
    let reopened = Store::open(paths).unwrap();
    assert_eq!(reopened.db().settings.sidebar, quiet);
}

#[test]
fn sidebar_tags_sort_by_usage_then_name() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mango = add_tag_in(&mut store, "Mango", None);
    let apple = add_tag_in(&mut store, "apple", None);
    let zebra = add_tag_in(&mut store, "Zebra", None);
    let _banana = add_tag_in(&mut store, "Banana", None);

    let first = add_task(&mut store, "First");
    let second = add_task(&mut store, "Second");
    let third = add_task(&mut store, "Third");
    store
        .execute(Command::SetTaskTags {
            ids: vec![first, second],
            add: vec![mango.clone()],
            remove: Vec::new(),
        })
        .unwrap();
    // A completed task is not live usage, so Mango stays at two.
    let finished = add_task(&mut store, "Finished");
    store
        .execute(Command::SetTaskTags {
            ids: vec![finished.clone()],
            add: vec![mango.clone()],
            remove: Vec::new(),
        })
        .unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![finished],
            completed: true,
        })
        .unwrap();
    store
        .execute(Command::SetTaskTags {
            ids: vec![third],
            add: vec![apple.clone()],
            remove: Vec::new(),
        })
        .unwrap();
    let fourth = add_task(&mut store, "Fourth");
    store
        .execute(Command::SetTaskTags {
            ids: vec![fourth],
            add: vec![zebra.clone()],
            remove: Vec::new(),
        })
        .unwrap();

    let ids = store.db().tags_sorted_by_usage(None);
    let order: Vec<String> = ids
        .iter()
        .map(|id| store.db().tags[id].name.clone())
        .collect();
    assert_eq!(order, ["Mango", "apple", "Zebra", "Banana"]);

    // Children follow the same rule inside their parent.
    let beta = add_tag_in(&mut store, "Beta", Some(&mango));
    let alpha = add_tag_in(&mut store, "Alpha", Some(&mango));
    let child_task = add_task(&mut store, "Child work");
    store
        .execute(Command::SetTaskTags {
            ids: vec![child_task],
            add: vec![beta.clone()],
            remove: Vec::new(),
        })
        .unwrap();
    let children = store.db().tags_sorted_by_usage(Some(&mango));
    let child_names: Vec<String> = children
        .iter()
        .map(|id| store.db().tags[id].name.clone())
        .collect();
    assert_eq!(child_names, ["Beta", "Alpha"]);
    assert!(children.contains(&alpha));
}

#[test]
fn folder_badge_counts_only_open_projects_with_work_left() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let folder = add_folder_in(&mut store, "Work", None);
    let live = add_project_in(&mut store, "Live", Some(&folder));
    let live_task = add_task(&mut store, "Ship it");
    store
        .execute(Command::MoveTasks {
            ids: vec![live_task],
            placement: TaskPlacement::Project {
                project: live.clone(),
                position: Position::End,
            },
        })
        .unwrap();
    assert_eq!(store.db().folder_active_project_count(&folder), 1);
    assert!(!store.db().project_is_ticked(&live));

    // A project with tasks but nothing left open shows a tick, so it stops
    // inflating the folder badge.
    let finished = add_project_in(&mut store, "Finished", Some(&folder));
    let done_task = add_task(&mut store, "Last task");
    store
        .execute(Command::MoveTasks {
            ids: vec![done_task.clone()],
            placement: TaskPlacement::Project {
                project: finished.clone(),
                position: Position::End,
            },
        })
        .unwrap();
    assert_eq!(store.db().folder_active_project_count(&folder), 2);
    store
        .execute(Command::CompleteTasks {
            ids: vec![done_task],
            completed: true,
        })
        .unwrap();
    assert!(store.db().project_is_ticked(&finished));
    assert_eq!(store.db().folder_active_project_count(&folder), 1);

    // An empty project is not ticked, and a closed project is hidden from the
    // rail entirely, so only the first counts.
    let fresh = add_project_in(&mut store, "Fresh", Some(&folder));
    assert_eq!(store.db().folder_active_project_count(&folder), 2);
    let archived = add_project_in(&mut store, "Archived", Some(&folder));
    store
        .execute(Command::SetProjectStatus {
            id: archived,
            status: ProjectStatus::Done,
        })
        .unwrap();
    assert_eq!(store.db().folder_active_project_count(&folder), 2);

    // Nested folders roll their live projects into the parent's badge.
    let nested = add_folder_in(&mut store, "Client", Some(&folder));
    let nested_live = add_project_in(&mut store, "Nested live", Some(&nested));
    let nested_task = add_task(&mut store, "Nested work");
    store
        .execute(Command::MoveTasks {
            ids: vec![nested_task],
            placement: TaskPlacement::Project {
                project: nested_live,
                position: Position::End,
            },
        })
        .unwrap();
    assert_eq!(store.db().folder_active_project_count(&folder), 3);
    assert_eq!(store.db().folder_active_project_count(&nested), 1);
    assert!(!store.db().project_is_ticked(&fresh));
}

#[test]
fn tag_location_edit_is_undoable() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let tag = store
        .execute(Command::CreateTag {
            name: "Errands".into(),
            parent: None,
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let tag_id = store.db().resolve_tag(&tag).unwrap();
    let geo = flowlist_core::model::Geo {
        lat: 12.9716,
        lon: 77.5946,
    };
    store
        .execute(Command::UpdateTag {
            id: tag_id.clone(),
            patch: flowlist_core::command::TagPatch {
                location: Some(Some(geo)),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(store.db().tags[&tag_id].location, Some(geo));

    store.undo().unwrap();
    assert_eq!(store.db().tags[&tag_id].location, None);
    store.redo().unwrap();
    assert_eq!(store.db().tags[&tag_id].location, Some(geo));
}

#[test]
fn moving_root_tag_under_parent_updates_both_lists() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let parent = store
        .execute(Command::CreateTag {
            name: "Parent".into(),
            parent: None,
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let parent_id = store.db().resolve_tag(&parent).unwrap();
    let child = store
        .execute(Command::CreateTag {
            name: "Child".into(),
            parent: None,
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let child_id = store.db().resolve_tag(&child).unwrap();

    store
        .execute(Command::UpdateTag {
            id: child_id.clone(),
            patch: flowlist_core::command::TagPatch {
                parent: Some(Some(parent_id.clone())),
                ..Default::default()
            },
        })
        .unwrap();

    assert_eq!(store.db().tags[&child_id].parent, Some(parent_id.clone()));
    assert!(store.db().tags[&parent_id].child_order.contains(&child_id));
    assert!(store.db().tag_roots.contains(&parent_id));
    assert!(!store.db().tag_roots.contains(&child_id));
    store.db().validate().unwrap();
}

#[test]
fn trashed_tasks_stay_out_of_every_other_perspective() {
    use flowlist_core::model::{BuiltinPerspective, Priority};
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let project = store
        .execute(Command::CreateProject(NewProject::new("Work")))
        .unwrap()
        .created[0]
        .clone();
    let project_id = store.db().resolve_project(&project).unwrap();
    let tag = store
        .execute(Command::CreateTag {
            name: "Office".into(),
            parent: None,
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let tag_id = store.db().resolve_tag(&tag).unwrap();

    let id = add(&mut store, "Throw me away");
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::MoveTasks {
            ids: vec![task_id.clone()],
            placement: TaskPlacement::Project {
                project: project_id.clone(),
                position: Position::End,
            },
        })
        .unwrap();
    store
        .execute(Command::SetTaskTags {
            ids: vec![task_id.clone()],
            add: vec![tag_id.clone()],
            remove: Vec::new(),
        })
        .unwrap();
    store
        .execute(Command::UpdateTask {
            id: task_id.clone(),
            patch: TaskPatch {
                flagged: Some(true),
                priority: Some(Some(Priority::High)),
                due: Some(Some(Stamp::date_only(local_date(Utc::now())))),
                ..Default::default()
            },
        })
        .unwrap();

    store
        .execute(Command::DeleteTasks {
            ids: vec![task_id.clone()],
        })
        .unwrap();

    let ids = |groups: Vec<query::Group>| {
        groups
            .into_iter()
            .flat_map(|group| group.rows)
            .map(|row| row.id)
            .collect::<Vec<_>>()
    };
    let at = Utc::now();
    for perspective in BuiltinPerspective::ALL {
        if perspective == BuiltinPerspective::Trash {
            continue;
        }
        assert!(
            !ids(query::view(store.db(), perspective, at)).contains(&task_id),
            "{perspective:?} lists a trashed task"
        );
    }
    assert!(!ids(query::priority(store.db(), Priority::High, at)).contains(&task_id));
    assert!(
        !store
            .db()
            .project_outline(&project_id, true)
            .iter()
            .any(|row| row.task == task_id)
    );
    assert!(!store.db().tasks_tagged(&tag_id, true).contains(&task_id));
    assert_eq!(
        ids(query::view(store.db(), BuiltinPerspective::Trash, at)),
        vec![task_id]
    );
}

#[test]
fn deleting_moves_to_trash_and_restores_or_purges() {
    use flowlist_core::model::BuiltinPerspective;
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let id = add(&mut store, "Buy milk");
    let task_id = store.db().resolve_task(&id).unwrap();

    store
        .execute(Command::DeleteTasks {
            ids: vec![task_id.clone()],
        })
        .unwrap();
    assert!(store.db().tasks[&task_id].is_trashed());
    assert!(store.db().trashed_roots().contains(&task_id));
    let inbox = query::view(store.db(), BuiltinPerspective::Inbox, Utc::now());
    assert!(
        inbox
            .iter()
            .flat_map(|group| &group.rows)
            .all(|row| row.id != task_id)
    );

    store
        .execute(Command::RestoreTasks {
            ids: vec![task_id.clone()],
        })
        .unwrap();
    assert!(!store.db().tasks[&task_id].is_trashed());
    assert!(!store.db().trashed_roots().contains(&task_id));

    store
        .execute(Command::PurgeTasks {
            ids: vec![task_id.clone()],
        })
        .unwrap();
    assert!(!store.db().tasks.contains_key(&task_id));

    store.undo().unwrap();
    assert!(store.db().tasks.contains_key(&task_id));
    assert!(!store.db().tasks[&task_id].is_trashed());

    store
        .execute(Command::DeleteTasks {
            ids: vec![task_id.clone()],
        })
        .unwrap();

    // A cutoff before the delete stamp keeps the task; a cutoff after it
    // removes the task permanently.
    store
        .execute(Command::PurgeExpiredTrash {
            before: Utc::now() - chrono::Duration::days(1),
        })
        .unwrap();
    assert!(store.db().tasks.contains_key(&task_id));
    store
        .execute(Command::PurgeExpiredTrash {
            before: Utc::now() + chrono::Duration::days(1),
        })
        .unwrap();
    assert!(!store.db().tasks.contains_key(&task_id));
}

#[test]
fn priorities_filter_and_route_to_the_sidebar_query() {
    use flowlist_core::model::{Condition, FilterNode, GroupBy, Priority, SortBy};
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let mut high = NewTask::new("Ship the release");
    high.priority = Some(Priority::High);
    let high_id = store.execute(Command::CreateTask(high)).unwrap().created[0].clone();
    let mut low = NewTask::new("Tidy the desk");
    low.priority = Some(Priority::Low);
    let low_id = store.execute(Command::CreateTask(low)).unwrap().created[0].clone();

    let at = Utc::now();
    let high_groups = query::priority(store.db(), Priority::High, at);
    let ids: Vec<String> = high_groups
        .iter()
        .flat_map(|group| &group.rows)
        .map(|row| row.id.to_string())
        .collect();
    assert_eq!(ids, vec![high_id.clone()]);
    assert!(!ids.contains(&low_id));

    let filter = FilterNode::condition(Condition::Priority {
        value: Priority::Low,
    });
    let groups = query::run(
        store.db(),
        &filter,
        SortBy::Manual,
        GroupBy::None,
        false,
        at,
    );
    let ids: Vec<String> = groups
        .iter()
        .flat_map(|group| &group.rows)
        .map(|row| row.id.to_string())
        .collect();
    assert_eq!(ids, vec![low_id]);
}

#[test]
fn each_project_keeps_its_own_review_cadence() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());

    let mut weekly = NewProject::new("Weekly");
    weekly.review_interval_days = Some(7);
    let weekly = store
        .execute(Command::CreateProject(weekly))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created id");
    let weekly = store.db().resolve_project(&weekly).unwrap();

    let mut monthly = NewProject::new("Monthly");
    monthly.review_interval_days = Some(30);
    let monthly = store
        .execute(Command::CreateProject(monthly))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created id");
    let monthly = store.db().resolve_project(&monthly).unwrap();

    assert_eq!(store.db().projects[&weekly].review_interval_days, 7);
    assert_eq!(store.db().projects[&monthly].review_interval_days, 30);
    assert_eq!(
        store.db().projects[&weekly].next_review,
        today + chrono::Duration::days(7)
    );
    assert_eq!(
        store.db().projects[&monthly].next_review,
        today + chrono::Duration::days(30)
    );

    // Changing one project's cadence leaves the other alone.
    store
        .execute(Command::UpdateProject {
            id: weekly.clone(),
            patch: ProjectPatch {
                review_interval_days: Some(14),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(store.db().projects[&weekly].review_interval_days, 14);
    assert_eq!(store.db().projects[&monthly].review_interval_days, 30);
    assert_eq!(
        store.db().projects[&weekly].next_review,
        today + chrono::Duration::days(14)
    );

    // An explicit next-review date wins over the cadence calculation.
    let chosen = today + chrono::Duration::days(3);
    store
        .execute(Command::UpdateProject {
            id: weekly.clone(),
            patch: ProjectPatch {
                review_interval_days: Some(30),
                next_review: Some(chosen),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(store.db().projects[&weekly].next_review, chosen);
}

#[test]
fn project_completes_with_last_action_unless_manual_or_single_actions() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let project = add_project_in(&mut store, "Automatic", None);
    let mut first = NewTask::new("First");
    first.project = Some(project.clone());
    let first_id = store
        .execute(Command::CreateTask(first))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created task");
    let first_id = store.db().resolve_task(&first_id).unwrap();
    let mut second = NewTask::new("Second");
    second.project = Some(project.clone());
    let second_id = store
        .execute(Command::CreateTask(second))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created task");
    let second_id = store.db().resolve_task(&second_id).unwrap();

    assert!(store.db().projects[&project].complete_with_last_action);
    store
        .execute(Command::CompleteTasks {
            ids: vec![first_id],
            completed: true,
        })
        .unwrap();
    assert_eq!(store.db().projects[&project].status, ProjectStatus::Active);
    store
        .execute(Command::CompleteTasks {
            ids: vec![second_id],
            completed: true,
        })
        .unwrap();
    assert_eq!(store.db().projects[&project].status, ProjectStatus::Done);
    assert!(store.db().projects[&project].completed_at.is_some());

    let mut manual_project = NewProject::new("Manual");
    manual_project.complete_with_last_action = false;
    let manual = store
        .execute(Command::CreateProject(manual_project))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created project");
    let manual = store.db().resolve_project(&manual).unwrap();
    let mut task = NewTask::new("Only");
    task.project = Some(manual.clone());
    let task_id = store
        .execute(Command::CreateTask(task))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created task");
    let task_id = store.db().resolve_task(&task_id).unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id],
            completed: true,
        })
        .unwrap();
    assert_eq!(store.db().projects[&manual].status, ProjectStatus::Active);
    assert!(store.db().project_is_ticked(&manual));

    let mut single = NewProject::new("Single actions");
    single.kind = ProjectKind::SingleActions;
    let single_id = store
        .execute(Command::CreateProject(single))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created project");
    let single = store.db().resolve_project(&single_id).unwrap();
    let mut task = NewTask::new("One-off");
    task.project = Some(single.clone());
    let task_id = store
        .execute(Command::CreateTask(task))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created task");
    let task_id = store.db().resolve_task(&task_id).unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id],
            completed: true,
        })
        .unwrap();
    assert_eq!(store.db().projects[&single].status, ProjectStatus::Active);
}

#[test]
fn auto_archive_controls_whether_closed_projects_leave_the_library() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    store
        .execute(Command::UpdateSettings(SettingsPatch {
            auto_archive_closed_projects: Some(false),
            ..Default::default()
        }))
        .unwrap();

    let project = add_project_in(&mut store, "Visible done", None);
    store
        .execute(Command::SetProjectStatus {
            id: project.clone(),
            status: ProjectStatus::Done,
        })
        .unwrap();
    assert!(!store.db().projects[&project].is_archived());
    assert!(flowlist_core::query::archived_projects(store.db()).is_empty());
    assert!(
        flowlist_core::query::view(store.db(), BuiltinPerspective::Projects, Utc::now())
            .iter()
            .any(|group| group.key == format!("project:{project}"))
    );

    store
        .execute(Command::ArchiveProjects {
            ids: vec![project.clone()],
            archived: true,
        })
        .unwrap();
    assert!(store.db().projects[&project].is_archived());
    assert_eq!(
        flowlist_core::query::archived_projects(store.db()),
        vec![project.clone()]
    );

    // Reopening an archived active project unarchives it.
    store
        .execute(Command::SetProjectStatus {
            id: project.clone(),
            status: ProjectStatus::Active,
        })
        .unwrap();
    assert!(!store.db().projects[&project].is_archived());

    store
        .execute(Command::UpdateSettings(SettingsPatch {
            auto_archive_closed_projects: Some(true),
            ..Default::default()
        }))
        .unwrap();
    store
        .execute(Command::SetProjectStatus {
            id: project.clone(),
            status: ProjectStatus::Dropped,
        })
        .unwrap();
    assert!(store.db().projects[&project].is_archived());
    assert_eq!(
        flowlist_core::query::archived_projects(store.db()),
        vec![project]
    );
}

#[test]
fn archived_projects_leave_active_counters() {
    use flowlist_core::stats;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let project = add_project_in(&mut store, "Shelved", None);
    store
        .execute(Command::ArchiveProjects {
            ids: vec![project.clone()],
            archived: true,
        })
        .unwrap();

    let counts = stats::compute(store.db(), Utc::now());
    assert_eq!(counts.active_projects, 0);
    assert_eq!(counts.projects_due_review, 0);
    assert!(store.db().projects[&project].is_archived());
}

#[test]
fn project_patch_archives_and_restores() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let project = add_project_in(&mut store, "Patched", None);

    store
        .execute(Command::UpdateProject {
            id: project.clone(),
            patch: ProjectPatch {
                archived: Some(true),
                ..Default::default()
            },
        })
        .unwrap();
    assert!(store.db().projects[&project].is_archived());

    store
        .execute(Command::UpdateProject {
            id: project.clone(),
            patch: ProjectPatch {
                archived: Some(false),
                ..Default::default()
            },
        })
        .unwrap();
    assert!(!store.db().projects[&project].is_archived());
}

#[test]
fn archived_project_actions_leave_active_views() {
    use flowlist_core::query;
    use flowlist_core::stats;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let project = add_project_in(&mut store, "Shelved", None);
    let tag = add_tag_in(&mut store, "shelved-tag", None);
    let mut task = NewTask::new("Shelved work");
    task.project = Some(project.clone());
    task.tags.push(tag);
    task.flagged = true;
    task.due = Some(Stamp::date_only(local_date(Utc::now())));
    let id = store
        .execute(Command::CreateTask(task))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created task");
    let id = store.db().resolve_task(&id).unwrap();

    store
        .execute(Command::ArchiveProjects {
            ids: vec![project],
            archived: true,
        })
        .unwrap();

    let at = Utc::now();
    for which in [
        BuiltinPerspective::Today,
        BuiltinPerspective::Forecast,
        BuiltinPerspective::Flagged,
        BuiltinPerspective::Tags,
        BuiltinPerspective::Changed,
    ] {
        let groups = query::view(store.db(), which, at);
        assert!(
            groups
                .iter()
                .flat_map(|group| group.rows.iter())
                .all(|row| row.id != id),
            "{which:?} still shows an archived project's action"
        );
    }
    let groups = query::run(
        store.db(),
        &FilterNode::All(Vec::new()),
        SortBy::Manual,
        GroupBy::None,
        false,
        at,
    );
    assert!(
        groups
            .iter()
            .flat_map(|group| group.rows.iter())
            .all(|row| row.id != id)
    );
    assert_eq!(stats::compute(store.db(), at).open_tasks, 0);
}

#[test]
fn tasks_in_an_on_hold_project_cannot_be_completed() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let project = add_project_in(&mut store, "Paused", None);
    let mut task = NewTask::new("Waiting");
    task.project = Some(project.clone());
    let task_id = store
        .execute(Command::CreateTask(task))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("created task");
    let task_id = store.db().resolve_task(&task_id).unwrap();

    store
        .execute(Command::SetProjectStatus {
            id: project.clone(),
            status: ProjectStatus::OnHold,
        })
        .unwrap();
    let error = store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap_err();
    assert!(error.to_string().contains("on hold"));
    assert!(!store.db().tasks[&task_id].completed);

    store
        .execute(Command::SetProjectStatus {
            id: project.clone(),
            status: ProjectStatus::Active,
        })
        .unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap();
    assert!(store.db().tasks[&task_id].completed);

    store
        .execute(Command::SetProjectStatus {
            id: project,
            status: ProjectStatus::OnHold,
        })
        .unwrap();
    let error = store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: false,
        })
        .unwrap_err();
    assert!(error.to_string().contains("edit the task"));
    assert!(store.db().tasks[&task_id].completed);
}

#[test]
fn project_kinds_round_trip_and_legacy_sequential_still_blocks() {
    use flowlist_core::model::{ProjectKind, ProjectStatus};

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let mut new_project = NewProject::new("Launch");
    new_project.kind = ProjectKind::Sequential;
    let outcome = store.execute(Command::CreateProject(new_project)).unwrap();
    let project_id = store.db().resolve_project(&outcome.created[0]).unwrap();
    let project = &store.db().projects[&project_id];
    assert_eq!(project.effective_kind(), ProjectKind::Sequential);
    assert!(project.is_sequential());

    store
        .execute(Command::UpdateProject {
            id: project_id.clone(),
            patch: ProjectPatch {
                kind: Some(ProjectKind::SingleActions),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(
        store.db().projects[&project_id].effective_kind(),
        ProjectKind::SingleActions
    );
    assert!(!store.db().projects[&project_id].is_sequential());
    assert_eq!(
        store.db().projects[&project_id].status,
        ProjectStatus::Active
    );
}

#[test]
fn tasks_on_date_uses_the_local_due_date() {
    use chrono::Duration;
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let mut task = NewTask::new("Dentist");
    task.due = Some(Stamp::date_only(today));
    let due_id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
    let mut later = NewTask::new("Later");
    later.defer = Some(Stamp::date_only(today + Duration::days(3)));
    let later_id = store.execute(Command::CreateTask(later)).unwrap().created[0].clone();

    let ids: Vec<String> = query::tasks_on_date(store.db(), today, Utc::now(), true, false, false)
        .into_iter()
        .map(|id| id.to_string())
        .collect();
    assert_eq!(ids, vec![due_id]);
    assert!(!ids.contains(&later_id));
}

#[test]
fn attachments_and_project_icons_round_trip() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let id = add(&mut store, "Read the brief");
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::UpdateTask {
            id: task_id.clone(),
            patch: TaskPatch {
                attachments: Some(vec![
                    "/tmp/brief.pdf".to_string(),
                    "/tmp/sketch.png".to_string(),
                ]),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(store.db().tasks[&task_id].attachments.len(), 2);

    let mut project = NewProject::new("Launch");
    assert_eq!(
        project.icon,
        IconSpec::builtin(flowlist_core::model::ProjectIcon::Project),
        "a new project starts with the project icon"
    );
    project.icon = IconSpec::builtin(flowlist_core::model::ProjectIcon::Rocket);
    project.attachments = vec!["/tmp/spec.pdf".to_string()];
    let created = store
        .execute(Command::CreateProject(project))
        .unwrap()
        .created[0]
        .clone();
    let project_id = store.db().resolve_project(&created).unwrap();
    assert_eq!(
        store.db().projects[&project_id].icon,
        IconSpec::builtin(flowlist_core::model::ProjectIcon::Rocket)
    );
    assert_eq!(
        store.db().projects[&project_id].attachments,
        vec!["/tmp/spec.pdf".to_string()]
    );

    store
        .execute(Command::UpdateProject {
            id: project_id.clone(),
            patch: ProjectPatch {
                icon: Some(IconSpec::builtin(flowlist_core::model::ProjectIcon::Star)),
                attachments: Some(vec![
                    " /tmp/spec.pdf ".to_string(),
                    String::new(),
                    "/tmp/mock.png".to_string(),
                ]),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(
        store.db().projects[&project_id].icon,
        IconSpec::builtin(flowlist_core::model::ProjectIcon::Star)
    );
    assert_eq!(
        store.db().projects[&project_id].attachments,
        vec!["/tmp/spec.pdf".to_string(), "/tmp/mock.png".to_string()]
    );
}

#[test]
fn convert_task_to_project_is_one_undo_step() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut new_parent = NewTask::new("Launch the site");
    new_parent.attachments = vec!["/tmp/brief.pdf".to_string()];
    let planned_day = chrono::NaiveDate::from_ymd_opt(2027, 2, 3).unwrap();
    let planned_stamp = Some(Stamp::date_only(planned_day));
    let custom_notifications = vec![Stamp::on(
        planned_day,
        chrono::NaiveTime::from_hms_opt(9, 30, 0).unwrap(),
    )];
    new_parent.planned = planned_stamp;
    new_parent.flagged = true;
    new_parent.fullscreen_reminder = true;
    new_parent.alerts = vec![TaskAlert::new(AlertEvent::Due, -15)];
    new_parent
        .removed_notifications
        .insert(DefaultNotification::Planned);
    new_parent.custom_notifications = custom_notifications.clone();
    let parent = store
        .execute(Command::CreateTask(new_parent))
        .unwrap()
        .created[0]
        .clone();
    let parent_id = store.db().resolve_task(&parent).unwrap();
    for title in ["Write copy", "Design hero"] {
        let mut child = NewTask::new(title);
        child.parent = Some(parent_id.clone());
        store.execute(Command::CreateTask(child)).unwrap();
    }
    store
        .execute(Command::AddChecklistItem {
            task: parent_id.clone(),
            title: "Book the launch slot".to_string(),
            position: None,
        })
        .unwrap();
    let children = store.db().tasks[&parent_id].child_order.clone();
    assert_eq!(children.len(), 2);

    let outcome = store
        .execute(Command::ConvertTaskToProject {
            id: parent_id.clone(),
            folder: None,
        })
        .unwrap();
    let project_id = store.db().resolve_project(&outcome.created[0]).unwrap();
    assert!(!store.db().tasks.contains_key(&parent_id));
    assert_eq!(
        store.db().projects[&project_id].icon,
        IconSpec::builtin(flowlist_core::model::ProjectIcon::Project),
        "converting a task keeps the default project icon"
    );
    // Two subtasks plus the checklist item, which became a task.
    assert_eq!(store.db().projects[&project_id].task_order.len(), 3);
    let project = &store.db().projects[&project_id];
    assert_eq!(project.attachments, vec!["/tmp/brief.pdf".to_string()]);
    assert_eq!(project.planned, planned_stamp);
    assert!(project.flagged);
    assert!(project.fullscreen_reminder);
    assert_eq!(project.alerts, vec![TaskAlert::new(AlertEvent::Due, -15)]);
    assert!(
        project
            .removed_notifications
            .contains(&DefaultNotification::Planned)
    );
    assert_eq!(project.custom_notifications, custom_notifications);
    for child in &children {
        assert_eq!(store.db().tasks[child].project, Some(project_id.clone()));
        assert_eq!(store.db().tasks[child].parent, None);
    }
    let checklist_task = store.db().projects[&project_id].task_order[2].clone();
    assert_eq!(
        store.db().tasks[&checklist_task].title,
        "Book the launch slot"
    );

    store.undo().unwrap();
    assert!(store.db().tasks.contains_key(&parent_id));
    assert!(!store.db().projects.contains_key(&project_id));
    for child in &children {
        assert_eq!(store.db().tasks[child].parent, Some(parent_id.clone()));
    }
}

#[test]
fn changed_perspective_lists_recent_edits() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let id = add(&mut store, "Fresh task");
    let task_id = store.db().resolve_task(&id).unwrap();
    let groups = flowlist_core::query::view(
        store.db(),
        flowlist_core::model::BuiltinPerspective::Changed,
        Utc::now(),
    );
    let rows: Vec<_> = groups.iter().flat_map(|group| &group.rows).collect();
    assert!(rows.iter().any(|row| row.id == task_id));
}

#[test]
fn archive_lists_only_finished_projects() {
    use flowlist_core::ids::ProjectId;
    use flowlist_core::model::{BuiltinPerspective, ProjectStatus};

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let create = |store: &mut Store, name: &str| -> ProjectId {
        let outcome = store
            .execute(Command::CreateProject(NewProject::new(name)))
            .unwrap();
        store.db().resolve_project(&outcome.created[0]).unwrap()
    };

    let active = create(&mut store, "Active");
    let done = create(&mut store, "Done");
    let dropped = create(&mut store, "Dropped");
    for (id, status) in [
        (done.clone(), ProjectStatus::Done),
        (dropped.clone(), ProjectStatus::Dropped),
    ] {
        store
            .execute(Command::SetProjectStatus { id, status })
            .unwrap();
    }
    let mut task = NewTask::new("Finish the write-up");
    task.project = Some(done.clone());
    let task_id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
    let task_id = store.db().resolve_task(&task_id).unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap();

    let archived = flowlist_core::query::archived_projects(store.db());
    assert_eq!(archived, vec![done.clone(), dropped.clone()]);
    assert!(!archived.contains(&active));

    // The shared view answers in tasks, including the completed ones, so the
    // CLI and MCP server can read the same archive.
    let groups = flowlist_core::query::view(store.db(), BuiltinPerspective::Archive, Utc::now());
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].title, "Done");
    assert!(groups[0].rows.iter().any(|row| row.id == task_id));

    // Reopening a project takes it out of the archive and is undoable.
    store
        .execute(Command::SetProjectStatus {
            id: done.clone(),
            status: ProjectStatus::Active,
        })
        .unwrap();
    assert_eq!(
        flowlist_core::query::archived_projects(store.db()),
        vec![dropped]
    );
    store.undo().unwrap();
    assert!(flowlist_core::query::archived_projects(store.db()).contains(&done));
}

#[test]
fn history_labels_use_entity_names() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let id = add(&mut store, "Plan the launch");
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::UpdateTask {
            id: task_id.clone(),
            patch: TaskPatch {
                notes: Some("Bring the deck".into()),
                ..Default::default()
            },
        })
        .unwrap();

    assert_eq!(
        store.undo_label().as_deref(),
        Some("Undo Edit task “Plan the launch”")
    );
    assert_eq!(store.redo_label(), None);

    store.undo().unwrap();
    assert_eq!(
        store.redo_label().as_deref(),
        Some("Redo Edit task “Plan the launch”")
    );

    // The no-database form used by other callers never leaks an id either.
    let label = Command::UpdateTask {
        id: task_id,
        patch: TaskPatch::default(),
    }
    .label();
    assert_eq!(label, "Edit task");
}

#[test]
fn assigning_an_unknown_project_path_creates_the_project() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let id = add(&mut store, "Draft the brief");
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::UpdateTask {
            id: task_id.clone(),
            patch: TaskPatch {
                project_path: Some(Some("Work / Client launch".into())),
                ..Default::default()
            },
        })
        .unwrap();

    let project = store
        .db()
        .find_project_by_path("Work / Client launch")
        .expect("typing a new path creates the project");
    assert_eq!(store.db().tasks[&task_id].project, Some(project.clone()));
    assert_eq!(
        store.undo_label().as_deref(),
        Some("Undo Edit task “Draft the brief”")
    );

    // One undo removes the assignment and the project it created together.
    store.undo().unwrap();
    assert_eq!(store.db().tasks[&task_id].project, None);
    assert!(!store.db().projects.contains_key(&project));
}

#[test]
fn deleting_a_project_trashes_its_tasks_and_undo_restores_both() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let project = store
        .execute(Command::CreateProject(NewProject::new("Launch")))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("project id");
    let project_id = store.db().resolve_project(&project).unwrap();

    let mut task = NewTask::new("Draft the brief");
    task.project = Some(project_id.clone());
    let task = store
        .execute(Command::CreateTask(task))
        .unwrap()
        .created
        .first()
        .cloned()
        .expect("task id");
    let task_id = store.db().resolve_task(&task).unwrap();

    store
        .execute(Command::DeleteProject {
            id: project_id.clone(),
        })
        .unwrap();

    assert!(!store.db().projects.contains_key(&project_id));
    assert!(store.db().tasks[&task_id].is_trashed());
    assert_eq!(
        store.undo_label().as_deref(),
        Some("Undo Delete project “Launch”")
    );

    store.undo().unwrap();
    assert!(store.db().projects.contains_key(&project_id));
    assert!(!store.db().tasks[&task_id].is_trashed());
    assert_eq!(
        store.db().tasks[&task_id].project.as_ref(),
        Some(&project_id)
    );
}

#[test]
fn dragging_a_project_into_a_folder_and_back_is_undoable() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let project_id = store
        .execute(Command::CreateProject(NewProject::new("Launch")))
        .unwrap()
        .created[0]
        .clone();
    let project_id = store.db().resolve_project(&project_id).unwrap();
    let folder_id = store
        .execute(Command::CreateFolder {
            name: "Work".into(),
            parent: None,
            position: ContainerPosition::End,
            fullscreen_reminder: false,
        })
        .unwrap()
        .created[0]
        .clone();
    let folder_id = store.db().resolve_folder(&folder_id).unwrap();
    assert!(store.db().projects[&project_id].folder.is_none());

    store
        .execute(Command::MoveProject {
            id: project_id.clone(),
            placement: ContainerPlacement {
                parent: Some(folder_id.clone()),
                position: ContainerPosition::End,
            },
        })
        .unwrap();
    assert_eq!(
        store.db().projects[&project_id].folder.as_ref(),
        Some(&folder_id)
    );
    assert!(store.db().folders[&folder_id].child_order.contains(
        &flowlist_core::ids::ContainerId::Project(project_id.clone())
    ));
    assert!(
        !store
            .db()
            .root
            .contains(&flowlist_core::ids::ContainerId::Project(
                project_id.clone()
            ))
    );

    // Undo puts the project back at the Library root.
    store.undo().unwrap();
    assert!(store.db().projects[&project_id].folder.is_none());
    assert!(
        store
            .db()
            .root
            .contains(&flowlist_core::ids::ContainerId::Project(
                project_id.clone()
            ))
    );

    // Redo files it again, so dropping on the LIBRARY heading has something to
    // move out.
    store.redo().unwrap();
    assert_eq!(
        store.db().projects[&project_id].folder.as_ref(),
        Some(&folder_id)
    );

    store
        .execute(Command::MoveProject {
            id: project_id.clone(),
            placement: ContainerPlacement {
                parent: None,
                position: ContainerPosition::End,
            },
        })
        .unwrap();
    assert!(store.db().projects[&project_id].folder.is_none());
    assert!(
        store
            .db()
            .root
            .contains(&flowlist_core::ids::ContainerId::Project(
                project_id.clone()
            ))
    );

    store.undo().unwrap();
    assert_eq!(
        store.db().projects[&project_id].folder.as_ref(),
        Some(&folder_id)
    );
}

#[test]
fn changed_perspective_hides_completed_tasks() {
    use flowlist_core::model::BuiltinPerspective;
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let open = add(&mut store, "Still open");
    let done = add(&mut store, "Already done");
    let open_id = store.db().resolve_task(&open).unwrap();
    let done_id = store.db().resolve_task(&done).unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![done_id.clone()],
            completed: true,
        })
        .unwrap();

    let groups = query::view(store.db(), BuiltinPerspective::Changed, Utc::now());
    let ids: Vec<String> = groups
        .iter()
        .flat_map(|group| group.rows.iter().map(|row| row.id.to_string()))
        .collect();
    assert_eq!(ids, vec![open_id.to_string()]);

    // Undoing completion brings it back into Changed.
    store.undo().unwrap();
    let groups = query::view(store.db(), BuiltinPerspective::Changed, Utc::now());
    let ids: Vec<String> = groups
        .iter()
        .flat_map(|group| group.rows.iter().map(|row| row.id.to_string()))
        .collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&done_id.to_string()));
}

#[test]
fn today_gathers_overdue_and_the_current_day() {
    use chrono::Duration;
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let day = |offset: i64| Stamp::date_only(today + Duration::days(offset));

    let mut overdue = NewTask::new("Overdue report");
    overdue.due = Some(day(-2));
    let overdue_id = store.execute(Command::CreateTask(overdue)).unwrap().created[0].clone();
    let overdue_id = store.db().resolve_task(&overdue_id).unwrap();

    let mut due_today = NewTask::new("Due today");
    due_today.due = Some(day(0));
    let due_id = store
        .execute(Command::CreateTask(due_today))
        .unwrap()
        .created[0]
        .clone();
    let due_id = store.db().resolve_task(&due_id).unwrap();

    let mut tomorrow = NewTask::new("Tomorrow");
    tomorrow.due = Some(day(1));
    let tomorrow_id = store
        .execute(Command::CreateTask(tomorrow))
        .unwrap()
        .created[0]
        .clone();
    let tomorrow_id = store.db().resolve_task(&tomorrow_id).unwrap();

    let mut deferred = NewTask::new("Deferred until today");
    deferred.defer = Some(day(0));
    let deferred_id = store
        .execute(Command::CreateTask(deferred))
        .unwrap()
        .created[0]
        .clone();
    let deferred_id = store.db().resolve_task(&deferred_id).unwrap();

    let mut later = NewTask::new("Deferred until later");
    later.defer = Some(day(3));
    let later_id = store.execute(Command::CreateTask(later)).unwrap().created[0].clone();
    let later_id = store.db().resolve_task(&later_id).unwrap();

    let mut done = NewTask::new("Finished today");
    done.due = Some(day(0));
    let done_id = store.execute(Command::CreateTask(done)).unwrap().created[0].clone();
    let done_id = store.db().resolve_task(&done_id).unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![done_id.clone()],
            completed: true,
        })
        .unwrap();

    let at = Utc::now();
    let groups = query::today(store.db(), true, at);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].title, "Overdue");
    assert_eq!(groups[0].rows[0].id, overdue_id);
    assert_eq!(groups[1].title, "Today");
    let today_ids: Vec<flowlist_core::ids::TaskId> =
        groups[1].rows.iter().map(|row| row.id.clone()).collect();
    assert!(today_ids.contains(&due_id));
    assert!(today_ids.contains(&deferred_id));
    assert!(!today_ids.contains(&tomorrow_id));
    assert!(!today_ids.contains(&later_id));
    assert!(!today_ids.contains(&done_id));

    // The header toggle drops the overdue group but keeps the day.
    let hidden = query::today(store.db(), false, at);
    assert_eq!(hidden.len(), 1);
    assert_eq!(hidden[0].title, "Today");

    // The shared built-in view includes overdue by default.
    let builtin = query::view(
        store.db(),
        flowlist_core::model::BuiltinPerspective::Today,
        at,
    );
    assert_eq!(builtin.len(), 2);
}

#[test]
fn today_keeps_slipped_plans_separate_from_planned_today() {
    use chrono::Duration;
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let day = |offset: i64| Stamp::date_only(today + Duration::days(offset));
    let make = |store: &mut Store, title: &str, planned: Option<Stamp>, due: Option<Stamp>| {
        let mut task = NewTask::new(title);
        task.planned = planned;
        task.due = due;
        let id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
        store.db().resolve_task(&id).unwrap()
    };

    let slipped = make(&mut store, "Slipped plan", Some(day(-2)), None);
    let planned_today = make(&mut store, "Plan today", Some(day(0)), Some(day(5)));
    let overdue = make(
        &mut store,
        "Overdue and planned",
        Some(day(-1)),
        Some(day(-1)),
    );

    let groups = query::today(store.db(), true, Utc::now());
    let titles: Vec<&str> = groups.iter().map(|group| group.title.as_str()).collect();
    assert_eq!(titles, ["Past plans", "Overdue", "Today"]);
    let past: Vec<TaskId> = groups[0].rows.iter().map(|row| row.id.clone()).collect();
    assert_eq!(past, [slipped]);
    let today_ids: Vec<TaskId> = groups[2].rows.iter().map(|row| row.id.clone()).collect();
    assert!(today_ids.contains(&planned_today));
    assert!(!today_ids.contains(&overdue));

    // One chip hides both carried-over groups.
    let hidden = query::today(store.db(), false, Utc::now());
    assert_eq!(hidden.len(), 1);
    assert_eq!(hidden[0].title, "Today");
}

#[test]
fn forecast_keeps_each_date_type_independent() {
    use chrono::Duration;
    use flowlist_core::query;
    use flowlist_core::query::forecast;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let day = |offset: i64| Stamp::date_only(today + Duration::days(offset));
    let make = |store: &mut Store, title: &str, planned: Option<Stamp>, due: Option<Stamp>| {
        let mut task = NewTask::new(title);
        task.planned = planned;
        task.due = due;
        let id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
        store.db().resolve_task(&id).unwrap()
    };

    let both = make(
        &mut store,
        "Planned today, due later",
        Some(day(0)),
        Some(day(5)),
    );
    let slipped = make(&mut store, "Slipped plan", Some(day(-1)), None);
    let future = make(&mut store, "Far plan", Some(day(9)), None);
    let near_future = make(&mut store, "Later this month", None, Some(day(20)));
    let far_future = make(&mut store, "Next month", None, Some(day(45)));

    let data = forecast::forecast(store.db(), Utc::now(), false, false);
    assert!(data.planned_today.contains(&both));
    assert!(
        data.days
            .get(&(today + Duration::days(5)))
            .is_some_and(|day| day.due.contains(&both))
    );
    assert!(data.past_planned.contains(&slipped));
    assert!(data.later.contains(&future));
    assert!(data.later.contains(&near_future));
    assert!(!data.later.contains(&far_future));
    assert!(data.next_month.contains(&far_future));

    let on_planned = query::tasks_on_date(store.db(), today, Utc::now(), true, false, false);
    assert!(on_planned.contains(&both));
    let on_due = query::tasks_on_date(
        store.db(),
        today + Duration::days(5),
        Utc::now(),
        true,
        false,
        false,
    );
    assert!(on_due.contains(&both));
}

#[test]
fn planned_dates_inherit_from_project_and_parent_with_overrides() {
    use chrono::Duration;
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let day = |offset: i64| Stamp::date_only(today + Duration::days(offset));

    let mut project = NewProject::new("Inherited plan");
    project.planned = Some(day(0));
    let project_id = store
        .execute(Command::CreateProject(project))
        .unwrap()
        .created[0]
        .clone();
    let project_id = store.db().resolve_project(&project_id).unwrap();

    let mut from_project = NewTask::new("From project");
    from_project.project = Some(project_id.clone());
    let from_project_id = store
        .execute(Command::CreateTask(from_project))
        .unwrap()
        .created[0]
        .clone();
    let from_project_id = store.db().resolve_task(&from_project_id).unwrap();
    assert_eq!(store.db().effective_planned(&from_project_id), Some(day(0)));

    let mut own = NewTask::new("Own plan wins");
    own.project = Some(project_id.clone());
    own.planned = Some(day(2));
    let own_id = store.execute(Command::CreateTask(own)).unwrap().created[0].clone();
    let own_id = store.db().resolve_task(&own_id).unwrap();
    assert_eq!(store.db().effective_planned(&own_id), Some(day(2)));

    let mut parent = NewTask::new("Parent plan");
    parent.project = Some(project_id.clone());
    parent.planned = Some(day(1));
    let parent_id = store.execute(Command::CreateTask(parent)).unwrap().created[0].clone();
    let parent_id = store.db().resolve_task(&parent_id).unwrap();

    let mut child = NewTask::new("Child inherits parent");
    child.parent = Some(parent_id.clone());
    let child_id = store.execute(Command::CreateTask(child)).unwrap().created[0].clone();
    let child_id = store.db().resolve_task(&child_id).unwrap();
    assert_eq!(store.db().effective_planned(&child_id), Some(day(1)));

    let mut child_override = NewTask::new("Child overrides");
    child_override.parent = Some(parent_id.clone());
    child_override.planned = Some(day(3));
    let child_override_id = store
        .execute(Command::CreateTask(child_override))
        .unwrap()
        .created[0]
        .clone();
    let child_override_id = store.db().resolve_task(&child_override_id).unwrap();
    assert_eq!(
        store.db().effective_planned(&child_override_id),
        Some(day(3))
    );

    // Inbox stays unscheduled-only: a planned date never files a task away.
    let mut inbox_task = NewTask::new("Planned inbox task");
    inbox_task.planned = Some(day(0));
    let inbox_id = store
        .execute(Command::CreateTask(inbox_task))
        .unwrap()
        .created[0]
        .clone();
    let inbox_id = store.db().resolve_task(&inbox_id).unwrap();
    assert!(
        store
            .db()
            .inbox_unscheduled_outline(false)
            .iter()
            .any(|row| row.task == inbox_id)
    );

    // Today sees the inherited plan.
    let groups = query::today(store.db(), true, Utc::now());
    let today_ids: Vec<TaskId> = groups
        .iter()
        .flat_map(|group| group.rows.iter().map(|row| row.id.clone()))
        .collect();
    assert!(today_ids.contains(&from_project_id));

    let forecast = flowlist_core::query::forecast::forecast(store.db(), Utc::now(), false, false);
    assert!(forecast.planned_today.contains(&from_project_id));

    // Clearing the project plan removes the inherited date.
    store
        .execute(Command::UpdateProject {
            id: project_id.clone(),
            patch: ProjectPatch {
                planned: Some(None),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(store.db().effective_planned(&from_project_id), None);
    assert_eq!(store.db().effective_planned(&own_id), Some(day(2)));
}

#[test]
fn project_due_and_defer_constrain_tasks() {
    use chrono::Duration;
    use flowlist_core::query;
    use flowlist_core::query::availability;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let day = |offset: i64| Stamp::date_only(today + Duration::days(offset));

    let mut project = NewProject::new("Project deadline");
    project.defer = Some(day(0));
    project.due = Some(day(4));
    let project_id = store
        .execute(Command::CreateProject(project))
        .unwrap()
        .created[0]
        .clone();
    let project_id = store.db().resolve_project(&project_id).unwrap();

    let mut plain = NewTask::new("Follows project");
    plain.project = Some(project_id.clone());
    let plain_id = store.execute(Command::CreateTask(plain)).unwrap().created[0].clone();
    let plain_id = store.db().resolve_task(&plain_id).unwrap();
    assert_eq!(store.db().effective_defer(&plain_id), Some(day(0)));
    assert_eq!(store.db().effective_due(&plain_id), Some(day(4)));

    // Earlier task dates win; later ones are clamped by the container.
    let mut early = NewTask::new("Earlier due");
    early.project = Some(project_id.clone());
    early.due = Some(day(2));
    let early_id = store.execute(Command::CreateTask(early)).unwrap().created[0].clone();
    let early_id = store.db().resolve_task(&early_id).unwrap();
    assert_eq!(store.db().effective_due(&early_id), Some(day(2)));

    // A task due later on the same day is not after its project's day.
    let mut same_day = NewTask::new("Same day, later time");
    same_day.project = Some(project_id.clone());
    same_day.due = Some(Stamp::on(
        (today + Duration::days(4)),
        chrono::NaiveTime::from_hms_opt(17, 0, 0).unwrap(),
    ));
    let same_day_id = store
        .execute(Command::CreateTask(same_day))
        .unwrap()
        .created[0]
        .clone();
    let same_day_id = store.db().resolve_task(&same_day_id).unwrap();
    assert_eq!(
        store.db().tasks[&same_day_id]
            .due
            .map(|stamp| stamp.local_date()),
        Some(today + Duration::days(4))
    );

    // A task with a later due cannot be moved in silently.
    let mut late = NewTask::new("Later due");
    late.due = Some(day(6));
    let late_id = store.execute(Command::CreateTask(late)).unwrap().created[0].clone();
    let late_id = store.db().resolve_task(&late_id).unwrap();
    let placement = flowlist_core::command::TaskPlacement::Project {
        project: project_id.clone(),
        position: flowlist_core::db::Position::End,
    };
    let conflicts =
        flowlist_core::command::date_conflicts_for_move(store.db(), &[late_id.clone()], &placement);
    assert_eq!(conflicts.len(), 1);
    assert!(conflicts[0].due.is_some());
    assert!(
        conflicts[0]
            .container
            .as_ref()
            .is_some_and(|(name, parent)| name.contains("Project deadline") && !parent)
    );
    assert!(
        store
            .execute(Command::MoveTasks {
                ids: vec![late_id.clone()],
                placement: placement.clone(),
            })
            .is_err()
    );
    store
        .execute(Command::MoveTasksAdjusted {
            ids: vec![late_id.clone()],
            placement,
        })
        .unwrap();
    assert_eq!(store.db().tasks[&late_id].due, Some(day(4)));

    let mut later_defer = NewTask::new("Later defer");
    later_defer.project = Some(project_id.clone());
    later_defer.defer = Some(day(2));
    let later_defer_id = store
        .execute(Command::CreateTask(later_defer))
        .unwrap()
        .created[0]
        .clone();
    let later_defer_id = store.db().resolve_task(&later_defer_id).unwrap();
    assert_eq!(store.db().effective_defer(&later_defer_id), Some(day(2)));

    // Parent action groups constrain children too.
    let mut parent = NewTask::new("Parent due");
    parent.project = Some(project_id.clone());
    parent.due = Some(day(1));
    let parent_id = store.execute(Command::CreateTask(parent)).unwrap().created[0].clone();
    let parent_id = store.db().resolve_task(&parent_id).unwrap();
    let mut child = NewTask::new("Child follows parent");
    child.parent = Some(parent_id.clone());
    let child_id = store.execute(Command::CreateTask(child)).unwrap().created[0].clone();
    let child_id = store.db().resolve_task(&child_id).unwrap();
    assert_eq!(store.db().effective_due(&child_id), Some(day(1)));

    // The same preflight works for an inspector project assignment.
    let mut patch_late = NewTask::new("Patch late");
    patch_late.due = Some(day(6));
    let patch_late_id = store
        .execute(Command::CreateTask(patch_late))
        .unwrap()
        .created[0]
        .clone();
    let patch_late_id = store.db().resolve_task(&patch_late_id).unwrap();
    let patch = flowlist_core::command::TaskPatch {
        project: Some(Some(project_id.clone())),
        ..Default::default()
    };
    assert_eq!(
        flowlist_core::command::date_conflicts_for_task_patch(store.db(), &patch_late_id, &patch)
            .len(),
        1
    );
    store
        .execute(Command::UpdateTaskAdjusted {
            id: patch_late_id.clone(),
            patch,
        })
        .unwrap();
    assert_eq!(store.db().tasks[&patch_late_id].due, Some(day(4)));

    // Moving a project deadline earlier asks to clamp its tasks.
    let project_patch = flowlist_core::command::ProjectPatch {
        due: Some(Some(day(2))),
        ..Default::default()
    };
    let project_conflicts = flowlist_core::command::date_conflicts_for_project_patch(
        store.db(),
        &project_id,
        &project_patch,
    );
    assert!(!project_conflicts.is_empty());
    assert!(
        project_conflicts[0]
            .container
            .as_ref()
            .is_some_and(|(name, parent)| name.contains("Project deadline") && !parent)
    );
    store
        .execute(Command::UpdateProjectAdjusted {
            id: project_id.clone(),
            patch: project_patch,
        })
        .unwrap();
    assert_eq!(store.db().tasks[&patch_late_id].due, Some(day(2)));
    // Put the deadline back for the remaining assertions.
    store
        .execute(Command::UpdateProject {
            id: project_id.clone(),
            patch: flowlist_core::command::ProjectPatch {
                due: Some(Some(day(4))),
                ..Default::default()
            },
        })
        .unwrap();

    // A project due today pulls its undated action into Today.
    let mut due_today_project = NewProject::new("Due today project");
    due_today_project.due = Some(day(0));
    let due_today_project_id = store
        .execute(Command::CreateProject(due_today_project))
        .unwrap()
        .created[0]
        .clone();
    let due_today_project_id = store.db().resolve_project(&due_today_project_id).unwrap();
    let mut due_today_task = NewTask::new("Due by project today");
    due_today_task.project = Some(due_today_project_id);
    let due_today_task_id = store
        .execute(Command::CreateTask(due_today_task))
        .unwrap()
        .created[0]
        .clone();
    let due_today_task_id = store.db().resolve_task(&due_today_task_id).unwrap();
    let groups = query::today(store.db(), true, Utc::now());
    assert!(
        groups
            .iter()
            .flat_map(|group| group.rows.iter())
            .any(|row| row.id == due_today_task_id)
    );

    // Forecast uses the effective due date.
    let forecast = query::forecast::forecast(store.db(), Utc::now(), false, false);
    assert!(
        forecast
            .days
            .get(&(today + Duration::days(4)))
            .is_some_and(|day| day.due.contains(&plain_id))
    );

    // A project defer date blocks availability, matching the project gate.
    let mut deferred_project = NewProject::new("Deferred project");
    deferred_project.defer = Some(day(1));
    let deferred_project_id = store
        .execute(Command::CreateProject(deferred_project))
        .unwrap()
        .created[0]
        .clone();
    let deferred_project_id = store.db().resolve_project(&deferred_project_id).unwrap();
    let mut blocked = NewTask::new("Blocked by project");
    blocked.project = Some(deferred_project_id);
    let blocked_id = store.execute(Command::CreateTask(blocked)).unwrap().created[0].clone();
    let blocked_id = store.db().resolve_task(&blocked_id).unwrap();
    assert!(!availability::availability(store.db(), &blocked_id, Utc::now()).is_available());
}

#[test]
fn attachment_links_sit_alongside_file_paths() {
    use flowlist_core::model::BuiltinPerspective;
    use flowlist_core::model::attachment;
    use flowlist_core::query;

    assert!(attachment::is_web_link("https://example.com/brief"));
    assert!(attachment::is_web_link("HTTP://example.com"));
    assert!(!attachment::is_web_link("/tmp/brief.pdf"));
    assert!(!attachment::is_web_link("https://"));
    assert_eq!(
        attachment::attachment_name("https://www.example.com/brief/"),
        "example.com/brief"
    );
    assert_eq!(attachment::attachment_name("/tmp/brief.pdf"), "brief.pdf");
    assert_eq!(
        attachment::normalize_web_link("example.com/brief"),
        Some("https://example.com/brief".to_string())
    );
    assert_eq!(
        attachment::normalize_web_link("https://example.com"),
        Some("https://example.com".to_string())
    );
    assert_eq!(attachment::normalize_web_link("two words"), None);
    assert_eq!(attachment::normalize_web_link("https://"), None);

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let id = add(&mut store, "Read the brief");
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::UpdateTask {
            id: task_id.clone(),
            patch: TaskPatch {
                attachments: Some(vec![
                    "/tmp/brief.pdf".into(),
                    "https://example.com/brief".into(),
                ]),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(
        store.db().tasks[&task_id].attachments,
        vec!["/tmp/brief.pdf", "https://example.com/brief"]
    );

    // The Attachments perspective counts links the same as files.
    let groups = query::view(store.db(), BuiltinPerspective::Attachments, Utc::now());
    let ids: Vec<_> = groups
        .iter()
        .flat_map(|group| group.rows.iter().map(|row| row.id.clone()))
        .collect();
    assert_eq!(ids, vec![task_id]);
}

#[test]
fn deleting_a_folder_takes_its_projects_and_tasks() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let work = add_folder_in(&mut store, "Work", None);
    let client = add_folder_in(&mut store, "Client", Some(&work));
    let bigco = add_folder_in(&mut store, "BigCo", Some(&client));
    let top = add_project_in(&mut store, "Top", Some(&work));
    let nested = add_project_in(&mut store, "Nested", Some(&bigco));
    let outside = add_project_in(&mut store, "Outside", None);
    assert_eq!(store.db().project_count(&work), 2);

    let mut nested_task = NewTask::new("Nested task");
    nested_task.project = Some(nested.clone());
    let nested_task = store
        .execute(Command::CreateTask(nested_task))
        .unwrap()
        .created[0]
        .clone();
    let nested_task = store.db().resolve_task(&nested_task).unwrap();
    let outside_task = add_task(&mut store, "Outside task");

    store
        .execute(Command::DeleteFolder { id: work.clone() })
        .unwrap();

    assert!(!store.db().folders.contains_key(&work));
    assert!(!store.db().folders.contains_key(&client));
    assert!(!store.db().folders.contains_key(&bigco));
    assert!(!store.db().projects.contains_key(&top));
    assert!(!store.db().projects.contains_key(&nested));
    assert!(store.db().projects.contains_key(&outside));
    assert!(store.db().tasks[&nested_task].is_trashed());
    assert!(!store.db().tasks[&outside_task].is_trashed());

    // One Undo brings back every folder, project and task together.
    store.undo().unwrap();
    assert!(store.db().folders.contains_key(&work));
    assert!(store.db().folders.contains_key(&client));
    assert!(store.db().folders.contains_key(&bigco));
    assert_eq!(store.db().project_count(&work), 2);
    assert!(!store.db().tasks[&nested_task].is_trashed());
    assert_eq!(store.db().projects[&nested].folder, Some(bigco));
}

#[test]
fn deleting_a_folder_without_projects_still_removes_its_tree() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let work = add_folder_in(&mut store, "Work", None);
    let client = add_folder_in(&mut store, "Client", Some(&work));
    store
        .execute(Command::DeleteFolder { id: work.clone() })
        .unwrap();
    assert!(store.db().folders.is_empty());
    assert!(store.db().root.is_empty());

    store.undo().unwrap();
    assert!(store.db().folders.contains_key(&work));
    assert!(store.db().folders.contains_key(&client));
    assert_eq!(store.db().folders[&client].parent, Some(work));
}

#[test]
fn json_null_in_a_patch_clears_the_field() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut task = NewTask::new("Clear the priority");
    task.priority = Some(Priority::High);
    let id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
    let task_id = store.db().resolve_task(&id).unwrap();

    // A phone sends the patch over JSON, so an explicit null has to mean
    // "clear this field" rather than "leave it alone".
    let command: Command = serde_json::from_str(&format!(
        r#"{{"update_task":{{"id":"{id}","patch":{{"priority":null,"due":null}}}}}}"#
    ))
    .unwrap();
    store.execute(command).unwrap();

    assert_eq!(store.db().tasks[&task_id].priority, None);
    assert!(store.db().tasks[&task_id].due.is_none());
}

#[test]
fn series_priority_reaches_every_occurrence_and_future_spawns() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut new_task = NewTask::new("Water plants");
    new_task.due = Some(Stamp::date_only(local_date(Utc::now())));
    new_task.repeat = Some(RepeatRule::new(
        RepeatMode::DueAgain,
        1,
        IntervalUnit::Weeks,
    ));
    let root = store
        .execute(Command::CreateTask(new_task))
        .unwrap()
        .created[0]
        .clone();
    let root = store.db().resolve_task(&root).unwrap();

    store
        .execute(Command::SetTaskPriority {
            ids: vec![root.clone()],
            priority: Some(Priority::Low),
            series: true,
        })
        .unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![root.clone()],
            completed: true,
        })
        .unwrap();

    let first = store
        .db()
        .tasks
        .values()
        .find(|task| !task.completed)
        .expect("next occurrence");
    assert_eq!(first.priority, Some(Priority::Low));
    let first_id = first.id.clone();

    // Changing one occurrence alone must not rewrite the series default.
    store
        .execute(Command::SetTaskPriority {
            ids: vec![first_id.clone()],
            priority: Some(Priority::High),
            series: false,
        })
        .unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![first_id],
            completed: true,
        })
        .unwrap();

    let second = store
        .db()
        .tasks
        .values()
        .find(|task| !task.completed)
        .expect("second next occurrence");
    assert_eq!(second.priority, Some(Priority::Low));
    let second_id = second.id.clone();

    store
        .execute(Command::SetTaskPriority {
            ids: vec![second_id],
            priority: Some(Priority::Medium),
            series: true,
        })
        .unwrap();

    let series = store.db().series_task_ids(&root);
    assert_eq!(series.len(), 3);
    for id in series {
        assert_eq!(store.db().tasks[&id].priority, Some(Priority::Medium));
    }
}

#[test]
fn defer_after_due_is_rejected_on_create_and_update() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let today = local_date(Utc::now());
    let due = Stamp::date_only(today);
    let late_defer = Stamp::date_only(today + chrono::Duration::days(1));

    let mut impossible = NewTask::new("Impossible dates");
    impossible.due = Some(due);
    impossible.defer = Some(late_defer);
    assert!(store.execute(Command::CreateTask(impossible)).is_err());

    let mut valid = NewTask::new("Valid dates");
    valid.due = Some(due);
    valid.defer = Some(Stamp::date_only(today - chrono::Duration::days(1)));
    let id = store.execute(Command::CreateTask(valid)).unwrap().created[0].clone();
    let task_id = store.db().resolve_task(&id).unwrap();

    assert!(
        store
            .execute(Command::UpdateTask {
                id: task_id.clone(),
                patch: TaskPatch {
                    defer: Some(Some(late_defer)),
                    ..TaskPatch::default()
                },
            })
            .is_err()
    );
    // The rejected edit left the original defer date in place.
    assert_eq!(
        store.db().tasks[&task_id].defer,
        Some(Stamp::date_only(today - chrono::Duration::days(1)))
    );
}

#[test]
fn converting_subtasks_flattens_them_into_one_off_steps() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let parent = add_task(&mut store, "Parent");
    let mut first = NewTask::new("First child");
    first.parent = Some(parent.clone());
    let first = store.execute(Command::CreateTask(first)).unwrap().created[0].clone();
    let first = store.db().resolve_task(&first).unwrap();
    let mut second = NewTask::new("Second child");
    second.parent = Some(parent.clone());
    let second = store.execute(Command::CreateTask(second)).unwrap().created[0].clone();
    let second = store.db().resolve_task(&second).unwrap();
    let mut nested = NewTask::new("Nested child");
    nested.parent = Some(second.clone());
    let nested = store.execute(Command::CreateTask(nested)).unwrap().created[0].clone();
    let nested = store.db().resolve_task(&nested).unwrap();

    store
        .execute(Command::CompleteTasks {
            ids: vec![first.clone()],
            completed: true,
        })
        .unwrap();

    store
        .execute(Command::ConvertSubtasksToOneOff { id: parent.clone() })
        .unwrap();

    let task = &store.db().tasks[&parent];
    assert!(task.steps_one_off);
    assert!(!task.sequential);
    assert!(task.child_order.is_empty());
    assert_eq!(
        task.checklist
            .iter()
            .map(|item| (item.title.as_str(), item.completed))
            .collect::<Vec<_>>(),
        vec![
            ("First child", true),
            ("Second child", false),
            ("Nested child", false)
        ]
    );
    assert!(!store.db().tasks.contains_key(&first));
    assert!(!store.db().tasks.contains_key(&second));
    assert!(!store.db().tasks.contains_key(&nested));
}

#[test]
fn sequential_children_must_be_completed_in_order() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut parent = NewTask::new("Sequential parent");
    parent.sequential = true;
    let parent = store.execute(Command::CreateTask(parent)).unwrap().created[0].clone();
    let parent = store.db().resolve_task(&parent).unwrap();

    let mut first = NewTask::new("First");
    first.parent = Some(parent.clone());
    let first = store.execute(Command::CreateTask(first)).unwrap().created[0].clone();
    let first = store.db().resolve_task(&first).unwrap();
    let mut second = NewTask::new("Second");
    second.parent = Some(parent.clone());
    let second = store.execute(Command::CreateTask(second)).unwrap().created[0].clone();
    let second = store.db().resolve_task(&second).unwrap();

    let error = store
        .execute(Command::CompleteTasks {
            ids: vec![second.clone()],
            completed: true,
        })
        .unwrap_err();
    assert!(error.to_string().contains("Finish “First” first"));

    store
        .execute(Command::CompleteTasks {
            ids: vec![first.clone()],
            completed: true,
        })
        .unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![second.clone()],
            completed: true,
        })
        .unwrap();
    assert!(store.db().tasks[&second].completed);
}

#[test]
fn setting_step_mode_converts_in_one_command() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let parent = add_task(&mut store, "Parent");
    for title in ["First", "Second", "Third"] {
        let mut child = NewTask::new(title);
        child.parent = Some(parent.clone());
        store.execute(Command::CreateTask(child)).unwrap();
    }

    store
        .execute(Command::SetTaskStepMode {
            id: parent.clone(),
            sequential: false,
            steps_one_off: true,
        })
        .unwrap();
    let task = &store.db().tasks[&parent];
    assert!(task.steps_one_off);
    assert!(!task.sequential);
    assert!(task.child_order.is_empty());
    assert_eq!(
        task.checklist
            .iter()
            .map(|item| item.title.as_str())
            .collect::<Vec<_>>(),
        vec!["First", "Second", "Third"]
    );

    store
        .execute(Command::SetTaskStepMode {
            id: parent.clone(),
            sequential: true,
            steps_one_off: false,
        })
        .unwrap();
    let task = &store.db().tasks[&parent];
    assert!(!task.steps_one_off);
    assert!(task.sequential);
    assert!(task.checklist.is_empty());
    assert_eq!(
        task.child_order
            .iter()
            .map(|id| store.db().tasks[id].title.as_str())
            .collect::<Vec<_>>(),
        vec!["First", "Second", "Third"]
    );
}

#[test]
fn converting_one_off_steps_back_to_subtasks() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let parent = add_task(&mut store, "Parent");
    store
        .execute(Command::AddChecklistItem {
            task: parent.clone(),
            title: "First".into(),
            position: None,
        })
        .unwrap();
    store
        .execute(Command::AddChecklistItem {
            task: parent.clone(),
            title: "Second".into(),
            position: None,
        })
        .unwrap();
    store
        .execute(Command::UpdateTask {
            id: parent.clone(),
            patch: TaskPatch {
                steps_one_off: Some(true),
                ..TaskPatch::default()
            },
        })
        .unwrap();

    store
        .execute(Command::ConvertOneOffToSubtasks { id: parent.clone() })
        .unwrap();

    let task = &store.db().tasks[&parent];
    assert!(!task.steps_one_off);
    assert!(task.checklist.is_empty());
    assert_eq!(
        task.child_order
            .iter()
            .map(|id| store.db().tasks[id].title.as_str())
            .collect::<Vec<_>>(),
        vec!["First", "Second"]
    );
}

#[test]
fn projectless_tasks_group_under_no_project() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    add_task(&mut store, "Loose task");

    let groups = flowlist_core::query::run(
        store.db(),
        &FilterNode::All(Vec::new()),
        SortBy::Manual,
        GroupBy::Project,
        false,
        Utc::now(),
    );
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].key, "inbox");
    assert_eq!(groups[0].title, "No project");
}

#[test]
fn every_project_icon_round_trips_by_slug() {
    use flowlist_core::model::ProjectIcon;
    let mut slugs = std::collections::BTreeSet::new();
    for icon in ProjectIcon::ALL {
        assert_eq!(ProjectIcon::from_slug(icon.slug()), Some(icon));
        assert!(slugs.insert(icon.slug()), "duplicate icon slug");
    }
    assert_eq!(ProjectIcon::ALL.len(), 63);
    // The retired running figure still resolves so old libraries load.
    assert_eq!(
        ProjectIcon::from_slug("running"),
        Some(ProjectIcon::Running)
    );
}

#[test]
fn fullscreen_reminders_follow_task_project_and_folder_marks() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let folder = store
        .execute(Command::CreateFolder {
            name: "Focus".into(),
            parent: None,
            position: ContainerPosition::End,
            fullscreen_reminder: true,
        })
        .unwrap()
        .created
        .first()
        .cloned()
        .unwrap();
    let folder = store.db().resolve_folder(&folder).unwrap();
    let project = add_project_in(&mut store, "Launch", Some(&folder));

    let mut task = NewTask::new("Call Ana");
    task.project = Some(project.clone());
    let task = store
        .execute(Command::CreateTask(task))
        .unwrap()
        .created
        .first()
        .cloned()
        .unwrap();
    let task = store.db().resolve_task(&task).unwrap();

    assert!(store.db().wants_fullscreen_reminder(&task));

    store
        .execute(Command::UpdateTask {
            id: task.clone(),
            patch: TaskPatch {
                fullscreen_reminder: Some(true),
                ..Default::default()
            },
        })
        .unwrap();
    assert!(store.db().wants_fullscreen_reminder(&task));

    store
        .execute(Command::UpdateProject {
            id: project,
            patch: ProjectPatch {
                fullscreen_reminder: Some(true),
                ..Default::default()
            },
        })
        .unwrap();
    assert!(store.db().wants_fullscreen_reminder(&task));
}

#[test]
fn a_view_can_filter_on_fullscreen_reminder_inheritance() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let folder = store
        .execute(Command::CreateFolder {
            name: "Alerts".into(),
            parent: None,
            position: ContainerPosition::End,
            fullscreen_reminder: true,
        })
        .unwrap()
        .created
        .first()
        .cloned()
        .unwrap();
    let folder = store.db().resolve_folder(&folder).unwrap();
    let project = add_project_in(&mut store, "Ops", Some(&folder));
    let mut marked = NewTask::new("Inherited alert");
    marked.project = Some(project.clone());
    marked.due = Some(Stamp::date_only(
        local_date(Utc::now()) + chrono::Duration::days(1),
    ));
    let marked = store
        .execute(Command::CreateTask(marked))
        .unwrap()
        .created
        .first()
        .cloned()
        .unwrap();
    let marked = store.db().resolve_task(&marked).unwrap();
    let mut undated = NewTask::new("Undated alert");
    undated.project = Some(project);
    let undated = store
        .execute(Command::CreateTask(undated))
        .unwrap()
        .created
        .first()
        .cloned()
        .unwrap();
    let undated = store.db().resolve_task(&undated).unwrap();
    let plain = add_task(&mut store, "Quiet task");
    let at = Utc::now();

    let ids_for = |value: bool| {
        let filter = FilterNode::condition(Condition::FullscreenReminder { value });
        flowlist_core::query::run(
            store.db(),
            &filter,
            SortBy::Manual,
            GroupBy::None,
            false,
            at,
        )
        .into_iter()
        .flat_map(|group| group.rows)
        .map(|row| row.id)
        .collect::<Vec<_>>()
    };

    assert_eq!(ids_for(true), vec![marked.clone()]);
    let without = ids_for(false);
    assert!(without.contains(&plain));
    assert!(without.contains(&undated));
    assert!(!without.contains(&marked));
}

#[test]
fn fullscreen_reminder_can_follow_due_or_use_its_own_time() {
    use chrono::{NaiveDate, NaiveTime};

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let due_day = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let reminder_day = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
    let task = add_task(&mut store, "Morning reminder");
    store
        .execute(Command::UpdateTask {
            id: task.clone(),
            patch: TaskPatch {
                due: Some(Some(Stamp::on(
                    due_day,
                    NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                ))),
                fullscreen_reminder: Some(true),
                ..Default::default()
            },
        })
        .unwrap();
    let due = store.db().reminder_stamp(&task).unwrap();
    assert_eq!(due.local_date(), due_day);

    store
        .execute(Command::UpdateTask {
            id: task.clone(),
            patch: TaskPatch {
                reminder_match_due: Some(false),
                reminder_at: Some(Some(Stamp::on(
                    reminder_day,
                    NaiveTime::from_hms_opt(7, 30, 0).unwrap(),
                ))),
                ..Default::default()
            },
        })
        .unwrap();
    let own = store.db().reminder_stamp(&task).unwrap();
    assert_eq!(own.local_date(), reminder_day);
    assert_eq!(own.local_time(), NaiveTime::from_hms_opt(7, 30, 0).unwrap());
}

#[test]
fn fullscreen_notifications_can_hold_several_times() {
    use chrono::{NaiveDate, NaiveTime};

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let task = add_task(&mut store, "Two full-screen alerts");
    let day = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
    let first = Stamp::on(day, NaiveTime::from_hms_opt(9, 0, 0).unwrap());
    let second = Stamp::on(day, NaiveTime::from_hms_opt(18, 0, 0).unwrap());
    store
        .execute(Command::UpdateTask {
            id: task.clone(),
            patch: TaskPatch {
                fullscreen_reminder: Some(true),
                fullscreen_notifications: Some(std::collections::BTreeSet::from([
                    first.at.timestamp(),
                    second.at.timestamp(),
                ])),
                ..Default::default()
            },
        })
        .unwrap();
    let stamps = store.db().fullscreen_reminder_stamps(&task);
    assert_eq!(stamps.len(), 2, "{stamps:?}");
    assert_eq!(stamps[0].at, first.at);
    assert_eq!(stamps[1].at, second.at);

    // A legacy single reminder still maps to one stamp until its task is
    // migrated, so old data keeps firing.
    let legacy = add_task(&mut store, "Legacy full-screen alert");
    store
        .execute(Command::UpdateTask {
            id: legacy.clone(),
            patch: TaskPatch {
                due: Some(Some(first)),
                fullscreen_reminder: Some(true),
                ..Default::default()
            },
        })
        .unwrap();
    let stamps = store.db().fullscreen_reminder_stamps(&legacy);
    assert_eq!(stamps.len(), 1, "{stamps:?}");
    assert_eq!(stamps[0].at, first.at);
}

#[test]
fn planned_dates_are_independent_of_availability() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let id = add_task(&mut store, "Plan the launch");
    let today = local_date(Utc::now());
    let stamp = Stamp::date_only(today);

    store
        .execute(Command::UpdateTask {
            id: id.clone(),
            patch: TaskPatch {
                planned: Some(Some(stamp)),
                ..TaskPatch::default()
            },
        })
        .unwrap();

    let db = store.db();
    assert_eq!(db.tasks[&id].planned, Some(stamp));
    // A planned date is informational: the task is still available.
    assert!(flowlist_core::query::availability::availability(db, &id, Utc::now()).is_available());
    let forecast = flowlist_core::query::forecast::forecast(db, Utc::now(), false, false);
    assert!(forecast.planned_today.contains(&id));

    // Sorts and groups can read it.
    let row = flowlist_core::query::row_for(db, &id, Utc::now());
    let mut rows = vec![row];
    flowlist_core::query::sort::sort_rows(db, &mut rows, SortBy::Planned);
    let groups = flowlist_core::query::regroup(db, rows, GroupBy::PlannedDate, Utc::now());
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].rows.len(), 1);

    // Clearing it removes the forecast entry.
    store
        .execute(Command::UpdateTask {
            id: id.clone(),
            patch: TaskPatch {
                planned: Some(None),
                ..TaskPatch::default()
            },
        })
        .unwrap();
    let forecast = flowlist_core::query::forecast::forecast(store.db(), Utc::now(), false, false);
    assert!(!forecast.planned_today.contains(&id));
}

#[test]
fn forecast_puts_project_dates_above_the_tasks() {
    use chrono::Duration;
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let day = |offset: i64| Stamp::date_only(today + Duration::days(offset));

    let mut due = NewProject::new("Due today");
    due.due = Some(day(0));
    due.planned = Some(day(0));
    let due_id = store.execute(Command::CreateProject(due)).unwrap().created[0].clone();
    let due_id = store.db().resolve_project(&due_id).unwrap();

    let mut deferred = NewProject::new("Deferred tomorrow");
    deferred.defer = Some(day(1));
    let deferred_id = store
        .execute(Command::CreateProject(deferred))
        .unwrap()
        .created[0]
        .clone();
    let deferred_id = store.db().resolve_project(&deferred_id).unwrap();

    let mut held = NewProject::new("On hold tomorrow");
    held.due = Some(day(1));
    let held_id = store.execute(Command::CreateProject(held)).unwrap().created[0].clone();
    let held_id = store.db().resolve_project(&held_id).unwrap();
    store
        .execute(Command::SetProjectStatus {
            id: held_id.clone(),
            status: ProjectStatus::OnHold,
        })
        .unwrap();

    let mut done = NewProject::new("Done today");
    done.due = Some(day(0));
    let done_id = store.execute(Command::CreateProject(done)).unwrap().created[0].clone();
    let done_id = store.db().resolve_project(&done_id).unwrap();
    store
        .execute(Command::SetProjectStatus {
            id: done_id.clone(),
            status: ProjectStatus::Done,
        })
        .unwrap();

    let mut later = NewProject::new("Later");
    later.due = Some(day(20));
    let later_id = store
        .execute(Command::CreateProject(later))
        .unwrap()
        .created[0]
        .clone();
    let later_id = store.db().resolve_project(&later_id).unwrap();

    let mut next = NewProject::new("Next month");
    next.due = Some(day(40));
    let next_id = store.execute(Command::CreateProject(next)).unwrap().created[0].clone();
    let next_id = store.db().resolve_project(&next_id).unwrap();

    let mut past = NewProject::new("Past due");
    past.due = Some(day(-2));
    let past_id = store.execute(Command::CreateProject(past)).unwrap().created[0].clone();
    let past_id = store.db().resolve_project(&past_id).unwrap();

    let mut alpha_task = NewTask::new("Alpha task");
    alpha_task.project = Some(due_id.clone());
    alpha_task.due = Some(day(0));
    let alpha_task_id = store
        .execute(Command::CreateTask(alpha_task))
        .unwrap()
        .created[0]
        .clone();
    let alpha_task_id = store.db().resolve_task(&alpha_task_id).unwrap();
    let mut other_task = NewTask::new("Other task");
    other_task.due = Some(day(0));
    let other_task_id = store
        .execute(Command::CreateTask(other_task))
        .unwrap()
        .created[0]
        .clone();
    let other_task_id = store.db().resolve_task(&other_task_id).unwrap();

    let groups = query::forecast_view(store.db(), Utc::now(), true, false, false);
    let group = |key: &str| groups.iter().find(|group| group.key == key).unwrap();
    // Due and planned on the same day still make one project row.
    assert_eq!(
        group("forecast:today")
            .projects
            .iter()
            .filter(|id| **id == due_id)
            .count(),
        1
    );
    assert!(group("forecast:past").projects.contains(&past_id));
    assert!(group("forecast:tomorrow").projects.contains(&deferred_id));
    assert!(group("forecast:tomorrow").projects.contains(&held_id));
    assert!(!groups.iter().any(|group| group.projects.contains(&done_id)));
    assert!(group("forecast:later").projects.contains(&later_id));
    assert!(group("forecast:next-month").projects.contains(&next_id));
    assert!(query::projects_on_date(store.db(), today, true, false).contains(&due_id));
    // The task from the project above the section comes before an unrelated one.
    let today_rows = &group("forecast:today").rows;
    assert_eq!(today_rows[0].id, alpha_task_id);
    assert!(today_rows.iter().any(|row| row.id == other_task_id));
    assert!(
        query::projects_on_date(store.db(), today + Duration::days(1), true, false)
            .contains(&deferred_id)
    );
    assert!(query::forecast_past_projects(store.db(), Utc::now(), true, false).contains(&past_id));
    assert!(
        query::forecast_future_projects(store.db(), today + Duration::days(7), true, false)
            .contains(&later_id)
    );

    // The Planned toggle hides a planned-only project without hiding its due
    // siblings.
    let mut planned_only = NewProject::new("Planned only");
    planned_only.planned = Some(day(0));
    let planned_id = store
        .execute(Command::CreateProject(planned_only))
        .unwrap()
        .created[0]
        .clone();
    let planned_id = store.db().resolve_project(&planned_id).unwrap();
    let groups = query::forecast_view(store.db(), Utc::now(), true, false, false);
    assert!(
        groups
            .iter()
            .find(|group| group.key == "forecast:planned-today")
            .is_some_and(|group| group.projects.contains(&planned_id))
    );
    let groups = query::forecast_view(store.db(), Utc::now(), false, false, false);
    assert!(
        !groups
            .iter()
            .any(|group| group.projects.contains(&planned_id))
    );
}

#[test]
fn batch_project_status_and_deletion_are_single_steps() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut alpha = NewProject::new("Alpha");
    alpha.position = ContainerPosition::End;
    let alpha_id = store
        .execute(Command::CreateProject(alpha))
        .unwrap()
        .created[0]
        .clone();
    let alpha_id = store.db().resolve_project(&alpha_id).unwrap();
    let mut beta = NewProject::new("Beta");
    beta.position = ContainerPosition::End;
    let beta_id = store.execute(Command::CreateProject(beta)).unwrap().created[0].clone();
    let beta_id = store.db().resolve_project(&beta_id).unwrap();

    store
        .execute(Command::SetProjectStatuses {
            ids: vec![alpha_id.clone(), beta_id.clone()],
            status: ProjectStatus::OnHold,
        })
        .unwrap();
    assert_eq!(store.db().projects[&alpha_id].status, ProjectStatus::OnHold);
    assert_eq!(store.db().projects[&beta_id].status, ProjectStatus::OnHold);
    store.undo().unwrap();
    assert_eq!(store.db().projects[&alpha_id].status, ProjectStatus::Active);
    assert_eq!(store.db().projects[&beta_id].status, ProjectStatus::Active);

    let folder_id = store
        .execute(Command::CreateFolder {
            name: "Work".to_string(),
            parent: None,
            position: ContainerPosition::End,
            fullscreen_reminder: false,
        })
        .unwrap()
        .created[0]
        .clone();
    let folder_id = store.db().resolve_folder(&folder_id).unwrap();
    let mut gamma = NewProject::new("Gamma");
    gamma.folder = Some(folder_id.clone());
    gamma.position = ContainerPosition::End;
    let gamma_id = store
        .execute(Command::CreateProject(gamma))
        .unwrap()
        .created[0]
        .clone();
    let gamma_id = store.db().resolve_project(&gamma_id).unwrap();

    store
        .execute(Command::DeleteContainers {
            projects: vec![alpha_id.clone()],
            folders: vec![folder_id.clone()],
        })
        .unwrap();
    assert!(!store.db().projects.contains_key(&alpha_id));
    assert!(!store.db().projects.contains_key(&gamma_id));
    assert!(store.db().projects.contains_key(&beta_id));
    assert!(!store.db().folders.contains_key(&folder_id));

    store.undo().unwrap();
    assert!(store.db().projects.contains_key(&alpha_id));
    assert!(store.db().projects.contains_key(&gamma_id));
    assert!(store.db().folders.contains_key(&folder_id));
}

#[test]
fn batch_task_updates_commit_once_and_roll_back_on_conflict() {
    use chrono::Duration;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let day = |offset: i64| Stamp::date_only(today + Duration::days(offset));

    let mut one = NewTask::new("One");
    let one_id = store.execute(Command::CreateTask(one)).unwrap().created[0].clone();
    let one_id = store.db().resolve_task(&one_id).unwrap();
    let mut two = NewTask::new("Two");
    two.due = Some(day(6));
    let two_id = store.execute(Command::CreateTask(two)).unwrap().created[0].clone();
    let two_id = store.db().resolve_task(&two_id).unwrap();

    store
        .execute(Command::BatchUpdateTasks {
            ids: vec![one_id.clone(), two_id.clone()],
            patch: TaskPatch {
                priority: Some(Some(Priority::High)),
                flagged: Some(true),
                estimate_min: Some(Some(45)),
                ..Default::default()
            },
            add_tags: vec!["Batch/Phone".to_string()],
            remove_tags: Vec::new(),
        })
        .unwrap();
    for id in [&one_id, &two_id] {
        let task = &store.db().tasks[id];
        assert_eq!(task.priority, Some(Priority::High));
        assert!(task.flagged);
        assert_eq!(task.estimate_min, Some(45));
        assert_eq!(task.tags.len(), 1);
    }
    store.undo().unwrap();
    assert_eq!(store.db().tasks[&one_id].priority, None);
    assert!(!store.db().tasks[&one_id].flagged);
    assert!(store.db().tasks[&one_id].tags.is_empty());

    let mut project = NewProject::new("Batch project");
    project.due = Some(day(2));
    let project_id = store
        .execute(Command::CreateProject(project))
        .unwrap()
        .created[0]
        .clone();
    let project_id = store.db().resolve_project(&project_id).unwrap();
    assert!(
        store
            .execute(Command::BatchUpdateTasks {
                ids: vec![one_id.clone(), two_id.clone()],
                patch: TaskPatch {
                    project: Some(Some(project_id.clone())),
                    ..Default::default()
                },
                add_tags: Vec::new(),
                remove_tags: Vec::new(),
            })
            .is_err()
    );
    assert_eq!(store.db().tasks[&one_id].project, None);
    assert_eq!(store.db().tasks[&two_id].project, None);
}

#[test]
fn forecast_tag_and_flagged_undated_tasks_join_forecast() {
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let tag_id = store
        .execute(Command::CreateTag {
            name: "Forecast".to_string(),
            parent: None,
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let tag_id = store.db().resolve_tag(&tag_id).unwrap();

    let mut tagged = NewTask::new("Tagged undated");
    let tagged_id = store.execute(Command::CreateTask(tagged)).unwrap().created[0].clone();
    let tagged_id = store.db().resolve_task(&tagged_id).unwrap();
    let mut flagged = NewTask::new("Flagged undated");
    flagged.flagged = true;
    let flagged_id = store.execute(Command::CreateTask(flagged)).unwrap().created[0].clone();
    let flagged_id = store.db().resolve_task(&flagged_id).unwrap();
    store
        .execute(Command::SetTaskTags {
            ids: vec![tagged_id.clone()],
            add: vec![tag_id.clone()],
            remove: Vec::new(),
        })
        .unwrap();
    store
        .execute(Command::UpdateSettings(
            flowlist_core::command::SettingsPatch {
                forecast_tag: Some(Some(tag_id)),
                forecast_flagged: Some(true),
                ..Default::default()
            },
        ))
        .unwrap();

    let groups = query::forecast_view(store.db(), Utc::now(), true, false, false);
    let group = |key: &str| groups.iter().find(|group| group.key == key).unwrap();
    assert!(
        group("forecast:tag")
            .rows
            .iter()
            .any(|row| row.id == tagged_id)
    );
    assert!(
        group("forecast:flagged")
            .rows
            .iter()
            .any(|row| row.id == flagged_id)
    );
}

#[test]
fn repeating_tasks_keep_removed_defaults_but_drop_absolute_notifications() {
    use std::collections::BTreeSet;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();

    let mut new_task = NewTask::new("Recurring reminder");
    new_task.due = Some(Stamp::date_only(local_date(Utc::now())));
    new_task.repeat = Some(RepeatRule::new(RepeatMode::DueAgain, 1, IntervalUnit::Days));
    new_task.alerts = vec![flowlist_core::model::TaskAlert::new(
        flowlist_core::model::AlertEvent::Due,
        -30,
    )];
    let id = store
        .execute(Command::CreateTask(new_task))
        .unwrap()
        .created[0]
        .clone();
    let task_id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::UpdateTask {
            id: task_id.clone(),
            patch: flowlist_core::command::TaskPatch {
                removed_notifications: Some(BTreeSet::from([
                    flowlist_core::model::DefaultNotification::Planned,
                ])),
                custom_notifications: Some(vec![Stamp::date_only(
                    local_date(Utc::now()) + chrono::Duration::days(2),
                )]),
                ..Default::default()
            },
        })
        .unwrap();

    store
        .execute(Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        })
        .unwrap();

    let next = store
        .db()
        .tasks
        .values()
        .find(|task| task.id != task_id)
        .expect("next occurrence exists");
    assert_eq!(next.alerts.len(), 1);
    assert!(
        next.removed_notifications
            .contains(&flowlist_core::model::DefaultNotification::Planned)
    );
    assert!(next.custom_notifications.is_empty());
}

#[test]
fn settings_patch_controls_default_notifications() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();

    assert!(store.db().settings.default_due_notification);
    assert!(!store.db().settings.default_defer_notification);
    assert!(!store.db().settings.default_planned_notification);
    assert!(!store.db().settings.default_latest_start_notification);

    store
        .execute(Command::UpdateSettings(
            flowlist_core::command::SettingsPatch {
                default_defer_notification: Some(true),
                default_planned_notification: Some(true),
                default_latest_start_notification: Some(true),
                default_due_notification: Some(false),
                default_custom_notification_time: Some(Some(
                    chrono::NaiveTime::from_hms_opt(8, 15, 0).unwrap(),
                )),
                ..Default::default()
            },
        ))
        .unwrap();
    let settings = &store.db().settings;
    assert!(settings.default_defer_notification);
    assert!(settings.default_planned_notification);
    assert!(settings.default_latest_start_notification);
    assert!(!settings.default_due_notification);
    assert_eq!(
        settings.default_custom_notification_time,
        chrono::NaiveTime::from_hms_opt(8, 15, 0)
    );

    let reopened = Store::open(paths).unwrap();
    assert!(!reopened.db().settings.default_due_notification);
}

#[test]
fn completing_a_review_records_the_last_reviewed_date() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let project = NewProject::new("Review cadence");
    let id = store
        .execute(Command::CreateProject(project))
        .unwrap()
        .created[0]
        .clone();
    let project_id = store.db().resolve_project(&id).unwrap();
    let reviewed_on = flowlist_core::time::local_date(Utc::now());
    store
        .execute(Command::CompleteReview {
            id: project_id.clone(),
            reviewed_on,
        })
        .unwrap();
    let project = store.db().projects.get(&project_id).unwrap();
    assert_eq!(project.last_reviewed, Some(reviewed_on));
    assert_eq!(
        project.next_review,
        reviewed_on + chrono::Duration::days(project.review_interval_days as i64)
    );
}

#[test]
fn due_only_forecast_skips_defer_and_planned_dates() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let tomorrow = today + chrono::Duration::days(1);

    let mut task = NewTask::new("Due only");
    task.defer = Some(Stamp::date_only(today));
    task.due = Some(Stamp::date_only(tomorrow));
    let id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
    let task_id = store.db().resolve_task(&id).unwrap();

    let normal = flowlist_core::query::forecast_view(store.db(), Utc::now(), true, false, false);
    let today_group = normal
        .iter()
        .find(|group| group.key == "forecast:deferred")
        .expect("deferred group");
    assert!(today_group.rows.iter().any(|row| row.id == task_id));

    let due_only = flowlist_core::query::forecast_view(store.db(), Utc::now(), true, true, false);
    assert!(
        !due_only
            .iter()
            .find(|group| group.key == "forecast:deferred")
            .is_some_and(|group| group.rows.iter().any(|row| row.id == task_id))
    );
    assert!(
        due_only
            .iter()
            .find(|group| group.key == "forecast:tomorrow")
            .is_some_and(|group| group.rows.iter().any(|row| row.id == task_id))
    );
    assert!(
        !flowlist_core::query::tasks_on_date(store.db(), today, Utc::now(), true, true, false)
            .contains(&task_id)
    );
    assert!(
        flowlist_core::query::tasks_on_date(store.db(), tomorrow, Utc::now(), true, true, false)
            .contains(&task_id)
    );
}

#[test]
fn the_shipped_running_view_is_renamed_without_touching_a_custom_one() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let mut shipped = store
        .db()
        .perspectives
        .values()
        .find(|perspective| perspective.name == "Running tasks")
        .cloned()
        .expect("fresh library seeds Running tasks");
    shipped.name = "Running".to_string();
    store
        .execute(Command::SavePerspective {
            perspective: shipped,
        })
        .unwrap();
    store
        .execute(Command::SavePerspective {
            perspective: Perspective::new("Running"),
        })
        .unwrap();
    drop(store);

    let store = Store::open(paths).unwrap();
    let names: Vec<&str> = store
        .db()
        .perspectives
        .values()
        .map(|perspective| perspective.name.as_str())
        .collect();
    assert_eq!(
        names
            .iter()
            .filter(|name| **name == "Running tasks")
            .count(),
        1
    );
    assert_eq!(
        names.iter().filter(|name| **name == "Running").count(),
        1,
        "a custom Running view keeps its name: {names:?}"
    );
}

#[test]
fn headings_reorder_and_file_tasks_in_one_step() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let project = add_project_in(&mut store, "Work", None);
    let task = add_task(&mut store, "Task");
    store
        .execute(Command::MoveTasks {
            ids: vec![task.clone()],
            placement: TaskPlacement::Project {
                project: project.clone(),
                position: Position::End,
            },
        })
        .unwrap();
    for title in ["Now", "Later", "Top"] {
        store
            .execute(Command::CreateHeading {
                project: project.clone(),
                title: title.into(),
            })
            .unwrap();
    }
    let ids: Vec<HeadingId> = store
        .db()
        .project(&project)
        .unwrap()
        .headings
        .iter()
        .map(|heading| heading.id.clone())
        .collect();
    assert_eq!(ids.len(), 3);

    store
        .execute(Command::MoveHeading {
            project: project.clone(),
            heading: ids[2].clone(),
            before: Some(ids[0].clone()),
        })
        .unwrap();
    let order: Vec<&str> = store
        .db()
        .project(&project)
        .unwrap()
        .headings
        .iter()
        .map(|heading| heading.title.as_str())
        .collect();
    assert_eq!(order, ["Top", "Now", "Later"]);

    store
        .execute(Command::MoveTasksToHeading {
            ids: vec![task.clone()],
            placement: TaskPlacement::Project {
                project: project.clone(),
                position: Position::End,
            },
            heading: Some(ids[1].clone()),
        })
        .unwrap();
    assert_eq!(
        store.db().tasks.get(&task).unwrap().heading,
        Some(ids[1].clone())
    );
    store.undo().unwrap();
    assert_eq!(store.db().tasks.get(&task).unwrap().heading, None);
}

#[test]
fn compact_archive_moves_restores_deletes_and_undoes() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let folder = add_folder_in(&mut store, "Work", None);
    let project = add_project_in(&mut store, "Old Project", Some(&folder));
    let tag = add_tag_in(&mut store, "Errands", None);
    let mut project_task = NewTask::new("Project task");
    project_task.project = Some(project.clone());
    project_task.tag_paths = vec!["Errands".to_string()];
    let project_task_id = store
        .execute(Command::CreateTask(project_task))
        .unwrap()
        .created
        .first()
        .cloned()
        .unwrap();
    let child_id = TaskId::new();
    let mut child = NewTask::new("Project child");
    child.id = Some(child_id.clone());
    child.parent = Some(store.db().resolve_task(&project_task_id).unwrap());
    store.execute(Command::CreateTask(child)).unwrap();
    store
        .execute(Command::SetProjectStatus {
            id: project.clone(),
            status: ProjectStatus::Done,
        })
        .unwrap();

    let inbox_task = add_task(&mut store, "Finished report");
    store
        .execute(Command::SetTaskTags {
            ids: vec![inbox_task.clone()],
            add: vec![tag.clone()],
            remove: Vec::new(),
        })
        .unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![inbox_task.clone()],
            completed: true,
        })
        .unwrap();

    let outcome = store
        .execute(Command::CompactArchive {
            projects: vec![project.clone()],
            tasks: vec![inbox_task.clone()],
        })
        .unwrap();
    assert!(
        outcome
            .message
            .as_deref()
            .unwrap_or_default()
            .contains("compacted archive"),
        "unexpected outcome: {outcome:?}"
    );
    assert!(!store.db().projects.contains_key(&project));
    assert!(!store.db().tasks.contains_key(&inbox_task));
    assert_eq!(store.archive().db.projects.len(), 1);
    assert_eq!(store.archive().db.tasks.len(), 1);
    let archived_project = &store.archive().db.projects[0];
    assert_eq!(archived_project.folder_path, "Work");
    assert!(archived_project.tasks.len() >= 2);
    let (projects, tasks) = store.archive().db.search("report");
    assert!(projects.is_empty());
    assert_eq!(tasks.len(), 1);
    let (projects, tasks) = store.archive().db.search("old project");
    assert_eq!(projects.len(), 1);
    assert!(tasks.is_empty());
    assert!(paths.archive().exists());

    // Undo brings both entries back and clears the archive file contents.
    store.undo().unwrap();
    assert!(store.db().projects.contains_key(&project));
    assert!(store.db().tasks.contains_key(&inbox_task));
    assert!(store.archive().is_empty());
    store.redo().unwrap();
    assert!(store.archive().db.projects.len() == 1);
    assert!(store.archive().db.tasks.len() == 1);

    // A fresh process sees the same compacted archive.
    drop(store);
    let mut store = Store::open(paths.clone()).unwrap();
    assert_eq!(store.archive().db.projects.len(), 1);
    assert_eq!(store.archive().db.tasks.len(), 1);

    // Restore both back into the active library.
    let restored = store
        .execute(Command::RestoreArchive {
            projects: vec![project.clone()],
            tasks: vec![inbox_task.clone()],
        })
        .unwrap();
    assert!(restored.message.unwrap_or_default().contains("Restored"));
    assert!(store.archive().is_empty());
    assert!(store.db().projects.contains_key(&project));
    let restored_project = store.db().projects.get(&project).unwrap();
    assert_eq!(restored_project.folder, Some(folder.clone()));
    assert!(!restored_project.task_order.is_empty());
    let restored_task = store.db().tasks.get(&inbox_task).unwrap();
    assert!(restored_task.completed);
    assert!(restored_task.completed_at.is_some());
    store.db().validate().unwrap();

    // Re-compact and delete permanently; undo restores the archive.
    store
        .execute(Command::CompactArchive {
            projects: vec![project.clone()],
            tasks: vec![inbox_task.clone()],
        })
        .unwrap();
    store
        .execute(Command::DeleteArchive {
            projects: vec![project.clone()],
            tasks: vec![inbox_task.clone()],
        })
        .unwrap();
    assert!(store.archive().is_empty());
    assert!(!store.db().projects.contains_key(&project));
    store.undo().unwrap();
    assert_eq!(store.archive().db.projects.len(), 1);
    assert_eq!(store.archive().db.tasks.len(), 1);
}

#[test]
fn exported_library_bundles_the_compacted_archive() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let task = add_task(&mut store, "Done long ago");
    store
        .execute(Command::CompleteTasks {
            ids: vec![task.clone()],
            completed: true,
        })
        .unwrap();
    store
        .execute(Command::CompactArchive {
            projects: Vec::new(),
            tasks: vec![task.clone()],
        })
        .unwrap();
    assert!(store.archive().is_empty() == false);
    let json = store.export_json().unwrap();
    let file = flowlist_core::export::from_json_file(&json).unwrap();
    assert!(
        file.archive
            .as_ref()
            .is_some_and(|archive| archive.db.tasks.len() == 1)
    );

    let (_other_dir, other_paths) = setup();
    let mut other = Store::open(other_paths.clone()).unwrap();
    other.import_data_file(file).unwrap();
    assert_eq!(other.archive().db.tasks.len(), 1);
    assert_eq!(other.archive().db.search("Done long ago").1.len(), 1);
    assert!(other.db().tasks.is_empty());
    let reloaded = Store::open(other_paths).unwrap();
    assert_eq!(reloaded.archive().db.tasks.len(), 1);
}

#[test]
fn active_projects_and_non_completed_tasks_are_not_compacted() {
    let (_dir, _paths) = setup();
    let mut store = Store::open(_paths).unwrap();
    let project = add_project_in(&mut store, "Active project", None);
    let task = add_task(&mut store, "Open task");
    assert!(
        store
            .execute(Command::CompactArchive {
                projects: vec![project],
                tasks: Vec::new(),
            })
            .is_err()
    );
    assert!(
        store
            .execute(Command::CompactArchive {
                projects: Vec::new(),
                tasks: vec![task],
            })
            .is_err()
    );
}

#[test]
fn cleanup_plan_respects_age_and_rule_switches() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let project = add_project_in(&mut store, "Work", None);
    let task = add_task(&mut store, "Done task");
    store
        .execute(Command::SetProjectStatus {
            id: project.clone(),
            status: ProjectStatus::Done,
        })
        .unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![task.clone()],
            completed: true,
        })
        .unwrap();
    let now = Utc::now();
    assert!(flowlist_core::archive_rules::plan(store.db(), now, Some(30), Some(30)).is_empty());
    let later = now + Duration::days(40);
    let both = flowlist_core::archive_rules::plan(store.db(), later, Some(30), Some(30));
    assert!(
        both.projects.contains(&project),
        "done project should be due"
    );
    assert!(both.tasks.contains(&task), "completed task should be due");
    let projects_only = flowlist_core::archive_rules::plan(store.db(), later, Some(30), None);
    assert!(!projects_only.projects.is_empty());
    assert!(projects_only.tasks.is_empty());
    let tasks_only = flowlist_core::archive_rules::plan(store.db(), later, None, Some(30));
    assert!(tasks_only.projects.is_empty());
    assert!(!tasks_only.tasks.is_empty());
    // The plan only reports what would move; nothing is trashed by planning.
    assert!(store.db().tasks.get(&task).is_some());
}

#[test]
fn keeping_session_after_lock_keeps_vault_open_and_encrypts_all_items() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    store.prepare_vault("correct horse battery").unwrap();
    store.commit_prepared_vault().unwrap();
    let first = add_project_in(&mut store, "First Secret", None);
    let second = add_project_in(&mut store, "Second Secret", None);

    store
        .lock_item_with_names_keeping_session(
            flowlist_core::ids::ContainerId::Project(first.clone()),
            None,
            false,
        )
        .unwrap();
    assert!(store.is_unlocked());
    let disk = std::fs::read_to_string(paths.data()).unwrap();
    assert!(!disk.contains("First Secret"));
    assert!(disk.contains("Second Secret"));

    // Ordinary saves while the session stays open must keep both items encrypted.
    add_project_in(&mut store, "Visible Project", None);
    let disk = std::fs::read_to_string(paths.data()).unwrap();
    assert!(!disk.contains("First Secret"));
    assert!(disk.contains("Visible Project"));

    store
        .lock_item_with_names_keeping_session(
            flowlist_core::ids::ContainerId::Project(second.clone()),
            None,
            false,
        )
        .unwrap();
    assert!(store.is_unlocked());
    assert!(
        !std::fs::read_to_string(paths.data())
            .unwrap()
            .contains("Second Secret")
    );

    // Backgrounding the app locks the session and hides both projects.
    store.lock_now().unwrap();
    assert!(!store.is_unlocked());
    assert!(!store.db().projects.contains_key(&first));
    assert!(!store.db().projects.contains_key(&second));
    store.unlock("correct horse battery").unwrap();
    assert!(store.db().projects.contains_key(&first));
    assert!(store.db().projects.contains_key(&second));
}

#[test]
fn vault_setup_from_settings_starts_unlocked_and_locks_immediately() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let before = std::fs::read_to_string(paths.data()).unwrap();

    let prepared = store.prepare_vault("correct horse battery").unwrap();
    assert!(!prepared.recovery_key.is_empty());
    assert!(!store.has_vault());
    assert_eq!(std::fs::read_to_string(paths.data()).unwrap(), before);
    store.cancel_prepared_vault();
    assert!(store.commit_prepared_vault().is_err());
    assert_eq!(std::fs::read_to_string(paths.data()).unwrap(), before);

    let prepared = store.prepare_vault("correct horse battery").unwrap();
    store.commit_prepared_vault().unwrap();
    assert!(store.has_vault());
    assert!(store.is_unlocked());
    assert!(store.db().locked.is_empty());
    assert!(
        !std::fs::read_to_string(paths.data())
            .unwrap()
            .contains("correct horse")
    );

    let project = add_project_in(&mut store, "Secret Project", None);
    store
        .lock_item(
            flowlist_core::ids::ContainerId::Project(project.clone()),
            None,
        )
        .unwrap();
    assert!(!store.is_unlocked());
    assert!(!store.db().projects.contains_key(&project));
    assert!(
        !std::fs::read_to_string(paths.data())
            .unwrap()
            .contains("Secret Project")
    );

    store.unlock_recovery(&prepared.recovery_key).unwrap();
    assert!(store.db().projects.contains_key(&project));
}

#[test]
fn replace_synced_keeps_an_empty_vault_and_refuses_locked_items() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    store.prepare_vault("correct horse battery").unwrap();
    store.commit_prepared_vault().unwrap();
    assert!(store.has_vault());
    assert!(store.is_unlocked());

    let (_remote_dir, remote_paths) = setup();
    let mut remote = Store::open(remote_paths).unwrap();
    add(&mut remote, "From the Mac");
    let remote_db = remote.db().clone();
    store.replace_synced(remote_db).unwrap();
    assert!(store.has_vault());
    assert!(store.is_unlocked());
    assert!(
        store
            .db()
            .tasks
            .values()
            .any(|task| task.title == "From the Mac")
    );
    assert!(
        std::fs::read_to_string(paths.data())
            .unwrap()
            .contains("\"vault\"")
    );

    // Locking an item pauses Mac sync instead of exposing the locked records.
    let project = add_project_in(&mut store, "Locked Project", None);
    store
        .lock_item(
            flowlist_core::ids::ContainerId::Project(project.clone()),
            None,
        )
        .unwrap();
    assert!(!store.is_unlocked());
    assert!(!store.db().projects.contains_key(&project));
    assert!(!store.db().locked.is_empty());
    let result = store.replace_synced(flowlist_core::db::Db::default());
    assert!(result.is_err(), "locked items must block a Mac replace");
    assert!(store.has_vault());
    assert!(!store.db().locked.is_empty());
}

#[test]
fn replace_synced_works_without_a_vault_or_with_a_locked_one() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let (_remote_dir, remote_paths) = setup();
    let mut remote = Store::open(remote_paths).unwrap();
    add(&mut remote, "Straight from the Mac");
    store.replace_synced(remote.db().clone()).unwrap();
    assert!(!store.has_vault());
    assert!(
        store
            .db()
            .tasks
            .values()
            .any(|task| task.title == "Straight from the Mac")
    );
}

#[test]
fn locking_a_folder_encrypts_content_and_survives_unlock_edit_and_undo() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let folder = add_folder_in(&mut store, "Private Folder", None);
    let project = add_project_in(&mut store, "Secret Project", Some(&folder));
    let task = add_task(&mut store, "Hidden task about gifts");
    store
        .execute(Command::MoveTasks {
            ids: vec![task.clone()],
            placement: TaskPlacement::Project {
                project: project.clone(),
                position: Position::End,
            },
        })
        .unwrap();
    let shared = add_tag_in(&mut store, "Shared", None);
    let private_parent = add_tag_in(&mut store, "Health", None);
    let private_child = add_tag_in(&mut store, "Meds", Some(&private_parent));
    let public_task = add_task(&mut store, "Public task");
    store
        .execute(Command::SetTaskTags {
            ids: vec![public_task.clone()],
            add: vec![shared.clone()],
            remove: vec![],
        })
        .unwrap();
    store
        .execute(Command::SetTaskTags {
            ids: vec![task.clone()],
            add: vec![shared.clone(), private_child.clone()],
            remove: vec![],
        })
        .unwrap();

    let outcome = store
        .lock_item(
            flowlist_core::ids::ContainerId::Folder(folder.clone()),
            Some("correct horse battery"),
        )
        .unwrap();
    assert!(outcome.recovery_key.is_some());
    assert!(outcome.tasks >= 1);

    let data_text = std::fs::read_to_string(paths.data()).unwrap();
    for secret in [
        "Private Folder",
        "Secret Project",
        "Hidden task about gifts",
        "Health",
        "Meds",
    ] {
        assert!(!data_text.contains(secret), "clear data leaked {secret}");
    }
    assert!(data_text.contains("locked"));
    let history_text = std::fs::read_to_string(paths.history()).unwrap();
    assert!(!history_text.contains("Hidden task about gifts"));
    for entry in std::fs::read_dir(paths.history_dir()).unwrap().flatten() {
        let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
        assert!(
            !text.contains("Hidden task about gifts"),
            "history snapshot {} leaked plaintext",
            entry.path().display()
        );
    }
    let journal = paths.journal();
    assert!(
        !journal.exists()
            || !std::fs::read_to_string(&journal)
                .unwrap()
                .contains("Hidden")
    );
    let backups = paths.backups_dir();
    if backups.exists() {
        for entry in std::fs::read_dir(&backups).unwrap().flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            assert!(
                !text.contains("Hidden task about gifts"),
                "backup {} leaked plaintext",
                entry.path().display()
            );
        }
    }

    let clear = store.db();
    assert!(clear.projects.get(&project).is_none());
    assert!(!clear.tasks.contains_key(&task));
    assert!(clear.tags.contains_key(&shared), "shared tag stays clear");
    assert!(!clear.tags.contains_key(&private_parent));
    assert!(!clear.tags.contains_key(&private_child));
    assert!(flowlist_core::query::view(clear, BuiltinPerspective::Projects, Utc::now()).is_empty());
    assert!(flowlist_core::search::search(clear, "Hidden", 10).is_empty());
    assert!(
        !flowlist_core::query::view(clear, BuiltinPerspective::Today, Utc::now())
            .iter()
            .any(|group| group.rows.iter().any(|row| row.id == task))
    );

    // Wrong passphrase leaves the store locked.
    assert!(store.unlock("wrong passphrase").is_err());
    assert!(!store.is_unlocked());

    let unlocked = store.unlock("correct horse battery").unwrap();
    assert!(unlocked.tasks >= 1);
    assert!(store.db().projects.contains_key(&project));
    assert_eq!(store.db().tasks[&task].title, "Hidden task about gifts");
    assert!(store.db().tags.contains_key(&private_parent));
    assert!(store.db().tags.contains_key(&private_child));
    assert!(
        store.db().tags[&private_parent]
            .child_order
            .contains(&private_child)
    );

    // Edit while unlocked, lock again, then undo while locked.
    store
        .execute(Command::UpdateTask {
            id: task.clone(),
            patch: TaskPatch {
                title: Some("Changed secret title".to_string()),
                ..Default::default()
            },
        })
        .unwrap();
    let sealed_text = std::fs::read_to_string(paths.data()).unwrap();
    assert!(!sealed_text.contains("Changed secret title"));
    let history_text = std::fs::read_to_string(paths.history()).unwrap();
    assert!(
        !history_text.contains("Changed secret title")
            && !history_text.contains("Hidden task about gifts"),
        "history labels and snapshots never store locked titles"
    );
    for entry in std::fs::read_dir(paths.history_dir()).unwrap().flatten() {
        let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
        assert!(
            !text.contains("Changed secret title") && !text.contains("Hidden task about gifts"),
            "history snapshot {} leaked locked titles",
            entry.path().display()
        );
    }
    if paths.journal().exists() {
        let journal_text = std::fs::read_to_string(paths.journal()).unwrap();
        assert!(!journal_text.contains("Changed secret title"));
    }
    store.lock_now().unwrap();
    assert!(!store.is_unlocked());
    assert!(!store.db().tasks.contains_key(&task));
    store.undo().unwrap();
    // Still locked; undo restored the previous encrypted snapshot.
    assert!(!store.is_unlocked());
    assert!(
        !std::fs::read_to_string(paths.data())
            .unwrap()
            .contains("Hidden task about gifts")
    );
    store.unlock("correct horse battery").unwrap();
    assert_eq!(store.db().tasks[&task].title, "Hidden task about gifts");

    // Locking a second project reuses the vault and keeps the passphrase.
    let other = add_project_in(&mut store, "Second Secret", None);
    let second = store
        .lock_item(
            flowlist_core::ids::ContainerId::Project(other.clone()),
            None,
        )
        .unwrap();
    assert!(second.recovery_key.is_none());
    let text = std::fs::read_to_string(paths.data()).unwrap();
    assert!(!text.contains("Second Secret"));
    assert!(!text.contains("Hidden task about gifts"));
    store.lock_now().unwrap();

    // Recovery unlock and passphrase change.
    let recovery = outcome.recovery_key.unwrap();
    store.unlock_recovery(&recovery).unwrap();
    assert!(store.db().projects.contains_key(&project));
    store.change_passphrase("new passphrase!").unwrap();
    store.lock_now().unwrap();
    assert!(store.unlock("correct horse battery").is_err());
    store.unlock("new passphrase!").unwrap();

    // Removing the lock decrypts everything back and drops the vault.
    store.remove_lock().unwrap();
    let clear_text = std::fs::read_to_string(paths.data()).unwrap();
    assert!(clear_text.contains("Hidden task about gifts"));
    assert!(clear_text.contains("Second Secret"));
    assert!(!clear_text.contains("\"vault\""));
    assert!(store.db().locked.is_empty());
}

#[test]
fn cancelled_first_lock_leaves_the_library_untouched() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let folder = add_folder_in(&mut store, "Private Folder", None);
    let before = std::fs::read_to_string(paths.data()).unwrap();
    let container = flowlist_core::ids::ContainerId::Folder(folder.clone());

    let prepared = store
        .prepare_first_lock(container.clone(), "correct horse battery", true)
        .unwrap();
    assert!(!prepared.recovery_key.is_empty());
    assert_eq!(std::fs::read_to_string(paths.data()).unwrap(), before);
    assert!(!store.has_vault());
    assert!(store.db().folders.contains_key(&folder));

    // Cancelling leaves the library and disk exactly as they were.
    store.cancel_prepared_lock();
    assert!(store.commit_prepared_lock().is_err());
    assert_eq!(std::fs::read_to_string(paths.data()).unwrap(), before);
    assert!(!store.has_vault());
    assert!(store.db().folders.contains_key(&folder));

    // Preparing again and confirming performs the lock with that key.
    let prepared = store
        .prepare_first_lock(container, "correct horse battery", true)
        .unwrap();
    let outcome = store.commit_prepared_lock().unwrap();
    assert!(outcome.containers >= 1);
    assert!(store.has_vault());
    assert!(!store.is_unlocked());
    let data = std::fs::read_to_string(paths.data()).unwrap();
    assert!(data.contains("Private Folder"), "public names stay on");
    assert!(!store.db().folders.contains_key(&folder));
    store.unlock_recovery(&prepared.recovery_key).unwrap();
    assert!(store.db().folders.contains_key(&folder));
}

#[test]
fn recovery_regeneration_waits_for_confirmation() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let folder = add_folder_in(&mut store, "Private Folder", None);
    let outcome = store
        .lock_item(
            flowlist_core::ids::ContainerId::Folder(folder.clone()),
            Some("passphrase123"),
        )
        .unwrap();
    let old = outcome.recovery_key.unwrap();

    store.unlock("passphrase123").unwrap();
    let new_code = store.prepare_recovery_regeneration().unwrap();
    assert_ne!(new_code, old);
    store.cancel_prepared_recovery();
    store.lock_now().unwrap();
    assert!(store.unlock_recovery(&new_code).is_err());
    assert!(store.unlock_recovery(&old).is_ok());

    let new_code = store.prepare_recovery_regeneration().unwrap();
    store.commit_prepared_recovery().unwrap();
    store.lock_now().unwrap();
    assert!(store.unlock_recovery(&old).is_err());
    assert!(store.unlock_recovery(&new_code).is_ok());
    assert!(store.db().folders.contains_key(&folder));
}

#[test]
fn reset_lock_deletes_locked_items_without_passphrase() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let folder = add_folder_in(&mut store, "Private", None);
    let project = add_project_in(&mut store, "Secret", Some(&folder));
    let public = add_task(&mut store, "Public task");
    store
        .lock_item(
            flowlist_core::ids::ContainerId::Folder(folder.clone()),
            Some("passphrase123"),
        )
        .unwrap();
    store.lock_now().unwrap();
    let removed = store.reset_lock().unwrap();
    assert!(removed >= 1);
    assert!(store.db().folders.get(&folder).is_none());
    assert!(store.db().tasks.contains_key(&public));
    assert!(
        !store
            .db()
            .locked
            .contains(&flowlist_core::ids::ContainerId::Project(project))
    );
    assert!(store.db().validate().is_ok());
    let text = std::fs::read_to_string(paths.data()).unwrap();
    assert!(!text.contains("Secret"));
    assert!(!text.contains("\"vault\""));
}

#[test]
fn locked_items_stay_hidden_from_every_view_and_public_names_are_optional() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let outer = add_folder_in(&mut store, "Outer", None);
    let secret = add_folder_in(&mut store, "Secret Folder", Some(&outer));
    let project = add_project_in(&mut store, "Very Private Project", Some(&secret));
    let hidden = add_task(&mut store, "Private action");
    store
        .execute(Command::MoveTasks {
            ids: vec![hidden.clone()],
            placement: TaskPlacement::Project {
                project: project.clone(),
                position: Position::End,
            },
        })
        .unwrap();
    let public = add_task(&mut store, "Visible action");
    let stats_before = flowlist_core::stats::compute(store.db(), Utc::now());
    assert_eq!(stats_before.total_tasks, 2);

    // Lock the inner folder, then turn public names on while unlocked.
    let outcome = store
        .lock_item_with_names(
            flowlist_core::ids::ContainerId::Folder(secret.clone()),
            Some("passphrase123"),
            true,
        )
        .unwrap();
    assert!(outcome.recovery_key.is_some());
    let data = std::fs::read_to_string(paths.data()).unwrap();
    assert!(data.contains("Secret Folder"));
    assert!(!data.contains("Private action"));
    assert!(!data.contains("Very Private Project"));
    let clear = store.db();
    assert!(clear.is_locked_placeholder(&flowlist_core::ids::ContainerId::Folder(secret.clone())));
    // The locked folder stays in its clear parent's order so the placeholder
    // keeps its position.
    assert!(
        clear.folders[&outer]
            .child_order
            .contains(&flowlist_core::ids::ContainerId::Folder(secret.clone()))
    );
    let stats = flowlist_core::stats::compute(clear, Utc::now());
    assert_eq!(stats.total_tasks, 1);
    assert_eq!(stats.folders, 1, "locked folder is not counted");
    assert_eq!(stats.open_tasks, 1);
    assert!(flowlist_core::search::search(clear, "Private", 10).is_empty());
    assert!(flowlist_core::search::search(clear, "Secret Folder", 10).is_empty());
    assert!(
        !flowlist_core::taskpaper::export(clear).contains("Private action"),
        "taskpaper export omits locked tasks"
    );
    assert!(
        flowlist_core::query::view(clear, BuiltinPerspective::Projects, Utc::now())
            .iter()
            .all(|group| group.title != "Very Private Project")
    );
    // Deleting the clear parent is refused while a locked placeholder is in it.
    let error = store
        .execute(Command::DeleteFolder { id: outer.clone() })
        .unwrap_err();
    assert!(error.to_string().contains("locked"), "{error}");
    assert!(store.db().folders.contains_key(&outer));

    // Privacy setting off removes clear titles from data and history.
    store.unlock("passphrase123").unwrap();
    assert!(store.set_public_locked_names(true).unwrap());
    let text = std::fs::read_to_string(paths.data()).unwrap();
    assert!(text.contains("Secret Folder"));
    assert!(!text.contains("Very Private Project"));
    assert!(store.set_public_locked_names(false).unwrap());
    let text = std::fs::read_to_string(paths.data()).unwrap();
    assert!(!text.contains("Secret Folder"));
    // Turning names on while locked only works when titles were stored before.
    store.lock_now().unwrap();
    assert!(!store.set_public_locked_names(true).unwrap());
    // Unlocked tasks survive and the locked one is only visible after unlock.
    assert!(store.db().tasks.contains_key(&public));
    assert!(!store.db().tasks.contains_key(&hidden));
    drop(store);

    // A fresh process starts locked and cannot see the private project.
    let mut fresh = Store::open(paths.clone()).unwrap();
    assert!(!fresh.is_unlocked());
    assert!(fresh.db().projects.get(&project).is_none());
    assert!(fresh.unlock("passphrase123").is_ok());
    assert_eq!(fresh.db().tasks[&hidden].title, "Private action");

    // Full JSON export carries ciphertext, never plaintext; importing it
    // replaces the library with the same vault.
    let exported = fresh.export_json().unwrap();
    assert!(!exported.contains("Private action"));
    assert!(exported.contains("\"vault\""));
    let parsed = flowlist_core::export::from_json_file(&exported).unwrap();
    assert!(parsed.vault.is_some());
    let (_dir2, paths2) = setup();
    let mut other = Store::open(paths2.clone()).unwrap();
    other.import_data_file(parsed).unwrap();
    assert!(!other.is_unlocked());
    assert!(other.unlock("passphrase123").is_ok());
    assert!(other.db().projects.contains_key(&project));

    // Repair preserves placeholders on a fresh locked library.
    let sealed = fresh.sealed_data().unwrap();
    let mut repaired = flowlist_core::lock::without_locked_placeholders(&sealed.db);
    let _ = repaired.repair();
    assert!(repaired.validate().is_ok());
}

#[test]
fn archived_projects_leave_active_views_search_and_stats() {
    use flowlist_core::model::BuiltinPerspective;
    use flowlist_core::{query, search, stats};

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let at = Utc::now();
    let today = local_date(at);
    let future = today + Duration::days(10);
    let tag = store
        .execute(Command::CreateTag {
            name: "Shelved".to_string(),
            parent: None,
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let tag = TagId::from_string(tag);
    let mut new_project = NewProject::new("Shelved project");
    new_project.tags = vec![tag.clone()].into_iter().collect();
    let project = store
        .execute(Command::CreateProject(new_project))
        .unwrap()
        .created[0]
        .clone();
    let project = store.db().resolve_project(&project).unwrap();

    let mut parent = NewTask::new("Archived parent");
    parent.project = Some(project.clone());
    parent.due = Some(Stamp::date_only(future));
    let parent = store.execute(Command::CreateTask(parent)).unwrap().created[0].clone();
    let parent = store.db().resolve_task(&parent).unwrap();
    let mut child = NewTask::new("Archived child");
    child.parent = Some(parent.clone());
    child.due = Some(Stamp::date_only(future));
    let child = store.execute(Command::CreateTask(child)).unwrap().created[0].clone();
    let child = store.db().resolve_task(&child).unwrap();
    let done = store
        .execute(Command::CreateTask(NewTask::new("Archived finished")))
        .unwrap()
        .created[0]
        .clone();
    let done = store.db().resolve_task(&done).unwrap();
    store
        .execute(Command::MoveTasks {
            ids: vec![done.clone()],
            placement: TaskPlacement::Project {
                project: project.clone(),
                position: Position::End,
            },
        })
        .unwrap();
    store
        .execute(Command::CompleteTasks {
            ids: vec![done.clone()],
            completed: true,
        })
        .unwrap();
    store
        .execute(Command::ArchiveProjects {
            ids: vec![project.clone()],
            archived: true,
        })
        .unwrap();

    let future_ids = query::forecast_future(store.db(), at, today, true, false, false);
    assert!(!future_ids.contains(&parent), "{future_ids:?}");
    assert!(!future_ids.contains(&child), "{future_ids:?}");
    let completed = query::view(store.db(), BuiltinPerspective::Completed, at);
    assert!(
        completed
            .iter()
            .all(|group| group.rows.iter().all(|row| row.id != done))
    );
    let tags = query::view(store.db(), BuiltinPerspective::Tags, at);
    assert!(tags.is_empty(), "{tags:?}");
    assert!(
        query::view(store.db(), BuiltinPerspective::Forecast, at)
            .iter()
            .all(|group| group
                .rows
                .iter()
                .all(|row| row.id != parent && row.id != child))
    );
    let hits = search::search(store.db(), "Archived", 20);
    assert!(
        hits.iter().all(|hit| hit.id != project.as_str()
            && hit.id != parent.as_str()
            && hit.id != child.as_str()
            && hit.id != done.as_str()),
        "{hits:?}"
    );
    let counts = stats::compute(store.db(), at);
    assert_eq!(counts.total_tasks, 0);
    assert_eq!(counts.completed_tasks, 0);
    assert_eq!(counts.open_tasks, 0);
    assert_eq!(store.db().tag_usage_count(&tag, true), 0);
}

#[test]
fn today_includes_deferred_today_with_a_later_due_date() {
    use flowlist_core::query;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let at = Utc::now();
    let today = local_date(at);
    let mut task = NewTask::new("Deferred with deadline");
    task.defer = Some(Stamp::date_only(today));
    task.due = Some(Stamp::date_only(today + Duration::days(3)));
    let id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
    let id = store.db().resolve_task(&id).unwrap();
    let mut later = NewTask::new("Deferred tomorrow");
    later.defer = Some(Stamp::date_only(today + Duration::days(1)));
    store.execute(Command::CreateTask(later)).unwrap();

    let groups = query::today(store.db(), true, at);
    let hits: Vec<TaskId> = groups
        .into_iter()
        .flat_map(|group| group.rows.into_iter().map(|row| row.id))
        .collect();
    assert_eq!(hits.iter().filter(|hit| **hit == id).count(), 1, "{hits:?}");
    assert_eq!(hits.len(), 1, "{hits:?}");
}

#[test]
fn forecast_tag_uses_inherited_project_tags() {
    use flowlist_core::query;
    use flowlist_core::query::forecast;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let tag = store
        .execute(Command::CreateTag {
            name: "Focus".to_string(),
            parent: None,
            status: TagStatus::Available,
            location: None,
            position: Position::End,
        })
        .unwrap()
        .created[0]
        .clone();
    let tag = TagId::from_string(tag);
    let mut new_project = NewProject::new("Tagged project");
    new_project.tags = vec![tag.clone()].into_iter().collect();
    let project = store
        .execute(Command::CreateProject(new_project))
        .unwrap()
        .created[0]
        .clone();
    let project = store.db().resolve_project(&project).unwrap();
    let mut task = NewTask::new("Inherited tag task");
    task.project = Some(project);
    let id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
    let id = store.db().resolve_task(&id).unwrap();
    store
        .execute(Command::UpdateSettings(SettingsPatch {
            forecast_tag: Some(Some(tag)),
            ..Default::default()
        }))
        .unwrap();
    let data = forecast::forecast(store.db(), Utc::now(), false, false);
    assert_eq!(data.tagged, vec![id.clone()]);
    let tags = query::view(store.db(), BuiltinPerspective::Tags, Utc::now());
    let tagged: Vec<TaskId> = tags
        .into_iter()
        .filter(|group| group.key.starts_with("tag:"))
        .flat_map(|group| group.rows.into_iter().map(|row| row.id))
        .collect();
    assert_eq!(tagged, vec![id]);
}

#[test]
fn search_task_ids_limit_is_for_tasks_only() {
    use flowlist_core::search;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    for index in 0..8 {
        let mut task = NewTask::new(format!("Work item {index}"));
        task.notes = "work".to_string();
        store.execute(Command::CreateTask(task)).unwrap();
    }
    for index in 0..4 {
        store
            .execute(Command::CreateProject(NewProject::new(format!(
                "Work project {index}"
            ))))
            .unwrap();
    }
    let ids = search::task_ids(store.db(), "work", 3);
    assert_eq!(ids.len(), 3, "{ids:?}");
    assert!(ids.iter().all(|id| store.db().tasks.contains_key(id)));
    assert!(search::search(store.db(), "work", 0).is_empty());
}

#[test]
fn project_date_conflicts_and_clamping_include_inherited_subtasks() {
    use flowlist_core::command::date_conflicts_for_project_patch;

    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let today = local_date(Utc::now());
    let later = today + Duration::days(10);
    let earlier = today + Duration::days(4);
    let mut new_project = NewProject::new("Paced");
    new_project.due = Some(Stamp::date_only(later));
    let project = store
        .execute(Command::CreateProject(new_project))
        .unwrap()
        .created[0]
        .clone();
    let project = store.db().resolve_project(&project).unwrap();
    let mut parent = NewTask::new("Parent action");
    parent.project = Some(project.clone());
    parent.due = Some(Stamp::date_only(later));
    let parent = store.execute(Command::CreateTask(parent)).unwrap().created[0].clone();
    let parent = store.db().resolve_task(&parent).unwrap();
    let mut child = NewTask::new("Inherited action");
    child.parent = Some(parent.clone());
    child.due = Some(Stamp::date_only(later));
    let child = store.execute(Command::CreateTask(child)).unwrap().created[0].clone();
    let child = store.db().resolve_task(&child).unwrap();

    let patch = ProjectPatch {
        due: Some(Some(Stamp::date_only(earlier))),
        ..Default::default()
    };
    let conflicts = date_conflicts_for_project_patch(store.db(), &project, &patch);
    assert!(
        conflicts.iter().any(|conflict| conflict.task == child),
        "subtask inherited-project conflict missing: {conflicts:?}"
    );
    assert!(conflicts.iter().any(|conflict| conflict.task == parent));

    store
        .execute(Command::UpdateProjectAdjusted {
            id: project.clone(),
            patch,
        })
        .unwrap();
    assert_eq!(
        store.db().tasks[&child].due,
        Some(Stamp::date_only(earlier))
    );
    assert_eq!(
        store.db().tasks[&parent].due,
        Some(Stamp::date_only(earlier))
    );
}

#[test]
fn personal_tasks_omit_collaboration_fields_from_storage() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths.clone()).unwrap();
    let task = add_task(&mut store, "Ordinary personal task");
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(paths.data()).unwrap()).unwrap();
    let stored = &raw["db"]["tasks"][task.to_string()];
    for key in ["assignee", "created_by", "updated_by", "external_ref"] {
        assert!(
            stored.get(key).is_none(),
            "{key} leaked into a personal task: {stored}"
        );
    }
    assert!(store.db().task(&task).unwrap().assignee.is_none());
    assert!(store.db().task(&task).unwrap().external_ref.is_none());
}

#[test]
fn workspace_assignment_external_ref_and_claim_round_trip() {
    let (_dir, paths) = setup();
    let mut store = Store::open(paths).unwrap();
    let hub = Actor::new("insightbooks", "42", "Reviewer");
    let other = Actor::new("insightbooks", "77", "Other checker");
    let reference = ExternalRef {
        provider: "insightbooks".into(),
        workspace_id: "ib-hub-1".into(),
        company_id: Some(1),
        entity_type: "approval".into(),
        entity_id: "123".into(),
        url: Some("http://hub/my-entries/vouchers?review=123".into()),
        summary: Some("Review purchase bill".into()),
    };
    let mut new_task = NewTask::new("Review purchase bill");
    new_task.assignee = Some(hub.clone());
    new_task.created_by = Some(other.clone());
    new_task.external_ref = Some(reference.clone());
    let outcome = store.execute(Command::CreateTask(new_task)).unwrap();
    let id = store.db().resolve_task(&outcome.created[0]).unwrap();
    let task = store.db().task(&id).unwrap();
    assert_eq!(task.assignee.as_ref(), Some(&hub));
    assert_eq!(task.created_by.as_ref(), Some(&other));
    assert_eq!(task.updated_by.as_ref(), Some(&other));
    assert_eq!(task.external_ref.as_ref(), Some(&reference));
    assert_eq!(
        store
            .db()
            .task_by_external_ref(&reference)
            .map(|task| &task.id),
        Some(&id)
    );
    assert_eq!(store.db().tasks_assigned_to(&hub), vec![task]);
    assert!(store.db().tasks_assigned_to(&other).is_empty());

    // A retry with the same external reference cannot create a second task.
    let mut duplicate = NewTask::new("Duplicate approval");
    duplicate.external_ref = Some(reference.clone());
    assert!(store.execute(Command::CreateTask(duplicate)).is_err());
    assert_eq!(store.db().tasks.len(), 1);

    // Claiming is atomic: an unassigned task can be claimed once.
    let open = add_task(&mut store, "Unassigned approval");
    store
        .execute(Command::ClaimTask {
            id: open.clone(),
            actor: hub.clone(),
        })
        .unwrap();
    assert_eq!(
        store.db().task(&open).unwrap().assignee.as_ref(),
        Some(&hub)
    );
    assert_eq!(
        store.db().task(&open).unwrap().updated_by.as_ref(),
        Some(&hub)
    );
    assert!(
        store
            .execute(Command::ClaimTask {
                id: open.clone(),
                actor: other.clone(),
            })
            .is_err()
    );
    // Claiming again by the same actor is idempotent.
    store
        .execute(Command::ClaimTask {
            id: open.clone(),
            actor: hub.clone(),
        })
        .unwrap();

    // JSON null clears collaboration fields through the normal patch path.
    let patch: TaskPatch =
        serde_json::from_str(r#"{"assignee": null, "external_ref": null}"#).unwrap();
    store
        .execute(Command::UpdateTask {
            id: id.clone(),
            patch,
        })
        .unwrap();
    assert!(store.db().task(&id).unwrap().assignee.is_none());
    assert!(store.db().task(&id).unwrap().external_ref.is_none());
    let imported = flowlist_core::export::from_json(&store.export_json().unwrap()).unwrap();
    assert_eq!(imported.task(&open).unwrap().assignee.as_ref(), Some(&hub));
}
