//! The change log: order, the current marker, and undo/redo boundaries.

use std::path::Path;
use std::process::{Command, Output};

use flowlist_core::paths::DataPaths;
use tempfile::TempDir;

fn library() -> (TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    std::fs::create_dir_all(&paths.root).unwrap();
    (dir, paths)
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(root)
        .env("COLUMNS", "100")
        .args(args)
        .output()
        .expect("run the flowlist binary")
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn json(root: &Path, args: &[&str]) -> serde_json::Value {
    let output = run(root, args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).expect("log json")
}

fn seed(root: &Path) {
    assert!(run(root, &["add", "First task", "-q"]).status.success());
    assert!(run(root, &["add", "Second task", "-q"]).status.success());
}

#[test]
fn log_lists_changes_newest_first_with_revisions() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let text = stdout(&run(&paths.root, &["log"]));
    let second = text.find("Add task “Second task”").expect("second add");
    let first = text.find("Add task “First task”").expect("first add");
    let initial = text.find("Initial state").expect("initial state");
    assert!(second < first, "newest first: {text}");
    assert!(first < initial, "oldest last: {text}");
    assert!(text.contains('→'), "the current entry is marked: {text}");
    assert!(text.contains('#'), "revisions are shown: {text}");
    assert!(
        text.contains("Undo "),
        "the footer says what undo does: {text}"
    );
}

#[test]
fn limit_caps_the_newest_entries() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let value = json(&paths.root, &["log", "--limit", "1", "--json"]);
    let entries = value["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["label"], "Add task “Second task”");
    assert_eq!(entries[0]["current"], true);
}

#[test]
fn undo_moves_the_marker_and_offers_redo() {
    let (_dir, paths) = library();
    seed(&paths.root);
    assert!(run(&paths.root, &["undo"]).status.success());

    let value = json(&paths.root, &["log", "--json"]);
    let entries = value["entries"].as_array().unwrap();
    let second = entries
        .iter()
        .find(|entry| entry["label"] == "Add task “Second task”")
        .expect("the undone entry stays in the log");
    let first = entries
        .iter()
        .find(|entry| entry["label"] == "Add task “First task”")
        .expect("the first add");
    assert_eq!(second["redo"], true, "the undone entry is redoable");
    assert_eq!(second["current"], false);
    assert_eq!(first["current"], true, "the marker moved back");
    assert!(
        value["redo"]
            .as_str()
            .unwrap_or_default()
            .contains("Second task"),
        "{value}"
    );
    assert!(
        value["undo"]
            .as_str()
            .unwrap_or_default()
            .contains("First task"),
        "{value}"
    );

    let text = stdout(&run(&paths.root, &["log"]));
    assert!(text.contains("(redo)"), "{text}");
}

#[test]
fn the_current_entry_carries_the_library_revision() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let value = json(&paths.root, &["log", "--json"]);
    let current = value["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["current"] == true)
        .expect("a current entry");
    assert_eq!(current["revision"], value["revision"], "{value}");
}

#[test]
fn limit_zero_shows_the_whole_history() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let all = json(&paths.root, &["log", "--limit", "0", "--json"]);
    let one = json(&paths.root, &["log", "--limit", "1", "--json"]);
    let all = all["entries"].as_array().unwrap().len();
    let one = one["entries"].as_array().unwrap().len();
    assert_eq!(one, 1);
    assert!(all > one, "the whole history is longer: {all} vs {one}");
}

#[test]
fn an_empty_history_still_answers() {
    let (_dir, paths) = library();
    let text = stdout(&run(&paths.root, &["log"]));
    assert!(
        text.contains("Initial state") || text.contains("No tasks"),
        "{text}"
    );
    let value = json(&paths.root, &["log", "--json"]);
    assert!(value["entries"].as_array().is_some());
}
