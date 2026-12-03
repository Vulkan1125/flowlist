//! Reordering projects through the CLI.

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

fn order(root: &Path) -> Vec<String> {
    let output = run(root, &["project", "list", "--json"]);
    assert!(output.status.success(), "{output:?}");
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("project json");
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|project| project["path"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn projects_can_be_moved_to_the_start_and_after_a_sibling() {
    let (_dir, paths) = library();
    for project in ["Alpha", "Beta", "Gamma"] {
        assert!(
            run(&paths.root, &["project", "add", project])
                .status
                .success()
        );
    }
    assert_eq!(order(&paths.root), ["Alpha", "Beta", "Gamma"]);

    assert!(
        run(&paths.root, &["project", "move", "Gamma", "--start"])
            .status
            .success()
    );
    assert_eq!(order(&paths.root), ["Gamma", "Alpha", "Beta"]);

    assert!(
        run(
            &paths.root,
            &["project", "move", "Alpha", "--after", "Beta"]
        )
        .status
        .success()
    );
    assert_eq!(order(&paths.root), ["Gamma", "Beta", "Alpha"]);

    assert!(
        run(
            &paths.root,
            &["project", "move", "Alpha", "--before", "Gamma"]
        )
        .status
        .success()
    );
    assert_eq!(order(&paths.root), ["Alpha", "Gamma", "Beta"]);
}

#[test]
fn a_project_can_move_into_a_folder() {
    let (_dir, paths) = library();
    assert!(
        run(&paths.root, &["project", "add", "Loose"])
            .status
            .success()
    );
    assert!(
        run(&paths.root, &["project", "add", "Work/Deep"])
            .status
            .success()
    );
    assert!(
        run(&paths.root, &["project", "add", "Other"])
            .status
            .success()
    );

    assert!(
        run(&paths.root, &["project", "add", "Work/Target"])
            .status
            .success()
    );
    assert!(
        run(
            &paths.root,
            &["project", "move", "Loose", "--folder", "Work"]
        )
        .status
        .success()
    );
    let paths_now = order(&paths.root);
    assert!(
        paths_now
            .iter()
            .any(|path| path.ends_with("Loose") && path.contains("Work")),
        "{paths_now:?}"
    );
    assert!(!paths_now.contains(&"Loose".to_string()));

    assert!(
        run(
            &paths.root,
            &["project", "move", "Loose", "--folder", "none"]
        )
        .status
        .success()
    );
    assert!(order(&paths.root).contains(&"Loose".to_string()));
}

#[test]
fn contradictory_placements_are_refused() {
    let (_dir, paths) = library();
    for project in ["Alpha", "Beta"] {
        assert!(
            run(&paths.root, &["project", "add", project])
                .status
                .success()
        );
    }
    let output = run(
        &paths.root,
        &[
            "project", "move", "Alpha", "--before", "Beta", "--after", "Beta",
        ],
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}
