//! `show` / `info`: one task's full detail, text and JSON, plus edge cases.

use std::path::Path;
use std::process::{Command, Output};

use flowlist_core::command::Command as CoreCommand;
use flowlist_core::ids::{ContainerId, TaskId};
use flowlist_core::paths::DataPaths;
use flowlist_core::store::Store;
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
        .env("COLUMNS", "100")
        .env_remove("NO_COLOR")
        .args(args)
        .output()
        .expect("run the flowlist binary")
}

fn ok(root: &Path, args: &[&str]) -> Output {
    let output = run(root, args);
    assert!(output.status.success(), "{args:?}\n{output:?}");
    output
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn json(root: &Path, args: &[&str]) -> Value {
    let output = ok(root, args);
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("invalid json for {args:?}: {error}"))
}

fn seed_rich(root: &Path) -> (String, String) {
    ok(root, &["project", "add", "Flowlist/Android", "-q"]);
    let created = json(
        root,
        &[
            "add",
            "Add vault locking for folders and projects on Android",
            "--project",
            "Flowlist/Android",
            "--note",
            "First line\nSecond line",
            "--tag",
            "feature",
            "--tag",
            "android",
            "--priority",
            "high",
            "--flag",
            "--estimate",
            "1h30m",
            "--due",
            "2099-01-02",
            "--defer",
            "2026-01-01",
            "--planned",
            "2099-01-03",
            "--attach",
            "docs/spec.pdf",
            "--attach",
            "https://example.com/spec",
            "--alerts",
            "due:-15m",
            "--remove-notification",
            "planned",
            "--custom-notification",
            "2099-01-01 09:00",
            "--fullscreen",
            "--json",
        ],
    );
    let id = created["id"].as_str().unwrap().to_string();
    let subtask = json(root, &["add", "Draft plan", "--parent", &id, "--json"]);
    let child_id = subtask["id"].as_str().unwrap().to_string();

    ok(root, &["checklist", "add", &id, "Checklist one", "-q"]);
    ok(root, &["checklist", "add", &id, "Checklist two", "-q"]);
    let items = json(root, &["checklist", "list", &id, "--json"]);
    let item_id = items["items"][0]["id"].as_str().unwrap().to_string();
    ok(root, &["checklist", "set", &id, &item_id, "--done", "-q"]);

    let mut store = Store::open(DataPaths::new(root.to_path_buf())).unwrap();
    let project_id = store
        .db()
        .find_project_by_path("Flowlist/Android")
        .expect("project");
    store
        .execute(CoreCommand::CreateHeading {
            project: project_id.clone(),
            title: "Core parity".into(),
        })
        .unwrap();
    let heading_id = store
        .db()
        .projects
        .get(&project_id)
        .unwrap()
        .headings
        .last()
        .unwrap()
        .id
        .clone();
    store
        .execute(CoreCommand::SetTaskHeading {
            id: TaskId::from_string(id.clone()),
            heading: Some(heading_id),
        })
        .unwrap();
    drop(store);

    (id, child_id)
}

fn short(id: &str) -> &str {
    &id[id.len() - 8..]
}

fn field(label: &str, value: &str) -> String {
    format!("{label:<12} {value}")
}

fn field_line(text: &str, label: &str, needle: &str) -> bool {
    let prefix = format!("{label:<13}");
    text.lines()
        .any(|line| line.starts_with(&prefix) && line.contains(needle))
}

