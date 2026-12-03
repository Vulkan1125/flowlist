//! A reader that quits early must end the process quietly, not panic.

use std::io::{BufRead, BufReader, Write};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use flowlist_core::paths::DataPaths;
use tempfile::TempDir;

#[cfg(unix)]
const SIGPIPE: i32 = 13;

fn library() -> (TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    std::fs::create_dir_all(&paths.root).unwrap();
    (dir, paths)
}

fn run_stdin(root: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(root)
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

#[test]
fn a_closed_reader_ends_the_process_quietly() {
    let (_dir, paths) = library();
    // More rows than a pipe buffer holds, so the writer is still going when
    // the reader goes away.
    let outline: String = (0..3000).map(|index| format!("Task {index}\n")).collect();
    let pasted = run_stdin(&paths.root, &["paste", "-q"], &outline);
    assert!(pasted.status.success(), "{pasted:?}");

    let mut child = Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(&paths.root)
        .arg("list")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run the flowlist binary");
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "No project · 3000");
    drop(reader);

    let output = child.wait_with_output().expect("wait for flowlist");
    #[cfg(unix)]
    assert_eq!(
        output.status.signal(),
        Some(SIGPIPE),
        "a closed pipe ends the process with SIGPIPE, not a panic: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    #[cfg(windows)]
    assert_eq!(
        output.status.code(),
        Some(0),
        "a closed pipe ends cleanly on Windows, not with a panic: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains("panicked"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
