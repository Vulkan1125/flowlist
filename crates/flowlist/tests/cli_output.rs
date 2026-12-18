//! The list command's table, TSV and default text shapes.

use std::path::Path;
use std::process::{Command, Output};

use flowlist_core::paths::DataPaths;
use tempfile::TempDir;

fn run(root: &Path, args: &[&str]) -> Output {
    run_env(root, args, &[])
}

fn run_env(root: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_flowlist"));
    command
        .arg("--data-dir")
        .arg(root)
        .env("COLUMNS", "100")
        .args(args);
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().expect("run the flowlist binary")
}

fn seed(root: &Path) {
    run(root, &["project", "add", "Website"]);
    run(root, &["project", "add", "Personal/Errands"]);
    run(
        root,
        &[
            "add",
            "Fix the login redirect loop on the marketing site before the launch",
            "--project",
            "Website",
            "--due",
            "2099-01-01",
            "--estimate",
            "45m",
            "--priority",
            "high",
            "--tag",
            "Work/Client",
        ],
    );
    run(root, &["add", "Buy milk", "--project", "Personal/Errands"]);
}

fn library() -> (TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    std::fs::create_dir_all(&paths.root).unwrap();
    (dir, paths)
}

#[test]
fn the_table_is_aligned_and_fits_the_width() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list", "--format", "table"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("ID"), "{text}");
    assert!(text.contains("TASK"), "{text}");
    assert!(text.contains("TAGS"), "{text}");
    assert!(text.contains('┌'), "the table has a boxed grid: {text}");
    assert!(text.contains('│'), "the table has column rules: {text}");
    assert!(text.contains('└'), "{text}");
    assert!(
        text.contains('…'),
        "the long title should be elided: {text}"
    );
    assert!(!text.contains('\u{1b}'), "piped output carries no colour");
    for line in text.lines() {
        assert!(line.chars().count() <= 100, "line too wide: {line:?}");
    }
}

#[test]
fn tidy_is_an_alias_for_table() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let table = run(&paths.root, &["list", "--format", "table"]).stdout;
    let tidy = run(&paths.root, &["list", "--tidy"]).stdout;
    assert_eq!(table, tidy);
}

#[test]
fn a_pipe_keeps_the_text_list() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        !text.contains("TASK"),
        "the default pipe shape is text: {text}"
    );
    assert!(text.contains("Fix the login redirect"));
}

#[test]
fn tsv_is_tab_separated_and_headed() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list", "--format", "tsv"]);
    let text = String::from_utf8(output.stdout).unwrap();
    let first = text.lines().next().unwrap();
    assert_eq!(first, "ID\tTASK\tDUE\tEST\tPRIORITY\tTAGS");
    assert!(text.lines().any(|line| line.contains("\tBuy milk\t")));
}

#[test]
fn an_unknown_format_fails_loudly() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list", "--format", "yaml"]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("unknown format"), "{error}");
}

#[test]
fn columns_are_chosen_and_ordered() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(
        &paths.root,
        &["list", "--format", "table", "--columns", "task,due"],
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("TASK"), "{text}");
    assert!(text.contains("DUE"), "{text}");
    assert!(
        !text.contains("ID "),
        "the id column was not asked for: {text}"
    );
    assert!(!text.contains("TAGS"), "{text}");
    assert!(
        text.find("TASK").unwrap() < text.find("DUE").unwrap(),
        "columns follow the flag order: {text}"
    );

    let output = run(
        &paths.root,
        &["list", "--format", "table", "--columns", "tags,task"],
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.find("TAGS").unwrap() < text.find("TASK").unwrap(),
        "tags were asked for first: {text}"
    );
}

#[test]
fn the_environment_supplies_the_columns() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run_env(
        &paths.root,
        &["list", "--format", "table"],
        &[("FLOWLIST_TABLE_COLUMNS", "minimal")],
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("TASK") && text.contains("DUE"), "{text}");
    assert!(!text.contains("PRIORITY"), "{text}");
}

#[test]
fn a_table_without_a_task_column_is_refused() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(
        &paths.root,
        &["list", "--format", "table", "--columns", "due,est"],
    );
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("task column"), "{error}");
}

#[test]
fn an_unknown_column_fails() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(
        &paths.root,
        &["list", "--format", "table", "--columns", "bogus"],
    );
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("unknown column"), "{error}");
}

