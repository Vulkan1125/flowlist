//! Regression coverage for CLI QA findings: view filters, output shapes,
//! default times, agenda dedupe and error handling.

use std::path::Path;
use std::process::{Command, Output};

use flowlist_core::command::{Command as CoreCommand, NewTask};
use flowlist_core::paths::DataPaths;
use flowlist_core::store::Store;
use serde_json::Value;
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
        .args(args)
        .output()
        .expect("run the flowlist binary")
}

fn ok(root: &Path, args: &[&str]) -> Output {
    let output = run(root, args);
    assert!(
        output.status.success(),
        "{args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn json(root: &Path, args: &[&str]) -> Value {
    let output = ok(root, args);
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "{args:?} did not print JSON ({error}): {}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn stdout(root: &Path, args: &[&str]) -> String {
    String::from_utf8(ok(root, args).stdout).unwrap()
}

fn titles(value: &Value) -> Vec<String> {
    value["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().unwrap())
        .map(|task| task["title"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn builtin_list_views_respect_extra_filters_and_review_limit() {
    let (_dir, paths) = library();
    let root = &paths.root;
    ok(root, &["project", "add", "Alpha"]);
    let project = json(root, &["project", "add", "Beta", "--json"]);
    let beta = project["id"].as_str().unwrap().to_string();

    let flagged = json(root, &["add", "Inbox flagged", "--flag", "--json"]);
    ok(root, &["add", "Inbox plain"]);
    let alpha_task = json(
        root,
        &["add", "Alpha thing", "--project", "Alpha", "--json"],
    );
    let alpha_task_id = alpha_task["id"].as_str().unwrap().to_string();
    ok(root, &["add", "Beta thing", "--project", "Beta"]);

    // Built-in Inbox view still honours --flagged.
    let inbox = json(root, &["list", "--inbox", "--flagged", "--json"]);
    let task_ids: Vec<&str> = inbox["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().unwrap())
        .map(|task| task["id"].as_str().unwrap())
        .collect();
    assert_eq!(task_ids, vec![flagged["id"].as_str().unwrap()]);

    // Built-in Today view still honours --project.
    ok(
        root,
        &["edit", &flagged["id"].as_str().unwrap(), "--due", "today"],
    );
    let today = json(root, &["list", "--today", "--project", "Alpha", "--json"]);
    assert!(titles(&today).is_empty(), "{today}");
    ok(root, &["edit", &alpha_task_id, "--due", "today"]);
    let today = json(root, &["list", "--today", "--project", "Alpha", "--json"]);
    assert_eq!(titles(&today), vec!["Alpha thing"]);

    // Review list honours limit, count and ids-only.
    let alpha = json(root, &["project", "list", "--json"]);
    let alpha_id = alpha
        .as_array()
        .unwrap()
        .iter()
        .find(|project| project["name"] == "Alpha")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    ok(
        root,
        &[
            "project",
            "edit",
            &alpha_id,
            "--next-review",
            "2020-01-01",
            "--review-days",
            "7",
        ],
    );
    ok(
        root,
        &[
            "project",
            "edit",
            &beta,
            "--next-review",
            "2020-01-01",
            "--review-days",
            "7",
        ],
    );
    let limited = json(root, &["list", "--review", "--limit", "1", "--json"]);
    assert_eq!(limited.as_array().unwrap().len(), 1, "{limited}");
    let counted = json(root, &["list", "--review", "--count", "--json"]);
    assert_eq!(counted["count"], 2);
    let ids = json(
        root,
        &["list", "--review", "--limit", "1", "--ids-only", "--json"],
    );
    assert_eq!(ids.as_array().unwrap().len(), 1);

    let conflict = run(root, &["list", "--review", "--ids-only", "--count"]);
    assert!(!conflict.status.success());
}

#[test]
fn agenda_csv_and_hide_overdue_keep_planned_tasks() {
    let (_dir, paths) = library();
    let root = &paths.root;
    ok(
        root,
        &[
            "add",
            "Overdue and planned",
            "--due",
            "yesterday",
            "--planned",
            "today",
        ],
    );
    let hidden = json(root, &["agenda", "--hide-overdue", "--json"]);
    let groups = hidden["groups"].as_array().unwrap();
    assert!(
        groups.iter().any(|group| group["title"] == "Planned today"
            && group["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|task| task["title"] == "Overdue and planned")),
        "{hidden}"
    );
    assert!(!groups.iter().any(|group| group["title"] == "Overdue"));

    let csv = stdout(root, &["agenda", "--format", "csv"]);
    assert!(csv.lines().next().unwrap().contains("TASK"), "{csv}");
    assert!(csv.contains("Overdue and planned"), "{csv}");

    let bad = run(root, &["agenda", "--format", "bogus"]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("unknown format"));
}

#[test]
fn next_and_ready_can_include_completed_tasks() {
    let (_dir, paths) = library();
    let root = &paths.root;
    ok(root, &["add", "Open work"]);
    let finished = json(root, &["add", "Finished work", "--json"]);
    ok(root, &["done", finished["id"].as_str().unwrap()]);

    let next = json(
        root,
        &["next", "--include-completed", "--limit", "0", "--json"],
    );
    let names = titles(&next);
    assert!(names.contains(&"Open work".to_string()), "{next}");
    assert!(names.contains(&"Finished work".to_string()), "{next}");

    let ready = json(
        root,
        &["ready", "--include-completed", "--limit", "0", "--json"],
    );
    let names = titles(&ready);
    assert!(names.contains(&"Finished work".to_string()), "{ready}");
}

#[test]
fn archive_noop_trash_results_and_mutation_json_shapes() {
    let (_dir, paths) = library();
    let root = &paths.root;

    let noop = json(root, &["archive", "--projects-days", "30", "--json"]);
    assert_eq!(noop["ok"], true);
    assert!(
        noop["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|message| message == "Nothing to compact right now"),
        "{noop}"
    );

    let task = json(root, &["add", "Trash this", "--json"]);
    let task_id = task["id"].as_str().unwrap().to_string();
    ok(root, &["remove", &task_id]);
    let restored = json(root, &["trash", "--restore", &task_id, "--json"]);
    assert_eq!(restored["ok"], true);
    assert_eq!(restored["restored"][0], task_id);
    ok(root, &["remove", &task_id]);
    let deleted = json(root, &["trash", "--delete", &task_id, "--json"]);
    assert_eq!(deleted["ok"], true);
    assert_eq!(deleted["deleted"][0], task_id);

    // Every mutation has a JSON value.
    let folder = json(root, &["folder", "add", "Work", "--json"]);
    let folder_id = folder["id"].as_str().unwrap().to_string();
    let renamed = json(
        root,
        &["folder", "rename", &folder_id, "Work Two", "--json"],
    );
    assert_eq!(renamed["path"], "Work Two");
    let removed = json(root, &["folder", "remove", &folder_id, "--json"]);
    assert_eq!(removed["deleted"], folder_id);

    let tag = json(root, &["tag", "add", "Errands", "--json"]);
    let tag_id = tag["id"].as_str().unwrap().to_string();
    let removed = json(root, &["tag", "remove", &tag_id, "--json"]);
    assert_eq!(removed["deleted"], tag_id);

    let project = json(root, &["project", "add", "Project", "--json"]);
    let project_id = project["id"].as_str().unwrap().to_string();
    let status = json(
        root,
        &["project", "status", &project_id, "on-hold", "--json"],
    );
    assert_eq!(status["status_key"], "on_hold");
    let moved = json(root, &["project", "move", &project_id, "--start", "--json"]);
    assert_eq!(moved["id"], project_id);
    let reviewed = json(root, &["project", "review", &project_id, "--json"]);
    assert_eq!(reviewed["id"], project_id);
    let review_done = json(root, &["review", "done", &project_id, "--json"]);
    assert_eq!(review_done["id"], project_id);
    let deleted = json(root, &["project", "delete", &project_id, "--json"]);
    assert_eq!(deleted["deleted"], project_id);

    let perspective = json(
        root,
        &[
            "perspective",
            "add",
            "Mine",
            "--group-by",
            "folder",
            "--sort",
            "due",
            "--filter",
            "{\"type\":\"all\",\"nodes\":[]}",
            "--json",
        ],
    );
    assert_eq!(perspective["group_by"], "folder");
    assert_eq!(perspective["sort"], "due");
    assert_eq!(perspective["filter"]["type"], "all");
    let perspective_id = perspective["id"].as_str().unwrap().to_string();
    let edited = json(
        root,
        &[
            "perspective",
            "edit",
            &perspective_id,
            "--name",
            "Mine edited",
            "--json",
        ],
    );
    assert_eq!(edited["name"], "Mine edited");
    let listed = json(root, &["perspective", "list", "--json"]);
    let row = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == perspective_id.as_str())
        .unwrap();
    assert_eq!(row["group_by"], "folder");
    assert!(row.get("filter").is_some());
    let removed = json(root, &["perspective", "remove", &perspective_id, "--json"]);
    assert_eq!(removed["deleted"], perspective_id);

    let where_json = json(root, &["where", "--json"]);
    assert!(where_json["backup"].is_string(), "{where_json}");
    assert!(where_json["history"].is_string(), "{where_json}");
    assert!(where_json["session"].is_string(), "{where_json}");
    assert!(where_json["lock"].is_string(), "{where_json}");
}

#[test]
fn defaults_apply_to_dates_custom_notifications_and_empty_doctor_fix() {
    let (_dir, paths) = library();
    let root = &paths.root;
    ok(
        root,
        &[
            "settings",
            "set",
            "default_due_time=17:00",
            "default_defer_time=08:15",
            "default_custom_notification_time=08:30",
        ],
    );
    let created = json(
        root,
        &[
            "add",
            "Timed task",
            "--due",
            "2099-01-04",
            "--defer",
            "2099-01-02",
            "--custom-notification",
            "2099-01-03",
            "--json",
        ],
    );
    assert_eq!(created["due"], "2099-01-04 17:00");
    assert_eq!(created["defer"], "2099-01-02 08:15");
    assert_eq!(created["custom_notifications"][0], "2099-01-03 08:30");
    let id = created["id"].as_str().unwrap().to_string();

    let edited = json(
        root,
        &[
            "edit",
            &id,
            "--due",
            "2099-02-01",
            "--custom-notification",
            "2099-02-02",
            "--json",
        ],
    );
    assert_eq!(edited["due"], "2099-02-01 17:00");
    assert!(
        edited["custom_notifications"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "2099-02-02 08:30"),
        "{edited}"
    );

    let project = json(
        root,
        &[
            "project",
            "add",
            "Timed project",
            "--due",
            "2099-03-01",
            "--json",
        ],
    );
    assert_eq!(project["due"], "2099-03-01 17:00");
    ok(
        root,
        &[
            "project",
            "edit",
            project["id"].as_str().unwrap(),
            "--custom-notification",
            "2099-03-02",
        ],
    );
    let project = json(root, &["project", "list", "--json"]);
    let timed = project
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["name"] == "Timed project")
        .unwrap();
    assert_eq!(timed["custom_notifications"][0], "2099-03-02 08:30");

    // doctor --fix on a clean library must not add a spurious undo step.
    let before = json(root, &["log", "--json"]);
    let entries_before = before["entries"].as_array().unwrap().len();
    let doctor = json(root, &["doctor", "--fix", "--json"]);
    assert!(doctor["validation"].is_null(), "{doctor}");
    assert_eq!(doctor["fixes"].as_array().unwrap().len(), 0, "{doctor}");
    let after = json(root, &["log", "--json"]);
    assert_eq!(after["entries"].as_array().unwrap().len(), entries_before);
}

#[test]
fn project_folder_conflict_paste_destination_and_mv_json() {
    let (_dir, paths) = library();
    let root = &paths.root;
    let conflict = run(root, &["project", "add", "A/B", "--folder", "C"]);
    assert!(!conflict.status.success());
    let stderr = String::from_utf8_lossy(&conflict.stderr);
    assert!(
        stderr.contains("either a Folder/Project name or --folder"),
        "{stderr}"
    );

    ok(root, &["project", "add", "Alpha"]);
    let one = json(root, &["add", "One", "--json"]);
    let two = json(root, &["add", "Two", "--json"]);
    let moved = json(
        root,
        &[
            "mv",
            one["id"].as_str().unwrap(),
            two["id"].as_str().unwrap(),
            "--project",
            "Alpha",
            "--json",
        ],
    );
    assert_eq!(moved["moved"], 2);
    assert_eq!(moved["ids"].as_array().unwrap().len(), 2);

    let parent = json(root, &["add", "Parent", "--json"]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_flowlist"));
    use std::io::Write as _;
    let mut handle = child
        .arg("--data-dir")
        .arg(root)
        .args([
            "paste",
            "--parent",
            parent["id"].as_str().unwrap(),
            "--project",
            "Alpha",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    handle
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"- Child\n")
        .unwrap();
    let output = handle.wait_with_output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--project or --parent"));
}

#[test]
fn report_flow_formats_and_sync_option_validation() {
    let (_dir, paths) = library();
    let root = &paths.root;
    let board = json(root, &["board", "add", "QA Board", "--json"]);
    assert!(board["id"].is_string(), "{board}");
    let report = json(
        root,
        &[
            "report",
            "add",
            "Flow",
            "--kind",
            "flow",
            "--board",
            "QA Board",
            "--by",
            "week",
            "--periods",
            "2",
            "--json",
        ],
    );
    assert_eq!(report["kind"]["type"], "flow");
    let tsv = stdout(root, &["report", "run", "Flow", "--format", "tsv"]);
    assert!(tsv.lines().next().unwrap().contains('\t'), "{tsv}");
    let bad = run(root, &["report", "run", "Flow", "--format", "bogus"]);
    assert!(!bad.status.success(), "{bad:?}");
    assert!(String::from_utf8_lossy(&bad.stderr).contains("unknown format"));

    let store = paths.root.parent().unwrap().join("sync-store");
    let invalid = run(
        root,
        &[
            "sync",
            "status",
            "--store",
            store.to_str().unwrap(),
            "--token",
            "secret",
        ],
    );
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("require --url"));
}

#[test]
fn list_search_finds_more_than_one_thousand_tasks() {
    let (_dir, paths) = library();
    {
        let mut store = Store::open(paths.clone()).unwrap();
        let tasks: Vec<NewTask> = (0..1005)
            .map(|index| NewTask::new(format!("Needle item {index}")))
            .collect();
        store.execute(CoreCommand::CreateTasks(tasks)).unwrap();
    }
    let listed = json(&paths.root, &["list", "--search", "Needle", "--json"]);
    assert_eq!(listed["count"], 1005, "{listed}");
}
