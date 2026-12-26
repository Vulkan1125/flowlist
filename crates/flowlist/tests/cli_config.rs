//! Local CLI preferences: command aliases and active filter contexts.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn library() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("library");
    std::fs::create_dir_all(&root).unwrap();
    (dir, root)
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(root)
        .env("COLUMNS", "120")
        .env_remove("NO_COLOR")
        .env_remove("FLOWLIST_HOME")
        .args(args)
        .output()
        .expect("run flowlist")
}

fn ok(root: &Path, args: &[&str]) -> Output {
    let output = run(root, args);
    assert!(output.status.success(), "{args:?}\n{output:?}");
    output
}

fn json(root: &Path, args: &[&str]) -> Value {
    let mut full = vec!["--json"];
    full.extend(args.iter().copied().filter(|arg| *arg != "--json"));
    let output = run(root, &full);
    assert!(
        output.status.success(),
        "{args:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "invalid JSON for {args:?}: {error}\n{}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn add(root: &Path, args: &[&str]) -> String {
    let mut full = vec!["add"];
    full.extend_from_slice(args);
    full.push("--json");
    let value = json(root, &full);
    value["id"].as_str().unwrap().to_string()
}

fn titles(root: &Path, args: &[&str]) -> Vec<String> {
    let mut full = args.to_vec();
    full.push("--json");
    let value = json(root, &full);
    let mut out: Vec<String> = value["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().cloned().unwrap_or_default())
        .filter_map(|task| task["title"].as_str().map(ToString::to_string))
        .collect();
    out.sort();
    out
}

#[test]
fn aliases_expand_before_clap_and_round_trip_through_cli_json() {
    let (_dir, root) = library();
    ok(&root, &["project", "add", "Home", "-q"]);
    add(
        &root,
        &["Pay rent", "--project", "Home", "--tag", "errands"],
    );
    add(&root, &["Read book", "--project", "Home"]);

    let rejected = run(&root, &["alias", "add", "list", "add x"]);
    assert!(!rejected.status.success());
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("built-in command"),
        "{rejected:?}"
    );

    let added = json(
        &root,
        &["alias", "add", "home", "list --filter 'project:Home'"],
    );
    assert_eq!(added["name"], "home");
    assert_eq!(added["command"][0], "list");

    let listed = json(&root, &["alias", "list"]);
    assert_eq!(listed["aliases"]["home"][0], "list");

    // The alias keeps its template flags and appends the caller's arguments.
    assert_eq!(
        titles(&root, &["home", "--tag", "errands"]),
        vec!["Pay rent"]
    );
    // Global flags before the alias are preserved.
    let output = ok(&root, &["--json", "home"]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    let count = value["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|group| group["tasks"].as_array().unwrap().len())
        .sum::<usize>();
    assert_eq!(count, 2);

    let removed = json(&root, &["alias", "remove", "home"]);
    assert_eq!(removed["removed"], "home");
    assert!(!run(&root, &["home"]).status.success());
    assert_eq!(
        json(&root, &["alias", "list"])["aliases"]
            .as_object()
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn contexts_filter_list_summary_agenda_reports_and_bulk_filters() {
    let (_dir, root) = library();
    ok(&root, &["project", "add", "Home", "-q"]);
    ok(&root, &["project", "add", "Work", "-q"]);
    add(
        &root,
        &["Buy milk", "--project", "Home", "--tag", "errands"],
    );
    add(
        &root,
        &[
            "Fix sink",
            "--project",
            "Home",
            "--tag",
            "errands",
            "--flag",
        ],
    );
    add(&root, &["Read book", "--project", "Home"]);
    add(&root, &["Email Sam", "--project", "Work"]);

    let invalid = run(&root, &["context", "add", "bad", "bogus:value"]);
    assert!(!invalid.status.success());
    assert!(
        String::from_utf8_lossy(&invalid.stderr).contains("unknown field"),
        "{invalid:?}"
    );

    let added = json(&root, &["context", "add", "errands", "+errands"]);
    assert_eq!(added["name"], "errands");
    assert_eq!(added["filter"], "+errands");
    let duplicate = run(&root, &["context", "add", "Errands", "+other"]);
    assert!(!duplicate.status.success());
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already exists"));

    let used = json(&root, &["context", "use", "ERRANDS"]);
    assert_eq!(used["active_context"], "errands");
    assert_eq!(json(&root, &["context", "show"])["filter"], "+errands");
    let listed = json(&root, &["context", "list"]);
    assert_eq!(listed["active_context"], "errands");
    assert_eq!(listed["contexts"][0]["active"], true);

    // List, filter combinations, summary and bulk --filter all honour it.
    assert_eq!(titles(&root, &["list"]), vec!["Buy milk", "Fix sink"]);
    assert_eq!(
        titles(&root, &["list", "--filter", "flagged:true"]),
        vec!["Fix sink"]
    );

    let home = json(&root, &["list", "--project", "Home"]);
    let home_count: usize = home["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|group| group["tasks"].as_array().unwrap().len())
        .sum();
    assert_eq!(home_count, 2);

    let summary = json(&root, &["summary", "--by", "project"]);
    let rows = summary["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "Home");
    assert_eq!(rows[0]["open"], 2);

    let agenda = json(&root, &["agenda", "--json"]);
    let agenda_titles: Vec<String> = agenda["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().cloned().unwrap_or_default())
        .filter_map(|task| task["title"].as_str().map(ToString::to_string))
        .collect();
    assert!(agenda_titles.is_empty());

    // A report adds the active context to its own saved filter.
    ok(
        &root,
        &[
            "report",
            "add",
            "Home work",
            "--kind",
            "list",
            "--filter",
            "project:Home",
            "-q",
        ],
    );
    let report = json(&root, &["report", "run", "Home work", "--format", "json"]);
    let report_titles: Vec<String> = report["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().cloned().unwrap_or_default())
        .filter_map(|task| task["title"].as_str().map(ToString::to_string))
        .collect();
    assert_eq!(report_titles.len(), 2);

    // Filter-driven bulk edits intersect with the active context.
    let edited = json(
        &root,
        &[
            "edit",
            "--filter",
            "project:Home or project:Work",
            "--priority",
            "high",
        ],
    );
    assert_eq!(edited.as_array().unwrap().len(), 2);
    assert!(
        titles(&root, &["list", "--include-completed"])
            .iter()
            .all(|title| title == "Buy milk" || title == "Fix sink")
    );

    // Editing and clearing the context restores the unfiltered library.
    ok(&root, &["context", "edit", "errands", "project:Work"]);
    assert_eq!(titles(&root, &["list"]), vec!["Email Sam"]);
    let cleared = json(&root, &["context", "clear"]);
    assert_eq!(cleared["active_context"], Value::Null);
    assert_eq!(titles(&root, &["list"]).len(), 4);

    // Removing the active context clears the active selection.
    ok(&root, &["context", "use", "errands"]);
    let removed = json(&root, &["context", "remove", "errands"]);
    assert_eq!(removed["removed"], "errands");
    assert_eq!(
        json(&root, &["context", "list"])["active_context"],
        Value::Null
    );
}
