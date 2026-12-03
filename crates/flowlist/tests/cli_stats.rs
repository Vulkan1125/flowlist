//! Stats: counts agree with the list filters, bars fit, pipes stay plain.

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
        .env_remove("LANG")
        .env_remove("LC_ALL")
        .env_remove("LC_CTYPE")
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
    for args in [
        &["project", "add", "Website"][..],
        &["project", "add", "Personal/Errands"][..],
    ] {
        assert!(run(root, args).status.success());
    }
    let cases: &[(&str, &[&str])] = &[
        ("Overdue task", &["--project", "Website", "--due", &day(-1)]),
        ("Today one", &["--project", "Website", "--due", &day(0)]),
        ("Today two", &["--project", "Website", "--due", &day(0)]),
        ("Errands task", &["--project", "Personal/Errands"]),
        ("Inbox task", &[]),
    ];
    for (title, flags) in cases {
        let mut args = vec!["add", title, "-q"];
        args.extend_from_slice(flags);
        assert!(run(root, &args).status.success(), "{title}");
    }
}

fn number(text: &str, label: &str) -> usize {
    text.lines()
        .find(|line| line.trim_start().starts_with(label))
        .and_then(|line| line.split_whitespace().last())
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| panic!("no {label} line in:\n{text}"))
}

fn bar_width(text: &str, label: &str) -> usize {
    text.lines()
        .find(|line| line.trim_start().starts_with(label))
        .map(|line| line.chars().filter(|ch| *ch == '#').count())
        .unwrap_or_else(|| panic!("no {label} bar in:\n{text}"))
}

#[test]
fn counts_match_the_list_filters() {
    let (_dir, paths) = library();
    seed(&paths.root);

    let text = stdout(&run(&paths.root, &["stats"]));
    for (label, args) in [
        ("Open tasks", &["list", "--count"][..]),
        ("Overdue", &["list", "--due", "overdue", "--count"][..]),
        ("Due today", &["list", "--due", "today", "--count"][..]),
    ] {
        let listed: usize = stdout(&run(&paths.root, args)).trim().parse().unwrap();
        assert_eq!(number(&text, label), listed, "{label} vs {args:?}");
    }
    let website: usize = stdout(&run(
        &paths.root,
        &["list", "--project", "Website", "--count"],
    ))
    .trim()
    .parse()
    .unwrap();
    let bars = stdout(&run(&paths.root, &["stats", "--bars", "--ascii"]));
    assert_eq!(number(&bars, "Website"), website);
}

#[test]
fn bars_scale_to_the_largest_bucket_and_fit() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let text = stdout(&run(&paths.root, &["stats", "--bars", "--ascii"]));

    let today = bar_width(&text, "Today");
    let overdue = bar_width(&text, "Overdue");
    assert!(today > overdue, "two tasks beat one: {text}");
    assert!(today <= 32, "bars are capped: {text}");
    for line in text.lines() {
        assert!(line.chars().count() <= 100, "line too wide: {line:?}");
        assert!(!line.contains('█'), "ascii was asked for: {line:?}");
    }
}

#[test]
fn piped_output_stays_plain_without_a_flag() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let text = stdout(&run(&paths.root, &["stats"]));
    assert!(text.contains("Open tasks"), "{text}");
    assert!(!text.contains('#'), "no bars when piped: {text}");
    assert!(!text.contains('█'), "{text}");
    assert!(!text.contains("Projects\n"), "no chart section: {text}");
}

#[test]
fn the_table_reuses_the_grid() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let text = stdout(&run(
        &paths.root,
        &["stats", "--format", "table", "--bars", "--ascii"],
    ));
    assert!(text.contains('┌') && text.contains('└'), "{text}");
    assert!(text.contains("METRIC") && text.contains("COUNT") && text.contains("BAR"));
    assert!(text.contains("Website"), "{text}");
    for line in text.lines() {
        assert!(line.chars().count() <= 100, "line too wide: {line:?}");
    }
}

#[test]
fn unicode_bars_follow_the_locale() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let mut command = Command::new(env!("CARGO_BIN_EXE_flowlist"));
    let output = command
        .arg("--data-dir")
        .arg(&paths.root)
        .env("COLUMNS", "100")
        .env("LANG", "en_US.UTF-8")
        .args(["stats", "--bars"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains('█'),
        "block bars under a UTF-8 locale: {text}"
    );
}

#[test]
fn json_keeps_its_shape() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let value: serde_json::Value =
        serde_json::from_slice(&run(&paths.root, &["stats", "--json"]).stdout).unwrap();
    assert!(value.get("open_tasks").is_some(), "{value}");
    assert!(
        value.get("projects").is_none(),
        "json is unchanged: {value}"
    );
    assert!(value.get("bars").is_none(), "{value}");
}

#[test]
fn contradictory_flags_are_refused() {
    let (_dir, paths) = library();
    let output = run(&paths.root, &["stats", "--bars", "--no-bars"]);
    assert_eq!(output.status.code(), Some(2));
    let output = run(&paths.root, &["stats", "--format", "tsv"]);
    assert_eq!(output.status.code(), Some(2));
}
