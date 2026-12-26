//! Multi-replica sync convergence tests over the file-backed sync store.

use flowlist_core::command::{Command, NewProject, NewTask, SettingsPatch, TaskPatch};
use flowlist_core::ids::{ContainerId, ProjectId, TaskId};
use flowlist_core::model::{Priority, TagStatus};
use flowlist_core::paths::DataPaths;
use flowlist_core::store::Store;
use tempfile::TempDir;

fn setup() -> (TempDir, DataPaths, DataPaths, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let a = DataPaths::new(dir.path().join("a"));
    let b = DataPaths::new(dir.path().join("b"));
    let store = dir.path().join("sync-store");
    (dir, a, b, store)
}

fn add_project(store: &mut Store, name: &str) -> ProjectId {
    let id = store
        .execute(Command::CreateProject(NewProject::new(name)))
        .unwrap()
        .created[0]
        .clone();
    store.db().resolve_project(&id).unwrap()
}

fn add_task(store: &mut Store, title: &str, project: Option<&ProjectId>) -> TaskId {
    let mut task = NewTask::new(title);
    task.project = project.cloned();
    let id = store.execute(Command::CreateTask(task)).unwrap().created[0].clone();
    store.db().resolve_task(&id).unwrap()
}

fn assert_same_data(a: &Store, b: &Store) {
    let da = a.db();
    let db = b.db();
    assert_eq!(da.tasks, db.tasks, "tasks differ");
    assert_eq!(da.projects, db.projects, "projects differ");
    assert_eq!(da.folders, db.folders, "folders differ");
    assert_eq!(da.tags, db.tags, "tags differ");
    assert_eq!(da.perspectives, db.perspectives, "perspectives differ");
    assert_eq!(da.reports, db.reports, "reports differ");
    assert_eq!(da.boards, db.boards, "boards differ");
    assert_eq!(da.root, db.root, "root order differs");
    assert_eq!(da.tag_roots, db.tag_roots, "tag roots differ");
    assert_eq!(da.inbox_order, db.inbox_order, "inbox order differs");
    assert_eq!(da.locked, db.locked, "locked differs");
    assert_eq!(da.settings, db.settings, "settings differ");
    a.db().validate().unwrap();
    b.db().validate().unwrap();
}

