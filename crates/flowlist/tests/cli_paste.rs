//! Outline paste: one tree, one undo step.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use flowlist_core::paths::DataPaths;
use tempfile::TempDir;

fn library() -> (TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    std::fs::create_dir_all(&paths.root).unwrap();
    (dir, paths)
}

fn run(root: &Path, args: &[&str]) -> Output {
    run_stdin(root, args, "")
}

fn run_stdin(root: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(root)
        .env("COLUMNS", "100")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run the flowlist binary");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().expect("collect the output")
}

fn tasks(root: &Path) -> Vec<serde_json::Value> {
    let output = run(root, &["list", "--json"]);
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("list json");
    value["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().unwrap().iter().cloned())
        .collect()
}

fn by_title<'a>(tasks: &'a [serde_json::Value], title: &str) -> &'a serde_json::Value {
    tasks
        .iter()
        .find(|task| task["title"] == title)
        .unwrap_or_else(|| panic!("no task titled {title}"))
}

const OUTLINE: &str = "Launch\n\tWrite copy\n\tReview draft\n\t\tAsk Sam\nErrands\n";

#[test]
fn paste_builds_the_tree_in_one_undo_step() {
    let (_dir, paths) = library();
    let output = run_stdin(&paths.root, &["paste"], OUTLINE);
    assert!(output.status.success(), "{:?}", output);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "Added 5 tasks to Inbox"
    );

    let tasks = tasks(&paths.root);
    assert_eq!(tasks.len(), 5);
    let launch = by_title(&tasks, "Launch");
    let copy = by_title(&tasks, "Write copy");
    let draft = by_title(&tasks, "Review draft");
    let ask = by_title(&tasks, "Ask Sam");
    let errands = by_title(&tasks, "Errands");

    assert!(launch["parent"].is_null(), "a root has no parent");
    assert_eq!(copy["parent"], launch["id"], "children hang off Launch");
    assert_eq!(draft["parent"], launch["id"]);
    assert_eq!(ask["parent"], draft["id"], "a grandchild");
    assert!(errands["parent"].is_null(), "a shallower line is a root");

    let undo = run(&paths.root, &["undo"]);
    assert!(undo.status.success());
    let count = run(&paths.root, &["list", "--count"]);
    assert_eq!(String::from_utf8_lossy(&count.stdout).trim(), "0");
}

#[test]
fn dry_run_prints_the_tree_and_writes_nothing() {
    let (_dir, paths) = library();
    let output = run_stdin(&paths.root, &["paste", "--dry-run"], OUTLINE);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Launch\n  Write copy\n  Review draft\n    Ask Sam\nErrands\n"
    );
    let count = run(&paths.root, &["list", "--count"]);
    assert_eq!(String::from_utf8_lossy(&count.stdout).trim(), "0");
}

#[test]
fn paste_files_the_roots_into_a_project() {
    let (_dir, paths) = library();
    let output = run_stdin(
        &paths.root,
        &["paste", "--project", "Website", "--tag", "Work"],
        OUTLINE,
    );
    assert!(output.status.success(), "{:?}", output);
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("to Website"),
        "{output:?}"
    );
    let tasks = tasks(&paths.root);
    for task in &tasks {
        assert_eq!(task["project_path"], "Website", "{task}");
    }
    assert_eq!(
        by_title(&tasks, "Launch")["tags"].as_array().unwrap().len(),
        1
    );
}

#[test]
fn empty_text_is_refused() {
    let (_dir, paths) = library();
    let output = run_stdin(&paths.root, &["paste"], "\n  \n");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("no tasks"),
        "{:?}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn add_stdin_takes_one_task() {
    let (_dir, paths) = library();
    let output = run_stdin(&paths.root, &["add", "--stdin"], "One task due:tomorrow\n");
    assert!(output.status.success(), "{output:?}");
    let tasks = tasks(&paths.root);
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0]["title"], "One task");
    assert!(!tasks[0]["due"].is_null(), "quick-entry dates still parse");
}

#[test]
fn add_stdin_refuses_an_outline() {
    let (_dir, paths) = library();
    let output = run_stdin(&paths.root, &["add", "--stdin"], OUTLINE);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("flowlist paste"), "{error}");
    assert_eq!(
        String::from_utf8_lossy(&run(&paths.root, &["list", "--count"]).stdout).trim(),
        "0",
        "a refused outline writes nothing"
    );
}

#[test]
fn the_tree_from_a_file_matches_stdin() {
    let (_dir, paths) = library();
    let file = paths.root.join("outline.txt");
    std::fs::write(&file, OUTLINE).unwrap();
    let output = run(&paths.root, &["paste", "--file", file.to_str().unwrap()]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "Added 5 tasks to Inbox"
    );
}
