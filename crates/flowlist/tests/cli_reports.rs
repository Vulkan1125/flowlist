//! Summary report and CSV output.

use std::path::Path;
use std::process::{Command, Output};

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
        .env("COLUMNS", "120")
        .env_remove("NO_COLOR")
        .env_remove("FLOWLIST_HOME")
        .args(args)
        .output()
        .expect("run flowlist")
}

fn ok(root: &Path, args: &[&str]) -> Output {
    let output = run(root, args);
    assert!(output.status.success(), "{args:?}\n{output:?}");
    output
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn json(root: &Path, args: &[&str]) -> Value {
    let output = ok(root, args);
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("invalid json for {args:?}: {error}\n{}", stdout(&output)))
}

fn add(root: &Path, args: &[&str]) {
    let mut full = vec!["add"];
    full.extend_from_slice(args);
    full.push("-q");
    ok(root, &full);
}

fn seed(root: &Path) {
    ok(root, &["folder", "add", "Work", "-q"]);
    ok(root, &["folder", "add", "Personal", "-q"]);
    ok(
        root,
        &["project", "add", "Website", "--folder", "Work", "-q"],
    );
    ok(
        root,
        &["project", "add", "Home Move", "--folder", "Personal", "-q"],
    );
    add(
        root,
        &["Pay host", "--project", "Website", "--due", "yesterday"],
    );
    add(
        root,
        &[
            "Launch copy",
            "--project",
            "Website",
            "--due",
            "today",
            "--priority",
            "high",
        ],
    );
    add(
        root,
        &["Book van", "--project", "Home Move", "--due", "today"],
    );
    add(root, &["Inbox item"]);
    add(
        root,
        &["Old website fix", "--project", "Website", "--completed"],
    );
    add(root, &["Old inbox fix", "--completed"]);
}

#[test]
fn summary_counts_by_project_folder_and_tag() {
    let (_dir, root) = library();
    seed(&root);

    let by_project = json(&root, &["summary", "--by", "project", "--json"]);
    assert_eq!(by_project["by"], "project");
    assert_eq!(by_project["days"], 30);
    let rows = by_project["rows"].as_array().unwrap();
    let find = |name: &str| rows.iter().find(|row| row["name"] == name).cloned();
    let website = find("Work / Website").expect("website row");
    assert_eq!(website["open"], 2);
    assert_eq!(website["overdue"], 1);
    assert_eq!(website["due_today"], 1);
    assert_eq!(website["completed"], 1);
    assert!(website["avg_urgency"].as_f64().unwrap() > 0.0);
    let home = find("Personal / Home Move").expect("home row");
    assert_eq!(home["open"], 1);
    assert_eq!(home["due_today"], 1);
    let inbox = find("Inbox").expect("inbox row");
    assert_eq!(inbox["open"], 1);
    assert_eq!(inbox["completed"], 1);

    let by_folder = json(&root, &["summary", "--by", "folder", "--json"]);
    let folder_rows = by_folder["rows"].as_array().unwrap();
    let work = folder_rows
        .iter()
        .find(|row| row["name"] == "Work")
        .unwrap();
    assert_eq!(work["open"], 2);
    assert_eq!(work["overdue"], 1);
    assert_eq!(work["completed"], 1);
    let personal = folder_rows
        .iter()
        .find(|row| row["name"] == "Personal")
        .unwrap();
    assert_eq!(personal["open"], 1);
    assert_eq!(personal["due_today"], 1);
    let no_folder = folder_rows
        .iter()
        .find(|row| row["name"] == "No folder")
        .unwrap();
    assert_eq!(no_folder["open"], 1);
    assert_eq!(no_folder["completed"], 1);

    // Tag counts inherit and focus on matching tasks.
    add(
        &root,
        &["Tagged work", "--project", "Website", "--tag", "work"],
    );
    let by_tag = json(&root, &["summary", "--by", "tag", "--json"]);
    let tag_rows = by_tag["rows"].as_array().unwrap();
    let work_tag = tag_rows.iter().find(|row| row["name"] == "work").unwrap();
    assert_eq!(work_tag["open"], 1);
    assert_eq!(work_tag["completed"], 0);
    assert!(tag_rows.iter().any(|row| row["name"] == "(untagged)"));

    // Filter narrows the same reports, and --days narrows completed counts.
    let filtered = json(&root, &["summary", "--filter", "+TODAY", "--json"]);
    let filtered_rows = filtered["rows"].as_array().unwrap();
    assert_eq!(filtered_rows.len(), 2);
    assert!(filtered_rows.iter().all(|row| row["open"] == 1));
    let today_only = json(
        &root,
        &["summary", "--filter", "+TODAY", "--days", "0", "--json"],
    );
    assert_eq!(today_only["rows"][0]["completed"], 0);

    // Text and CSV output carry the same rows.
    let csv = stdout(&ok(
        &root,
        &["summary", "--by", "project", "--format", "csv"],
    ));
    assert!(csv.starts_with("name,open,overdue,due_today,completed,avg_urgency\n"));
    assert!(csv.contains("Work / Website,3,1,1,1,"), "{csv}");
    let text = stdout(&ok(&root, &["summary"]));
    assert!(text.contains("NAME") && text.contains("AVG URG"), "{text}");
    assert!(text.contains("Website"), "{text}");

    // Bad grouping is a usage error.
    assert_eq!(
        run(&root, &["summary", "--by", "mood"]).status.code(),
        Some(2)
    );
}