#[test]
fn columns_imply_the_table() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list", "--columns", "task,due"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains('┌'),
        "asking for columns paints the table: {text}"
    );
    assert!(text.contains("DUE"), "{text}");
}

#[test]
fn columns_help_lists_the_names() {
    let (_dir, paths) = library();
    let output = run(&paths.root, &["list", "--columns", "help"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    for name in [
        "id", "task", "project", "tags", "due", "defer", "planned", "est",
    ] {
        assert!(text.contains(name), "{name} missing from: {text}");
    }
    assert!(text.contains("FLOWLIST_TABLE_COLUMNS"), "{text}");
}

#[test]
fn columns_with_the_text_format_are_refused() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(
        &paths.root,
        &["list", "--format", "text", "--columns", "task,due"],
    );
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("needs a table"), "{error}");
}

#[test]
fn ids_only_prints_one_id_per_line() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list", "--ids-only"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    for line in lines {
        assert_eq!(line.chars().count(), 8, "a short id: {line:?}");
        assert!(
            line.chars().all(|ch| ch.is_ascii_alphanumeric()),
            "{line:?}"
        );
    }
}

#[test]
fn count_prints_only_the_number() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list", "--count"]);
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "2");

    let output = run(&paths.root, &["list", "--today", "--count"]);
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), "0");

    let output = run(&paths.root, &["list", "--count", "--json"]);
    assert!(output.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("count json parses");
    assert_eq!(value["count"], 2);
}

#[test]
fn quiet_silences_success_but_not_errors() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let added = run(&paths.root, &["add", "Quiet task", "-q"]);
    assert!(added.status.success());
    assert_eq!(String::from_utf8(added.stdout).unwrap(), "");

    let id = run(&paths.root, &["list", "--ids-only"]).stdout;
    let id = String::from_utf8(id).unwrap();
    let id = id.lines().next().unwrap().to_string();
    let done = run(&paths.root, &["done", &id, "--quiet"]);
    assert!(done.status.success());
    assert_eq!(String::from_utf8(done.stdout).unwrap(), "");

    let failed = run(&paths.root, &["done", "nope", "-q"]);
    assert!(!failed.status.success());
    assert!(!failed.stderr.is_empty(), "errors still reach stderr");
}

#[test]
fn quiet_and_json_are_refused() {
    let (_dir, paths) = library();
    let output = run(&paths.root, &["list", "--quiet", "--json"]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("--quiet"), "{error}");
}

#[test]
fn color_always_paints_even_when_piped() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let plain = run(&paths.root, &["list"]);
    assert!(!String::from_utf8_lossy(&plain.stdout).contains('\u{1b}'));

    let painted = run(&paths.root, &["list", "--color", "always"]);
    let text = String::from_utf8(painted.stdout).unwrap();
    assert!(text.contains('\u{1b}'), "colour was forced: {text:?}");

    let no_color = run_env(
        &paths.root,
        &["list", "--color", "always"],
        &[("NO_COLOR", "1")],
    );
    assert!(
        String::from_utf8(no_color.stdout)
            .unwrap()
            .contains('\u{1b}'),
        "an explicit --color always wins over NO_COLOR"
    );
}

#[test]
fn an_unknown_color_is_refused() {
    let (_dir, paths) = library();
    let output = run(&paths.root, &["list", "--color", "bogus"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unknown color"),
        "{:?}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn text_headings_carry_counts_and_air() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("Website · 1"),
        "the heading has a count: {text}"
    );
    assert!(text.contains("Errands · 1"), "{text}");
    assert!(
        text.contains("\n\nErrands · 1"),
        "a blank line separates the groups: {text:?}"
    );
    assert!(
        !text.ends_with("\n\n"),
        "the list does not end in a blank line: {text:?}"
    );
    assert!(!text.contains('\u{1b}'), "piped output is plain");
}

#[test]
fn tsv_headings_are_marked_and_counted() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list", "--format", "tsv"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("## Website · 1"), "{text}");
    assert!(text.contains("## Errands · 1"), "{text}");
    for line in text.lines().filter(|line| line.starts_with("## ")) {
        assert!(
            !line.contains('\t'),
            "a heading is its own single-field row: {line:?}"
        );
    }
}
