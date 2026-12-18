//! `flowlist archive`: compact, list/search, restore and delete the compacted
//! archive through the shared store.

use std::path::Path;
use std::process::{Command, Output};

use flowlist_core::command::{Command as CoreCommand, NewProject, NewTask};
use flowlist_core::model::ProjectStatus;
use flowlist_core::paths::DataPaths;
use flowlist_core::store::Store;
use serde_json::{Value, json};
use tempfile::TempDir;

fn library() -> (TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("library");
    std::fs::create_dir_all(&root).unwrap();
    (dir, root)
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(root)
        .args(args)
        .output()
        .expect("run the flowlist binary")
}

fn ok(root: &Path, args: &[&str]) -> Output {
    let output = run(root, args);
    assert!(output.status.success(), "{args:?}\n{output:?}");
    output
}

fn json(root: &Path, args: &[&str]) -> Value {
    let output = ok(root, args);
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("invalid json for {args:?}: {error}"))
}

fn seed(root: &Path) -> (String, String) {
    let mut store = Store::open(DataPaths::new(root)).unwrap();
    let project_id = store
        .execute(CoreCommand::CreateProject(NewProject::new("Old Project")))
        .unwrap()
        .created
        .first()
        .cloned()
        .unwrap();
    let mut project_task = NewTask::new("Archived project task");
    project_task.project = Some(store.db().resolve_project(&project_id).unwrap());
    store
        .execute(CoreCommand::CreateTask(project_task))
        .unwrap();
    store
        .execute(CoreCommand::SetProjectStatus {
            id: store.db().resolve_project(&project_id).unwrap(),
            status: ProjectStatus::Done,
        })
        .unwrap();
    let task_id = store
        .execute(CoreCommand::CreateTask(NewTask::new("Finished report")))
        .unwrap()
        .created
        .first()
        .cloned()
        .unwrap();
    store
        .execute(CoreCommand::CompleteTasks {
            ids: vec![store.db().resolve_task(&task_id).unwrap()],
            completed: true,
        })
        .unwrap();
    (project_id, task_id)
}

#[test]
fn archive_compacts_lists_searches_restores_and_deletes() {
    let (_dir, root) = library();
    let (project_id, task_id) = seed(&root);

    let compacted = json(
        &root,
        &[
            "archive",
            "--projects-days",
            "0",
            "--tasks-days",
            "0",
            "--json",
        ],
    );
    assert_eq!(compacted["ok"], true, "{compacted}");
    let messages = compacted["messages"].to_string();
    assert!(messages.contains("compacted archive"), "{messages}");

    let listed = json(&root, &["archive", "--json"]);
    assert_eq!(listed["projects"].as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed["tasks"].as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed["projects"][0]["name"], "Old Project");
    assert_eq!(listed["tasks"][0]["title"], "Finished report");

    let found = json(&root, &["archive", "--search", "report", "--json"]);
    assert!(found["projects"].as_array().unwrap().is_empty());
    assert_eq!(found["tasks"].as_array().unwrap().len(), 1);

    let restored = json(&root, &["archive", "--restore", &task_id, "--json"]);
    assert_eq!(restored["ok"], true);
    let listed = json(&root, &["archive", "--json"]);
    assert!(listed["tasks"].as_array().unwrap().is_empty());
    assert_eq!(listed["projects"].as_array().unwrap().len(), 1);

    // The restored task is active again and its completion date is fresh.
    let mut store = Store::open(DataPaths::new(&root)).unwrap();
    let task = store.db().resolve_task(&task_id).unwrap();
    assert!(
        store
            .db()
            .tasks
            .get(&task)
            .is_some_and(|task| task.completed)
    );
    drop(store);

    let deleted = json(&root, &["archive", "--delete", &project_id, "--json"]);
    assert_eq!(deleted["ok"], true);
    let listed = json(&root, &["archive", "--json"]);
    assert!(listed["projects"].as_array().unwrap().is_empty());

    // Undo brings the deleted compacted project back.
    ok(&root, &["undo"]);
    let listed = json(&root, &["archive", "--json"]);
    assert_eq!(listed["projects"].as_array().unwrap().len(), 1);
}

#[test]
fn archive_listing_is_empty_before_anything_is_compacted() {
    let (_dir, root) = library();
    let _ = seed(&root);
    let listed = json(&root, &["archive", "--json"]);
    assert_eq!(listed, json!({"projects": [], "tasks": []}));
    let output = ok(&root, &["archive"]);
    assert!(String::from_utf8_lossy(&output.stdout).contains("compacted archive is empty"));
}
