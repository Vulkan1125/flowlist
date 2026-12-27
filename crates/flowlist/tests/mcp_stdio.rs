//! End-to-end MCP stdio protocol and tool coverage.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use flowlist_core::paths::DataPaths;
use serde_json::{Value, json};
use tempfile::TempDir;

struct Mcp {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

fn library() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::new(dir.path().join("library"));
    std::fs::create_dir_all(&paths.root).unwrap();
    (dir, paths.root)
}

impl Mcp {
    fn start(root: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_flowlist"))
            .arg("--data-dir")
            .arg(root)
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start flowlist mcp");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            stdin: Some(stdin),
            stdout,
            next_id: 0,
        }
    }

    fn send(&mut self, value: &Value) {
        let stdin = self.stdin.as_mut().unwrap();
        writeln!(stdin, "{}", serde_json::to_string(value).unwrap()).unwrap();
        stdin.flush().unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        let bytes = self.stdout.read_line(&mut line).unwrap();
        assert!(bytes > 0, "MCP server closed stdout");
        serde_json::from_str(&line)
            .unwrap_or_else(|error| panic!("bad JSON line {line:?}: {error}"))
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        let response = self.read();
        assert_eq!(response["id"], id, "{response}");
        response
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(&json!({"jsonrpc":"2.0","method":method,"params":params}));
    }

    fn tool_response(&mut self, name: &str, args: Value) -> Value {
        self.request("tools/call", json!({"name": name, "arguments": args}))["result"].clone()
    }

    fn tool(&mut self, name: &str, args: Value) -> Value {
        let result = self.tool_response(name, args);
        assert_ne!(result["isError"], true, "{name}: {result}");
        result["structuredContent"].clone()
    }

    fn tool_error(&mut self, name: &str, args: Value) -> String {
        let result = self.tool_response(name, args);
        assert_eq!(result["isError"], true, "{name} should fail: {result}");
        result["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    fn shutdown(&mut self) {
        let response = self.request("shutdown", json!({}));
        assert!(response.get("result").is_some(), "{response}");
        self.stdin = None;
        let status = self.child.wait().unwrap();
        assert!(status.success(), "server exited with {status}");
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn cli(root: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_flowlist"))
        .arg("--data-dir")
        .arg(root)
        .args(args)
        .output()
        .expect("run flowlist cli");
    assert!(
        output.status.success(),
        "{args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap_or(Value::Null)
}

#[test]
fn legacy_stdio_lifecycle_errors_resources_and_shutdown() {
    let (_dir, root) = library();
    let mut mcp = Mcp::start(&root);

    // A broken JSON line returns a parse error without killing the server.
    {
        let stdin = mcp.stdin.as_mut().unwrap();
        writeln!(stdin, "{{not json").unwrap();
        stdin.flush().unwrap();
    }
    let parse = mcp.read();
    assert_eq!(parse["error"]["code"], -32700, "{parse}");

    let init = mcp.request(
        "initialize",
        json!({
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "qa", "version": "1"},
        }),
    );
    assert_eq!(init["result"]["protocolVersion"], "2025-11-25", "{init}");
    assert_eq!(init["result"]["serverInfo"]["name"], "flowlist");
    assert_eq!(
        init["result"]["capabilities"]["tools"]["listChanged"],
        false
    );

    // Notifications produce no response: the next line is the ping reply.
    mcp.notify("notifications/initialized", json!({}));
    let ping = mcp.request("ping", json!({}));
    assert_eq!(ping["result"], json!({}));

    let tools = mcp.request("tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    for expected in [
        "capture",
        "add_task",
        "update_task",
        "list_tasks",
        "search_archive",
        "add_tasks_to_board",
        "add_cards_to_board",
        "move_folder",
        "sync_compact_store",
    ] {
        assert!(
            names.contains(&expected),
            "missing tool {expected}: {names:?}"
        );
    }
    for tool in tools["result"]["tools"].as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{tool}");
    }

    let resources = mcp.request("resources/list", json!({}));
    let resource = &resources["result"]["resources"][0];
    assert_eq!(resource["uri"], "flowlist://library/summary");
    let read = mcp.request(
        "resources/read",
        json!({"uri": "flowlist://library/summary"}),
    );
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    let summary: Value = serde_json::from_str(text).unwrap();
    assert!(summary["counts"]["open_tasks"].is_number(), "{summary}");
    assert!(summary["review"].is_array(), "{summary}");

    let missing = mcp.request("does/not/exist", json!({}));
    assert_eq!(missing["error"]["code"], -32601, "{missing}");
    let bad_resource = mcp.request("resources/read", json!({"uri": "flowlist://missing"}));
    assert_eq!(bad_resource["error"]["code"], -32000, "{bad_resource}");

    let error = mcp.tool_error("no_such_tool", json!({}));
    assert!(error.contains("unknown tool"), "{error}");
    let error = mcp.tool_error("add_task", json!({}));
    assert!(error.contains("missing required argument"), "{error}");
    let error = mcp.tool_error("list_tasks", json!({"view": "inbx"}));
    assert!(error.contains("unknown view"), "{error}");

    mcp.shutdown();
}

#[test]
fn modern_discover_and_cache_hints() {
    let (_dir, root) = library();
    let mut mcp = Mcp::start(&root);
    let meta = json!({"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}});
    let discover = mcp.request("server/discover", meta.clone());
    assert_eq!(discover["result"]["resultType"], "complete", "{discover}");
    assert_eq!(discover["result"]["ttlMs"], 0, "{discover}");
    assert_eq!(discover["result"]["cacheScope"], "private", "{discover}");
    assert!(
        discover["result"]["supportedVersions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|version| version == "2026-07-28")
    );
    let tools = mcp.request("tools/list", meta);
    assert_eq!(tools["result"]["resultType"], "complete", "{tools}");
    assert_eq!(tools["result"]["ttlMs"], 0, "{tools}");
    mcp.shutdown();
}

#[test]
fn quick_capture_update_listing_settings_tags_and_projects() {
    let (_dir, root) = library();
    // Seed a UDA through the CLI so MCP sorting by uda.<name> can be exercised.
    cli(
        &root,
        &[
            "uda", "define", "size", "--type", "string", "--values", "S,M,L", "-q",
        ],
    );
    let mut mcp = Mcp::start(&root);

    // Defaults are applied to quick capture and explicit fields.
    let settings = mcp.tool(
        "update_settings",
        json!({
            "default_due_time": "17:00",
            "default_defer_time": "08:15",
            "default_custom_notification_time": "08:30",
            "forecast_due_counts": true,
        }),
    );
    assert_eq!(settings["default_due_time"], "17:00");
    assert_eq!(settings["default_custom_notification_time"], "08:30");

    let captured = mcp.tool(
        "capture",
        json!({
            "title": "Buy milk #Errands ::Work/Home due:2099-01-04 defer:2099-01-02 ! @1 est:30m // remember the oats",
            "custom_notifications": ["2099-01-03"],
            "udas": {"size": "L"},
        }),
    );
    assert_eq!(captured["title"], "Buy milk", "{captured}");
    assert_eq!(captured["notes"], "remember the oats");
    assert_eq!(captured["project_path"], "Work / Home");
    assert_eq!(captured["tags"], json!(["Errands"]));
    assert_eq!(captured["flagged"], true);
    assert_eq!(captured["priority_key"], "high");
    assert_eq!(captured["estimate_min"], 30);
    assert_eq!(captured["due"], "2099-01-04 17:00");
    assert_eq!(captured["defer"], "2099-01-02 08:15");
    assert_eq!(
        captured["custom_notifications"],
        json!(["2099-01-03 08:30"])
    );
    let first_id = captured["id"].as_str().unwrap().to_string();

    let alias = mcp.tool("add_task", json!({"title": "Plain #Home", "notes": "n"}));
    assert_eq!(alias["title"], "Plain");
    assert_eq!(alias["tags"], json!(["Home"]));
    let second_id = alias["id"].as_str().unwrap().to_string();
    mcp.tool(
        "add_task",
        json!({"title": "Inbox flagged", "flagged": true}),
    );
    mcp.tool(
        "add_task",
        json!({"title": "UDA sorted", "udas": {"size": "S"}}),
    );

    // update_task resolves projects/parents and clears null fields.
    let updated = mcp.tool(
        "update_task",
        json!({
            "id": first_id,
            "project": "Work/Home",
            "custom_notifications": null,
            "title": "Renamed",
        }),
    );
    assert_eq!(updated["title"], "Renamed");
    assert_eq!(updated["project_path"], "Work / Home");
    assert_eq!(updated["custom_notifications"], json!([]));
    let parented = mcp.tool("update_task", json!({"id": first_id, "parent": second_id}));
    assert_eq!(parented["parent"], second_id);
    let error = mcp.tool_error(
        "update_task",
        json!({"id": first_id, "project": "Work/Home", "parent": second_id}),
    );
    assert!(error.contains("project or parent"), "{error}");
    let cleared = mcp.tool(
        "update_task",
        json!({"id": first_id, "project": null, "parent": "none"}),
    );
    assert!(cleared["parent"].is_null(), "{cleared}");
    assert!(cleared["project_path"].is_null(), "{cleared}");
    let error = mcp.tool_error(
        "update_task",
        json!({"id": first_id, "project": "Missing/Project"}),
    );
    assert!(error.contains("project not found"), "{error}");
    let error = mcp.tool_error(
        "update_task",
        json!({"id": first_id, "title": "Should not stick", "step_mode": "bogus"}),
    );
    assert!(error.contains("unknown step_mode"), "{error}");
    let unchanged = mcp.tool("get_task", json!({"id": first_id}));
    assert_eq!(
        unchanged["title"], "Renamed",
        "invalid step_mode must be atomic"
    );

    // update_project applies kind and sequential together; create_project
    // supports a Folder/Project path and archived.
    let project = mcp.tool("create_project", json!({"name": "Work/Child"}));
    assert_eq!(project["path"], "Work / Child");
    assert_eq!(project["archived"], false);
    let project_id = project["id"].as_str().unwrap().to_string();
    let patched = mcp.tool(
        "update_project",
        json!({"id": project_id, "kind": "parallel", "sequential": true}),
    );
    assert_eq!(patched["sequential"], true, "{patched}");
    let archived = mcp.tool(
        "create_project",
        json!({"name": "Archived", "archived": true}),
    );
    assert_eq!(archived["archived"], true, "{archived}");
    let open = mcp.tool("list_projects", json!({}));
    assert!(
        !open["projects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "Archived"),
        "{open}"
    );
    let all = mcp.tool("list_projects", json!({"include_closed": true}));
    assert!(
        all["projects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["name"] == "Archived"),
        "{all}"
    );
    let error = mcp.tool_error("create_project", json!({"name": "A/B", "folder": "C"}));
    assert!(error.contains("not both"), "{error}");

    // list_tasks filters built-in views, custom perspectives and uda sorts.
    let perspective = mcp.tool(
        "create_perspective",
        json!({
            "name": "Flagged view",
            "filter": {"type":"condition","condition":{"type":"flagged","value":true}},
            "group_by": "none",
        }),
    );
    assert_eq!(perspective["group_by"], "none");
    let by_name = mcp.tool("list_tasks", json!({"perspective": "Flagged view"}));
    assert!(by_name["count"].as_u64().unwrap() >= 2, "{by_name}");
    let filtered = mcp.tool("list_tasks", json!({"view": "inbox", "flagged": true}));
    assert!(filtered["count"].as_u64().unwrap() >= 1, "{filtered}");
    let sorted = mcp.tool(
        "list_tasks",
        json!({"inbox": true, "sort": "uda.size", "group": "none"}),
    );
    assert!(sorted["count"].as_u64().unwrap() >= 1, "{sorted}");

    // Tags: half a location fails without creating the chain; null clears parent.
    let error = mcp.tool_error("create_tag", json!({"path": "Leak/Child", "lat": 1.0}));
    assert!(error.contains("lat and lon"), "{error}");
    let tags = mcp.tool("list_tags", json!({}));
    assert!(
        !tags["tags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tag| tag["path"] == "Leak/Child"),
        "invalid tag creation leaked intermediate tags: {tags}"
    );
    let tag = mcp.tool(
        "create_tag",
        json!({"path": "Parent", "status": "available"}),
    );
    let parent_tag = tag["id"].as_str().unwrap().to_string();
    let child = mcp.tool("create_tag", json!({"path": "Parent/Child"}));
    let child_id = child["id"].as_str().unwrap().to_string();
    let rooted = mcp.tool("update_tag", json!({"id": child_id, "parent": null}));
    assert!(rooted["parent"].is_null(), "{rooted}");
    assert_eq!(rooted["path"], "Child");
    let _ = parent_tag;

    // Folder moves accept null to move to the root.
    let folder = mcp.tool("create_folder", json!({"path": "Top/Nested"}));
    let folder_id = folder["id"].as_str().unwrap().to_string();
    let moved = mcp.tool("move_folder", json!({"id": folder_id, "parent": null}));
    assert_eq!(moved["path"], "Nested", "{moved}");

    // Perspective icon null clears; settings validate keys and clear optional fields.
    let icon = mcp.tool(
        "create_perspective",
        json!({"name": "Iconic", "icon": "star"}),
    );
    assert!(
        icon["icon"].is_object() || icon["icon"].is_string(),
        "{icon}"
    );
    let cleared_icon = mcp.tool(
        "update_perspective",
        json!({"id": icon["id"], "icon": null}),
    );
    assert!(cleared_icon["icon"].is_null(), "{cleared_icon}");
    let error = mcp.tool_error("update_settings", json!({"trash_retention_day": 30}));
    assert!(error.contains("unknown setting"), "{error}");
    let settings = mcp.tool(
        "update_settings",
        json!({
            "nearby_map_provider": "maptiler",
            "current_location_name": "Home base",
            "home_tag": "Parent",
            "urgency": {"due": 1.5},
        }),
    );
    assert_eq!(settings["nearby_map_provider"], "maptiler");
    assert_eq!(settings["current_location_name"], "Home base");
    assert_eq!(settings["home_tag"], "Parent");
    assert_eq!(settings["urgency"]["due"], 1.5);
    let cleared = mcp.tool(
        "update_settings",
        json!({"current_location_name": null, "home_tag": null}),
    );
    assert!(cleared["current_location_name"].is_null());
    assert!(cleared["home_tag"].is_null());

    // Sync rejects HTTPS-only credentials alongside a file store.
    let store = root.parent().unwrap().join("sync-store");
    let error = mcp.tool_error(
        "sync_status",
        json!({"store": store.display().to_string(), "token": "secret"}),
    );
    assert!(error.contains("require url"), "{error}");

    mcp.shutdown();
}

#[test]
fn checklist_moves_boards_reports_archive_sync_and_undo_tools() {
    let (_dir, root) = library();
    let mut mcp = Mcp::start(&root);

    let task = mcp.tool("capture", json!({"title": "Main task"}));
    let task_id = task["id"].as_str().unwrap().to_string();
    let other = mcp.tool("capture", json!({"title": "Other task"}));
    let other_id = other["id"].as_str().unwrap().to_string();

    let annotated = mcp.tool(
        "annotate_task",
        json!({"id": task_id, "text": "first note"}),
    );
    assert_eq!(annotated["annotations"].as_array().unwrap().len(), 1);
    let denotated = mcp.tool("denotate_task", json!({"id": task_id, "text": "first"}));
    assert_eq!(denotated["annotations"].as_array().unwrap().len(), 0);
    let started = mcp.tool("start_task", json!({"id": task_id}));
    assert!(started["started_at"].is_string());
    let stopped = mcp.tool("stop_task", json!({"id": task_id}));
    assert!(stopped["started_at"].is_null());

    let item = mcp.tool(
        "add_checklist_item",
        json!({"id": task_id, "title": "Step one"}),
    );
    assert_eq!(item["task"]["checklist_total"], 1, "{item}");
    let item_id = item["task"]["checklist"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let checked = mcp.tool(
        "update_checklist_item",
        json!({"id": task_id, "item": item_id, "completed": true}),
    );
    assert_eq!(checked["checklist_completed"], 1);
    let second = mcp.tool(
        "add_checklist_item",
        json!({"id": task_id, "title": "Step two"}),
    );
    let second_id = second["task"]["checklist"][1]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let moved = mcp.tool(
        "move_checklist_item",
        json!({"id": task_id, "item": second_id, "to": 0}),
    );
    assert_eq!(moved["checklist"][0]["title"], "Step two");
    let removed = mcp.tool(
        "delete_checklist_item",
        json!({"id": task_id, "item": second_id}),
    );
    assert_eq!(removed["checklist"].as_array().unwrap().len(), 1);
    let checklist = mcp.tool("list_checklist", json!({"id": task_id}));
    assert_eq!(checklist["total"], 1);

    let duplicate = mcp.tool("duplicate_task", json!({"id": task_id}));
    assert_ne!(duplicate["id"], task_id);

    // move_task conflict validation and normal moves.
    let error = mcp.tool_error(
        "move_task",
        json!({"id": task_id, "inbox": true, "parent": other_id}),
    );
    assert!(error.contains("exactly one destination"), "{error}");
    let project = mcp.tool("create_project", json!({"name": "Move target"}));
    let moved = mcp.tool(
        "move_task",
        json!({"id": task_id, "project": "Move target"}),
    );
    assert_eq!(moved["project_path"], "Move target");
    let tagged = mcp.tool(
        "set_task_tags",
        json!({"id": task_id, "add": ["Review/Now"], "remove": []}),
    );
    assert!(
        tagged["tasks"][0]["tags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tag| tag == "Review / Now"),
        "{tagged}"
    );

    // Conversions, trash round-trip and purge.
    let converted = mcp.tool("convert_task_to_project", json!({"id": other_id}));
    assert_eq!(converted["name"], "Other task");
    let doomed = mcp.tool("capture", json!({"title": "Doomed"}));
    let doomed_id = doomed["id"].as_str().unwrap().to_string();
    let deleted = mcp.tool("delete_task", json!({"id": doomed_id}));
    assert_eq!(deleted["deleted"], doomed_id);
    let restored = mcp.tool("restore_tasks", json!({"ids": [doomed_id]}));
    assert_eq!(restored["restored"][0], doomed_id);
    mcp.tool("delete_task", json!({"id": doomed_id}));
    let purged = mcp.tool("purge_tasks", json!({"ids": [doomed_id]}));
    assert_eq!(purged["purged"], json!([doomed_id]));

    // Boards: create, columns, cards, colour, remove, update, delete.
    let board = mcp.tool(
        "create_board",
        json!({"name": "QA Board", "columns": ["Todo", "Done"]}),
    );
    let board_id = board["id"].as_str().unwrap().to_string();
    let columns = board["columns"].as_array().unwrap();
    let todo = columns[0]["name"].as_str().unwrap().to_string();
    let done = columns[1]["name"].as_str().unwrap().to_string();
    let card = mcp.tool(
        "move_card",
        json!({"board": board_id, "task": task_id, "column": "Todo"}),
    );
    assert!(
        card["board"]["columns"][0]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|card| card["task_id"] == task_id.as_str()),
        "{card}"
    );
    let colored = mcp.tool(
        "set_card_color",
        json!({"board": board_id, "task": task_id, "color": "red"}),
    );
    assert!(
        colored["board"]["columns"][0]["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|card| card["task_id"] == task_id.as_str() && card["color"] == "red"),
        "{colored}"
    );
    let added = mcp.tool(
        "add_cards_to_board",
        json!({"board": board_id, "column": "Done", "ids": [task_id]}),
    );
    assert_eq!(added["board"]["id"], board_id);
    let removed = mcp.tool("remove_card", json!({"board": board_id, "task": task_id}));
    assert_eq!(removed["board"]["id"], board_id);
    let col = mcp.tool(
        "add_board_column",
        json!({"board": board_id, "name": "Doing"}),
    );
    let doing = col["columns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|column| column["name"] == "Doing")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let edited_col = mcp.tool(
        "update_board_column",
        json!({"board": board_id, "column": doing, "wip_limit": 2}),
    );
    assert!(
        edited_col["columns"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["wip_limit"] == 2)
    );
    let moved_col = mcp.tool(
        "move_board_column",
        json!({"board": board_id, "column": doing, "before": done}),
    );
    assert!(moved_col["columns"][1]["name"] == "Doing", "{moved_col}");
    let removed_col = mcp.tool(
        "remove_board_column",
        json!({"board": board_id, "column": doing, "move_to": todo}),
    );
    assert!(
        !removed_col["board"]["columns"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["name"] == "Doing"),
        "{removed_col}"
    );
    let updated_board = mcp.tool(
        "update_board",
        json!({"id": board_id, "description": "QA", "archived": true}),
    );
    assert_eq!(updated_board["archived"], true);
    let listed = mcp.tool("list_boards", json!({"include_archived": true}));
    assert!(
        listed["boards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["id"] == board_id)
    );
    let shown = mcp.tool("show_board", json!({"board": board_id}));
    assert_eq!(shown["id"], board_id);
    mcp.tool("delete_board", json!({"board": board_id}));

    // Reports, review queue and complete_review.
    let report = cli(
        &root,
        &[
            "--json", "report", "add", "Summary", "--kind", "summary", "--by", "project",
        ],
    );
    assert_eq!(report["name"], "Summary");
    let reports = mcp.tool("list_reports", json!({}));
    assert!(
        reports["reports"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"] == "Summary")
    );
    let ran = mcp.tool("run_report", json!({"name": "Summary"}));
    assert_eq!(ran["kind"], "summary");
    assert!(ran["rows"].is_array());
    let review_project = mcp.tool("create_project", json!({"name": "Review target"}));
    let project_id = review_project["id"].as_str().unwrap().to_string();
    cli(
        &root,
        &[
            "project",
            "edit",
            &project_id,
            "--next-review",
            "2020-01-01",
            "--review-days",
            "7",
        ],
    );
    let review = mcp.tool("review_list", json!({}));
    assert!(
        review["projects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == project_id),
        "review={review}"
    );
    let reviewed = mcp.tool("complete_review", json!({"id": project_id}));
    assert_ne!(reviewed["next_review"], "2020-01-01");

    // Undo/redo, library info, export/import and sync file store.
    let undo = mcp.tool("undo", json!({}));
    assert!(undo["steps"].as_array().unwrap().len() == 1);
    let redo = mcp.tool("redo", json!({}));
    assert!(redo["steps"].as_array().unwrap().len() == 1);
    let info = mcp.tool("library_info", json!({}));
    assert_eq!(info["name"], "Flowlist");
    let exported = mcp.tool("export_library", json!({"format": "taskpaper"}));
    assert!(exported["content"].as_str().unwrap().contains("Main task"));
    let imported = mcp.tool(
        "import_library",
        json!({"data": "- Imported task\n", "format": "taskpaper", "merge": true}),
    );
    assert!(imported.get("label").is_some(), "{imported}");
    let _ = mcp.tool("sync_init", json!({}));
    let store = root.parent().unwrap().join("sync-store");
    let pushed = mcp.tool("sync_push", json!({"store": store.display().to_string()}));
    assert!(pushed.is_object(), "{pushed}");
    let status = mcp.tool("sync_status", json!({"store": store.display().to_string()}));
    assert!(status.is_object(), "{status}");
    let compacted = mcp.tool(
        "sync_compact_store",
        json!({"store": store.display().to_string()}),
    );
    assert!(compacted.is_object(), "{compacted}");

    // Search and archive listing aliases.
    let hits = mcp.tool("search", json!({"query": "Main task"}));
    assert!(hits["count"].as_u64().unwrap() >= 1, "{hits}");
    let archive = mcp.tool("search_archive", json!({"query": "nothing"}));
    assert!(archive["projects"].is_array(), "{archive}");

    mcp.shutdown();
}

#[test]
fn workspace_actor_assignee_claim_and_assignee_filter() {
    let (_dir, root) = library();
    cli(&root, &["project", "add", "Approvals", "-q"]);
    cli(
        &root,
        &["--json", "workspace", "init", "--name", "Accounts Team"],
    );
    cli(
        &root,
        &[
            "workspace",
            "member",
            "add",
            "42",
            "--name",
            "Reviewer",
            "--role",
            "admin",
        ],
    );
    cli(
        &root,
        &["workspace", "member", "add", "7", "--name", "Submitter"],
    );
    cli(&root, &["workspace", "me", "42"]);

    let mut mcp = Mcp::start(&root);
    let linked = mcp.tool(
        "capture",
        json!({
            "title": "Review purchase bill",
            "project": "Approvals",
            "assignee": "7",
            "external_ref": {
                "provider": "acme",
                "workspace_id": "ws-1",
                "company_id": 1,
                "entity_type": "approval",
                "entity_id": 123,
                "url": "https://example.test/review/123",
                "summary": "Review bill"
            }
        }),
    );
    assert_eq!(linked["assignee"]["id"], "7");
    assert_eq!(linked["assignee"]["name"], "Submitter");
    assert_eq!(linked["created_by"]["id"], "42");
    assert_eq!(linked["updated_by"]["id"], "42");
    assert_eq!(linked["external_ref"]["entity_id"], "123");
    let linked_id = linked["id"].as_str().unwrap().to_string();

    let open = mcp.tool(
        "capture",
        json!({"title": "Open approval", "project": "Approvals"}),
    );
    assert!(open.get("assignee").is_none());
    let open_id = open["id"].as_str().unwrap().to_string();

    let queue = mcp.tool(
        "list_tasks",
        json!({"project": "Approvals", "assignee": "unassigned", "group": "none"}),
    );
    assert_eq!(queue["count"], 1, "{queue}");
    let mine_before = mcp.tool(
        "list_tasks",
        json!({"project": "Approvals", "assignee": "me", "group": "none"}),
    );
    assert_eq!(mine_before["count"], 0, "{mine_before}");
    let seven = mcp.tool(
        "list_tasks",
        json!({"project": "Approvals", "assignee": "7", "group": "none"}),
    );
    assert_eq!(seven["count"], 1, "{seven}");

    let claimed = mcp.tool("claim_task", json!({"id": open_id}));
    assert_eq!(claimed["assignee"]["id"], "42");
    assert_eq!(claimed["updated_by"]["id"], "42");
    let error = mcp.tool_error("claim_task", json!({"id": open_id, "actor": "7"}));
    assert!(error.contains("already assigned"), "{error}");

    let updated = mcp.tool(
        "update_task",
        json!({
            "id": linked_id,
            "assignee": "me",
            "external_ref": null,
        }),
    );
    assert_eq!(updated["assignee"]["id"], "42");
    assert!(updated.get("external_ref").is_none());
    assert_eq!(updated["updated_by"]["id"], "42");

    let mine_after = mcp.tool(
        "list_tasks",
        json!({"project": "Approvals", "assignee": "me", "group": "none"}),
    );
    assert_eq!(mine_after["count"], 2, "{mine_after}");

    let cleared = mcp.tool(
        "update_task",
        json!({"id": linked_id, "assignee": null, "actor": "7"}),
    );
    assert!(cleared.get("assignee").is_none());
    assert_eq!(cleared["updated_by"]["id"], "7");

    mcp.shutdown();
}
