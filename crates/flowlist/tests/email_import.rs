//! Importing an `.eml` message from the command line.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use flowlist_core::paths::DataPaths;
use serde_json::Value;
use tempfile::TempDir;

const MESSAGE: &str = concat!(
    "From: Sam <sam@example.com>\r\n",
    "To: me@example.com\r\n",
    "Subject: Review the proposal\r\n",
    "MIME-Version: 1.0\r\n",
    "Content-Type: multipart/mixed; boundary=\"outer\"\r\n",
    "\r\n",
    "--outer\r\n",
    "Content-Type: text/plain; charset=utf-8\r\n",
    "\r\n",
    "Please review the proposal.\r\n",
    "--outer\r\n",
    "Content-Type: application/pdf; name=\"brief.pdf\"\r\n",
    "Content-Disposition: attachment; filename=\"brief.pdf\"\r\n",
    "Content-Transfer-Encoding: base64\r\n",
    "\r\n",
    "JVBERi0xLjQK\r\n",
    "--outer--\r\n",
);

fn run(root: &Path, args: &[&str]) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(root)
        .args(args)
        .output()
        .expect("run the flowlist binary");
    assert!(
        output.status.success(),
        "flowlist {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn library() -> (TempDir, DataPaths) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    std::fs::create_dir_all(&paths.root).unwrap();
    (dir, paths)
}

fn tasks(root: &Path) -> Vec<Value> {
    let output = run(root, &["list", "--json"]);
    let data: Value = serde_json::from_slice(&output.stdout).expect("list emits JSON");
    data["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().cloned().unwrap_or_default())
        .collect()
}

#[test]
fn an_eml_file_becomes_a_task_with_its_attachment() {
    let (_dir, paths) = library();
    let message = paths.root.join("message.eml");
    std::fs::write(&message, MESSAGE).unwrap();
    run(
        &paths.root,
        &["import", message.to_str().unwrap(), "--json"],
    );

    let tasks = tasks(&paths.root);
    assert_eq!(tasks.len(), 1);
    let task = &tasks[0];
    assert_eq!(task["title"], "Review the proposal");
    assert!(
        task["notes"].as_str().unwrap().contains("Please review"),
        "{}",
        task["notes"]
    );
    let attachments = task["attachments"].as_array().unwrap();
    assert_eq!(attachments.len(), 1);
    let path = Path::new(attachments[0].as_str().unwrap());
    assert!(path.starts_with(paths.root.join("attachments")));
    assert_eq!(std::fs::read(path).unwrap(), b"%PDF-1.4\n");
}

#[test]
fn an_eml_piped_through_stdin_uses_the_same_path() {
    let (_dir, paths) = library();
    let mut child = Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(&paths.root)
        .args(["import", "-", "--format", "eml", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn the flowlist binary");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(MESSAGE.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(tasks(&paths.root).len(), 1);
}

#[test]
fn an_html_only_message_gets_readable_notes() {
    let (_dir, paths) = library();
    let message = paths.root.join("newsletter.eml");
    std::fs::write(
        &message,
        concat!(
            "Subject: Newsletter\r\n",
            "Content-Type: text/html; charset=utf-8\r\n",
            "\r\n",
            "<p>Hello &amp; welcome</p><p>Second line</p>",
        ),
    )
    .unwrap();
    run(&paths.root, &["import", message.to_str().unwrap()]);
    let tasks = tasks(&paths.root);
    let notes = tasks[0]["notes"].as_str().unwrap();
    assert!(notes.contains("Hello & welcome"), "{notes}");
    assert!(notes.contains("Second line"), "{notes}");
    assert!(!notes.contains('<'), "{notes}");
}

#[test]
fn a_file_that_is_not_a_message_fails_loudly() {
    let (_dir, paths) = library();
    let message = paths.root.join("notes.txt");
    std::fs::write(&message, "not an email").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(&paths.root)
        .args(["import", message.to_str().unwrap(), "--format", "eml"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(tasks(&paths.root).is_empty());
}