#[test]
fn show_prints_the_full_task_sheet_and_info_is_an_alias() {
    let (_dir, root) = library();
    let (id, child_id) = seed_rich(&root);

    let text = stdout(&run(&root, &["show", &id]));
    assert!(text.contains(&format!("Task · {}", short(&id))), "{text}");
    assert!(
        text.contains("Add vault locking for folders and projects on Android"),
        "{text}"
    );
    assert!(
        text.contains(&field("Status", "Open · Available")),
        "{text}"
    );
    assert!(
        text.contains(&field("Project", "Flowlist / Android › Core parity")),
        "{text}"
    );
    assert!(
        text.contains(&field("Tags", "#android  #feature")),
        "{text}"
    );
    assert!(
        text.contains(&field("Priority", "High · Flagged")),
        "{text}"
    );
    assert!(
        text.contains(&field("Estimate", "1h 30m (90 min)")),
        "{text}"
    );
    assert!(field_line(&text, "Due", "(2099-01-02"), "{text}");
    assert!(field_line(&text, "Defer", "(2026-01-01)"), "{text}");
    assert!(field_line(&text, "Planned", "(2099-01-03)"), "{text}");
    assert!(text.contains(&field("Fullscreen", "On")), "{text}");
    assert!(text.contains(&field("Alerts", "due:-15m")), "{text}");
    assert!(text.contains(&field("Muted", "planned")), "{text}");
    assert!(
        text.contains(&field("Extra alerts", "2099-01-01 09:00")),
        "{text}"
    );
    assert!(
        text.contains("\nNotes\n  First line\n  Second line\n"),
        "{text}"
    );
    assert!(text.contains("Checklist (1/2)"), "{text}");
    assert!(text.contains("  [x] Checklist one"), "{text}");
    assert!(text.contains("  [ ] Checklist two"), "{text}");
    assert!(text.contains("Subtasks (1)"), "{text}");
    assert!(text.contains("Draft plan"), "{text}");
    assert!(text.contains(short(&child_id)), "{text}");
    assert!(text.contains("Attachments (2)"), "{text}");
    assert!(text.contains("  docs/spec.pdf"), "{text}");
    assert!(text.contains("  https://example.com/spec"), "{text}");
    assert!(text.contains(&format!("{:<13}", "Created")), "{text}");
    assert!(text.contains(&format!("{:<13}", "Modified")), "{text}");
    assert!(!text.contains('\u{1b}'), "piped output stays plain: {text}");

    let alias = stdout(&run(&root, &["info", &id]));
    assert_eq!(alias, text, "info is an alias for show");
}

#[test]
fn show_json_carries_derived_fields_and_subtasks() {
    let (_dir, root) = library();
    let (id, child_id) = seed_rich(&root);

    let value = json(&root, &["show", &id, "--json"]);
    assert_eq!(value["id"], id);
    assert_eq!(value["short_id"], short(&id));
    assert_eq!(value["project_path"], "Flowlist / Android");
    assert_eq!(value["heading_title"], "Core parity");
    assert!(value["heading"].is_string(), "{value}");
    assert_eq!(value["availability"], "Available");
    assert_eq!(value["availability_key"], "available");
    assert_eq!(value["blocked_by"], Value::Null);
    assert_eq!(value["parent_title"], Value::Null);
    assert_eq!(value["estimate_min"], json!(90));
    assert_eq!(value["priority_key"], "high");
    assert_eq!(value["flagged"], true);
    assert_eq!(value["fullscreen_reminder"], true);
    assert_eq!(value["alerts_text"], "due:-15m");
    assert_eq!(value["removed_notifications"], json!(["planned"]));
    assert_eq!(value["custom_notifications"], json!(["2099-01-01 09:00"]));
    assert_eq!(value["checklist_completed"], json!(1));
    assert_eq!(value["checklist_total"], json!(2));
    assert_eq!(value["attachments"].as_array().unwrap().len(), 2);
    let subtasks = value["subtasks"].as_array().unwrap();
    assert_eq!(subtasks.len(), 1, "{value}");
    assert_eq!(subtasks[0]["id"], child_id);
    assert_eq!(subtasks[0]["title"], "Draft plan");
    assert_eq!(subtasks[0]["completed"], false);
    assert!(subtasks[0]["availability"].is_string());

    let child = json(&root, &["show", &child_id, "--json"]);
    assert_eq!(child["parent"], id);
    assert_eq!(
        child["parent_title"],
        "Add vault locking for folders and projects on Android"
    );
    let child_text = stdout(&run(&root, &["show", &child_id]));
    assert!(
        child_text.contains(&field(
            "Parent",
            &format!(
                "Add vault locking for folders and projects on Android ({})",
                short(&id)
            )
        )),
        "{child_text}"
    );
}

