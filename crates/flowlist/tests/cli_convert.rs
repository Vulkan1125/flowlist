//! `flowlist convert`: promote an inbox task into a project and carry its
//! dates, reminders, notes, attachments and subtasks across.

use std::path::Path;
use std::process::{Command, Output};

use chrono::{NaiveDate, NaiveTime};
use flowlist_core::command::{Command as CoreCommand, NewTask};
use flowlist_core::model::{AlertEvent, DefaultNotification, TaskAlert};
use flowlist_core::paths::DataPaths;
use flowlist_core::store::Store;
use flowlist_core::time::Stamp;
use serde_json::{Value, json};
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
        .args(args)
        .output()
        .expect("run the flowlist binary")
}

fn json(root: &Path, args: &[&str]) -> Value {
    let output = run(root, args);
    assert!(output.status.success(), "{args:?}\n{output:?}");
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("invalid json for {args:?}: {error}"))
}

#[test]
fn convert_cli_promotes_inbox_task_with_dates_and_reminders() {
    let (_dir, root) = library();
    let day = NaiveDate::from_ymd_opt(2027, 2, 3).unwrap();
    let mut store = Store::open(DataPaths::new(&root)).unwrap();
    let mut task = NewTask::new("Launch the site");
    task.notes = "Ship notes".to_string();
    task.planned = Some(Stamp::date_only(day));
    task.due = Some(Stamp::date_only(day + chrono::Duration::days(1)));
    task.flagged = true;
    task.fullscreen_reminder = true;
    task.alerts = vec![TaskAlert::new(AlertEvent::Due, -15)];
    task.removed_notifications
        .insert(DefaultNotification::Planned);
    task.custom_notifications = vec![Stamp::on(day, NaiveTime::from_hms_opt(9, 30, 0).unwrap())];
    let created = store
        .execute(CoreCommand::CreateTask(task))
        .unwrap()
        .created
        .first()
        .cloned()
        .unwrap();
    let task_id = store.db().resolve_task(&created).unwrap();
    let mut child = NewTask::new("Write copy");
    child.parent = Some(task_id.clone());
    store.execute(CoreCommand::CreateTask(child)).unwrap();

    let project = json(&root, &["convert", task_id.as_str(), "--json"]);
    assert_eq!(project["name"], "Launch the site");
    assert_eq!(project["notes"], "Ship notes");
    assert_eq!(project["planned"], "2027-02-03");
    assert_eq!(project["due"], "2027-02-04");
    assert_eq!(project["flagged"], true);
    assert_eq!(project["fullscreen_reminder"], true);
    assert_eq!(project["alerts_text"], "due:-15m");
    assert_eq!(project["removed_notifications"], json!(["planned"]));
    assert_eq!(project["custom_notifications"], json!(["2027-02-03 09:30"]));
    assert_eq!(project["total_tasks"], 1);

    let inbox = json(&root, &["list", "--inbox", "--json"]);
    assert!(
        !inbox["groups"].to_string().contains("Launch the site"),
        "the promoted task no longer appears in Inbox: {inbox}"
    );
}
