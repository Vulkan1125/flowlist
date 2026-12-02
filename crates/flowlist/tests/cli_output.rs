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
            "2026-12-05",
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
    assert!(text.contains('…'), "the long title should be elided: {text}");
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
    assert!(!text.contains("TASK"), "the default pipe shape is text: {text}");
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
    let output = run(&paths.root, &["list", "--format", "table", "--columns", "task,due"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("TASK"), "{text}");
    assert!(text.contains("DUE"), "{text}");
    assert!(!text.contains("ID "), "the id column was not asked for: {text}");
    assert!(!text.contains("TAGS"), "{text}");
    assert!(
        text.find("TASK").unwrap() < text.find("DUE").unwrap(),
        "columns follow the flag order: {text}"
    );

    let output = run(&paths.root, &["list", "--format", "table", "--columns", "tags,task"]);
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
    let output = run(&paths.root, &["list", "--format", "table", "--columns", "due,est"]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("task column"), "{error}");
}

#[test]
fn an_unknown_column_fails() {
    let (_dir, paths) = library();
    seed(&paths.root);
    let output = run(&paths.root, &["list", "--format", "table", "--columns", "bogus"]);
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
    assert!(text.contains('┌'), "asking for columns paints the table: {text}");
    assert!(text.contains("DUE"), "{text}");
}

#[test]
fn columns_help_lists_the_names() {
    let (_dir, paths) = library();
    let output = run(&paths.root, &["list", "--columns", "help"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    for name in ["id", "task", "project", "tags", "due", "defer", "planned", "est"] {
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
