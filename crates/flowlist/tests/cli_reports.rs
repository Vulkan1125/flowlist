//! Summary report and CSV output.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;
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

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn json(root: &Path, args: &[&str]) -> Value {
    let output = ok(root, args);
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("invalid json for {args:?}: {error}\n{}", stdout(&output)))
}

fn add(root: &Path, args: &[&str]) {
    let mut full = vec!["add"];
    full.extend_from_slice(args);
    full.push("-q");
    ok(root, &full);
}

fn seed(root: &Path) {
    ok(root, &["folder", "add", "Work", "-q"]);
    ok(root, &["folder", "add", "Personal", "-q"]);
    ok(
        root,
        &["project", "add", "Website", "--folder", "Work", "-q"],
    );
    ok(
        root,
        &["project", "add", "Home Move", "--folder", "Personal", "-q"],
    );
    add(
        root,
        &["Pay host", "--project", "Website", "--due", "yesterday"],
    );
    add(
        root,
        &[
            "Launch copy",
            "--project",
            "Website",
            "--due",
            "today",
            "--priority",
            "high",
        ],
    );
    add(
        root,
        &["Book van", "--project", "Home Move", "--due", "today"],
    );
    add(root, &["Inbox item"]);
    add(
        root,
        &["Old website fix", "--project", "Website", "--completed"],
    );
    add(root, &["Old inbox fix", "--completed"]);
}

#[test]
fn summary_counts_by_project_folder_and_tag() {
    let (_dir, root) = library();
    seed(&root);

    let by_project = json(&root, &["summary", "--by", "project", "--json"]);
    assert_eq!(by_project["by"], "project");
    assert_eq!(by_project["days"], 30);
    let rows = by_project["rows"].as_array().unwrap();
    let find = |name: &str| rows.iter().find(|row| row["name"] == name).cloned();
    let website = find("Work / Website").expect("website row");
    assert_eq!(website["open"], 2);
    assert_eq!(website["overdue"], 1);
    assert_eq!(website["due_today"], 1);
    assert_eq!(website["completed"], 1);
    assert!(website["avg_urgency"].as_f64().unwrap() > 0.0);
    let home = find("Personal / Home Move").expect("home row");
    assert_eq!(home["open"], 1);
    assert_eq!(home["due_today"], 1);
    let inbox = find("Inbox").expect("inbox row");
    assert_eq!(inbox["open"], 1);
    assert_eq!(inbox["completed"], 1);

    let by_folder = json(&root, &["summary", "--by", "folder", "--json"]);
    let folder_rows = by_folder["rows"].as_array().unwrap();
    let work = folder_rows
        .iter()
        .find(|row| row["name"] == "Work")
        .unwrap();
    assert_eq!(work["open"], 2);
    assert_eq!(work["overdue"], 1);
    assert_eq!(work["completed"], 1);
    let personal = folder_rows
        .iter()
        .find(|row| row["name"] == "Personal")
        .unwrap();
    assert_eq!(personal["open"], 1);
    assert_eq!(personal["due_today"], 1);
    let no_folder = folder_rows
        .iter()
        .find(|row| row["name"] == "No folder")
        .unwrap();
    assert_eq!(no_folder["open"], 1);
    assert_eq!(no_folder["completed"], 1);

    // Tag counts inherit and focus on matching tasks.
    add(
        &root,
        &["Tagged work", "--project", "Website", "--tag", "work"],
    );
    let by_tag = json(&root, &["summary", "--by", "tag", "--json"]);
    let tag_rows = by_tag["rows"].as_array().unwrap();
    let work_tag = tag_rows.iter().find(|row| row["name"] == "work").unwrap();
    assert_eq!(work_tag["open"], 1);
    assert_eq!(work_tag["completed"], 0);
    assert!(tag_rows.iter().any(|row| row["name"] == "(untagged)"));

    // Filter narrows the same reports, and --days narrows completed counts.
    let filtered = json(&root, &["summary", "--filter", "+TODAY", "--json"]);
    let filtered_rows = filtered["rows"].as_array().unwrap();
    assert_eq!(filtered_rows.len(), 2);
    assert!(filtered_rows.iter().all(|row| row["open"] == 1));
    let today_only = json(
        &root,
        &["summary", "--filter", "+TODAY", "--days", "0", "--json"],
    );
    assert_eq!(today_only["rows"][0]["completed"], 0);

    // Text and CSV output carry the same rows.
    let csv = stdout(&ok(
        &root,
        &["summary", "--by", "project", "--format", "csv"],
    ));
    assert!(csv.starts_with("name,open,overdue,due_today,completed,avg_urgency\n"));
    assert!(csv.contains("Work / Website,3,1,1,1,"), "{csv}");
    let text = stdout(&ok(&root, &["summary"]));
    assert!(text.contains("NAME") && text.contains("AVG URG"), "{text}");
    assert!(text.contains("Website"), "{text}");

    // Bad grouping is a usage error.
    assert_eq!(
        run(&root, &["summary", "--by", "mood"]).status.code(),
        Some(2)
    );
}

#[test]
fn list_csv_quotes_commas_and_honours_columns() {
    let (_dir, root) = library();
    add(
        &root,
        &["Draft copy, then review", "--due", "today", "--tag", "work"],
    );
    let csv = stdout(&ok(
        &root,
        &[
            "list",
            "--filter",
            "+TODAY",
            "--format",
            "csv",
            "--columns",
            "task,due,project,tags",
        ],
    ));
    let mut lines = csv.lines();
    assert_eq!(lines.next().unwrap(), "TASK,DUE,PROJECT,TAGS");
    let row = lines.next().unwrap();
    assert!(row.starts_with("\"Draft copy, then review\""), "{row}");
    assert!(row.contains("#work"), "{row}");
    assert_eq!(lines.count(), 0);

    let empty = stdout(&ok(
        &root,
        &["list", "--filter", "+OVERDUE", "--format", "csv"],
    ));
    assert_eq!(empty.lines().count(), 1);
    assert_eq!(
        run(&root, &["list", "--format", "xml"]).status.code(),
        Some(2)
    );
}