#[test]
fn baseline_pull_offline_edits_and_repair_converge() {
    let (_dir, paths_a, paths_b, store_dir) = setup();
    let mut a = Store::open(paths_a).unwrap();
    let work = add_project(&mut a, "Work");
    let plan = add_task(&mut a, "Plan release", Some(&work));
    let errand = add_task(&mut a, "Buy milk", None);
    let init = a.sync_init().unwrap();
    assert!(!init.already_enabled);
    assert_eq!(init.local_ops, 1);
    let again = a.sync_init().unwrap();
    assert!(again.already_enabled);
    assert_eq!(again.replica, init.replica);

    let pushed = a.sync_push(&store_dir).unwrap();
    assert_eq!(pushed.accepted, 1);
    assert_eq!(pushed.duplicates, 0);
    assert_eq!(pushed.latest_order, 1);

    let mut b = Store::open(paths_b).unwrap();
    let b_init = b.sync_init().unwrap();
    assert_eq!(b_init.local_ops, 0, "fresh replica has no baseline yet");
    let pulled = b.sync_pull(&store_dir).unwrap();
    assert_eq!(pulled.applied, 1);
    assert_eq!(pulled.skipped_own, 0);
    assert!(pulled.conflicts.is_empty());
    assert_eq!(pulled.cursor, 1);
    assert_same_data(&a, &b);

    // Offline edits on both replicas: additions to the same project, inbox
    // ordering and a concurrent edit of the same task's priority.
    let task_a = add_task(&mut a, "Offline A", Some(&work));
    let task_b = add_task(&mut b, "Offline B", Some(&work));
    a.execute(Command::SetTaskPriority {
        ids: vec![plan.clone()],
        priority: Some(Priority::High),
        series: false,
    })
    .unwrap();
    b.execute(Command::SetTaskPriority {
        ids: vec![plan.clone()],
        priority: Some(Priority::Low),
        series: false,
    })
    .unwrap();
    b.execute(Command::CompleteTasks {
        ids: vec![errand.clone()],
        completed: true,
    })
    .unwrap();
    b.execute(Command::UpdateTask {
        id: task_b.clone(),
        patch: TaskPatch {
            title: Some("Offline B edited".to_string()),
            ..TaskPatch::default()
        },
    })
    .unwrap();

    let push_a = a.sync_push(&store_dir).unwrap();
    assert_eq!(
        push_a.accepted, 2,
        "baseline already pushed earlier, two new ops"
    );
    let push_b = b.sync_push(&store_dir).unwrap();
    assert_eq!(
        push_b.accepted, 4,
        "one create + priority + complete + edit"
    );

    let pull_a = a.sync_pull(&store_dir).unwrap();
    assert!(pull_a.conflicts.is_empty(), "{:?}", pull_a.conflicts);
    assert_eq!(pull_a.applied, 4);
    assert_eq!(pull_a.skipped_own, 3);
    let pull_b = b.sync_pull(&store_dir).unwrap();
    assert!(pull_b.conflicts.is_empty(), "{:?}", pull_b.conflicts);
    assert_eq!(pull_b.applied + pull_b.skipped_stale, 2);
    assert_eq!(pull_b.skipped_own, 4);

    assert_same_data(&a, &b);
    assert!(a.db().tasks.contains_key(&task_a));
    assert!(a.db().tasks.contains_key(&task_b));
    assert_eq!(a.db().tasks[&task_b].title, "Offline B edited");
    assert_eq!(a.db().tasks[&errand].completed, true);
    let priority_a = a.db().tasks[&plan].priority;
    assert_eq!(priority_a, b.db().tasks[&plan].priority);
    assert!(matches!(priority_a, Some(Priority::High | Priority::Low)));
    let project_order = &a.db().projects[&work].task_order;
    assert!(project_order.contains(&plan));
    assert!(project_order.contains(&task_a));
    assert!(project_order.contains(&task_b));
    assert_eq!(project_order, &b.db().projects[&work].task_order);

    // Pushing again is idempotent; pulling again applies nothing.
    let duplicates = a.sync_push(&store_dir).unwrap();
    assert_eq!(duplicates.accepted, 0);
    assert!(duplicates.duplicates >= 3);
    let noop = b.sync_pull(&store_dir).unwrap();
    assert_eq!(noop.applied, 0);
    assert_eq!(noop.skipped_own, 0);

    // A subsequent local edit flows in both directions too.
    a.execute(Command::UpdateTask {
        id: plan.clone(),
        patch: TaskPatch {
            notes: Some("ship it".to_string()),
            ..TaskPatch::default()
        },
    })
    .unwrap();
    let run = a.sync_run(&store_dir).unwrap();
    assert_eq!(run.push.accepted, 1);
    assert_eq!(run.pull.applied, 0);
    let pulled = b.sync_pull(&store_dir).unwrap();
    assert_eq!(pulled.applied, 1);
    assert_eq!(b.db().tasks[&plan].notes, "ship it");
    assert_same_data(&a, &b);

    let status = a.sync_status(Some(&store_dir)).unwrap();
    assert!(status.enabled);
    assert_eq!(status.store.unwrap().latest_order, 8);
    assert_eq!(status.replica, Some(init.replica));
}