#[test]
fn show_omits_empty_fields_unless_all_and_respects_no_notes() {
    let (_dir, root) = library();
    let created = json(
        &root,
        &["add", "Buy milk", "--note", "Secret note", "--json"],
    );
    let id = created["id"].as_str().unwrap().to_string();

    let text = stdout(&run(&root, &["show", &id]));
    assert!(
        text.contains(&field("Status", "Open · Available")),
        "{text}"
    );
    assert!(text.contains(&field("Project", "Inbox")), "{text}");
    assert!(text.contains("  Secret note"), "{text}");
    assert!(!text.contains(&field("Due", "")), "{text}");
    assert!(!text.contains(&field("Tags", "")), "{text}");
    assert!(!text.contains("Checklist ("), "{text}");
    assert!(!text.contains("Subtasks ("), "{text}");
    assert!(!text.contains("Attachments ("), "{text}");

    let all = stdout(&run(&root, &["show", &id, "--all"]));
    assert!(all.contains(&field("Due", "—")), "{all}");
    assert!(all.contains(&field("Tags", "—")), "{all}");
    assert!(all.contains(&field("Priority", "—")), "{all}");
    assert!(all.contains(&field("Fullscreen", "Off")), "{all}");
    assert!(all.contains("\nNotes\n  Secret note\n"), "{all}");
    assert!(all.contains("Checklist (0/0)"), "{all}");
    assert!(all.contains("Subtasks (0)"), "{all}");
    assert!(all.contains("Attachments (0)"), "{all}");
    assert!(all.contains(&field("Completed", "—")), "{all}");
    assert!(all.contains(&field("Trashed", "—")), "{all}");

    let no_notes = stdout(&run(&root, &["show", &id, "--no-notes"]));
    assert!(!no_notes.contains("Secret note"), "{no_notes}");
    assert!(!no_notes.contains("\nNotes\n"), "{no_notes}");
    let all_no_notes = stdout(&run(&root, &["show", &id, "--all", "--no-notes"]));
    assert!(!all_no_notes.contains("Secret note"), "{all_no_notes}");
    assert!(!all_no_notes.contains("\nNotes\n"), "{all_no_notes}");
}

#[test]
fn show_reports_blockers_and_keeps_completed_and_trashed_tasks() {
    let (_dir, root) = library();
    let project = json(&root, &["project", "add", "Website", "--json"]);
    let project_id = project["id"].as_str().unwrap().to_string();
    ok(
        &root,
        &["tag", "add", "waiting", "--status", "blocked", "-q"],
    );
    let blocked = json(
        &root,
        &["add", "Waiting on review", "--tag", "waiting", "--json"],
    );
    let blocked_id = blocked["id"].as_str().unwrap().to_string();

    let text = stdout(&run(&root, &["show", &blocked_id]));
    assert!(
        text.contains(&field(
            "Status",
            "Open · Blocked by tag — “waiting” is blocked"
        )),
        "{text}"
    );
    let value = json(&root, &["show", &blocked_id, "--json"]);
    assert_eq!(value["availability_key"], "blocked_by_tag");
    assert_eq!(value["blocked_by"]["kind"], "tag");
    assert_eq!(value["blocked_by"]["name"], "waiting");
    assert_eq!(value["blocked_by"]["path"], "waiting");

    let done = json(&root, &["add", "Done thing", "--json"]);
    let done_id = done["id"].as_str().unwrap().to_string();
    ok(&root, &["done", &done_id, "-q"]);
    let done_text = stdout(&run(&root, &["show", &done_id]));
    assert!(
        done_text.contains(&field("Status", "Completed")),
        "{done_text}"
    );
    assert!(
        done_text
            .lines()
            .any(|line| line.starts_with(&format!("{:<13}", "Completed"))),
        "{done_text}"
    );
    let done_value = json(&root, &["show", &done_id, "--json"]);
    assert_eq!(done_value["availability_key"], "completed");

    let trashed = json(&root, &["add", "Trash me", "--json"]);
    let trashed_id = trashed["id"].as_str().unwrap().to_string();
    ok(&root, &["remove", &trashed_id, "-q"]);
    let trashed_text = stdout(&run(&root, &["show", &trashed_id]));
    assert!(
        trashed_text.contains(&field("Status", "Trashed")),
        "{trashed_text}"
    );
    assert!(
        trashed_text
            .lines()
            .any(|line| line.starts_with(&format!("{:<13}", "Trashed"))),
        "{trashed_text}"
    );
    let trashed_value = json(&root, &["show", &trashed_id, "--json"]);
    assert_eq!(trashed_value["trashed"], true);

    let unknown = run(&root, &["show", "NOPE1234"]);
    assert!(!unknown.status.success());
    assert_eq!(unknown.status.code(), Some(2));
    let error = String::from_utf8_lossy(&unknown.stderr);
    assert!(error.contains("task not found: NOPE1234"), "{error}");

    let wrong_kind = run(&root, &["show", &project_id]);
    assert!(!wrong_kind.status.success());
    let error = String::from_utf8_lossy(&wrong_kind.stderr);
    assert!(error.contains("is a project"), "{error}");
}