#[test]
fn list_csv_quotes_commas_and_honours_columns() {
    let (_dir, root) = library();
    add(
        &root,
        &["Draft copy, then review", "--due", "today", "--tag", "work"],
    );
    let csv = stdout(&ok(
        &root,
        &[
            "list",
            "--filter",
            "+TODAY",
            "--format",
            "csv",
            "--columns",
            "task,due,project,tags",
        ],
    ));
    let mut lines = csv.lines();
    assert_eq!(lines.next().unwrap(), "TASK,DUE,PROJECT,TAGS");
    let row = lines.next().unwrap();
    assert!(row.starts_with("\"Draft copy, then review\""), "{row}");
    assert!(row.contains("#work"), "{row}");
    assert_eq!(lines.count(), 0);

    let empty = stdout(&ok(
        &root,
        &["list", "--filter", "+OVERDUE", "--format", "csv"],
    ));
    assert_eq!(empty.lines().count(), 1);
    assert_eq!(
        run(&root, &["list", "--format", "xml"]).status.code(),
        Some(2)
    );
}

fn add_id(root: &Path, args: &[&str]) -> String {
    let mut full = vec!["add"];
    full.extend_from_slice(args);
    full.push("--json");
    json(root, &full)["id"].as_str().unwrap().to_string()
}

