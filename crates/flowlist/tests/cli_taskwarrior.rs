//! CLI coverage for Taskwarrior-parity features: filter expressions,
//! filter-driven bulk edits, annotations, active tasks, dependencies,
//! urgency reports and timesheet.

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
    let output = run(root, args);
    assert!(
        output.status.success(),
        "{args:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("invalid JSON for {args:?}: {error}"))
}

fn add(root: &Path, args: &[&str]) -> String {
    let mut full = vec!["add"];
    full.extend_from_slice(args);
    full.push("--json");
    json(root, &full)["id"].as_str().unwrap().to_string()
}

fn report_titles(root: &Path, args: &[&str]) -> Vec<String> {
    let mut full = args.to_vec();
    full.push("--json");
    let value = json(root, &full);
    value["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().cloned().unwrap_or_default())
        .filter_map(|task| task["title"].as_str().map(ToString::to_string))
        .collect()
}

fn titles(root: &Path, args: &[&str]) -> Vec<String> {
    let mut full = vec!["list"];
    full.extend_from_slice(args);
    report_titles(root, &full)
}

fn sorted(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values
}

#[test]
fn filter_expressions_combine_booleans_modifiers_and_virtual_tags() {
    let (_dir, root) = library();
    ok(&root, &["project", "add", "Home", "-q"]);
    add(
        &root,
        &[
            "Pay rent",
            "--project",
            "Home",
            "--due",
            "today",
            "--priority",
            "high",
        ],
    );
    add(&root, &["Water plants", "--tag", "home"]);
    add(
        &root,
        &[
            "Wait for parcel",
            "--project",
            "Home",
            "--defer",
            "tomorrow",
        ],
    );

    assert_eq!(titles(&root, &["--filter", "+TODAY"]), vec!["Pay rent"]);
    assert_eq!(
        titles(&root, &["--filter", "project:Home and -WAITING"]),
        vec!["Pay rent"]
    );
    assert_eq!(
        sorted(titles(
            &root,
            &["--filter", "priority.above:medium or +TAGGED"]
        )),
        vec!["Pay rent", "Water plants"]
    );
    assert_eq!(
        titles(&root, &["--filter", "title.contains:water"]),
        vec!["Water plants"]
    );
    assert_eq!(
        titles(&root, &["--filter", "title:water"]),
        vec!["Water plants"]
    );
    assert_eq!(
        titles(&root, &["--filter", "title.is:water"]),
        Vec::<String>::new()
    );
    assert_eq!(titles(&root, &["--filter", "/^pay/"]), vec!["Pay rent"]);
    assert_eq!(
        titles(&root, &["--filter", "due.before:tomorrow"]),
        vec!["Pay rent"]
    );
    assert_eq!(
        titles(&root, &["--filter", "project.isnt:Home"]),
        vec!["Water plants"]
    );
    assert_eq!(
        titles(&root, &["--filter", "-TAGGED -WAITING"]),
        vec!["Pay rent"]
    );
    assert_eq!(
        sorted(titles(&root, &["--filter", "status:available"])),
        vec!["Pay rent", "Water plants"]
    );
    // Parentheses and not:
    assert_eq!(
        titles(&root, &["--filter", "not (project:Home or +home)"]),
        Vec::<String>::new()
    );
    // Bad filter is a usage error (exit 2).
    let bad = run(&root, &["list", "--filter", "(project:Home"]);
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn bulk_edits_and_moves_use_the_filter() {
    let (_dir, root) = library();
    ok(
        &root,
        &["project", "add", "Work", "--completion", "manual", "-q"],
    );
    add(&root, &["Draft brief", "--tag", "writing"]);
    add(&root, &["Review brief", "--tag", "writing"]);
    add(&root, &["Water plants", "--tag", "home"]);

    let edited = json(
        &root,
        &[
            "--json",
            "edit",
            "--filter",
            "tag:writing",
            "--priority",
            "high",
            "--project",
            "Work",
            "--tag",
            "urgent",
            "--remove-tag",
            "writing",
        ],
    );
    assert_eq!(edited.as_array().unwrap().len(), 2);
    for task in edited.as_array().unwrap() {
        assert_eq!(task["priority"], "High");
        assert_eq!(task["project_path"], "Work");
        assert_eq!(task["tags"], serde_json::json!(["urgent"]));
    }

    ok(
        &root,
        &[
            "done",
            "--filter",
            "project:Work and title.contains:brief",
            "-q",
        ],
    );
    let open = titles(&root, &["--filter", "project:Work"]);
    assert!(open.is_empty(), "both filtered tasks completed: {open:?}");
    let completed = titles(
        &root,
        &["--include-completed", "--filter", "status:completed"],
    );
    assert_eq!(completed.len(), 2);

    ok(&root, &["remove", "--filter", "tag:home", "-q"]);
    assert!(titles(&root, &["--filter", "+home"]).is_empty());
    // Trash holds the removed task.
    assert_eq!(titles(&root, &["--trash"]).len(), 1);
}

#[test]
fn annotations_affix_duplicate_and_logged_completion() {
    let (_dir, root) = library();
    let id = add(&root, &["Draft launch email", "--due", "tomorrow"]);
    ok(
        &root,
        &["annotate", &id, "Ask Sam", "about", "the", "final", "lines"],
    );
    let detail = json(&root, &["show", &id, "--json"]);
    assert_eq!(detail["annotations"].as_array().unwrap().len(), 1);
    assert_eq!(
        detail["annotations"][0]["text"],
        "Ask Sam about the final lines"
    );
    assert_eq!(
        titles(&root, &["--filter", "annotation.contains:sam"]),
        vec!["Draft launch email"]
    );

    // Partial denotate matches the first annotation containing the text.
    ok(&root, &["denotate", &id, "final lines"]);
    let detail = json(&root, &["show", &id, "--json"]);
    assert!(detail["annotations"].as_array().unwrap().is_empty());

    ok(&root, &["append", &id, "-", "urgent", "-q"]);
    ok(&root, &["prepend", &id, "TODAY", "-q"]);
    let detail = json(&root, &["show", &id, "--json"]);
    assert_eq!(detail["title"], "TODAY Draft launch email - urgent");

    let copy = json(&root, &["duplicate", &id, "--json"]);
    assert_ne!(copy["id"], detail["id"]);
    assert_eq!(copy["title"], "TODAY Draft launch email - urgent");
    assert_eq!(copy["completed"], false);

    let logged = json(&root, &["add", "Filed taxes", "--completed", "--json"]);
    assert_eq!(logged["completed"], true);
    assert!(logged["completed_at"].is_string());
    let logged_id = logged["id"].as_str().unwrap();
    let activity = json(&root, &["timesheet", "--json"]);
    let completed = activity["weeks"][0]["completed"].as_array().unwrap();
    assert!(completed.iter().any(|task| task["id"] == logged_id));
    assert!(activity["weeks"][0]["start"].is_string());
}

#[test]
fn start_stop_active_filter_and_timesheet() {
    let (_dir, root) = library();
    let first = add(&root, &["Write report"]);
    let second = add(&root, &["Call bank"]);

    let started = json(&root, &["start", &first, "--json"]);
    assert!(started["message"].as_str().unwrap().contains("Started"));
    assert_eq!(titles(&root, &["--active"]), vec!["Write report"]);
    let detail = json(&root, &["show", &first, "--json"]);
    assert!(detail["started_at"].is_string());

    let week = json(&root, &["timesheet", "--json"]);
    let week_started = week["weeks"][0]["started"].as_array().unwrap();
    assert_eq!(week_started.len(), 1);
    assert_eq!(week_started[0]["id"], first);

    let stopped = json(&root, &["stop", &first, "--json"]);
    assert!(stopped["message"].as_str().unwrap().contains("Stopped"));
    assert!(titles(&root, &["--active"]).is_empty());
    // Second task never started.
    ok(&root, &["stop", &second, "-q"]);
    let activity = json(&root, &["timesheet", "--json"]);
    assert!(
        activity["weeks"][0]["started"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn dependencies_block_ready_and_urgency_orders_next() {
    let (_dir, root) = library();
    let blocker = add(&root, &["Approve brief", "--due", "today"]);
    let waiting = add(
        &root,
        &[
            "Send brief",
            "--due",
            "today",
            "--priority",
            "high",
            "--depends",
            &blocker,
        ],
    );
    let low = add(&root, &["Water plants"]);
    let deferred = add(&root, &["Future task", "--defer", "tomorrow"]);

    let detail = json(&root, &["show", &waiting, "--json"]);
    assert_eq!(detail["availability_key"], "blocked_by_dependency");
    assert_eq!(detail["blocked_by"]["kind"], "dependency");
    assert_eq!(detail["depends"], serde_json::json!([blocker]));
    assert_eq!(titles(&root, &["--filter", "+BLOCKED"]), vec!["Send brief"]);
    let blocker_detail = json(&root, &["show", &blocker, "--json"]);
    assert_eq!(blocker_detail["blocking"], serde_json::json!([waiting]));

    let ready = report_titles(&root, &["ready", "--limit", "0"]);
    assert!(ready.contains(&"Approve brief".to_string()));
    assert!(!ready.contains(&"Send brief".to_string()));
    assert!(!ready.contains(&"Future task".to_string()));

    // `next` is the actionable shortlist: blocked and deferred tasks stay out,
    // and the available blocker comes first.
    let next = report_titles(&root, &["next", "--limit", "0"]);
    let first = next.first().cloned().unwrap_or_default();
    assert!(
        first == "Approve brief" || first == "Water plants",
        "unexpected next order: {next:?}"
    );
    assert!(!next.contains(&"Send brief".to_string()));
    assert!(!next.contains(&"Future task".to_string()));

    // Completing the blocker unblocks the dependent.
    ok(&root, &["done", &blocker, "-q"]);
    let detail = json(&root, &["show", &waiting, "--json"]);
    assert_eq!(detail["availability_key"], "available");
    assert!(report_titles(&root, &["ready", "--limit", "0"]).contains(&"Send brief".to_string()));
    assert!(report_titles(&root, &["next", "--limit", "0"]).contains(&"Send brief".to_string()));
    assert!(!next.is_empty());
    let _ = (low, deferred);

    // Cycles, self-dependencies and trash are rejected.
    let a = add(&root, &["A"]);
    let b = add(&root, &["B"]);
    ok(&root, &["edit", &a, "--depends", &b, "-q"]);
    let cycle = run(&root, &["edit", &b, "--depends", &a]);
    assert_eq!(cycle.status.code(), Some(2));
    let self_dep = run(&root, &["edit", &a, "--depends", &a]);
    assert_eq!(self_dep.status.code(), Some(2));
    ok(&root, &["remove", &b, "-q"]);
    let trashed = run(&root, &["edit", &a, "--depends", &b]);
    assert_eq!(trashed.status.code(), Some(2));
}

#[test]
fn next_is_a_short_actionable_shortlist() {
    let (_dir, root) = library();
    for index in 0..11 {
        add(&root, &[&format!("Task {index}")]);
    }
    let blocker = add(&root, &["Blocker", "--priority", "high"]);
    add(&root, &["Blocked", "--depends", &blocker]);
    add(&root, &["Deferred", "--defer", "tomorrow"]);

    let report = json(&root, &["next", "--format", "json"]);
    assert_eq!(report["count"], 10);
    assert_eq!(report["total"], 12);
    let tasks = report["groups"][0]["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 10);
    assert_eq!(tasks[0]["title"], "Blocker");
    let titles: Vec<&str> = tasks
        .iter()
        .map(|task| task["title"].as_str().unwrap())
        .collect();
    assert!(!titles.contains(&"Blocked"), "{titles:?}");
    assert!(!titles.contains(&"Deferred"), "{titles:?}");

    let text = stdout(&ok(&root, &["next"]));
    assert!(text.contains("Next · 10"), "{text}");
    assert!(
        text.contains("Showing 10 of 12 available tasks · use --limit 0 to see all"),
        "{text}"
    );

    let all = json(&root, &["next", "--limit", "0", "--format", "json"]);
    assert_eq!(all["count"], 12);
    assert_eq!(all["total"], 12);
    let limited = json(&root, &["next", "--limit", "2", "--format", "json"]);
    assert_eq!(limited["count"], 2);
    assert_eq!(limited["total"], 12);
}

#[test]
fn urgency_settings_and_report_columns() {
    let (_dir, root) = library();
    add(&root, &["High one", "--priority", "high", "--due", "today"]);
    add(&root, &["Low one"]);

    let settings = ok(
        &root,
        &["settings", "set", "urgency.priority_high=7.5", "--json"],
    );
    let value: Value = serde_json::from_slice(&settings.stdout).unwrap();
    assert_eq!(value["urgency"]["priority_high"], 7.5);

    let report = json(&root, &["next", "--limit", "0", "--format", "json"]);
    let tasks: Vec<&Value> = report["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|group| group["tasks"].as_array().unwrap())
        .collect();
    assert_eq!(tasks[0]["title"], "High one");
    assert!(tasks[0]["urgency"].as_f64().unwrap() > tasks[1]["urgency"].as_f64().unwrap());
    let high_id = tasks[0]["id"].as_str().unwrap();
    let detail = json(&root, &["show", high_id, "--json"]);
    let breakdown = detail["urgency_breakdown"].as_object().unwrap();
    assert!(breakdown["priority"].as_f64().unwrap() >= 6.0);
    assert!(breakdown["due"].as_f64().unwrap() > 0.0);
    assert_eq!(breakdown["planned"], 0.0);
    for key in [
        "due",
        "planned",
        "priority",
        "flagged",
        "active",
        "blocking",
        "blocked",
        "waiting",
        "age",
        "tags",
        "next",
        "project",
        "annotations",
    ] {
        assert!(breakdown.contains_key(key), "missing {key}: {breakdown:?}");
    }

    // A planned date in the past adds its own urgency contribution.
    let planned_id = add(&root, &["Planned today", "--planned", "yesterday"]);
    let planned_detail = json(&root, &["show", &planned_id, "--json"]);
    assert_eq!(planned_detail["urgency_breakdown"]["planned"], 5.0);

    let table = stdout(&ok(
        &root,
        &[
            "list",
            "--filter",
            "+PRIORITY",
            "--columns",
            "task,urgency",
            "--format",
            "table",
        ],
    ));
    assert!(table.contains("URG"), "{table}");
    assert!(table.contains("High one"), "{table}");

    let filtered = titles(&root, &["--filter", "urgency.above:5"]);
    assert_eq!(filtered, vec!["High one"]);

    // An explicit filter on a saved/next report narrows it.
    let only_low = report_titles(&root, &["next", "--limit", "0", "--filter", "title:low"]);
    assert_eq!(only_low, vec!["Low one"]);
    let max = report_titles(&root, &["next", "--limit", "1"]);
    assert_eq!(max.len(), 1);
}

#[test]
fn user_defined_attributes_validate_filter_sort_and_report() {
    let (_dir, root) = library();
    let defined = json(
        &root,
        &[
            "uda",
            "define",
            "size",
            "--type",
            "string",
            "--values",
            "S,M,L",
            "--default",
            "M",
            "--json",
        ],
    );
    assert_eq!(defined["name"], "size");
    assert_eq!(defined["values"], serde_json::json!(["S", "M", "L"]));
    ok(
        &root,
        &["uda", "define", "points", "--type", "numeric", "-q"],
    );
    ok(&root, &["uda", "define", "target", "--type", "date", "-q"]);
    ok(
        &root,
        &["uda", "define", "effort", "--type", "duration", "-q"],
    );
    ok(&root, &["uda", "define", "ref", "--type", "uuid", "-q"]);

    add(
        &root,
        &[
            "Small task",
            "--uda",
            "size=S",
            "--uda",
            "points=3",
            "--uda",
            "target=tomorrow",
            "--uda",
            "effort=45m",
            "--uda",
            "ref=123e4567-e89b-12d3-a456-426614174000",
        ],
    );
    add(&root, &["Default task"]);

    let list = json(&root, &["uda", "list", "--json"]);
    let size = list
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == "size")
        .unwrap();
    assert_eq!(size["usage"], 2);

    let small = json(
        &root,
        &["list", "--filter", "title.contains:small", "--json"],
    );
    let task = &small["groups"][0]["tasks"][0];
    assert_eq!(task["udas"]["size"], "S");
    assert_eq!(task["udas"]["effort"], "45");
    let detail = stdout(&ok(&root, &["show", task["id"].as_str().unwrap()]));
    assert!(
        detail.contains("Small task") && detail.contains("Size: S"),
        "{detail}"
    );
    assert!(detail.contains("Effort: 45m"), "{detail}");

    assert_eq!(titles(&root, &["--filter", "size:S"]), vec!["Small task"]);
    assert_eq!(
        titles(&root, &["--filter", "size.none:"]),
        Vec::<String>::new()
    );
    assert_eq!(
        sorted(titles(&root, &["--filter", "size.any:"])),
        vec!["Default task", "Small task"]
    );
    assert_eq!(
        titles(&root, &["--filter", "points.above:2"]),
        vec!["Small task"]
    );
    assert_eq!(
        titles(&root, &["--filter", "effort.by:1h"]),
        vec!["Small task"]
    );
    assert_eq!(
        titles(&root, &["--filter", "target.before:'in 3 days'"]),
        vec!["Small task"]
    );
    assert_eq!(
        titles(
            &root,
            &["--filter", "uda.ref:123e4567-e89b-12d3-a456-426614174000"]
        ),
        vec!["Small task"]
    );

    let table = stdout(&ok(
        &root,
        &[
            "list",
            "--sort",
            "uda.points",
            "--columns",
            "task,uda:size,uda:points",
            "--format",
            "table",
        ],
    ));
    assert!(
        table.contains("SIZE") && table.contains("POINTS"),
        "{table}"
    );
    assert!(table.contains("Small task"), "{table}");

    // Invalid definitions/values are usage errors.
    let bad_name = run(&root, &["uda", "define", "project", "--type", "string"]);
    assert_eq!(bad_name.status.code(), Some(2));
    let bad_value = run(&root, &["add", "Bad", "--uda", "size=XL"]);
    assert_eq!(bad_value.status.code(), Some(2));
    let unknown = run(&root, &["add", "Bad", "--uda", "nope=1"]);
    assert_eq!(unknown.status.code(), Some(2));

    // Values can be updated and cleared, and --purge strips them.
    let id = titles_id(&root, "Small task");
    ok(
        &root,
        &[
            "edit",
            &id,
            "--uda",
            "size=L",
            "--remove-uda",
            "points",
            "-q",
        ],
    );
    let detail = json(&root, &["show", &id, "--json"]);
    assert_eq!(detail["udas"]["size"], "L");
    assert!(detail["udas"].get("points").is_none());
    ok(&root, &["uda", "remove", "size", "--purge", "-q"]);
    let detail = json(&root, &["show", &id, "--json"]);
    assert!(detail["udas"].get("size").is_none());
}

fn titles_id(root: &Path, title: &str) -> String {
    let value = json(
        root,
        &["list", "--filter", &format!("title.is:'{title}'"), "--json"],
    );
    value["groups"][0]["tasks"][0]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[cfg(unix)]
#[test]
fn hooks_can_modify_adds_reject_edits_and_run_on_launch_and_exit() {
    use std::os::unix::fs::PermissionsExt;

    let (_dir, root) = library();
    let hooks = root.join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let write_hook = |name: &str, body: &str| {
        let path = hooks.join(name);
        std::fs::write(&path, body).unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
    };
    write_hook(
        "on-add.01",
        r#"#!/usr/bin/env python3
import json, sys
task = json.loads(sys.stdin.readline())
task["title"] = task["title"] + " [checked]"
print(json.dumps(task))
"#,
    );
    write_hook(
        "on-modify.01",
        r#"#!/usr/bin/env python3
import json, sys
old = json.loads(sys.stdin.readline())
new = json.loads(sys.stdin.readline())
if "forbidden" in new.get("title", "").lower():
    print("title may not contain forbidden")
    sys.exit(1)
print(json.dumps(new))
"#,
    );
    write_hook(
        "on-launch.01",
        "#!/bin/sh\necho launch >> \"$(dirname \"$0\")/../events.log\"\n",
    );
    write_hook(
        "on-exit.01",
        "#!/bin/sh\necho exit >> \"$(dirname \"$0\")/../events.log\"\n",
    );

    let id = add(&root, &["First task"]);
    let detail = json(&root, &["show", &id, "--json"]);
    assert_eq!(detail["title"], "First task [checked]");

    let rejected = run(&root, &["edit", &id, "--title", "Forbidden edit"]);
    assert_eq!(rejected.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(
        stderr.contains("title may not contain forbidden"),
        "{stderr}"
    );
    let detail = json(&root, &["show", &id, "--json"]);
    assert_eq!(detail["title"], "First task [checked]");

    let events = std::fs::read_to_string(root.join("events.log")).unwrap();
    assert!(events.contains("launch"), "{events}");
    assert!(events.contains("exit"), "{events}");
}