#[test]
fn three_replicas_converge_with_concurrent_deletes_and_settings() {
    let dir = tempfile::tempdir().unwrap();
    let paths_a = DataPaths::new(dir.path().join("a"));
    let paths_b = DataPaths::new(dir.path().join("b"));
    let paths_c = DataPaths::new(dir.path().join("c"));
    let store_dir = dir.path().join("store");

    let mut a = Store::open(paths_a).unwrap();
    let inbox_task = add_task(&mut a, "Shared inbox", None);
    let project = add_project(&mut a, "Project");
    let del_task = add_task(&mut a, "Delete me", Some(&project));
    a.sync_init().unwrap();
    a.sync_push(&store_dir).unwrap();

    let mut b = Store::open(paths_b).unwrap();
    b.sync_init().unwrap();
    b.sync_pull(&store_dir).unwrap();
    let mut c = Store::open(paths_c).unwrap();
    c.sync_init().unwrap();
    c.sync_pull(&store_dir).unwrap();
    assert_same_data(&a, &b);
    assert_same_data(&a, &c);

    // Offline: A deletes a task and renames the project; B adds a tag and
    // changes week start; C completes the inbox task and adds a folder.
    a.execute(Command::PurgeTasks {
        ids: vec![del_task.clone()],
    })
    .unwrap();
    b.execute(Command::CreateTag {
        name: "errand".to_string(),
        parent: None,
        status: TagStatus::Available,
        location: None,
        position: flowlist_core::db::Position::End,
    })
    .unwrap();
    b.execute(Command::UpdateSettings(SettingsPatch {
        week_starts_on: Some(2),
        ..SettingsPatch::default()
    }))
    .unwrap();
    c.execute(Command::CompleteTasks {
        ids: vec![inbox_task.clone()],
        completed: true,
    })
    .unwrap();

    a.sync_push(&store_dir).unwrap();
    c.sync_push(&store_dir).unwrap();
    b.sync_push(&store_dir).unwrap();

    let pa = a.sync_pull(&store_dir).unwrap();
    let pb = b.sync_pull(&store_dir).unwrap();
    let pc = c.sync_pull(&store_dir).unwrap();
    assert!(pa.conflicts.is_empty(), "{:?}", pa.conflicts);
    assert!(pb.conflicts.is_empty(), "{:?}", pb.conflicts);
    assert!(pc.conflicts.is_empty(), "{:?}", pc.conflicts);
    assert_same_data(&a, &b);
    assert_same_data(&a, &c);
    assert!(!a.db().tasks.contains_key(&del_task));
    assert!(a.db().tags.values().any(|tag| tag.name == "errand"));
    assert!(a.db().tasks[&inbox_task].completed);
    assert_eq!(a.db().settings.week_starts_on, 2);
}

#[test]
fn sync_is_opt_in_and_status_reports_disabled_library() {
    let (_dir, paths_a, paths_b, store_dir) = setup();
    let mut store = Store::open(paths_a.clone()).unwrap();
    add_task(&mut store, "Local only", None);
    assert!(!flowlist_core::sync::enabled(&paths_a));
    let status = store.sync_status(None).unwrap();
    assert!(!status.enabled);
    assert_eq!(status.local_ops, 0);
    assert!(store.sync_push(&store_dir).is_err());
    assert!(!store.paths().sync_state().exists());

    let _ = Store::open(paths_b.clone()).unwrap();
    assert!(!flowlist_core::sync::enabled(&paths_b));
}

#[test]
fn archive_changes_sync_incrementally() {
    let (_dir, paths_a, paths_b, store_dir) = setup();
    let mut a = Store::open(paths_a).unwrap();
    let completed = add_task(&mut a, "Finished work", None);
    a.execute(Command::CompleteTasks {
        ids: vec![completed.clone()],
        completed: true,
    })
    .unwrap();
    a.sync_init().unwrap();
    a.sync_push(&store_dir).unwrap();

    let mut b = Store::open(paths_b).unwrap();
    b.sync_init().unwrap();
    b.sync_pull(&store_dir).unwrap();
    assert_same_data(&a, &b);

    a.execute(Command::CompactArchive {
        projects: Vec::new(),
        tasks: vec![completed.clone()],
    })
    .unwrap();
    assert!(!a.archive_db().is_empty());
    assert!(!a.db().tasks.contains_key(&completed));
    a.sync_push(&store_dir).unwrap();
    let pull = b.sync_pull(&store_dir).unwrap();
    assert!(pull.conflicts.is_empty(), "{:?}", pull.conflicts);
    assert_same_data(&a, &b);
    assert_eq!(a.archive_db(), b.archive_db());
    assert!(b.archive_db().task(&completed).is_some());

    b.execute(Command::RestoreArchive {
        projects: Vec::new(),
        tasks: vec![completed.clone()],
    })
    .unwrap();
    b.sync_push(&store_dir).unwrap();
    let pull = a.sync_pull(&store_dir).unwrap();
    assert!(pull.conflicts.is_empty(), "{:?}", pull.conflicts);
    assert_same_data(&a, &b);
    assert!(a.archive_db().is_empty());
    assert!(a.db().tasks.contains_key(&completed));
}

