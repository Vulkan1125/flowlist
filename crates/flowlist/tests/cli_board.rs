//! `flowlist board`: board/column/card CLI through the shared core.

use std::path::Path;
use std::process::{Command, Output};

use flowlist_core::paths::DataPaths;
use flowlist_core::store::Store;
use serde_json::Value;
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

fn ok(root: &Path, args: &[&str]) -> Output {
    let output = run(root, args);
    assert!(output.status.success(), "{args:?}\n{output:?}");
    output
}

fn json(root: &Path, args: &[&str]) -> Value {
    let output = ok(root, args);
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("invalid json for {args:?}: {error}"))
}

#[test]
fn board_cli_crud_columns_move_wip_done_and_undo() {
    let (_dir, root) = library();
    ok(&root, &["project", "add", "Android"]);
    ok(&root, &["add", "Fix sync ::Android"]);
    ok(&root, &["add", "Write docs ::Android"]);
    ok(&root, &["add", "Home chore"]);

    let board = json(
        &root,
        &[
            "board",
            "add",
            "Android App",
            "--filter",
            "project:Android",
            "--columns",
            "Backlog,Doing,Done",
            "--swimlane",
            "priority",
            "--card-fields",
            "project,tags,due,priority",
            "--json",
        ],
    );
    assert_eq!(board["name"], "Android App");
    assert_eq!(board["columns"].as_array().unwrap().len(), 3);
    assert_eq!(board["columns"][2]["kind"], "done");
    assert_eq!(board["card_count"], 2);
    let board_id = board["id"].as_str().unwrap().to_string();
    let backlog_id = board["columns"][0]["id"].as_str().unwrap().to_string();
    let doing_id = board["columns"][1]["id"].as_str().unwrap().to_string();
    let done_id = board["columns"][2]["id"].as_str().unwrap().to_string();
    let fix_id = board["columns"][0]["cards"][0]["task_id"]
        .as_str()
        .unwrap()
        .to_string();
    let docs_id = board["columns"][0]["cards"][1]["task_id"]
        .as_str()
        .unwrap()
        .to_string();

    // Text show lists the columns and default cards.
    let shown = String::from_utf8(ok(&root, &["board", "show", "Android App"]).stdout).unwrap();
    assert!(shown.contains("Android App"), "{shown}");
    assert!(shown.contains("Backlog"), "{shown}");
    assert!(shown.contains("Fix sync"), "{shown}");
    assert!(!shown.contains("Home chore"), "{shown}");

    // Edit column WIP/policy, move, and verify WIP blocking + --force.
    ok(
        &root,
        &[
            "board",
            "column",
            "edit",
            "Android App",
            "Doing",
            "--wip",
            "1",
            "--wip-policy",
            "block",
        ],
    );
    let moved = json(
        &root,
        &[
            "board",
            "move",
            "Android App",
            &fix_id,
            "Doing",
            "--top",
            "--json",
        ],
    );
    assert!(moved["message"].as_str().unwrap().contains("Fix sync"));
    let teal = json(
        &root,
        &[
            "board",
            "card-color",
            "Android App",
            &fix_id,
            "teal",
            "--json",
        ],
    );
    assert_eq!(teal["board"]["columns"][1]["cards"][0]["color"], "teal");
    let shown_colour =
        String::from_utf8(ok(&root, &["board", "show", "Android App"]).stdout).unwrap();
    assert!(shown_colour.contains("color:teal"), "{shown_colour}");
    let invalid_colour = run(
        &root,
        &["board", "card-color", "Android App", &fix_id, "chartreuse"],
    );
    assert!(!invalid_colour.status.success());
    let invalid_stderr = String::from_utf8_lossy(&invalid_colour.stderr);
    assert!(
        invalid_stderr.contains("unknown colour"),
        "{invalid_stderr}"
    );
    let blocked = run(
        &root,
        &[
            "board",
            "move",
            "Android App",
            &docs_id,
            "Doing",
            "--bottom",
        ],
    );
    assert!(!blocked.status.success(), "{blocked:?}");
    let stderr = String::from_utf8_lossy(&blocked.stderr);
    assert!(stderr.contains("WIP limit"), "{stderr}");
    ok(
        &root,
        &[
            "board",
            "move",
            "Android App",
            &docs_id,
            "Doing",
            "--bottom",
            "--force",
        ],
    );
    let view = json(&root, &["--json", "board", "show", "Android App"]);
    assert_eq!(view["columns"][1]["count"], 2);
    assert_eq!(view["columns"][1]["over_wip"], true);
    let hex = json(
        &root,
        &[
            "board",
            "card-color",
            "Android App",
            &docs_id,
            "#ff8800",
            "--json",
        ],
    );
    assert_eq!(hex["board"]["columns"][1]["cards"][1]["color"], "#FF8800");
    let cleared = json(
        &root,
        &[
            "board",
            "card-color",
            "Android App",
            &docs_id,
            "none",
            "--json",
        ],
    );
    assert!(cleared["board"]["columns"][1]["cards"][1]["color"].is_null());

    // Moving into Done completes the task; moving out reopens it.
    ok(&root, &["board", "move", "Android App", &fix_id, "Done"]);
    let store = Store::open(DataPaths::new(root.clone())).unwrap();
    let task_id = store.db().resolve_task(&fix_id).unwrap();
    assert!(store.db().tasks[&task_id].completed);
    let done_view = json(
        &root,
        &["--json", "board", "show", "Android App", "--column", "Done"],
    );
    assert_eq!(done_view["columns"].as_array().unwrap().len(), 1);
    assert_eq!(done_view["columns"][0]["count"], 1);

    ok(&root, &["board", "move", "Android App", &fix_id, "Backlog"]);
    let store = Store::open(DataPaths::new(root.clone())).unwrap();
    assert!(!store.db().tasks[&task_id].completed);

    // Add a card directly into a column. Matching tasks keep filter
    // membership; a non-matching quick-entry card becomes a manual card.
    let before_tasks = store.db().tasks.len();
    let added = json(
        &root,
        &[
            "--json",
            "board",
            "add-task",
            "Android App",
            "Backlog",
            "New board card ::Android",
        ],
    );
    assert_eq!(added["title"], "New board card");
    assert!(added["project_path"].as_str().unwrap().contains("Android"));
    let outside = json(
        &root,
        &[
            "--json",
            "board",
            "add-task",
            "Android App",
            "Backlog",
            "Outside card",
        ],
    );
    assert_eq!(outside["title"], "Outside card");
    let store = Store::open(DataPaths::new(root.clone())).unwrap();
    assert_eq!(store.db().tasks.len(), before_tasks + 2);
    let view = json(&root, &["--json", "board", "show", "Android App"]);
    let manual_card = view["columns"][0]["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["title"] == "Outside card")
        .expect("outside card is placed explicitly");
    assert_eq!(manual_card["manual"], true);
    let outside_id = outside["id"].as_str().unwrap();
    ok(&root, &["board", "remove-task", "Android App", outside_id]);

    // Add an existing Inbox task directly to the board, then remove it.
    let inbox = json(&root, &["--json", "add", "Inbox errand"]);
    let inbox_id = inbox["id"].as_str().unwrap();
    let added_existing = json(
        &root,
        &[
            "--json",
            "board",
            "add-tasks",
            "Android App",
            "Backlog",
            inbox_id,
        ],
    );
    let existing_card = added_existing["board"]["columns"][0]["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["title"] == "Inbox errand")
        .expect("existing task added to board");
    assert_eq!(existing_card["manual"], true);
    ok(&root, &["board", "remove-task", "Android App", inbox_id]);
    let view = json(&root, &["--json", "board", "show", "Android App"]);
    assert!(
        !view["columns"][0]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|card| card["title"] == "Inbox errand")
    );

    // Column add/reorder/edit/remove with --move-to.
    let added_col = json(
        &root,
        &[
            "--json",
            "board",
            "column",
            "add",
            "Android App",
            "Review",
            "--before",
            "Done",
            "--wip",
            "2",
            "--wip-policy",
            "warn",
            "--column-color",
            "teal",
        ],
    );
    let cols: Vec<&str> = added_col["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|column| column["name"].as_str().unwrap())
        .collect();
    assert_eq!(cols, vec!["Backlog", "Doing", "Review", "Done"]);
    ok(
        &root,
        &[
            "board",
            "column",
            "move",
            "Android App",
            "Review",
            "--start",
        ],
    );
    let reordered = json(&root, &["--json", "board", "show", "Android App"]);
    assert_eq!(reordered["columns"][0]["name"], "Review");
    let remove_without_target = run(
        &root,
        &["board", "column", "remove", "Android App", "Doing"],
    );
    assert!(!remove_without_target.status.success());
    ok(
        &root,
        &[
            "board",
            "column",
            "remove",
            "Android App",
            "Doing",
            "--move-to",
            "Backlog",
        ],
    );

    // Editing board metadata and filter via CLI.
    let edited = json(
        &root,
        &[
            "--json",
            "board",
            "edit",
            "Android App",
            "--description",
            "Android sprint",
            "--swimlane",
            "none",
            "--card-fields",
            "none",
            "--archive",
        ],
    );
    assert_eq!(edited["description"], "Android sprint");
    assert_eq!(edited["archived"], true);
    assert!(edited["swimlane_by"].is_null());
    assert_eq!(edited["card_fields"].as_array().unwrap().len(), 0);
    let default_list = String::from_utf8(ok(&root, &["board", "list"]).stdout).unwrap();
    assert!(default_list.contains("No boards"), "{default_list}");
    let all_list = String::from_utf8(ok(&root, &["board", "list", "--all"]).stdout).unwrap();
    assert!(all_list.contains("Android App"), "{all_list}");

    // Remove explicit placement: matching card returns to the default column.
    ok(&root, &["board", "remove-task", "Android App", &docs_id]);
    let view = json(&root, &["--json", "board", "show", "Android App"]);
    let backlog = view["columns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|column| column["name"] == "Backlog")
        .unwrap();
    assert_eq!(backlog["count"], 2, "{view}");

    // Undo restores the placement.
    ok(&root, &["undo", "-q"]);
    let view = json(&root, &["--json", "board", "show", "Android App"]);
    let backlog = view["columns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|column| column["name"] == "Backlog")
        .unwrap();
    assert_eq!(backlog["count"], 3, "{view}");

    // Column edit clears WIP with none.
    ok(
        &root,
        &[
            "board",
            "column",
            "edit",
            "Android App",
            "Backlog",
            "--wip",
            "3",
        ],
    );
    let cleared = json(
        &root,
        &[
            "--json",
            "board",
            "column",
            "edit",
            "Android App",
            "Backlog",
            "--wip",
            "none",
        ],
    );
    let backlog = cleared["columns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|column| column["id"] == backlog_id)
        .unwrap();
    assert!(backlog["wip_limit"].is_null());

    // Delete board via short id or name.
    let deleted = json(&root, &["--json", "board", "remove", "Android App"]);
    assert_eq!(deleted["deleted"], board_id);
    let _ = done_id;
}

#[test]
fn board_add_auto_detects_done_column_and_rejects_duplicate_names() {
    let (_dir, root) = library();
    let board = json(
        &root,
        &[
            "board",
            "add",
            "Sprint",
            "--columns",
            "Todo,Complete",
            "--json",
        ],
    );
    assert_eq!(board["columns"][1]["kind"], "done");
    let duplicate = run(&root, &["board", "add", "sprint"]);
    assert!(!duplicate.status.success());
    let error = String::from_utf8_lossy(&duplicate.stderr);
    assert!(error.contains("already exists"), "{error}");

    let explicit_none = json(
        &root,
        &[
            "board",
            "add",
            "No Done",
            "--columns",
            "Todo,Doing",
            "--done-column",
            "none",
            "--json",
        ],
    );
    assert!(
        explicit_none["columns"]
            .as_array()
            .unwrap()
            .iter()
            .all(|column| column["kind"] == "normal")
    );
}
