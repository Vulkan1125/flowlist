//! The agenda: overdue, due today, planned today.

use std::path::Path;
use std::process::{Command, Output};

use chrono::{Duration, Local};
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

fn day(offset: i64) -> String {
    (Local::now().date_naive() + Duration::days(offset))
        .format("%Y-%m-%d")
        .to_string()
}

fn seed(root: &Path) {
    let cases: [(&str, &[&str]); 5] = [
        ("Overdue thing", &["--due", &day(-1)]),
        ("Due today thing", &["--due", &day(0)]),
        ("Planned thing", &["--planned", &day(0)]),
        ("Both", &["--due", &day(0), "--planned", &day(0)]),
        ("Tomorrow thing", &["--due", &day(1)]),
    ];
    for (title, flags) in cases {
        let mut args = vec!["add", title, "-q"];
        args.extend_from_slice(flags);
        let output = run(root, &args);
        assert!(output.status.success(), "{title}: {output:?}");
    }
}

#[test]
fn groups_in_order_with_counts_and_a_total() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let text = stdout(&run(&paths.root, &["agenda"]));
    let overdue = text.find("Overdue · 1").expect("overdue group");
    let today = text.find("Due today · 2").expect("due-today group");
    let planned = text.find("Planned today · 1").expect("planned group");
    assert!(overdue < today, "{text}");
    assert!(today < planned, "{text}");
    assert!(text.trim_end().ends_with("4 tasks"), "{text}");
    assert!(!text.contains("Tomorrow thing"), "{text}");
}

#[test]
fn a_task_planned_and_due_today_is_listed_once() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let value: serde_json::Value =
        serde_json::from_slice(&run(&paths.root, &["agenda", "--json"]).stdout).unwrap();
    let groups = value["groups"].as_array().unwrap();
    let titles: Vec<&str> = groups
        .iter()
        .map(|group| group["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Overdue", "Due today", "Planned today"]);
    let planned: Vec<&str> = groups[2]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| task["title"].as_str().unwrap())
        .collect();
    assert_eq!(planned, ["Planned thing"]);
    let both = groups
        .iter()
        .flat_map(|group| group["tasks"].as_array().unwrap())
        .filter(|task| task["title"] == "Both")
        .count();
    assert_eq!(both, 1, "the planned copy is dropped: {value}");
}

#[test]
fn hide_overdue_drops_the_first_group() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let text = stdout(&run(&paths.root, &["agenda", "--hide-overdue"]));
    assert!(!text.contains("Overdue"), "{text}");
    assert!(text.contains("Due today · 2"), "{text}");
    assert!(text.trim_end().ends_with("3 tasks"), "{text}");
}

#[test]
fn limit_caps_across_the_groups() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let text = stdout(&run(&paths.root, &["agenda", "--limit", "2"]));
    assert!(text.contains("Overdue · 1"), "{text}");
    assert!(text.contains("Due today · 1"), "{text}");
    assert!(!text.contains("Planned today"), "{text}");
    assert!(text.trim_end().ends_with("2 tasks"), "{text}");
}

#[test]
fn the_table_keeps_the_group_headings() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let text = stdout(&run(&paths.root, &["agenda", "--format", "table"]));
    assert!(text.contains('┌'), "{text}");
    assert!(text.contains("Overdue · 1"), "{text}");
    assert!(text.contains("Due today · 2"), "{text}");
    assert!(text.contains("Planned today · 1"), "{text}");
    for line in text.lines() {
        assert!(line.chars().count() <= 100, "line too wide: {line:?}");
    }
}

#[test]
fn an_empty_agenda_says_so() {
    let (_dir, paths) = library();
    let text = stdout(&run(&paths.root, &["agenda"]));
    assert!(text.contains("Nothing on the agenda"), "{text}");
    let value: serde_json::Value =
        serde_json::from_slice(&run(&paths.root, &["agenda", "--json"]).stdout).unwrap();
    assert!(value["groups"].as_array().unwrap().is_empty());
}