#[test]
fn vaulted_libraries_sync_clear_items_and_keep_locked_items_local() {
    let (_dir, paths_a, paths_b, store_dir) = setup();
    let mut a = Store::open(paths_a.clone()).unwrap();
    a.prepare_vault("correct horse battery").unwrap();
    a.commit_prepared_vault().unwrap();
    let private = add_project(&mut a, "Private");
    let secret = add_task(&mut a, "Secret", Some(&private));
    let public = add_project(&mut a, "Public");
    let shared = add_task(&mut a, "Shared", Some(&public));
    a.lock_item(ContainerId::Project(private.clone()), None)
        .unwrap();
    assert!(!a.is_unlocked());
    assert!(!a.db().projects.contains_key(&private));

    let init = a.sync_init().unwrap();
    assert!(init.local_ops >= 1);
    let ops_text = std::fs::read_to_string(paths_a.sync_ops()).unwrap();
    assert!(!ops_text.contains("Secret"));
    assert!(!ops_text.contains("Private"));
    assert!(ops_text.contains("Shared"));
    a.sync_push(&store_dir).unwrap();

    let mut b = Store::open(paths_b).unwrap();
    b.sync_init().unwrap();
    let pull = b.sync_pull(&store_dir).unwrap();
    assert!(pull.conflicts.is_empty(), "{:?}", pull.conflicts);
    assert!(b.db().tasks.contains_key(&shared));
    assert!(b.db().tasks.values().all(|task| task.title != "Secret"));
    assert!(
        b.db()
            .projects
            .values()
            .all(|project| project.name != "Private")
    );

    let from_b = add_task(&mut b, "From B", None);
    b.sync_push(&store_dir).unwrap();
    let pull = a.sync_pull(&store_dir).unwrap();
    assert!(pull.applied >= 1);
    assert!(a.db().tasks.contains_key(&from_b));
    assert!(
        !a.db().locked.is_empty(),
        "locked placeholder remains local"
    );

    a.unlock("correct horse battery").unwrap();
    assert!(a.db().projects.contains_key(&private));
    assert_eq!(a.db().tasks[&secret].title, "Secret");
    assert!(a.db().tasks.contains_key(&shared));

    let after = add_task(&mut a, "After unlock", None);
    a.sync_push(&store_dir).unwrap();
    let pull = b.sync_pull(&store_dir).unwrap();
    assert!(pull.applied >= 1);
    assert!(b.db().tasks.contains_key(&after));
    assert!(b.db().tasks.values().all(|task| task.title != "Secret"));
    let ops_text = std::fs::read_to_string(paths_a.sync_ops()).unwrap();
    assert!(!ops_text.contains("Secret"));
    assert!(!ops_text.contains("Private"));
}