#[test]
fn show_hints_unlock_when_locked_items_hide_the_task() {
    let (_dir, root) = library();
    ok(&root, &["project", "add", "Secret", "-q"]);
    let task = json(
        &root,
        &[
            "add",
            "Hidden task about gifts",
            "--project",
            "Secret",
            "--json",
        ],
    );
    let task_id = task["id"].as_str().unwrap().to_string();

    let mut store = Store::open(DataPaths::new(root.clone())).unwrap();
    let project_id = store.db().find_project_by_path("Secret").unwrap();
    let locked = store
        .lock_item(
            ContainerId::Project(project_id),
            Some("correct horse battery"),
        )
        .unwrap();
    assert!(locked.recovery_key.is_some());
    drop(store);

    let output = run(&root, &["show", &task_id]);
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty(), "{output:?}");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("flowlist unlock"), "{error}");
    assert!(!error.contains("Hidden task"), "{error}");

    let json_output = run(&root, &["show", &task_id, "--json"]);
    assert!(!json_output.status.success());
    assert!(json_output.stdout.is_empty(), "{json_output:?}");
}

#[test]
fn contact_phone_round_trips_in_show_edit_and_search() {
    let (_dir, root) = library();
    let created = json(
        &root,
        &[
            "add",
            "Call Ramesh about the GST number",
            "--phone",
            "+91 98765 43210",
            "--contact-name",
            "Ramesh",
            "--json",
        ],
    );
    let id = created["id"].as_str().unwrap().to_string();
    assert_eq!(created["contact"]["name"], "Ramesh");
    assert_eq!(created["contact"]["phone"], "+91 98765 43210");

    let shown = json(&root, &["show", &id, "--json"]);
    assert_eq!(shown["contact"]["phone"], "+91 98765 43210");
    let text = stdout(&run(&root, &["show", &id]));
    assert!(text.contains("Contact"), "{text}");
    assert!(text.contains("Ramesh · +91 98765 43210"), "{text}");

    // Phone search finds the task through the contact snapshot.
    let hits = json(&root, &["search", "98765", "--json"]);
    assert!(
        hits["hits"]
            .as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["id"] == id),
        "{hits}"
    );

    ok(
        &root,
        &[
            "edit",
            &id,
            "--phone",
            "+91 99999 00000",
            "--contact-name",
            "Ramesh Kumar",
            "-q",
        ],
    );
    let edited = json(&root, &["show", &id, "--json"]);
    assert_eq!(edited["contact"]["name"], "Ramesh Kumar");
    assert_eq!(edited["contact"]["phone"], "+91 99999 00000");

    // `--contact-name` alone updates the label while keeping the number.
    ok(&root, &["edit", &id, "--contact-name", "Ramesh", "-q"]);
    let renamed = json(&root, &["show", &id, "--json"]);
    assert_eq!(renamed["contact"]["name"], "Ramesh");
    assert_eq!(renamed["contact"]["phone"], "+91 99999 00000");

    ok(&root, &["edit", &id, "--phone", "none", "-q"]);
    let cleared = json(&root, &["show", &id, "--json"]);
    assert_eq!(cleared["contact"], Value::Null);
}