#[test]
fn ledger_history_and_burndown_track_lifecycle_and_undo() {
    let (_dir, root) = library();
    let first = add_id(&root, &["First"]);
    let second = add_id(&root, &["Second"]);
    let third = add_id(&root, &["Third"]);

    ok(&root, &["done", &second, "-q"]);
    ok(&root, &["undo", "-q"]);
    ok(&root, &["redo", "-q"]);
    ok(&root, &["remove", &first, "-q"]);
    ok(&root, &["trash", "--restore", &first, "-q"]);
    let _ = third;

    let ledger = json(
        &root,
        &["history", "--by", "day", "--periods", "1", "--json"],
    );
    let point = &ledger["points"][0];
    // Three tasks were created; Second was completed, undone and redone;
    // First was trashed and restored.
    assert_eq!(point["created"], 3);
    assert_eq!(point["completed"], 2);
    assert_eq!(point["reopened"], 1);
    assert_eq!(point["trashed"], 1);
    assert_eq!(point["restored"], 1);
    assert_eq!(point["deleted"], 0);
    assert_eq!(point["open"], 2);

    let file: Value =
        serde_json::from_slice(&std::fs::read(root.join("ledger.json")).unwrap()).unwrap();
    let kinds: Vec<&str> = file["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"created"));
    assert!(kinds.contains(&"completed"));
    assert!(kinds.contains(&"reopened"));
    assert!(kinds.contains(&"trashed"));
    assert!(kinds.contains(&"restored"));
    assert!(
        file["events"]
            .as_array()
            .unwrap()
            .iter()
            .all(|event| event["revision"].as_u64().unwrap() > 0)
    );

    let burndown = json(
        &root,
        &["burndown", "--by", "day", "--periods", "1", "--json"],
    );
    assert_eq!(burndown["points"][0]["open"], 2);
    let text = stdout(&ok(
        &root,
        &["burndown", "--by", "day", "--periods", "1", "--ascii"],
    ));
    assert!(text.contains("Daily Burndown"), "{text}");
    assert!(
        text.contains("Pending 2") && text.contains("Done 1"),
        "{text}"
    );
    assert!(text.contains("Peak open 2"), "{text}");
    let csv = stdout(&ok(
        &root,
        &[
            "history",
            "--by",
            "week",
            "--periods",
            "1",
            "--format",
            "csv",
        ],
    ));
    assert!(
        csv.starts_with("start,end,created,completed,reopened,trashed,restored,deleted,open\n")
    );
    assert!(run(&root, &["history", "--by", "fortnight"]).status.code() == Some(2));

    // Deleting the ledger falls back to bootstrapping from task timestamps.
    std::fs::remove_file(root.join("ledger.json")).unwrap();
    let fallback = json(
        &root,
        &["history", "--by", "day", "--periods", "1", "--json"],
    );
    let point = &fallback["points"][0];
    assert_eq!(point["created"], 3);
    assert_eq!(point["completed"], 1);
    assert_eq!(point["open"], 2);
}

#[test]
fn history_buckets_events_by_local_calendar_day() {
    use chrono::{Duration, Local, TimeZone};

    let (_dir, root) = library();
    // Create an empty library (and data files) without any tasks.
    ok(&root, &["list"]);
    let today = Local::now().date_naive();
    let stamp = |days_ago: i64| {
        let date = today - Duration::days(days_ago);
        Local
            .with_ymd_and_hms(date.year(), date.month(), date.day(), 12, 0, 0)
            .single()
            .unwrap()
            .with_timezone(&chrono::Utc)
            .to_rfc3339()
    };
    use chrono::Datelike;
    let t1 = "01AAAAAAAAAAAAAAAAAAAAAAAA";
    let t2 = "01BBBBBBBBBBBBBBBBBBBBBBBB";
    let events = vec![
        serde_json::json!({"at": stamp(3), "revision": 1, "kind": "created", "task": t1}),
        serde_json::json!({"at": stamp(3), "revision": 1, "kind": "created", "task": t2}),
        serde_json::json!({"at": stamp(2), "revision": 2, "kind": "completed", "task": t1}),
        serde_json::json!({"at": stamp(1), "revision": 3, "kind": "reopened", "task": t1}),
        serde_json::json!({"at": stamp(0), "revision": 4, "kind": "trashed", "task": t2}),
        serde_json::json!({"at": stamp(0), "revision": 5, "kind": "deleted", "task": t1}),
    ];
    std::fs::write(
        root.join("ledger.json"),
        serde_json::to_string_pretty(&serde_json::json!({"schema_version": 1, "events": events}))
            .unwrap(),
    )
    .unwrap();

    let history = json(
        &root,
        &["history", "--by", "day", "--periods", "4", "--json"],
    );
    let points = history["points"].as_array().unwrap();
    assert_eq!(points.len(), 4);
    assert_eq!(points[0]["created"], 2);
    assert_eq!(points[0]["open"], 2);
    assert_eq!(points[1]["completed"], 1);
    assert_eq!(points[1]["open"], 1);
    assert_eq!(points[2]["reopened"], 1);
    assert_eq!(points[2]["open"], 2);
    assert_eq!(points[3]["trashed"], 1);
    assert_eq!(points[3]["deleted"], 1);
    assert_eq!(points[3]["open"], 0);
    // A window after the events still carries the final state.
    let trend = json(
        &root,
        &["burndown", "--by", "day", "--periods", "5", "--json"],
    );
    let opens: Vec<u64> = trend["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| point["open"].as_u64().unwrap())
        .collect();
    assert_eq!(opens, vec![0, 2, 1, 2, 0]);
}

#[test]
fn saved_reports_crud_run_and_survive_export() {
    let (_dir, root) = library();
    seed(&root);

    let summary = json(
        &root,
        &[
            "report",
            "add",
            "Open today",
            "--kind",
            "summary",
            "--by",
            "project",
            "--filter",
            "+TODAY",
            "--description",
            "Only today's work",
            "--json",
        ],
    );
    let summary_id = summary["id"].as_str().unwrap().to_string();
    assert_eq!(summary["kind"]["type"], "summary");
    assert_eq!(summary["kind"]["by"], "project");

    let list = json(
        &root,
        &[
            "report",
            "add",
            "Today list",
            "--kind",
            "list",
            "--filter",
            "+TODAY",
            "--group",
            "none",
            "--sort",
            "priority",
            "--columns",
            "task,project,due,priority",
            "--json",
        ],
    );
    assert_eq!(list["kind"]["type"], "list");
    assert_eq!(list["kind"]["columns"][0], "task");
    let list_id = list["id"].as_str().unwrap().to_string();

    json(
        &root,
        &[
            "report",
            "add",
            "Weekly activity",
            "--kind",
            "history",
            "--by",
            "week",
            "--periods",
            "4",
            "--json",
        ],
    );
    json(
        &root,
        &[
            "report",
            "add",
            "Daily remaining",
            "--kind",
            "burndown",
            "--by",
            "day",
            "--periods",
            "3",
            "--json",
        ],
    );

    // Saved definitions are listed by name and can be run by name or id.
    let listed = json(&root, &["report", "list", "--json"]);
    let names: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|report| report["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        vec![
            "Daily remaining",
            "Open today",
            "Today list",
            "Weekly activity"
        ]
    );

    let ran_summary = json(&root, &["report", "run", "Open today", "--format", "json"]);
    assert_eq!(ran_summary["by"], "project");
    let rows = ran_summary["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row["open"] == 1));

    let short_id = &summary_id[summary_id.len() - 8..];
    let ran_by_id = json(&root, &["report", "run", short_id, "--format", "json"]);
    assert_eq!(ran_by_id["rows"], ran_summary["rows"]);

    let ran_list = json(
        &root,
        &[
            "report",
            "run",
            "Today list",
            "--format",
            "json",
            "--limit",
            "1",
        ],
    );
    assert_eq!(ran_list["columns"][0], "task");
    assert_eq!(ran_list["count"], 1);

    let ran_history = json(
        &root,
        &["report", "run", "Weekly activity", "--format", "json"],
    );
    assert_eq!(ran_history["by"], "week");
    assert_eq!(ran_history["periods"], 4);
    assert_eq!(ran_history["points"].as_array().unwrap().len(), 4);

    let burndown_csv = stdout(&ok(
        &root,
        &["report", "run", "Daily remaining", "--format", "csv"],
    ));
    assert!(
        burndown_csv.starts_with("start,end,open,created,completed,"),
        "{burndown_csv}"
    );
    assert_eq!(burndown_csv.lines().count(), 4);

    // Editing keeps untouched fields; filters and kind fields can be replaced.
    let edited = json(
        &root,
        &[
            "report",
            "edit",
            &list_id,
            "--name",
            "Overdue list",
            "--filter",
            "+OVERDUE",
            "--show-completed",
            "--description",
            "Late work",
            "--json",
        ],
    );
    assert_eq!(edited["name"], "Overdue list");
    assert_eq!(edited["description"], "Late work");
    assert_eq!(edited["kind"]["show_completed"], true);
    assert_eq!(edited["kind"]["group_by"], "none");
    assert_eq!(edited["kind"]["columns"][0], "task");
    let ran_overdue = json(
        &root,
        &["report", "run", "Overdue list", "--format", "json"],
    );
    assert_eq!(ran_overdue["count"], 1);

    // Names are unique regardless of case.
    let duplicate = run(&root, &["report", "add", "open today"]);
    assert!(!duplicate.status.success());

    // Removing a report forgets it and running it again fails.
    let removed = json(&root, &["report", "remove", "Weekly activity", "--json"]);
    assert_eq!(removed["name"], "Weekly activity");
    assert!(
        !run(&root, &["report", "run", "Weekly activity"])
            .status
            .success()
    );
    assert_eq!(
        json(&root, &["report", "list", "--json"])
            .as_array()
            .unwrap()
            .len(),
        3
    );

    // Reports travel with the library through export and import.
    let exported = root.parent().unwrap().join("export.json");
    ok(
        &root,
        &[
            "export",
            "--format",
            "json",
            "-o",
            exported.to_str().unwrap(),
        ],
    );
    let (_other_dir, other) = library();
    ok(
        &other,
        &[
            "import",
            exported.to_str().unwrap(),
            "--format",
            "json",
            "-q",
        ],
    );
    let reimported = json(&other, &["report", "list", "--json"]);
    assert_eq!(
        reimported.as_array().unwrap().len(),
        3,
        "reports should round-trip through JSON export/import"
    );
}

#[test]
fn cli_charts_have_axes_legends_and_started_segments() {
    let (_dir, root) = library();
    let active = add_id(&root, &["Active item"]);
    let done = add_id(&root, &["Done item"]);
    ok(&root, &["start", &active, "-q"]);
    ok(&root, &["stop", &active, "-q"]);
    ok(&root, &["start", &active, "-q"]);
    ok(&root, &["done", &done, "-q"]);

    let ledger: Value =
        serde_json::from_slice(&std::fs::read(root.join("ledger.json")).unwrap()).unwrap();
    let kinds: Vec<&str> = ledger["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"started"), "{kinds:?}");
    assert!(kinds.contains(&"stopped"), "{kinds:?}");

    let burndown = stdout(&ok(
        &root,
        &["burndown", "--by", "day", "--periods", "1", "--ascii"],
    ));
    assert!(burndown.contains("Daily Burndown"), "{burndown}");
    assert!(burndown.contains("Pending 0"), "{burndown}");
    assert!(burndown.contains("Started 1"), "{burndown}");
    assert!(burndown.contains("Done 1"), "{burndown}");
    assert!(
        burndown.contains("++ Started 1") && burndown.contains("## Done 1"),
        "ascii legend carries series glyphs: {burndown}"
    );
    assert!(burndown.contains("Peak open 1"), "{burndown}");
    assert!(
        burndown
            .lines()
            .all(|line| line.chars().count() <= 120 && !line.contains('█')),
        "{burndown}"
    );

    let history = stdout(&ok(
        &root,
        &["history", "--by", "week", "--periods", "2", "--ascii"],
    ));
    assert!(history.contains("History · weekly"), "{history}");
    assert!(history.contains("Created 2 · Completed 1"), "{history}");
    assert!(
        history.contains("C Created 2") && history.contains("D Completed 1"),
        "{history}"
    );
    assert!(history.contains("Open "), "{history}");
    assert!(
        history
            .lines()
            .all(|line| line.chars().count() <= 120 && !line.contains('█')),
        "{history}"
    );

    // Colour is applied when requested even when stdout is a pipe.
    let colored = Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(&root)
        .arg("--color")
        .arg("always")
        .args(["burndown", "--by", "day", "--periods", "1"])
        .output()
        .unwrap();
    let colored = String::from_utf8_lossy(&colored.stdout);
    assert!(
        colored.contains("\x1b[33m"),
        "started is yellow: {colored:?}"
    );
    assert!(colored.contains("\x1b[32m"), "done is green: {colored:?}");

    // The numeric table remains available for scripts and narrow terminals.
    let table = stdout(&ok(
        &root,
        &[
            "burndown",
            "--by",
            "day",
            "--periods",
            "1",
            "--format",
            "table",
        ],
    ));
    assert!(
        table.contains("PERIOD") && table.contains("BURNDOWN"),
        "{table}"
    );
}