#[test]
fn compacting_local_ops_keeps_sync_working_for_known_stores() {
    let (_dir, paths_a, paths_b, store_dir) = setup();
    let mut a = Store::open(paths_a).unwrap();
    let base = add_task(&mut a, "Base", None);
    a.sync_init().unwrap();
    a.sync_push(&store_dir).unwrap();
    let mut b = Store::open(paths_b).unwrap();
    b.sync_init().unwrap();
    b.sync_pull(&store_dir).unwrap();

    let second = add_task(&mut a, "Second", None);
    a.sync_push(&store_dir).unwrap();
    let compact = a.sync_compact().unwrap();
    assert!(compact.removed >= 2);
    assert_eq!(compact.kept, 0);
    assert_eq!(compact.pruned_through, 2);
    assert_eq!(a.sync_status(None).unwrap().local_ops, 0);

    let third = add_task(&mut a, "Third", None);
    a.sync_push(&store_dir).unwrap();
    assert_eq!(a.sync_status(None).unwrap().local_ops, 1);
    let pull = b.sync_pull(&store_dir).unwrap();
    assert!(pull.conflicts.is_empty(), "{:?}", pull.conflicts);
    assert!(b.db().tasks.contains_key(&base));
    assert!(b.db().tasks.contains_key(&second));
    assert!(b.db().tasks.contains_key(&third));
    assert_same_data(&a, &b);

    // A brand-new store after pruning is refused rather than given an
    // incomplete log.
    let fresh_store = _dir.path().join("other-store");
    let error = a.sync_push(&fresh_store).unwrap_err().to_string();
    assert!(error.contains("compacted"), "{error}");
}

#[test]
fn store_compaction_waits_for_replicas_and_seeds_new_replicas() {
    let dir = tempfile::tempdir().unwrap();
    let paths_a = DataPaths::new(dir.path().join("a"));
    let paths_b = DataPaths::new(dir.path().join("b"));
    let paths_c = DataPaths::new(dir.path().join("c"));
    let store_dir = dir.path().join("store");

    let mut a = Store::open(paths_a).unwrap();
    let base = add_task(&mut a, "Base", None);
    a.sync_init().unwrap();
    a.sync_push(&store_dir).unwrap();
    a.sync_pull(&store_dir).unwrap();

    let mut b = Store::open(paths_b).unwrap();
    b.sync_init().unwrap();
    b.sync_pull(&store_dir).unwrap();
    let from_b = add_task(&mut b, "From B", None);
    b.sync_push(&store_dir).unwrap();
    b.sync_pull(&store_dir).unwrap();

    let store = flowlist_core::sync::SyncStore::open(&store_dir).unwrap();
    // A has not pulled B's operation yet, so the store must refuse compaction.
    let error = a
        .sync_compact_store_backend(&store)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("catch up") || error.contains("latest"),
        "{error}"
    );

    a.sync_pull(&store_dir).unwrap();
    let compacted = a.sync_compact_store_backend(&store).unwrap();
    assert_eq!(compacted.compacted_ops, 2);
    assert_eq!(compacted.snapshot_order, 2);
    assert_eq!(compacted.latest_order, 2);
    assert_eq!(compacted.replicas, 2);
    assert_eq!(store.ops().unwrap().len(), 1);
    assert!(matches!(
        store.ops().unwrap()[0].op.kind,
        flowlist_core::sync::SyncOpKind::Snapshot { .. }
    ));

    let mut c = Store::open(paths_c).unwrap();
    c.sync_init().unwrap();
    let pull = c.sync_pull(&store_dir).unwrap();
    assert_eq!(pull.applied, 1);
    assert!(pull.conflicts.is_empty(), "{:?}", pull.conflicts);
    assert!(c.db().tasks.contains_key(&base));
    assert!(c.db().tasks.contains_key(&from_b));
    assert_same_data(&a, &b);
    assert_same_data(&a, &c);

    let later = add_task(&mut a, "Later A", None);
    a.sync_push(&store_dir).unwrap();
    let pull_b = b.sync_pull(&store_dir).unwrap();
    let pull_c = c.sync_pull(&store_dir).unwrap();
    assert_eq!(pull_b.applied, 1);
    assert_eq!(pull_c.applied, 1);
    assert!(b.db().tasks.contains_key(&later));
    assert!(c.db().tasks.contains_key(&later));
    assert_same_data(&a, &b);
    assert_same_data(&a, &c);
}
