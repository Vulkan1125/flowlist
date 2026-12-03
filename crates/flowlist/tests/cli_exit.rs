//! Exit codes: 2 for a bad request, 1 for a broken library, 0 for success.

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
        .args(args)
        .output()
        .expect("run the flowlist binary")
}

fn run_env(root: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_flowlist"));
    command.arg("--data-dir").arg(root).args(args);
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().expect("run the flowlist binary")
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap_or(-1)
}

#[test]
fn bad_requests_exit_two_with_one_line() {
    let (_dir, paths) = library();
    let cases: &[&[&str]] = &[
        &["add", ""],
        &["add", "X", "--due", "nonsense"],
        &["done", "nope"],
        &["edit", "nope", "--title", "Y"],
        &["list", "--format", "bogus"],
        &["list", "--columns", "bogus"],
    ];
    for args in cases {
        let output = run(&paths.root, args);
        assert_eq!(code(&output), 2, "{args:?}: {output:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            error.lines().count(),
            1,
            "{args:?} should say one line: {error:?}"
        );
        assert!(error.starts_with("error: "), "{args:?}: {error:?}");
    }
}

#[test]
fn a_broken_library_exits_one() {
    let dir = tempfile::tempdir().unwrap();
    let not_a_directory = dir.path().join("library");
    std::fs::write(&not_a_directory, "in the way").unwrap();
    let output = run(&not_a_directory, &["list"]);
    assert_eq!(code(&output), 1, "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("i/o error"),
        "{output:?}"
    );
}

#[test]
fn success_is_zero() {
    let (_dir, paths) = library();
    assert_eq!(code(&run(&paths.root, &["add", "Fine task", "-q"])), 0);
    assert_eq!(code(&run(&paths.root, &["list", "--count"])), 0);
    assert_eq!(code(&run(&paths.root, &["done", "nope"])), 2);
}

#[test]
fn a_backtrace_setting_does_not_change_the_output() {
    let (_dir, paths) = library();
    let output = run_env(&paths.root, &["add", ""], &[("RUST_BACKTRACE", "1")]);
    assert_eq!(code(&output), 2);
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(error.lines().count(), 1, "{error:?}");
    assert!(!error.contains("backtrace"), "{error:?}");
    assert!(!error.contains("panicked"), "{error:?}");
}
