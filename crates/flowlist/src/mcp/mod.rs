//! A hand-rolled Model Context Protocol server over stdio.
//!
//! Supports the modern `2026-07-28` lifecycle (`server/discover`, per-request
//! `_meta`, `resultType`) and the legacy `initialize` handshake used by older
//! clients. stdout carries JSON-RPC lines only; diagnostics go to stderr.

use std::io::{BufRead, Write};

use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};

use flowlist_core::command::{
    BoardColumnPatch, BoardPatch, Command as CoreCommand, ImportMode, NewBoard, NewProject,
    NewTask, ProjectPatch, SettingsPatch, TagPatch, TaskPatch, TaskPlacement,
};
use flowlist_core::db::{ContainerPosition, Db, Position};
use flowlist_core::ids::{
    BoardId, ChecklistId, ColumnId, ContainerId, FolderId, ProjectId, TagId, TaskId,
};
use flowlist_core::model::{
    Actor, BoardCardField, BoardColumn, BoardColumnKind, BoardSwimlane, BuiltinPerspective,
    CardPosition, ColumnPosition, Condition, DefaultNotification, ExternalRef, FilterNode, Geo,
    GroupBy, IconSpec, Perspective, Priority, ProjectKind, ProjectStatus, SortBy, TagStatus,
    TaskAlert, TaskStatus, UdaType, WipPolicy,
};
use flowlist_core::parse::{
    parse_duration, parse_quick, parse_repeat, parse_stamp, with_default_time,
};
use flowlist_core::paths::DataPaths;
use flowlist_core::persist;
use flowlist_core::query::{self, Group, availability};
use flowlist_core::store::Store;
use flowlist_core::time::{Stamp, local_date, now};
use flowlist_core::{export, search as search_engine, stats, taskpaper};

use crate::render;

pub const SERVER_NAME: &str = "flowlist";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MODERN_PROTOCOL: &str = "2026-07-28";
pub const SUPPORTED_PROTOCOLS: [&str; 4] =
    [MODERN_PROTOCOL, "2025-11-25", "2025-06-18", "2024-11-05"];

pub fn serve(paths: DataPaths) -> Result<()> {
    let store = Store::open(paths).context("opening the library")?;
    if let Some(warning) = store.warning() {
        eprintln!("warning: {warning}");
    }
    let mut server = Server {
        store,
        protocol: SUPPORTED_PROTOCOLS[1].to_string(),
        shutting_down: false,
    };

    let stdin = std::io::stdin();
    let mut stdout = std::io::BufWriter::new(std::io::stdout());
    for line in stdin.lock().lines() {
        let line = line.context("reading stdin")?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(request) => server.handle(request),
            Err(error) => Some(error_response(
                Value::Null,
                -32700,
                &format!("parse error: {error}"),
            )),
        };
        if let Some(response) = response {
            serde_json::to_writer(&mut stdout, &response).context("writing response")?;
            stdout.write_all(b"\n").context("writing newline")?;
            stdout.flush().context("flushing stdout")?;
        }
        if server.shutting_down {
            break;
        }
    }
    Ok(())
}

struct Server {
    store: Store,
    protocol: String,
    shutting_down: bool,
}

impl Server {
    fn handle(&mut self, request: Value) -> Option<Value> {
        let id = request.get("id").cloned();
        let method = request.get("method").and_then(Value::as_str).unwrap_or("");
        let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
        let modern = is_modern(&params) || self.protocol == MODERN_PROTOCOL;

        if id.is_none() {
            // Notifications need no response.
            return None;
        }
        let id = id.unwrap();

        let result: Result<Value> = match method {
            "initialize" => Ok(self.initialize(&params)),
            "server/discover" => Ok(discover()),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tool_definitions()})),
            "tools/call" => self.call_tool(&params),
            "resources/list" => Ok(json!({"resources": resources_list()})),
            "resources/read" => self.read_resource(&params),
            "prompts/list" => Ok(json!({"prompts": []})),
            "logging/setLevel" => Ok(json!({})),
            "shutdown" => {
                self.shutting_down = true;
                Ok(json!({}))
            }
            other => {
                return Some(error_response(
                    id,
                    -32601,
                    &format!("method not found: {other}"),
                ));
            }
        };

        match result {
            Ok(mut value) => {
                if modern {
                    if let Some(object) = value.as_object_mut() {
                        object.insert("resultType".into(), json!("complete"));
                        // Cached listings carry an explicit freshness hint.
                        // Everything here is local and user-specific, so keep
                        // it private and immediately stale.
                        if matches!(
                            method,
                            "server/discover"
                                | "tools/list"
                                | "resources/list"
                                | "resources/read"
                                | "prompts/list"
                        ) {
                            object.insert("ttlMs".into(), json!(0));
                            object.insert("cacheScope".into(), json!("private"));
                        }
                    }
                }
                Some(json!({"jsonrpc": "2.0", "id": id, "result": value}))
            }
            Err(error) => Some(error_response(id, -32000, &format!("{error:#}"))),
        }
    }

    fn initialize(&mut self, params: &Value) -> Value {
        let requested = params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .unwrap_or(MODERN_PROTOCOL);
        self.protocol = if SUPPORTED_PROTOCOLS.contains(&requested) {
            requested.to_string()
        } else {
            MODERN_PROTOCOL.to_string()
        };
        json!({
            "protocolVersion": self.protocol,
            "capabilities": capabilities(),
            "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
            "instructions": "Flowlist is a local-first task manager. Use list_tasks with a view or filter, then add_task/update_task/complete_task. Every mutation is undoable with undo.",
        })
    }

    fn call_tool(&mut self, params: &Value) -> Result<Value> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("tools/call requires a tool name"))?;
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if let Err(error) = self.store.refresh() {
            eprintln!("warning: could not refresh library: {error}");
        }
        match self.dispatch(name, &args) {
            Ok(value) => {
                let text = if let Some(text) = value.as_str() {
                    text.to_string()
                } else {
                    serde_json::to_string_pretty(&value).unwrap_or_default()
                };
                Ok(json!({
                    "content": [{"type": "text", "text": text}],
                    "structuredContent": value,
                    "isError": false,
                }))
            }
            Err(error) => Ok(json!({
                "content": [{"type": "text", "text": format!("Error: {error:#}")}],
                "isError": true,
            })),
        }
    }

    fn dispatch(&mut self, name: &str, args: &Value) -> Result<Value> {
        match name {
            "capture" | "add_task" => self.tool_add_task(args),
            "get_task" => self.tool_get_task(args),
            "update_task" => self.tool_update_task(args),
            "annotate_task" => self.tool_annotate_task(args),
            "denotate_task" => self.tool_denotate_task(args),
            "start_task" | "stop_task" => self.tool_start_stop(name == "start_task", args),
            "claim_task" | "claim" => self.tool_claim_task(args),
            "duplicate_task" => self.tool_duplicate_task(args),
            "complete_task" => self.tool_complete_task(args),
            "delete_task" => self.tool_delete_task(args),
            "list_trash" => self.tool_list_trash(args),
            "restore_tasks" => self.tool_restore_tasks(args),
            "purge_tasks" => self.tool_purge_tasks(args),
            "empty_trash" => self.tool_empty_trash(args),
            "list_archive" | "search_archive" => self.tool_list_archive(args),
            "compact_archive" => self.tool_compact_archive(args),
            "restore_archive" => self.tool_restore_archive(args),
            "delete_archive" => self.tool_delete_archive(args),
            "move_task" => self.tool_move_task(args),
            "convert_task_to_project" => self.tool_convert_task(args),
            "set_task_tags" => self.tool_set_task_tags(args),
            "list_checklist" => self.tool_list_checklist(args),
            "add_checklist_item" => self.tool_add_checklist_item(args),
            "update_checklist_item" => self.tool_update_checklist_item(args),
            "delete_checklist_item" => self.tool_delete_checklist_item(args),
            "move_checklist_item" => self.tool_move_checklist_item(args),
            "list_tasks" => self.tool_list_tasks(args),
            "search" => self.tool_search(args),
            "list_projects" => self.tool_list_projects(args),
            "create_project" => self.tool_create_project(args),
            "update_project" => self.tool_update_project(args),
            "set_project_status" => self.tool_set_project_status(args),
            "archive_projects" => self.tool_archive_projects(args),
            "archive_folder" => self.tool_archive_folder(args),
            "delete_project" => self.tool_delete_project(args),
            "list_tags" => self.tool_list_tags(args),
            "create_tag" => self.tool_create_tag(args),
            "update_tag" => self.tool_update_tag(args),
            "delete_tag" => self.tool_delete_tag(args),
            "list_folders" => self.tool_list_folders(args),
            "create_folder" => self.tool_create_folder(args),
            "rename_folder" => self.tool_rename_folder(args),
            "move_folder" => self.tool_move_folder(args),
            "delete_folder" => self.tool_delete_folder(args),
            "list_reports" => self.tool_list_reports(args),
            "run_report" => self.tool_run_report(args),
            "ledger_info" => self.tool_ledger_info(args),
            "compact_ledger" => self.tool_compact_ledger(args),
            "sync_init" => self.tool_sync_init(args),
            "sync_status" => self.tool_sync_status(args),
            "sync_push" => self.tool_sync_push(args),
            "sync_pull" => self.tool_sync_pull(args),
            "sync_compact" => self.tool_sync_compact(args),
            "sync_compact_store" => self.tool_sync_compact_store(args),
            "list_perspectives" => self.tool_list_perspectives(args),
            "create_perspective" => self.tool_create_perspective(args),
            "update_perspective" => self.tool_update_perspective(args),
            "delete_perspective" => self.tool_delete_perspective(args),
            "list_boards" => self.tool_list_boards(args),
            "show_board" => self.tool_show_board(args),
            "create_board" => self.tool_create_board(args),
            "update_board" => self.tool_update_board(args),
            "delete_board" => self.tool_delete_board(args),
            "add_board_column" => self.tool_add_board_column(args),
            "update_board_column" => self.tool_update_board_column(args),
            "move_board_column" => self.tool_move_board_column(args),
            "remove_board_column" => self.tool_remove_board_column(args),
            "move_card" => self.tool_move_card(args),
            "add_tasks_to_board" | "add_cards_to_board" => self.tool_add_tasks_to_board(args),
            "remove_card" => self.tool_remove_card(args),
            "set_card_color" => self.tool_set_card_color(args),
            "get_settings" => self.tool_get_settings(args),
            "update_settings" => self.tool_update_settings(args),
            "review_list" => self.tool_review_list(args),
            "complete_review" => self.tool_complete_review(args),
            "stats" => self.tool_stats(args),
            "undo" => self.tool_undo(args, false),
            "redo" => self.tool_undo(args, true),
            "export_library" => self.tool_export(args),
            "import_library" => self.tool_import(args),
            "library_info" => self.tool_library_info(args),
            other => bail!("unknown tool: {other}"),
        }
    }

    // ---------------------------------------------------------------- tasks

    fn tool_add_task(&mut self, args: &Value) -> Result<Value> {
        let title = require_string(args, "title")?;
        let reference = now();
        let settings = self.store.db().settings.clone();
        let workspace_config = workspace_config_for_store(&self.store);
        let actor = self.workspace_actor(args, workspace_config.as_ref())?;
        let entry = parse_quick(&title, reference)?;
        let mut new_task = entry.into_new_task();
        if let Some(notes) = string_arg(args, "notes")? {
            new_task.notes = notes;
        }
        if let Some(project) = string_arg(args, "project")?.or(string_arg(args, "project_path")?) {
            new_task.project_path = Some(project);
        }
        for tag in string_array(args, "tags")? {
            if !new_task.tag_paths.contains(&tag) {
                new_task.tag_paths.push(tag);
            }
        }
        if let Some(parent) = string_arg(args, "parent")? {
            new_task.parent = Some(self.store.db().resolve_task(&parent)?);
        }
        if let Some(due) = string_arg(args, "due")? {
            new_task.due = Some(parse_stamp(&due, reference)?);
        }
        if let Some(defer) = string_arg(args, "defer")? {
            new_task.defer = Some(parse_stamp(&defer, reference)?);
        }
        if let Some(planned) = string_arg(args, "planned")? {
            new_task.planned = Some(parse_stamp(&planned, reference)?);
        }
        if let Some(estimate) = estimate_patch(args)? {
            new_task.estimate_min = estimate;
        }
        if bool_arg(args, "flagged")?.unwrap_or(false) {
            new_task.flagged = true;
        }
        if let Some(priority) = string_arg(args, "priority")? {
            new_task.priority = if priority.eq_ignore_ascii_case("none") {
                None
            } else {
                Some(parse_priority(&priority)?)
            };
        }
        if let Some(alerts) = string_arg(args, "alerts")? {
            new_task.alerts = if alerts.eq_ignore_ascii_case("none") {
                Vec::new()
            } else {
                TaskAlert::parse_list(&alerts).map_err(|error| anyhow!(error))?
            };
        }
        if let Some(values) = args.get("removed_notifications").and_then(Value::as_array) {
            for value in values {
                let slug = value
                    .as_str()
                    .ok_or_else(|| anyhow!("removed_notifications values must be strings"))?;
                let kind = DefaultNotification::from_slug(slug)
                    .ok_or_else(|| anyhow!("Unknown notification type: {slug}"))?;
                new_task.removed_notifications.insert(kind);
            }
        }
        if let Some(values) = args.get("custom_notifications").and_then(Value::as_array) {
            for value in values {
                let text = value
                    .as_str()
                    .ok_or_else(|| anyhow!("custom_notifications values must be strings"))?;
                let stamp = parse_custom_notification(self.store.db(), text, reference)?;
                if !new_task
                    .custom_notifications
                    .iter()
                    .any(|existing| existing.instant() == stamp.instant())
                {
                    new_task.custom_notifications.push(stamp);
                }
            }
            new_task
                .custom_notifications
                .sort_by_key(|stamp| stamp.instant());
        }
        if let Some(repeat) = repeat_patch(args, reference)? {
            new_task.repeat = repeat;
        }
        if bool_arg(args, "sequential")?.unwrap_or(false) {
            new_task.sequential = true;
        }
        if bool_arg(args, "fullscreen_reminder")?.unwrap_or(false) {
            new_task.fullscreen_reminder = true;
        }
        new_task.attachments = string_array(args, "attachments")?;
        if let Some(values) = args.get("depends").and_then(Value::as_array) {
            for value in values {
                let spec = value
                    .as_str()
                    .ok_or_else(|| anyhow!("depends values must be task ids"))?;
                new_task.depends.push(self.store.db().resolve_task(spec)?);
            }
        }
        if let Some(values) = args.get("udas").and_then(Value::as_object) {
            for (key, value) in values {
                let text = value
                    .as_str()
                    .ok_or_else(|| anyhow!("udas values must be strings"))?;
                new_task.udas.insert(key.clone(), text.to_string());
            }
        }
        new_task.due = new_task
            .due
            .map(|stamp| with_default_time(stamp, settings.default_due_time));
        new_task.defer = new_task
            .defer
            .map(|stamp| with_default_time(stamp, settings.default_defer_time));
        if let Some(value) = args.get("assignee").filter(|value| !value.is_null())
            && !is_none_string(value)
        {
            new_task.assignee = Some(resolve_actor_json(
                value,
                workspace_config.as_ref(),
                actor.as_ref(),
                "assignee",
            )?);
        }
        if let Some(value) = args.get("external_ref").filter(|value| !value.is_null())
            && !is_none_string(value)
        {
            new_task.external_ref = Some(external_ref_from_json(value)?);
        }
        let creator = match args.get("created_by").filter(|value| !value.is_null()) {
            Some(value) => Some(resolve_actor_json(
                value,
                workspace_config.as_ref(),
                actor.as_ref(),
                "created_by",
            )?),
            None => actor.clone(),
        };
        if let Some(creator) = creator {
            new_task.created_by = Some(creator.clone());
            new_task.updated_by = Some(creator);
        }
        let outcome = self.store.execute(CoreCommand::CreateTask(new_task))?;
        let created = outcome
            .created
            .first()
            .cloned()
            .ok_or_else(|| anyhow!("task was not created"))?;
        let id = self.store.db().resolve_task(&created)?;
        Ok(render::task_value(self.store.db(), &id))
    }

    fn tool_get_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let value = render::task_value(self.store.db(), &id);
        if value.is_null() {
            bail!("task not found: {id}");
        }
        Ok(value)
    }

    fn tool_update_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let reference = now();
        let workspace_config = workspace_config_for_store(&self.store);
        let actor = self.workspace_actor(args, workspace_config.as_ref())?;
        let mut patch = TaskPatch::default();
        if let Some(title) = string_arg(args, "title")? {
            patch.title = Some(title);
        }
        if let Some(notes) = string_arg(args, "notes")? {
            patch.notes = Some(notes);
        }
        patch.due = stamp_patch(args, "due", reference)?;
        patch.defer = stamp_patch(args, "defer", reference)?;
        patch.planned = stamp_patch(args, "planned", reference)?;
        patch.estimate_min = estimate_patch(args)?;
        if let Some(flagged) = bool_arg(args, "flagged")? {
            patch.flagged = Some(flagged);
        }
        if let Some(priority) = string_arg(args, "priority")? {
            patch.priority = if priority.eq_ignore_ascii_case("none") {
                Some(None)
            } else {
                Some(Some(parse_priority(&priority)?))
            };
        }
        if let Some(alerts) = string_arg(args, "alerts")? {
            patch.alerts = Some(if alerts.eq_ignore_ascii_case("none") {
                Vec::new()
            } else {
                TaskAlert::parse_list(&alerts).map_err(|error| anyhow!(error))?
            });
        }
        if let Some(values) = args.get("removed_notifications").and_then(Value::as_array) {
            let mut removed = std::collections::BTreeSet::new();
            for value in values {
                let slug = value
                    .as_str()
                    .ok_or_else(|| anyhow!("removed_notifications values must be strings"))?;
                let kind = DefaultNotification::from_slug(slug)
                    .ok_or_else(|| anyhow!("Unknown notification type: {slug}"))?;
                removed.insert(kind);
            }
            patch.removed_notifications = Some(removed);
        }
        if let Some(value) = args.get("custom_notifications") {
            let mut custom = Vec::new();
            match value {
                Value::Null => {}
                Value::Array(values) => {
                    for value in values {
                        let text = value.as_str().ok_or_else(|| {
                            anyhow!("custom_notifications values must be strings")
                        })?;
                        custom.push(parse_custom_notification(self.store.db(), text, reference)?);
                    }
                }
                _ => bail!("custom_notifications must be an array or null"),
            }
            custom.sort_by_key(|stamp| stamp.instant());
            patch.custom_notifications = Some(custom);
        }
        if let Some(repeat) = repeat_patch(args, reference)? {
            patch.repeat = Some(repeat);
        }
        if let Some(project) = project_patch(self.store.db(), args)? {
            patch.project = Some(project);
        }
        if let Some(parent) = parent_patch(self.store.db(), args)? {
            patch.parent = Some(parent);
        }
        if matches!(patch.project, Some(Some(_))) && matches!(patch.parent, Some(Some(_))) {
            bail!("choose either project or parent, not both");
        }
        if let Some(sequential) = bool_arg(args, "sequential")? {
            patch.sequential = Some(sequential);
        }
        if let Some(fullscreen) = bool_arg(args, "fullscreen_reminder")? {
            patch.fullscreen_reminder = Some(fullscreen);
        }
        if bool_arg(args, "clear_attachments")?.unwrap_or(false) {
            patch.attachments = Some(Vec::new());
        } else if args.get("attachments").is_some() {
            patch.attachments = Some(string_array(args, "attachments")?);
        }
        if args.get("depends") == Some(&Value::Null) {
            patch.depends = Some(None);
        } else if let Some(values) = args.get("depends").and_then(Value::as_array) {
            let mut depends = std::collections::BTreeSet::new();
            for value in values {
                let spec = value
                    .as_str()
                    .ok_or_else(|| anyhow!("depends values must be task ids"))?;
                depends.insert(self.store.db().resolve_task(spec)?);
            }
            patch.depends = Some(Some(depends));
        }
        if let Some(values) = args.get("depends_add").and_then(Value::as_array) {
            for value in values {
                let spec = value
                    .as_str()
                    .ok_or_else(|| anyhow!("depends_add values must be task ids"))?;
                patch.depends_add.push(self.store.db().resolve_task(spec)?);
            }
        }
        if let Some(values) = args.get("depends_remove").and_then(Value::as_array) {
            for value in values {
                let spec = value
                    .as_str()
                    .ok_or_else(|| anyhow!("depends_remove values must be task ids"))?;
                patch
                    .depends_remove
                    .push(self.store.db().resolve_task(spec)?);
            }
        }
        if let Some(values) = args.get("udas").and_then(Value::as_object) {
            for (key, value) in values {
                let text = value
                    .as_str()
                    .ok_or_else(|| anyhow!("udas values must be strings"))?;
                patch.udas.insert(key.clone(), text.to_string());
            }
        }
        if let Some(values) = args.get("remove_udas").and_then(Value::as_array) {
            for value in values {
                let name = value
                    .as_str()
                    .ok_or_else(|| anyhow!("remove_udas values must be strings"))?;
                patch.remove_udas.push(name.to_string());
            }
        }
        if let Some(value) = args.get("assignee") {
            if value.is_null() || is_none_string(value) {
                patch.assignee = Some(None);
            } else {
                patch.assignee = Some(Some(resolve_actor_json(
                    value,
                    workspace_config.as_ref(),
                    actor.as_ref(),
                    "assignee",
                )?));
            }
        }
        if let Some(value) = args.get("external_ref") {
            if value.is_null() || is_none_string(value) {
                patch.external_ref = Some(None);
            } else {
                patch.external_ref = Some(Some(external_ref_from_json(value)?));
            }
        }
        if let Some(actor) = &actor {
            patch.updated_by = Some(Some(actor.clone()));
        }
        let step_mode = match string_arg(args, "step_mode")? {
            Some(mode) => Some(match mode.to_lowercase().as_str() {
                "parallel" => (false, false),
                "sequential" => (true, false),
                "one_off" | "one-off" | "checklist" => (false, true),
                other => bail!("unknown step_mode: {other}"),
            }),
            None => None,
        };
        self.store.execute(CoreCommand::UpdateTask {
            id: id.clone(),
            patch,
        })?;
        if let Some((sequential, one_off)) = step_mode {
            self.store.execute(CoreCommand::SetTaskStepMode {
                id: id.clone(),
                sequential,
                steps_one_off: one_off,
            })?;
        }
        Ok(render::task_value(self.store.db(), &id))
    }

    fn workspace_actor(
        &self,
        args: &Value,
        config: Option<&crate::workspace_config::WorkspaceConfig>,
    ) -> Result<Option<Actor>> {
        let Some(value) = args.get("actor").filter(|value| !value.is_null()) else {
            return Ok(config.and_then(|config| config.me().cloned()));
        };
        if let Value::String(spec) = value
            && spec.trim().eq_ignore_ascii_case("me")
        {
            return config
                .and_then(|config| config.me().cloned())
                .map(Some)
                .ok_or_else(|| {
                    anyhow!("no workspace actor selected; configure `flowlist workspace me`")
                });
        }
        let actor = match value {
            Value::String(spec) => match config {
                Some(config) => config.resolve_actor(spec, None, None)?,
                None => crate::workspace_config::parse_actor_spec(spec, None, None)?,
            },
            _ => actor_from_json(value, "actor")?,
        };
        Ok(Some(ensure_active_actor(config, actor)?))
    }

    fn tool_claim_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let workspace_config = workspace_config_for_store(&self.store);
        let actor = self
            .workspace_actor(args, workspace_config.as_ref())?
            .ok_or_else(|| {
                anyhow!(
                    "no workspace actor selected; pass actor or configure `flowlist workspace me`"
                )
            })?;
        self.store.execute(CoreCommand::ClaimTask {
            id: id.clone(),
            actor,
        })?;
        Ok(render::task_value(self.store.db(), &id))
    }

    fn tool_complete_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let completed = bool_arg(args, "completed")?.unwrap_or(true);
        let outcome = self.store.execute(CoreCommand::CompleteTasks {
            ids: vec![id.clone()],
            completed,
        })?;
        Ok(json!({
            "task": render::task_value(self.store.db(), &id),
            "created": outcome.created,
            "completed": completed,
        }))
    }

    fn tool_delete_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let series = bool_arg(args, "series")?.unwrap_or(false);
        if series {
            self.store.execute(CoreCommand::DeleteTaskSeries {
                ids: vec![id.clone()],
            })?;
        } else {
            self.store.execute(CoreCommand::DeleteTasks {
                ids: vec![id.clone()],
            })?;
        }
        Ok(json!({"deleted": id.to_string(), "series": series}))
    }

    fn tool_list_trash(&mut self, _args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let at = now();
        let groups = query::view(self.store.db(), BuiltinPerspective::Trash, at);
        Ok(render::groups_value(self.store.db(), &groups))
    }

    fn tool_restore_tasks(&mut self, args: &Value) -> Result<Value> {
        let ids = self.resolve_id_list(args)?;
        let outcome = self
            .store
            .execute(CoreCommand::RestoreTasks { ids: ids.clone() })?;
        Ok(json!({
            "restored": ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "message": outcome.message,
        }))
    }

    fn tool_purge_tasks(&mut self, args: &Value) -> Result<Value> {
        let ids = self.resolve_id_list(args)?;
        let outcome = self
            .store
            .execute(CoreCommand::PurgeTasks { ids: ids.clone() })?;
        Ok(json!({
            "purged": ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "message": outcome.message,
        }))
    }

    fn tool_empty_trash(&mut self, _args: &Value) -> Result<Value> {
        let outcome = self
            .store
            .execute(CoreCommand::PurgeExpiredTrash { before: now() })?;
        Ok(json!({"message": outcome.message}))
    }

    fn tool_list_archive(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let query = string_arg(args, "query")?
            .or(string_arg(args, "search")?)
            .unwrap_or_default();
        let (projects, tasks) = self.store.archive().db.search(&query);
        let project_values: Vec<Value> = projects
            .iter()
            .map(|entry| {
                let (done, total) = flowlist_core::archive::ArchiveDb::project_progress(entry);
                json!({
                    "id": entry.project.id.to_string(),
                    "short_id": entry.project.id.short(),
                    "name": entry.project.name,
                    "folder_path": entry.folder_path,
                    "status": entry.project.status.label(),
                    "status_key": entry.project.status.slug(),
                    "tags": entry.tag_names,
                    "done": done,
                    "total": total,
                    "archived_at": entry.archived_at.to_rfc3339(),
                    "finished_at": flowlist_core::archive::ArchiveDb::project_finished_at(entry).to_rfc3339(),
                })
            })
            .collect();
        let task_values: Vec<Value> = tasks
            .iter()
            .map(|entry| {
                json!({
                    "id": entry.task.id.to_string(),
                    "short_id": entry.task.id.short(),
                    "title": entry.task.title,
                    "project_path": entry.project_path,
                    "tags": entry.tag_names,
                    "completed_at": entry.task.completed_at.map(|at| at.to_rfc3339()),
                    "archived_at": entry.archived_at.to_rfc3339(),
                    "descendants": entry.descendants.len(),
                })
            })
            .collect();
        Ok(json!({"projects": project_values, "tasks": task_values}))
    }

    fn tool_compact_archive(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let projects_days = optional_u32(args, "projects_days")?;
        let tasks_days = optional_u32(args, "tasks_days")?;
        if projects_days.is_none() && tasks_days.is_none() {
            bail!("provide projects_days or tasks_days with at least one rule");
        }
        let plan =
            flowlist_core::archive_rules::plan(self.store.db(), now(), projects_days, tasks_days);
        if plan.is_empty() {
            return Ok(
                json!({"message": "Nothing to compact right now", "projects": 0, "tasks": 0}),
            );
        }
        let project_count = plan.projects.len();
        let task_count = plan.tasks.len();
        let outcome = self.store.execute(CoreCommand::CompactArchive {
            projects: plan.projects,
            tasks: plan.tasks,
        })?;
        Ok(json!({
            "message": outcome.message,
            "projects": project_count,
            "tasks": task_count,
        }))
    }

    fn archive_ids(&self, args: &Value) -> Result<(Vec<ProjectId>, Vec<TaskId>)> {
        let specs = id_list(args, "ids").or_else(|_| id_list(args, "id"))?;
        if specs.is_empty() {
            bail!("provide ids with at least one compacted item");
        }
        let mut projects: Vec<ProjectId> = Vec::new();
        let mut tasks: Vec<TaskId> = Vec::new();
        for spec in specs {
            match self.store.archive().db.resolve_item(&spec)? {
                flowlist_core::archive::ArchiveItem::Project(id) => {
                    if !projects.contains(&id) {
                        projects.push(id);
                    }
                }
                flowlist_core::archive::ArchiveItem::Task(id) => {
                    if !tasks.contains(&id) {
                        tasks.push(id);
                    }
                }
            }
        }
        Ok((projects, tasks))
    }

    fn tool_restore_archive(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let (projects, tasks) = self.archive_ids(args)?;
        let outcome = self.store.execute(CoreCommand::RestoreArchive {
            projects: projects.clone(),
            tasks: tasks.clone(),
        })?;
        Ok(json!({
            "restored_projects": projects.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "restored_tasks": tasks.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "message": outcome.message,
        }))
    }

    fn tool_delete_archive(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let (projects, tasks) = self.archive_ids(args)?;
        let outcome = self.store.execute(CoreCommand::DeleteArchive {
            projects: projects.clone(),
            tasks: tasks.clone(),
        })?;
        Ok(json!({
            "deleted_projects": projects.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "deleted_tasks": tasks.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "message": outcome.message,
        }))
    }

    fn resolve_id_list(&self, args: &Value) -> Result<Vec<TaskId>> {
        let raw = id_list(args, "ids").or_else(|_| id_list(args, "id"))?;
        if raw.is_empty() {
            bail!("provide `ids` (or `id`) with at least one task");
        }
        let mut ids = Vec::with_capacity(raw.len());
        for spec in &raw {
            ids.push(self.store.db().resolve_task(spec)?);
        }
        Ok(ids)
    }

    fn tool_move_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let inbox = bool_arg(args, "inbox")?.unwrap_or(false);
        let parent = string_arg(args, "parent")?;
        let project = string_arg(args, "project")?;
        let targets =
            usize::from(inbox) + usize::from(parent.is_some()) + usize::from(project.is_some());
        if targets != 1 {
            bail!("choose exactly one destination: project, parent or inbox");
        }
        if string_arg(args, "before")?.is_some() && string_arg(args, "after")?.is_some() {
            bail!("choose at most one of before or after");
        }
        let position = if let Some(before) = string_arg(args, "before")? {
            Position::Before(self.store.db().resolve_task(&before)?)
        } else if let Some(after) = string_arg(args, "after")? {
            Position::After(self.store.db().resolve_task(&after)?)
        } else {
            Position::End
        };
        let placement = if inbox {
            TaskPlacement::Inbox(position)
        } else if let Some(parent) = parent {
            TaskPlacement::Parent {
                parent: self.store.db().resolve_task(&parent)?,
                position,
            }
        } else {
            let project =
                resolve_project_spec(self.store.db(), project.as_deref().unwrap_or_default())?;
            TaskPlacement::Project { project, position }
        };
        self.store.execute(CoreCommand::MoveTasks {
            ids: vec![id.clone()],
            placement,
        })?;
        Ok(render::task_value(self.store.db(), &id))
    }

    fn tool_set_task_tags(&mut self, args: &Value) -> Result<Value> {
        let specs = id_list(args, "id")?;
        let ids = specs
            .iter()
            .map(|spec| {
                self.store
                    .db()
                    .resolve_task(spec)
                    .map_err(|error| anyhow!("{error}"))
            })
            .collect::<Result<Vec<_>>>()?;
        let add = string_array(args, "add")?;
        let remove = string_array(args, "remove")?;
        let mut add_ids = Vec::new();
        for path in add {
            add_ids.push(self.ensure_tag_chain(&path)?);
        }
        let mut remove_ids = Vec::new();
        for spec in remove {
            remove_ids.push(resolve_tag(self.store.db(), &spec)?);
        }
        self.store.execute(CoreCommand::SetTaskTags {
            ids: ids.clone(),
            add: add_ids,
            remove: remove_ids,
        })?;
        Ok(json!({
            "tasks": ids.iter().map(|id| render::task_value(self.store.db(), id)).collect::<Vec<_>>()
        }))
    }

    fn tool_list_checklist(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let task_id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let task = self
            .store
            .db()
            .tasks
            .get(&task_id)
            .ok_or_else(|| anyhow!("task not found"))?;
        Ok(json!({
            "task_id": task_id.to_string(),
            "task_title": task.title,
            "items": task.checklist.iter().map(|item| json!({
                "id": item.id.to_string(),
                "short_id": item.id.short(),
                "title": item.title,
                "completed": item.completed,
            })).collect::<Vec<_>>(),
            "completed": task.checklist_progress().0,
            "total": task.checklist_progress().1,
        }))
    }

    fn resolve_checklist_item(&self, task: &TaskId, spec: &str) -> Result<ChecklistId> {
        let task_entity = self
            .store
            .db()
            .tasks
            .get(task)
            .ok_or_else(|| anyhow!("task not found"))?;
        let matches: Vec<&ChecklistId> = task_entity
            .checklist
            .iter()
            .filter(|item| item.id.matches_spec(spec))
            .map(|item| &item.id)
            .collect();
        match matches.as_slice() {
            [] => bail!("checklist item not found: {spec}"),
            [item] => Ok((*item).clone()),
            _ => bail!("checklist item id is ambiguous: {spec}"),
        }
    }

    fn tool_add_checklist_item(&mut self, args: &Value) -> Result<Value> {
        let task = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let title = require_string(args, "title")?;
        let position = args
            .get("position")
            .and_then(Value::as_u64)
            .map(|value| value as usize);
        let outcome = self.store.execute(CoreCommand::AddChecklistItem {
            task: task.clone(),
            title,
            position,
        })?;
        let created = outcome.created.first().cloned().unwrap_or_default();
        Ok(json!({
            "task": render::task_value(self.store.db(), &task),
            "item_id": created,
        }))
    }

    fn tool_update_checklist_item(&mut self, args: &Value) -> Result<Value> {
        let task = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let item = self.resolve_checklist_item(&task, &require_string(args, "item")?)?;
        let title = string_arg(args, "title")?.unwrap_or_else(|| {
            self.store
                .db()
                .tasks
                .get(&task)
                .and_then(|task| task.checklist_item(&item))
                .map(|item| item.title.clone())
                .unwrap_or_default()
        });
        let completed = args.get("completed").and_then(Value::as_bool);
        self.store.execute(CoreCommand::UpdateChecklistItem {
            task: task.clone(),
            item,
            title,
            completed,
        })?;
        Ok(render::task_value(self.store.db(), &task))
    }

    fn tool_delete_checklist_item(&mut self, args: &Value) -> Result<Value> {
        let task = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let item = self.resolve_checklist_item(&task, &require_string(args, "item")?)?;
        self.store.execute(CoreCommand::DeleteChecklistItem {
            task: task.clone(),
            item,
        })?;
        Ok(render::task_value(self.store.db(), &task))
    }

    fn tool_move_checklist_item(&mut self, args: &Value) -> Result<Value> {
        let task = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let item = self.resolve_checklist_item(&task, &require_string(args, "item")?)?;
        let to = args
            .get("to")
            .and_then(Value::as_u64)
            .ok_or_else(|| anyhow!("move_checklist_item requires `to`"))? as usize;
        self.store.execute(CoreCommand::MoveChecklistItem {
            task: task.clone(),
            item,
            to,
        })?;
        Ok(render::task_value(self.store.db(), &task))
    }

    fn tool_convert_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let folder = match string_arg(args, "folder")? {
            Some(path) => Some(self.ensure_folder(&path)?),
            None => None,
        };
        let outcome = self
            .store
            .execute(CoreCommand::ConvertTaskToProject { id, folder })?;
        let created = outcome.created.first().cloned().unwrap_or_default();
        let project = self.store.db().resolve_project(&created)?;
        Ok(render::project_value(self.store.db(), &project))
    }

    fn tool_annotate_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let text = require_string(args, "text")?;
        self.store.execute(CoreCommand::AnnotateTasks {
            ids: vec![id.clone()],
            text,
        })?;
        Ok(render::task_value(self.store.db(), &id))
    }

    fn tool_denotate_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let all = bool_arg(args, "all")?.unwrap_or(false);
        let text = string_arg(args, "text")?;
        self.store.execute(CoreCommand::DenotateTasks {
            ids: vec![id.clone()],
            text,
            all,
        })?;
        Ok(render::task_value(self.store.db(), &id))
    }

    fn tool_start_stop(&mut self, started: bool, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        self.store.execute(CoreCommand::SetTaskStarted {
            ids: vec![id.clone()],
            started,
        })?;
        Ok(render::task_value(self.store.db(), &id))
    }

    fn tool_duplicate_task(&mut self, args: &Value) -> Result<Value> {
        let id = self.store.db().resolve_task(&require_string(args, "id")?)?;
        let outcome = self.store.execute(CoreCommand::DuplicateTask { id })?;
        let created = outcome
            .created
            .first()
            .cloned()
            .ok_or_else(|| anyhow!("task was not duplicated"))?;
        let new_id = self.store.db().resolve_task(&created)?;
        Ok(render::task_value(self.store.db(), &new_id))
    }

    fn tool_list_tasks(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let at = now();
        let workspace_config = workspace_config_for_store(&self.store);
        let current_actor = self.workspace_actor(args, workspace_config.as_ref())?;
        let db = self.store.db();
        let raw_view = string_arg(args, "view")?;
        let perspective_spec = string_arg(args, "perspective")?;
        let view = match (raw_view.as_deref(), perspective_spec.as_deref()) {
            (None, Some(_)) => "custom".to_string(),
            (Some(view), Some(_)) => {
                let lower = view.to_lowercase();
                if lower == "all" || lower == "custom" || lower == "perspective" {
                    "custom".to_string()
                } else {
                    bail!("perspective is only valid with view=custom");
                }
            }
            (Some(view), None) => view.to_lowercase(),
            (None, None) => "all".to_string(),
        };
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .map(|value| value as usize);

        if view == "review" {
            let mut ids = query::review_projects(db, at);
            if let Some(project) = string_arg(args, "project")? {
                let wanted = resolve_project_spec(db, &project)?;
                ids.retain(|id| id == &wanted);
            }
            if let Some(folder) = string_arg(args, "folder")? {
                let folder = db
                    .find_folder_path(&folder)
                    .ok_or_else(|| anyhow!("folder not found: {folder}"))?;
                ids.retain(|id| db.project_is_in_folder(id, &folder, true));
            }
            if let Some(query_text) = string_arg(args, "search")? {
                let needle = query_text.to_lowercase();
                ids.retain(|id| {
                    db.project_path(id).to_lowercase().contains(&needle)
                        || db
                            .projects
                            .get(id)
                            .is_some_and(|project| project.name.to_lowercase().contains(&needle))
                });
            }
            if let Some(limit) = limit {
                ids.truncate(limit);
            }
            return Ok(json!({
                "projects": ids.iter().map(|id| render::project_value(db, id)).collect::<Vec<_>>(),
            }));
        }

        let mut extra_conditions: Vec<Condition> = Vec::new();
        if bool_arg(args, "flagged")?.unwrap_or(false) {
            extra_conditions.push(Condition::Flagged { value: true });
        }
        if bool_arg(args, "completed")?.unwrap_or(false) {
            extra_conditions.push(Condition::Status {
                value: TaskStatus::Completed,
            });
        }
        if bool_arg(args, "inbox")?.unwrap_or(false) {
            extra_conditions.push(Condition::InInbox);
        }
        if bool_arg(args, "available")?.unwrap_or(false) {
            extra_conditions.push(Condition::Status {
                value: TaskStatus::Available,
            });
        }
        if let Some(project) = string_arg(args, "project")? {
            let id = resolve_project_spec(db, &project)?;
            extra_conditions.push(Condition::Project { id });
        }
        if let Some(folder) = string_arg(args, "folder")? {
            let id = db
                .find_folder_path(&folder)
                .ok_or_else(|| anyhow!("folder not found: {folder}"))?;
            extra_conditions.push(Condition::Folder {
                id,
                include_children: true,
            });
        }
        for tag in string_array(args, "tags")? {
            extra_conditions.push(Condition::Tag {
                id: resolve_tag(db, &tag)?,
                include_children: true,
            });
        }
        if let Some(due) = string_arg(args, "due")? {
            extra_conditions.push(Condition::Due {
                window: due_window(&due, at)?,
            });
        }
        if let Some(planned) = string_arg(args, "planned")? {
            extra_conditions.push(Condition::Planned {
                window: due_window(&planned, at)?,
            });
        }
        if let Some(priority) = string_arg(args, "priority")? {
            extra_conditions.push(Condition::Priority {
                value: parse_priority(&priority)?,
            });
        }
        let explicit_filter = match args.get("filter") {
            None => None,
            Some(Value::Null) => Some(FilterNode::all_conditions(Vec::new())),
            Some(Value::String(value)) => {
                Some(serde_json::from_str(value).context("filter must be a JSON filter tree")?)
            }
            Some(value) => Some(
                serde_json::from_value(value.clone())
                    .context("filter must be a JSON filter tree")?,
            ),
        };
        let extra_filter = match (explicit_filter, extra_conditions.is_empty()) {
            (Some(node), _) => Some(node),
            (None, true) => None,
            (None, false) => Some(FilterNode::all_conditions(extra_conditions)),
        };
        let sort_spec = string_arg(args, "sort")?;
        let uda_sort = sort_spec.as_deref().and_then(|value| {
            let lower = value.to_lowercase();
            lower
                .strip_prefix("uda.")
                .or_else(|| lower.strip_prefix("uda:"))
                .map(str::to_string)
        });
        let sort = match &sort_spec {
            Some(value) if uda_sort.is_some() => SortBy::Manual,
            Some(value) => parse_sort(value)?,
            None => SortBy::Manual,
        };
        let group_by = string_arg(args, "group")?
            .map(|value| parse_group(&value))
            .transpose()?;

        let mut groups: Vec<Group> = match view.as_str() {
            "inbox" => query::view(db, BuiltinPerspective::Inbox, at),
            "today" => query::view(db, BuiltinPerspective::Today, at),
            "projects" => query::view(db, BuiltinPerspective::Projects, at),
            "forecast" => query::view(db, BuiltinPerspective::Forecast, at),
            "flagged" => query::view(db, BuiltinPerspective::Flagged, at),
            "tags" => query::view(db, BuiltinPerspective::Tags, at),
            "completed" => query::view(db, BuiltinPerspective::Completed, at),
            "archive" => query::view(db, BuiltinPerspective::Archive, at),
            "nearby" => query::view(db, BuiltinPerspective::Nearby, at),
            "changed" => query::view(db, BuiltinPerspective::Changed, at),
            "attachments" => query::view(db, BuiltinPerspective::Attachments, at),
            "fullscreen" => query::view(db, BuiltinPerspective::Fullscreen, at),
            "trash" => query::view(db, BuiltinPerspective::Trash, at),
            "all" => {
                let filter = extra_filter
                    .clone()
                    .unwrap_or_else(|| FilterNode::all_conditions(Vec::new()));
                query::run(
                    db,
                    &filter,
                    sort,
                    group_by.unwrap_or(GroupBy::Project),
                    bool_arg(args, "show_completed")?.unwrap_or(false),
                    at,
                )
            }
            "custom" => {
                let spec = perspective_spec
                    .as_deref()
                    .ok_or_else(|| anyhow!("view=custom requires perspective"))?;
                let perspective = find_perspective(db, &spec)?;
                let perspective: Perspective = db.perspectives[&perspective].clone();
                query::custom(db, &perspective, at)
            }
            other => bail!("unknown view: {other}"),
        };

        if view != "all" && view != "custom" {
            if let Some(node) = &extra_filter {
                groups = groups
                    .into_iter()
                    .map(|mut group| {
                        group.rows.retain(|row| {
                            db.tasks
                                .get(&row.id)
                                .is_some_and(|task| query::perspective::matches(db, task, node, at))
                        });
                        group
                    })
                    .filter(|group| !group.rows.is_empty())
                    .collect();
            }
            if let Some(group_by) = group_by {
                groups = query::regroup_sorted(db, groups, sort, group_by, at);
            } else if sort_spec.is_some() {
                for group in &mut groups {
                    query::sort::sort_rows(db, &mut group.rows, sort);
                }
            }
        }
        if bool_arg(args, "active")?.unwrap_or(false) || bool_arg(args, "ready")?.unwrap_or(false) {
            let active = bool_arg(args, "active")?.unwrap_or(false);
            let ready = bool_arg(args, "ready")?.unwrap_or(false);
            groups = groups
                .into_iter()
                .map(|mut group| {
                    group.rows.retain(|row| {
                        let Some(task) = db.tasks.get(&row.id) else {
                            return false;
                        };
                        if ready {
                            !task.completed
                                && availability::availability(db, &row.id, at).is_available()
                        } else {
                            active && !task.completed && task.started_at.is_some()
                        }
                    });
                    group
                })
                .filter(|group| !group.rows.is_empty())
                .collect();
        }
        if let Some(name) = &uda_sort {
            for group in &mut groups {
                group
                    .rows
                    .sort_by(|left, right| compare_uda(db, &left.id, &right.id, name, at));
            }
        }
        if let Some(query_text) = string_arg(args, "search")? {
            let wanted: std::collections::HashSet<TaskId> =
                search_engine::task_ids(db, &query_text, db.tasks.len().max(1))
                    .into_iter()
                    .collect();
            groups = groups
                .into_iter()
                .map(|mut group| {
                    group.rows.retain(|row| wanted.contains(&row.id));
                    group
                })
                .filter(|group| !group.rows.is_empty())
                .collect();
        }
        if let Some(assignee) = string_arg(args, "assignee")? {
            groups = filter_groups_by_assignee(
                db,
                groups,
                &assignee,
                workspace_config.as_ref(),
                current_actor.as_ref(),
            )?;
        }
        if let Some(limit) = limit {
            let mut remaining = limit;
            groups = groups
                .into_iter()
                .filter_map(|mut group| {
                    if remaining == 0 {
                        return None;
                    }
                    group.rows.truncate(remaining);
                    remaining -= group.rows.len();
                    (!group.rows.is_empty()).then_some(group)
                })
                .collect();
        }
        Ok(render::groups_value(db, &groups))
    }

    fn tool_search(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let query = require_string(args, "query")?;
        let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(25) as usize;
        let hits = search_engine::search(self.store.db(), &query, limit);
        Ok(render::search_value(self.store.db(), &hits))
    }

    // ------------------------------------------------------------- projects

    fn tool_list_projects(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let include_closed = bool_arg(args, "include_closed")?.unwrap_or(false);
        let db = self.store.db();
        let ids: Vec<ProjectId> = db
            .flatten_containers()
            .into_iter()
            .filter_map(|row| match row.container {
                ContainerId::Project(id) => db
                    .projects
                    .get(&id)
                    .filter(|project| {
                        (include_closed || !project.is_archived())
                            && (include_closed || project.status.is_open())
                    })
                    .map(|_| id),
                ContainerId::Folder(_) => None,
            })
            .collect();
        Ok(json!({
            "projects": ids.iter().map(|id| render::project_value(db, id)).collect::<Vec<_>>(),
        }))
    }

    fn tool_create_project(&mut self, args: &Value) -> Result<Value> {
        let raw_name = require_string(args, "name")?;
        let reference = now();
        let settings = self.store.db().settings.clone();
        let explicit_folder = string_arg(args, "folder")?;
        let (folder_path, name) = match (&explicit_folder, raw_name.rsplit_once('/')) {
            (Some(_), Some(_)) => {
                bail!("use either a Folder/Project name or folder, not both")
            }
            (Some(folder), None) => (Some(folder.clone()), raw_name.trim().to_string()),
            (None, Some((folder, name))) => {
                let name = name.trim().to_string();
                if folder.trim().is_empty() || name.is_empty() {
                    bail!("project name must not be empty");
                }
                (Some(folder.trim().to_string()), name)
            }
            (None, None) => (None, raw_name.trim().to_string()),
        };
        let folder = match folder_path {
            Some(path) => Some(self.ensure_folder(&path)?),
            None => None,
        };
        let mut project = NewProject::new(name);
        project.folder = folder;
        project.notes = string_arg(args, "notes")?.unwrap_or_default();
        project.due = optional_stamp(args, "due", reference)?
            .map(|stamp| with_default_time(stamp, settings.default_due_time));
        project.defer = optional_stamp(args, "defer", reference)?
            .map(|stamp| with_default_time(stamp, settings.default_defer_time));
        project.planned = optional_stamp(args, "planned", reference)?;
        project.review_interval_days = optional_u32(args, "review_interval_days")?;
        project.kind = string_arg(args, "kind")?
            .as_deref()
            .map(parse_project_kind)
            .transpose()?
            .unwrap_or(ProjectKind::Parallel);
        project.sequential = bool_arg(args, "sequential")?.unwrap_or(false)
            || project.kind == ProjectKind::Sequential;
        project.complete_with_last_action =
            bool_arg(args, "complete_with_last_action")?.unwrap_or(true);
        if let Some(icon) = string_arg(args, "icon")? {
            project.icon = parse_project_icon(&icon)?;
        }
        project.fullscreen_reminder = bool_arg(args, "fullscreen_reminder")?.unwrap_or(false);
        project.attachments = string_array(args, "attachments")?;
        project.archived = bool_arg(args, "archived")?.unwrap_or(false);
        if let Some(alerts) = string_arg(args, "alerts")? {
            project.alerts = if alerts.eq_ignore_ascii_case("none") {
                Vec::new()
            } else {
                TaskAlert::parse_list(&alerts).map_err(|error| anyhow!(error))?
            };
        }
        if let Some(values) = args.get("removed_notifications").and_then(Value::as_array) {
            for value in values {
                let slug = value
                    .as_str()
                    .ok_or_else(|| anyhow!("removed_notifications values must be strings"))?;
                let kind = DefaultNotification::from_slug(slug)
                    .ok_or_else(|| anyhow!("Unknown notification type: {slug}"))?;
                project.removed_notifications.insert(kind);
            }
        }
        if let Some(values) = args.get("custom_notifications").and_then(Value::as_array) {
            for value in values {
                let text = value
                    .as_str()
                    .ok_or_else(|| anyhow!("custom_notifications values must be strings"))?;
                let stamp = parse_custom_notification(self.store.db(), text, reference)?;
                if !project
                    .custom_notifications
                    .iter()
                    .any(|existing| existing.instant() == stamp.instant())
                {
                    project.custom_notifications.push(stamp);
                }
            }
            project
                .custom_notifications
                .sort_by_key(|stamp| stamp.instant());
        }
        let outcome = self.store.execute(CoreCommand::CreateProject(project))?;
        let created = outcome.created.first().cloned().unwrap_or_default();
        let id = self.store.db().resolve_project(&created)?;
        Ok(render::project_value(self.store.db(), &id))
    }

    fn tool_update_project(&mut self, args: &Value) -> Result<Value> {
        let id = self
            .store
            .db()
            .resolve_project(&require_string(args, "id")?)?;
        let reference = now();
        let mut patch = ProjectPatch::default();
        if let Some(name) = string_arg(args, "name")? {
            patch.name = Some(name);
        }
        if let Some(notes) = string_arg(args, "notes")? {
            patch.notes = Some(notes);
        }
        if let Some(folder) = folder_patch(args)? {
            match folder {
                Some(path) => patch.folder = Some(Some(self.ensure_folder(&path)?)),
                None => patch.folder = Some(None),
            }
        }
        patch.due = stamp_patch(args, "due", reference)?.map(|value| {
            value.map(|stamp| with_default_time(stamp, self.store.db().settings.default_due_time))
        });
        patch.defer = stamp_patch(args, "defer", reference)?.map(|value| {
            value.map(|stamp| with_default_time(stamp, self.store.db().settings.default_defer_time))
        });
        patch.planned = stamp_patch(args, "planned", reference)?;
        if let Some(days) = optional_u32(args, "review_interval_days")? {
            patch.review_interval_days = Some(days);
        }
        if let Some(next) = string_arg(args, "next_review")? {
            patch.next_review = Some(flowlist_core::parse::parse_date(&next, reference)?);
        }
        if let Some(kind) = string_arg(args, "kind")? {
            patch.kind = Some(parse_project_kind(&kind)?);
        }
        if let Some(sequential) = bool_arg(args, "sequential")? {
            patch.sequential = Some(sequential);
        }
        if let Some(complete) = bool_arg(args, "complete_with_last_action")? {
            patch.complete_with_last_action = Some(complete);
        }
        if let Some(archived) = bool_arg(args, "archived")? {
            patch.archived = Some(archived);
        }
        if let Some(icon) = string_arg(args, "icon")? {
            patch.icon = Some(parse_project_icon(&icon)?);
        }
        if let Some(fullscreen) = bool_arg(args, "fullscreen_reminder")? {
            patch.fullscreen_reminder = Some(fullscreen);
        }
        if bool_arg(args, "clear_attachments")?.unwrap_or(false) {
            patch.attachments = Some(Vec::new());
        } else if args.get("attachments").is_some() {
            patch.attachments = Some(string_array(args, "attachments")?);
        }
        if let Some(alerts) = string_arg(args, "alerts")? {
            patch.alerts = Some(if alerts.eq_ignore_ascii_case("none") {
                Vec::new()
            } else {
                TaskAlert::parse_list(&alerts).map_err(|error| anyhow!(error))?
            });
        }
        if let Some(values) = args.get("removed_notifications").and_then(Value::as_array) {
            let mut removed = std::collections::BTreeSet::new();
            for value in values {
                let slug = value
                    .as_str()
                    .ok_or_else(|| anyhow!("removed_notifications values must be strings"))?;
                let kind = DefaultNotification::from_slug(slug)
                    .ok_or_else(|| anyhow!("Unknown notification type: {slug}"))?;
                removed.insert(kind);
            }
            patch.removed_notifications = Some(removed);
        }
        if let Some(value) = args.get("custom_notifications") {
            let mut custom = Vec::new();
            match value {
                Value::Null => {}
                Value::Array(values) => {
                    for value in values {
                        let text = value.as_str().ok_or_else(|| {
                            anyhow!("custom_notifications values must be strings")
                        })?;
                        custom.push(parse_custom_notification(self.store.db(), text, reference)?);
                    }
                }
                _ => bail!("custom_notifications must be an array or null"),
            }
            custom.sort_by_key(|stamp| stamp.instant());
            patch.custom_notifications = Some(custom);
        }
        self.store.execute(CoreCommand::UpdateProject {
            id: id.clone(),
            patch,
        })?;
        Ok(render::project_value(self.store.db(), &id))
    }

    fn tool_set_project_status(&mut self, args: &Value) -> Result<Value> {
        let id = self
            .store
            .db()
            .resolve_project(&require_string(args, "id")?)?;
        let status = parse_project_status(&require_string(args, "status")?)?;
        self.store.execute(CoreCommand::SetProjectStatus {
            id: id.clone(),
            status,
        })?;
        Ok(render::project_value(self.store.db(), &id))
    }

    fn tool_archive_projects(&mut self, args: &Value) -> Result<Value> {
        let specs = id_list(args, "ids")?;
        if specs.is_empty() {
            bail!("provide at least one project id");
        }
        let mut ids = Vec::new();
        for spec in specs {
            ids.push(self.store.db().resolve_project(&spec)?);
        }
        let archived = bool_arg(args, "archived")?.unwrap_or(true);
        let outcome = self.store.execute(CoreCommand::ArchiveProjects {
            ids: ids.clone(),
            archived,
        })?;
        Ok(json!({
            "archived": archived,
            "projects": ids.iter().map(|id| render::project_value(self.store.db(), id)).collect::<Vec<_>>(),
            "message": outcome.message,
        }))
    }

    fn tool_archive_folder(&mut self, args: &Value) -> Result<Value> {
        let folder = resolve_folder(self.store.db(), &require_string(args, "folder")?)?;
        let ids: Vec<ProjectId> = self
            .store
            .db()
            .projects
            .values()
            .filter(|project| {
                self.store
                    .db()
                    .project_is_in_folder(&project.id, &folder, true)
            })
            .map(|project| project.id.clone())
            .collect();
        let archived = bool_arg(args, "archived")?.unwrap_or(true);
        let outcome = self.store.execute(CoreCommand::ArchiveProjects {
            ids: ids.clone(),
            archived,
        })?;
        Ok(json!({
            "folder": self.store.db().folder_path(&folder),
            "archived": archived,
            "projects": ids.iter().map(|id| render::project_value(self.store.db(), id)).collect::<Vec<_>>(),
            "message": outcome.message,
        }))
    }

    fn tool_delete_project(&mut self, args: &Value) -> Result<Value> {
        let id = self
            .store
            .db()
            .resolve_project(&require_string(args, "id")?)?;
        self.store
            .execute(CoreCommand::DeleteProject { id: id.clone() })?;
        Ok(json!({ "deleted": id.to_string() }))
    }

    // ----------------------------------------------------------------- tags
    fn tool_list_tags(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let db = self.store.db();
        let ids: Vec<TagId> = db.flatten_tags().into_iter().map(|row| row.tag).collect();
        let _ = args;
        Ok(json!({
            "tags": render::tag_values(db, &ids),
        }))
    }

    fn tool_create_tag(&mut self, args: &Value) -> Result<Value> {
        let path = require_string(args, "path")?;
        let status = match string_arg(args, "status")? {
            Some(status) => Some(parse_tag_status(&status)?),
            None => None,
        };
        let location = match (
            args.get("lat").and_then(Value::as_f64),
            args.get("lon").and_then(Value::as_f64),
        ) {
            (Some(lat), Some(lon)) => Some(Some(Geo { lat, lon })),
            (None, None) => None,
            _ => bail!("lat and lon must be given together"),
        };
        let id = self.ensure_tag_chain(&path)?;
        let mut patch = TagPatch::default();
        if let Some(status) = status {
            patch.status = Some(status);
        }
        if let Some(location) = location {
            patch.location = Some(location);
        }
        if patch.status.is_some() || patch.location.is_some() {
            self.store.execute(CoreCommand::UpdateTag {
                id: id.clone(),
                patch,
            })?;
        }
        Ok(render::tag_value(self.store.db(), &id))
    }

    fn tool_update_tag(&mut self, args: &Value) -> Result<Value> {
        let id = resolve_tag(self.store.db(), &require_string(args, "id")?)?;
        let mut patch = TagPatch::default();
        if let Some(name) = string_arg(args, "name")? {
            patch.name = Some(name);
        }
        match args.get("parent") {
            None => {}
            Some(Value::Null) => patch.parent = Some(None),
            Some(Value::String(parent)) if parent.eq_ignore_ascii_case("none") => {
                patch.parent = Some(None);
            }
            Some(Value::String(parent)) => {
                patch.parent = Some(Some(resolve_tag(self.store.db(), parent)?));
            }
            _ => bail!("parent must be a tag path or null"),
        }
        if let Some(status) = string_arg(args, "status")? {
            patch.status = Some(parse_tag_status(&status)?);
        }
        if bool_arg(args, "clear_location")?.unwrap_or(false) {
            patch.location = Some(None);
        } else if let (Some(lat), Some(lon)) = (
            args.get("lat").and_then(Value::as_f64),
            args.get("lon").and_then(Value::as_f64),
        ) {
            patch.location = Some(Some(Geo { lat, lon }));
        } else if args.get("lat").is_some() || args.get("lon").is_some() {
            bail!("lat and lon must be given together");
        }
        self.store.execute(CoreCommand::UpdateTag {
            id: id.clone(),
            patch,
        })?;
        Ok(render::tag_value(self.store.db(), &id))
    }

    fn tool_delete_tag(&mut self, args: &Value) -> Result<Value> {
        let id = resolve_tag(self.store.db(), &require_string(args, "id")?)?;
        self.store
            .execute(CoreCommand::DeleteTag { id: id.clone() })?;
        Ok(json!({"deleted": id.to_string()}))
    }

    // -------------------------------------------------------------- folders

    fn tool_list_folders(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let _ = args;
        let db = self.store.db();
        let folders: Vec<Value> = db
            .flatten_containers()
            .into_iter()
            .filter_map(|row| match &row.container {
                ContainerId::Folder(id) => Some(json!({
                    "id": id.to_string(),
                    "short_id": id.short(),
                    "path": db.folder_path(id),
                    "depth": row.depth,
                    "projects": db.project_count(id),
                })),
                ContainerId::Project(_) => None,
            })
            .collect();
        Ok(json!({"folders": folders}))
    }

    fn tool_create_folder(&mut self, args: &Value) -> Result<Value> {
        let path = require_string(args, "path")?;
        let fullscreen = bool_arg(args, "fullscreen_reminder")?.unwrap_or(false);
        let id = self.ensure_folder_with_fullscreen(&path, fullscreen)?;
        Ok(json!({
            "id": id.to_string(),
            "short_id": id.short(),
            "path": self.store.db().folder_path(&id),
        }))
    }

    fn tool_rename_folder(&mut self, args: &Value) -> Result<Value> {
        let id = resolve_folder(self.store.db(), &require_string(args, "id")?)?;
        let name = require_string(args, "name")?;
        self.store.execute(CoreCommand::RenameFolder {
            id: id.clone(),
            name,
        })?;
        Ok(json!({
            "id": id.to_string(),
            "short_id": id.short(),
            "path": self.store.db().folder_path(&id),
        }))
    }

    fn tool_move_folder(&mut self, args: &Value) -> Result<Value> {
        let id = resolve_folder(self.store.db(), &require_string(args, "id")?)?;
        let parent = match args.get("parent") {
            None => self
                .store
                .db()
                .folders
                .get(&id)
                .and_then(|folder| folder.parent.clone()),
            Some(Value::Null) => None,
            Some(Value::String(path)) if path.eq_ignore_ascii_case("none") => None,
            Some(Value::String(path)) => Some(resolve_folder(self.store.db(), path)?),
            _ => bail!("parent must be a folder path or null"),
        };
        let position = if let Some(before) = string_arg(args, "before")? {
            ContainerPosition::Before(ContainerId::Folder(resolve_folder(
                self.store.db(),
                &before,
            )?))
        } else if let Some(after) = string_arg(args, "after")? {
            ContainerPosition::After(ContainerId::Folder(resolve_folder(
                self.store.db(),
                &after,
            )?))
        } else if bool_arg(args, "start")?.unwrap_or(false) {
            ContainerPosition::Start
        } else {
            ContainerPosition::End
        };
        self.store.execute(CoreCommand::MoveFolder {
            id: id.clone(),
            placement: flowlist_core::command::ContainerPlacement { parent, position },
        })?;
        Ok(json!({
            "id": id.to_string(),
            "short_id": id.short(),
            "path": self.store.db().folder_path(&id),
        }))
    }

    fn tool_delete_folder(&mut self, args: &Value) -> Result<Value> {
        let id = resolve_folder(self.store.db(), &require_string(args, "id")?)?;
        self.store
            .execute(CoreCommand::DeleteFolder { id: id.clone() })?;
        Ok(json!({"deleted": id.to_string()}))
    }

    // --------------------------------------------------------- perspectives

    fn tool_list_reports(&mut self, _args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let db = self.store.db();
        let mut reports: Vec<&flowlist_core::model::ReportDef> = db.reports.values().collect();
        reports.sort_by(|left, right| {
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
                .then_with(|| left.name.cmp(&right.name))
        });
        let values: Vec<Value> = reports
            .iter()
            .map(|report| serde_json::to_value(report).unwrap_or(Value::Null))
            .collect();
        Ok(json!({"reports": values}))
    }

    fn tool_run_report(&mut self, args: &Value) -> Result<Value> {
        use flowlist_core::model::ReportKind;
        self.store.refresh()?;
        let id = self
            .store
            .db()
            .resolve_report(&require_string(args, "name")?)?;
        let report = self.store.db().reports[&id].clone();
        let at = now();
        let db = self.store.db();
        match &report.kind {
            ReportKind::Summary { by } => {
                let rows = query::report::summary(db, at, *by, &report.filter, None);
                let values: Vec<Value> = rows
                    .iter()
                    .map(|row| {
                        json!({
                            "name": row.name,
                            "open": row.open,
                            "overdue": row.overdue,
                            "due_today": row.due_today,
                            "completed": row.completed,
                            "avg_urgency": row.avg_urgency,
                        })
                    })
                    .collect();
                Ok(json!({
                    "kind": "summary",
                    "name": report.name,
                    "by": by.slug(),
                    "rows": values,
                }))
            }
            ReportKind::History { by, periods } | ReportKind::Burndown { by, periods } => {
                let burndown = matches!(report.kind, ReportKind::Burndown { .. });
                let points = query::report::history(db, self.store.ledger(), at, *by, *periods);
                let values: Vec<Value> = points
                    .iter()
                    .map(|point| {
                        json!({
                            "start": point.start.to_string(),
                            "end": point.end.to_string(),
                            "created": point.created,
                            "completed": point.completed,
                            "reopened": point.reopened,
                            "trashed": point.trashed,
                            "restored": point.restored,
                            "deleted": point.deleted,
                            "open": point.open,
                        })
                    })
                    .collect();
                Ok(json!({
                    "kind": if burndown { "burndown" } else { "history" },
                    "name": report.name,
                    "by": by.slug(),
                    "points": values,
                }))
            }
            ReportKind::Flow { board, by, periods } => {
                let Some(flow) = query::report::flow_report(
                    db,
                    self.store.ledger(),
                    at,
                    board.as_ref(),
                    *by,
                    *periods,
                ) else {
                    return Ok(json!({
                        "kind": "flow",
                        "name": report.name,
                        "board": null,
                        "message": "No boards yet",
                    }));
                };
                Ok(json!({
                    "kind": "flow",
                    "name": report.name,
                    "board": {"id": flow.board.to_string(), "name": flow.name},
                    "columns": flow.columns.iter().map(|column| json!({
                        "id": column.id.to_string(),
                        "name": column.name,
                        "kind": column.kind.slug(),
                    })).collect::<Vec<_>>(),
                    "aging": flow.aging.iter().map(|column| json!({
                        "id": column.id.to_string(),
                        "name": column.name,
                        "wip_limit": column.wip_limit,
                        "count": column.count,
                        "over_wip": column.over_wip,
                        "avg_age_hours": column.avg_age_hours,
                        "oldest_age_hours": column.oldest_age_hours,
                        "cards": column.cards.iter().map(|card| json!({
                            "task": card.task.to_string(),
                            "title": card.title,
                            "entered_at": card.entered_at.to_rfc3339(),
                            "age_hours": card.age_hours,
                        })).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                    "cycle": {
                        "count": flow.cycle.count,
                        "avg_hours": flow.cycle.avg_hours,
                        "median_hours": flow.cycle.median_hours,
                        "p90_hours": flow.cycle.p90_hours,
                        "completed": flow.cycle.completed.iter().map(|item| json!({
                            "task": item.task.to_string(),
                            "title": item.title,
                            "started_at": item.started_at.to_rfc3339(),
                            "completed_at": item.completed_at.to_rfc3339(),
                            "cycle_hours": item.cycle_hours,
                        })).collect::<Vec<_>>(),
                    },
                    "cumulative": flow.cumulative.iter().map(|point| json!({
                        "start": point.start.to_string(),
                        "end": point.end.to_string(),
                        "counts": point.counts,
                        "total": point.total,
                    })).collect::<Vec<_>>(),
                }))
            }
            ReportKind::List {
                group_by,
                sort,
                show_completed,
                columns,
            } => {
                let mut groups =
                    query::run(db, &report.filter, *sort, *group_by, *show_completed, at);
                if let Some(limit) = args.get("limit").and_then(Value::as_u64) {
                    let mut remaining = limit as usize;
                    groups = groups
                        .into_iter()
                        .filter_map(|mut group| {
                            if remaining == 0 {
                                return None;
                            }
                            group.rows.truncate(remaining);
                            remaining -= group.rows.len();
                            (!group.rows.is_empty()).then_some(group)
                        })
                        .collect();
                }
                let value = render::groups_value(db, &groups);
                Ok(json!({
                    "kind": "list",
                    "name": report.name,
                    "columns": columns,
                    "groups": value["groups"],
                    "count": value["count"],
                }))
            }
        }
    }

    fn tool_list_perspectives(&mut self, _args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let db = self.store.db();
        let mut rows: Vec<&Perspective> = db.perspectives.values().collect();
        rows.sort_by_key(|perspective| perspective.position);
        Ok(json!({
            "perspectives": rows.iter().map(|perspective| perspective_value(perspective)).collect::<Vec<_>>(),
        }))
    }

    fn tool_create_perspective(&mut self, args: &Value) -> Result<Value> {
        let name = require_string(args, "name")?;
        let mut perspective = Perspective::new(name);
        apply_perspective_args(&mut perspective, args)?;
        let outcome = self
            .store
            .execute(CoreCommand::SavePerspective { perspective })?;
        let saved = outcome
            .affected
            .first()
            .cloned()
            .ok_or_else(|| anyhow!("perspective was not saved"))?;
        let id = self.store.db().resolve_perspective(&saved)?;
        Ok(perspective_value(&self.store.db().perspectives[&id]))
    }

    fn tool_update_perspective(&mut self, args: &Value) -> Result<Value> {
        let id = find_perspective(self.store.db(), &require_string(args, "id")?)?;
        let mut perspective = self.store.db().perspectives[&id].clone();
        apply_perspective_args(&mut perspective, args)?;
        self.store
            .execute(CoreCommand::SavePerspective { perspective })?;
        Ok(perspective_value(&self.store.db().perspectives[&id]))
    }

    fn tool_delete_perspective(&mut self, args: &Value) -> Result<Value> {
        let id = find_perspective(self.store.db(), &require_string(args, "id")?)?;
        self.store
            .execute(CoreCommand::DeletePerspective { id: id.clone() })?;
        Ok(json!({"deleted": id.to_string()}))
    }

    // ---------------------------------------------------------------- boards

    fn tool_list_boards(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let include_archived = bool_arg(args, "include_archived")?.unwrap_or(false);
        let db = self.store.db();
        let mut boards: Vec<&flowlist_core::model::Board> = db
            .boards
            .values()
            .filter(|board| include_archived || !board.archived)
            .collect();
        boards.sort_by_key(|board| (board.position, board.name.to_lowercase()));
        let ids: Vec<BoardId> = boards.iter().map(|board| board.id.clone()).collect();
        Ok(json!({"boards": render::board_values(db, &ids)}))
    }

    fn tool_show_board(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let id = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        Ok(render::board_value(self.store.db(), &id, now()))
    }

    fn tool_create_board(&mut self, args: &Value) -> Result<Value> {
        let reference = now();
        let mut new_board = NewBoard::new(require_string(args, "name")?);
        if let Some(description) = string_arg(args, "description")? {
            new_board.description = description;
        }
        if let Some(filter) = string_arg(args, "filter")? {
            new_board.filter = parse_board_filter(self.store.db(), &filter, reference)?;
        }
        new_board.columns = mcp_board_columns(args)?;
        if let Some(swimlane) = string_arg(args, "swimlane_by")? {
            new_board.swimlane_by = parse_board_swimlane_arg(&swimlane)?;
        }
        if let Some(value) = args.get("card_fields") {
            new_board.card_fields = mcp_board_card_fields(value)?;
        }
        if let Some(icon) = string_arg(args, "icon")? {
            new_board.icon = Some(parse_project_icon(&icon)?);
        }
        let outcome = self.store.execute(CoreCommand::CreateBoard(new_board))?;
        let created = outcome
            .created
            .first()
            .ok_or_else(|| anyhow!("board was not created"))?;
        let id = resolve_board_id(self.store.db(), created)?;
        Ok(render::board_value(self.store.db(), &id, now()))
    }

    fn tool_update_board(&mut self, args: &Value) -> Result<Value> {
        let reference = now();
        let id = resolve_board_id(
            self.store.db(),
            &require_string(args, "id").or_else(|_| require_string(args, "board"))?,
        )?;
        let mut patch = BoardPatch::default();
        if let Some(name) = string_arg(args, "name")? {
            patch.name = Some(name);
        }
        if let Some(description) = string_arg(args, "description")? {
            patch.description = Some(description);
        }
        if let Some(filter) = string_arg(args, "filter")? {
            patch.filter = Some(parse_board_filter(self.store.db(), &filter, reference)?);
        }
        if let Some(swimlane) = string_arg(args, "swimlane_by")? {
            patch.swimlane_by = Some(parse_board_swimlane_arg(&swimlane)?);
        }
        if let Some(value) = args.get("card_fields") {
            patch.card_fields = Some(mcp_board_card_fields(value)?);
        }
        if let Some(archived) = bool_arg(args, "archived")? {
            patch.archived = Some(archived);
        }
        if let Some(position) = optional_u32(args, "position")? {
            patch.position = Some(position);
        }
        if let Some(icon) = string_arg(args, "icon")? {
            patch.icon = Some(if icon.eq_ignore_ascii_case("none") {
                None
            } else {
                Some(parse_project_icon(&icon)?)
            });
        }
        self.store.execute(CoreCommand::UpdateBoard {
            id: id.clone(),
            patch,
        })?;
        Ok(render::board_value(self.store.db(), &id, now()))
    }

    fn tool_delete_board(&mut self, args: &Value) -> Result<Value> {
        let id = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        self.store
            .execute(CoreCommand::DeleteBoard { id: id.clone() })?;
        Ok(json!({"deleted": id.to_string()}))
    }

    fn tool_add_board_column(&mut self, args: &Value) -> Result<Value> {
        let board = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        let name = require_string(args, "name")?;
        let mut column = if bool_arg(args, "done")?.unwrap_or(false) {
            BoardColumn::done(name)
        } else {
            BoardColumn::new(name)
        };
        if let Some(limit) = optional_u32(args, "wip_limit")? {
            column.wip_limit = Some(limit);
        }
        if let Some(policy) = string_arg(args, "wip_policy")? {
            column.wip_policy = parse_board_wip_policy(&policy)?;
        }
        if let Some(color) = string_arg(args, "color")? {
            column.color = Some(color);
        }
        if let Some(description) = string_arg(args, "description")? {
            column.description = description;
        }
        let position = if let Some(before) = string_arg(args, "before")? {
            ColumnPosition::Before(resolve_board_column_id(self.store.db(), &board, &before)?)
        } else if let Some(after) = string_arg(args, "after")? {
            ColumnPosition::After(resolve_board_column_id(self.store.db(), &board, &after)?)
        } else if bool_arg(args, "start")?.unwrap_or(false) {
            ColumnPosition::Start
        } else {
            ColumnPosition::End
        };
        self.store.execute(CoreCommand::AddBoardColumn {
            board: board.clone(),
            column,
            position,
        })?;
        Ok(render::board_value(self.store.db(), &board, now()))
    }

    fn tool_update_board_column(&mut self, args: &Value) -> Result<Value> {
        let board = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        let column =
            resolve_board_column_id(self.store.db(), &board, &require_string(args, "column")?)?;
        let mut patch = BoardColumnPatch::default();
        if let Some(name) = string_arg(args, "name")? {
            patch.name = Some(name);
        }
        if let Some(value) = args.get("wip_limit") {
            if value.is_null() {
                patch.wip_limit = Some(None);
            } else if let Some(limit) = value.as_u64() {
                patch.wip_limit = Some(Some(limit as u32));
            } else {
                bail!("wip_limit must be a positive integer or null");
            }
        }
        if let Some(policy) = string_arg(args, "wip_policy")? {
            patch.wip_policy = Some(parse_board_wip_policy(&policy)?);
        }
        if let Some(value) = args.get("color") {
            patch.color = if value.is_null() {
                Some(None)
            } else if let Some(color) = value.as_str() {
                Some(Some(color.to_string()))
            } else {
                bail!("color must be a string or null");
            };
        }
        if let Some(description) = string_arg(args, "description")? {
            patch.description = Some(description);
        }
        self.store.execute(CoreCommand::UpdateBoardColumn {
            board: board.clone(),
            column,
            patch,
        })?;
        Ok(render::board_value(self.store.db(), &board, now()))
    }

    fn tool_move_board_column(&mut self, args: &Value) -> Result<Value> {
        let board = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        let column =
            resolve_board_column_id(self.store.db(), &board, &require_string(args, "column")?)?;
        let position = if let Some(before) = string_arg(args, "before")? {
            ColumnPosition::Before(resolve_board_column_id(self.store.db(), &board, &before)?)
        } else if let Some(after) = string_arg(args, "after")? {
            ColumnPosition::After(resolve_board_column_id(self.store.db(), &board, &after)?)
        } else if bool_arg(args, "start")?.unwrap_or(false) {
            ColumnPosition::Start
        } else {
            ColumnPosition::End
        };
        self.store.execute(CoreCommand::MoveBoardColumn {
            board: board.clone(),
            column,
            position,
        })?;
        Ok(render::board_value(self.store.db(), &board, now()))
    }

    fn tool_remove_board_column(&mut self, args: &Value) -> Result<Value> {
        let board = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        let column =
            resolve_board_column_id(self.store.db(), &board, &require_string(args, "column")?)?;
        let move_to = match string_arg(args, "move_to")? {
            Some(spec) => Some(resolve_board_column_id(self.store.db(), &board, &spec)?),
            None => None,
        };
        let outcome = self.store.execute(CoreCommand::RemoveBoardColumn {
            board: board.clone(),
            column,
            move_to,
        })?;
        Ok(json!({
            "message": outcome.message,
            "board": render::board_value(self.store.db(), &board, now()),
        }))
    }

    fn tool_move_card(&mut self, args: &Value) -> Result<Value> {
        let board = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        let task = self
            .store
            .db()
            .resolve_task(&require_string(args, "task")?)?;
        let column =
            resolve_board_column_id(self.store.db(), &board, &require_string(args, "column")?)?;
        let position = if bool_arg(args, "top")?.unwrap_or(false) {
            CardPosition::Top
        } else if let Some(before) = string_arg(args, "before")? {
            CardPosition::Before(self.store.db().resolve_task(&before)?)
        } else if let Some(after) = string_arg(args, "after")? {
            CardPosition::After(self.store.db().resolve_task(&after)?)
        } else {
            CardPosition::Bottom
        };
        let force = bool_arg(args, "force")?.unwrap_or(false);
        let outcome = self.store.execute(CoreCommand::MoveCard {
            board: board.clone(),
            task,
            column,
            position,
            force,
        })?;
        Ok(json!({
            "message": outcome.message,
            "label": outcome.label,
            "affected": outcome.affected,
            "board": render::board_value(self.store.db(), &board, now()),
        }))
    }

    fn tool_add_tasks_to_board(&mut self, args: &Value) -> Result<Value> {
        let board = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        let column =
            resolve_board_column_id(self.store.db(), &board, &require_string(args, "column")?)?;
        let specs = id_list(args, "ids").or_else(|_| id_list(args, "tasks"))?;
        let mut ids = Vec::with_capacity(specs.len());
        for spec in specs {
            ids.push(self.store.db().resolve_task(&spec)?);
        }
        let position = if bool_arg(args, "top")?.unwrap_or(false) {
            CardPosition::Top
        } else if let Some(before) = string_arg(args, "before")? {
            CardPosition::Before(self.store.db().resolve_task(&before)?)
        } else if let Some(after) = string_arg(args, "after")? {
            CardPosition::After(self.store.db().resolve_task(&after)?)
        } else {
            CardPosition::Bottom
        };
        let force = bool_arg(args, "force")?.unwrap_or(false);
        let outcome = self.store.execute(CoreCommand::AddTasksToBoard {
            board: board.clone(),
            column,
            ids,
            position,
            force,
        })?;
        Ok(json!({
            "message": outcome.message,
            "label": outcome.label,
            "affected": outcome.affected,
            "board": render::board_value(self.store.db(), &board, now()),
        }))
    }

    fn tool_remove_card(&mut self, args: &Value) -> Result<Value> {
        let board = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        let task = self
            .store
            .db()
            .resolve_task(&require_string(args, "task")?)?;
        let outcome = self.store.execute(CoreCommand::RemoveCardPlacement {
            board: board.clone(),
            task,
        })?;
        Ok(json!({
            "message": outcome.message,
            "board": render::board_value(self.store.db(), &board, now()),
        }))
    }

    fn tool_set_card_color(&mut self, args: &Value) -> Result<Value> {
        let board = resolve_board_id(self.store.db(), &require_string(args, "board")?)?;
        let task = self
            .store
            .db()
            .resolve_task(&require_string(args, "task")?)?;
        let color = require_string(args, "color")?;
        let outcome = self.store.execute(CoreCommand::SetCardColor {
            board: board.clone(),
            task,
            color: Some(color),
        })?;
        Ok(json!({
            "message": outcome.message,
            "label": outcome.label,
            "affected": outcome.affected,
            "board": render::board_value(self.store.db(), &board, now()),
        }))
    }

    // -------------------------------------------------------------- settings

    fn tool_get_settings(&mut self, _args: &Value) -> Result<Value> {
        self.store.refresh()?;
        Ok(render::settings_value(self.store.db()))
    }

    fn tool_update_settings(&mut self, args: &Value) -> Result<Value> {
        let patch = settings_patch(args, self.store.db())?;
        self.store.execute(CoreCommand::UpdateSettings(patch))?;
        Ok(render::settings_value(self.store.db()))
    }

    // --------------------------------------------------------------- review

    fn tool_review_list(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let _ = args;
        let db = self.store.db();
        let ids = query::review_projects(db, now());
        Ok(json!({
            "projects": ids.iter().map(|id| render::project_value(db, id)).collect::<Vec<_>>(),
        }))
    }

    fn tool_complete_review(&mut self, args: &Value) -> Result<Value> {
        let id = self
            .store
            .db()
            .resolve_project(&require_string(args, "id")?)?;
        let reviewed_on = match string_arg(args, "on")? {
            Some(value) => flowlist_core::parse::parse_date(&value, now())?,
            None => local_date(now()),
        };
        self.store.execute(CoreCommand::CompleteReview {
            id: id.clone(),
            reviewed_on,
        })?;
        Ok(render::project_value(self.store.db(), &id))
    }

    // ------------------------------------------------------------- library

    fn tool_stats(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let _ = args;
        let counts = stats::compute(self.store.db(), now());
        Ok(render::stats_value(&counts))
    }

    fn tool_undo(&mut self, args: &Value, redo: bool) -> Result<Value> {
        let steps = args
            .get("steps")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .max(1) as usize;
        let mut labels = Vec::new();
        for _ in 0..steps {
            let outcome = if redo {
                self.store.redo()?
            } else {
                self.store.undo()?
            };
            labels.push(outcome.label);
        }
        Ok(json!({"steps": labels}))
    }

    fn tool_export(&mut self, args: &Value) -> Result<Value> {
        let format = string_arg(args, "format")?.unwrap_or_else(|| "json".to_string());
        let content = match format.to_lowercase().as_str() {
            "json" => self.store.export_json()?,
            "taskpaper" | "tp" => taskpaper::export(&self.store.sealed_data()?.db),
            other => bail!("unknown export format: {other}"),
        };
        Ok(json!({"format": format, "content": content}))
    }

    fn tool_import(&mut self, args: &Value) -> Result<Value> {
        let data = require_string(args, "data")?;
        let format = string_arg(args, "format")?.unwrap_or_else(|| "auto".to_string());
        let normalised = format.to_lowercase();
        let resolved = match normalised.as_str() {
            "auto" => {
                if data.trim_start().starts_with('{') {
                    "json"
                } else {
                    "taskpaper"
                }
            }
            other => other,
        };
        let mode = if bool_arg(args, "merge")?.unwrap_or(false) {
            ImportMode::Merge
        } else {
            ImportMode::Replace
        };
        let outcome = if resolved == "json" {
            let file = export::from_json_file(&data)?;
            let has_archive = file
                .archive
                .as_ref()
                .is_some_and(|archive| !archive.is_empty());
            if file.vault.is_some() || has_archive {
                if mode == ImportMode::Merge {
                    bail!(
                        "Importing a vaulted library or compacted archive in merge mode is not supported; use replace."
                    );
                }
                self.store.import_data_file(file)?
            } else {
                self.store
                    .execute(CoreCommand::Import { db: file.db, mode })?
            }
        } else if resolved == "taskpaper" || resolved == "tp" {
            let db = taskpaper::import(&data)?;
            self.store.execute(CoreCommand::Import { db, mode })?
        } else {
            bail!("unknown import format: {resolved}")
        };
        Ok(json!({
            "label": outcome.label,
            "message": outcome.message,
            "tasks": self.store.db().tasks.len(),
            "projects": self.store.db().projects.len(),
        }))
    }

    fn tool_ledger_info(&mut self, _args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let summary = self.store.ledger().summary();
        Ok(json!({
            "schema_version": summary.schema_version,
            "events": summary.events,
            "rollups": summary.rollups,
            "compacted_through": summary.compacted_through.map(|date| date.to_string()),
            "oldest_event": summary.oldest_event.map(|at| at.to_rfc3339()),
            "newest_event": summary.newest_event.map(|at| at.to_rfc3339()),
            "task_states": summary.task_states,
            "boards": summary.boards,
            "active_board_cards": summary.active_board_cards,
        }))
    }

    fn tool_compact_ledger(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let today = local_date(now());
        let before = string_arg(args, "before")?;
        let days = optional_u32(args, "days")?;
        if before.is_some() && days.is_some() {
            bail!("pass either days or before, not both");
        }
        let cutoff = if let Some(before) = before {
            parse_stamp(&before, now())
                .map_err(|error| anyhow!("invalid before date: {error}"))?
                .local_date()
        } else {
            let days = days.unwrap_or(90);
            if days == 0 {
                bail!("days must be at least 1");
            }
            today - chrono::Duration::days(days as i64 - 1)
        };
        if cutoff > today {
            bail!("compaction cutoff cannot be in the future");
        }
        let dry_run = bool_arg(args, "dry_run")?.unwrap_or(false);
        let outcome = self.store.compact_ledger(cutoff, dry_run)?;
        Ok(json!({
            "dry_run": dry_run,
            "cutoff": outcome.cutoff.to_string(),
            "compacted_through": outcome.compacted_through.map(|date| date.to_string()),
            "changed": outcome.changed,
            "removed_events": outcome.removed_events,
            "kept_events": outcome.kept_events,
            "rollup_days": outcome.rollup_days,
            "new_rollup_days": outcome.new_rollup_days,
        }))
    }

    fn sync_transport(args: &Value) -> Result<Option<Box<dyn flowlist_core::sync::SyncTransport>>> {
        use flowlist_core::sync::{SyncStore, SyncTransport};
        let store = string_arg(args, "store")?;
        let url = string_arg(args, "url")?;
        match (store, url) {
            (Some(_), Some(_)) => bail!("pass either store or url, not both"),
            (None, None) => {
                if args.get("token").is_some()
                    || args.get("ca_cert").is_some()
                    || args.get("fingerprint").is_some()
                {
                    bail!("token, ca_cert and fingerprint require url");
                }
                Ok(None)
            }
            (Some(path), None) => {
                if args.get("token").is_some()
                    || args.get("ca_cert").is_some()
                    || args.get("fingerprint").is_some()
                {
                    bail!("token, ca_cert and fingerprint require url");
                }
                let store = SyncStore::open(path)?;
                Ok(Some(Box::new(store) as Box<dyn SyncTransport>))
            }
            (None, Some(url)) => {
                let token = string_arg(args, "token")?;
                let ca_cert = string_arg(args, "ca_cert")?;
                let fingerprint = string_arg(args, "fingerprint")?;
                let client = crate::sync_https::HttpSyncClient::with_fingerprint(
                    &url,
                    token.as_deref(),
                    ca_cert.as_deref().map(std::path::Path::new),
                    fingerprint.as_deref(),
                )?;
                Ok(Some(Box::new(client) as Box<dyn SyncTransport>))
            }
        }
    }

    fn tool_sync_init(&mut self, _args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let outcome = self.store.sync_init()?;
        Ok(serde_json::to_value(outcome)?)
    }

    fn tool_sync_status(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let mut status = self.store.sync_status(None)?;
        if let Some(transport) = Self::sync_transport(args)? {
            status.store = Some(transport.status()?);
        }
        Ok(serde_json::to_value(status)?)
    }

    fn tool_sync_push(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let transport = Self::sync_transport(args)?.ok_or_else(|| anyhow!("pass store or url"))?;
        let outcome = self.store.sync_push_backend(&*transport)?;
        Ok(serde_json::to_value(outcome)?)
    }

    fn tool_sync_pull(&mut self, args: &Value) -> Result<Value> {
        let transport = Self::sync_transport(args)?.ok_or_else(|| anyhow!("pass store or url"))?;
        let outcome = self.store.sync_pull_backend(&*transport)?;
        Ok(serde_json::to_value(outcome)?)
    }

    fn tool_sync_compact(&mut self, _args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let outcome = self.store.sync_compact()?;
        Ok(serde_json::to_value(outcome)?)
    }

    fn tool_sync_compact_store(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let transport = Self::sync_transport(args)?.ok_or_else(|| anyhow!("pass store or url"))?;
        self.store.sync_pull_backend(&*transport)?;
        self.store.sync_push_backend(&*transport)?;
        self.store.sync_pull_backend(&*transport)?;
        let outcome = self.store.sync_compact_store_backend(&*transport)?;
        Ok(serde_json::to_value(outcome)?)
    }

    fn tool_library_info(&mut self, args: &Value) -> Result<Value> {
        self.store.refresh()?;
        let _ = args;
        let db = self.store.db();
        let counts = stats::compute(db, now());
        let paths = self.store.paths();
        let ledger = self.store.ledger().summary();
        Ok(json!({
            "name": "Flowlist",
            "version": SERVER_VERSION,
            "schema_version": persist::SCHEMA_VERSION,
            "revision": self.store.revision(),
            "root": paths.root.display().to_string(),
            "data_file": paths.data().display().to_string(),
            "history_file": paths.history().display().to_string(),
            "ledger": {
                "events": ledger.events,
                "rollups": ledger.rollups,
                "compacted_through": ledger.compacted_through.map(|date| date.to_string()),
            },
            "can_undo": self.store.can_undo(),
            "can_redo": self.store.can_redo(),
            "undo_label": self.store.undo_label(),
            "redo_label": self.store.redo_label(),
            "stats": render::stats_value(&counts),
            "builtin_perspectives": BuiltinPerspective::ALL.iter().map(|perspective| json!({
                "slug": perspective.slug(),
                "name": perspective.label(),
            })).collect::<Vec<_>>(),
        }))
    }

    // -------------------------------------------------------------- helpers

    fn ensure_folder(&mut self, path: &str) -> Result<FolderId> {
        self.ensure_folder_with_fullscreen(path, false)
    }

    fn ensure_folder_with_fullscreen(
        &mut self,
        path: &str,
        fullscreen_reminder: bool,
    ) -> Result<FolderId> {
        let parts: Vec<&str> = path
            .split('/')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        let last = parts.len().saturating_sub(1);
        let mut parent: Option<FolderId> = None;
        for (index, part) in parts.iter().enumerate() {
            let siblings = self.store.db().container_children(parent.clone()).to_vec();
            let existing = siblings.into_iter().find_map(|container| match container {
                ContainerId::Folder(id) => self
                    .store
                    .db()
                    .folders
                    .get(&id)
                    .filter(|folder| folder.name.eq_ignore_ascii_case(part))
                    .map(|_| id),
                ContainerId::Project(_) => None,
            });
            parent = Some(match existing {
                Some(id) => id,
                None => {
                    let outcome = self.store.execute(CoreCommand::CreateFolder {
                        name: part.to_string(),
                        parent: parent.clone(),
                        position: ContainerPosition::End,
                        fullscreen_reminder: fullscreen_reminder && index == last,
                    })?;
                    let created = outcome
                        .created
                        .first()
                        .cloned()
                        .ok_or_else(|| anyhow!("folder was not created"))?;
                    self.store.db().resolve_folder(&created)?
                }
            });
        }
        parent.ok_or_else(|| anyhow!("empty folder path"))
    }

    fn ensure_tag_chain(&mut self, path: &str) -> Result<TagId> {
        let mut parent: Option<TagId> = None;
        for part in path
            .split('/')
            .map(str::trim)
            .filter(|part| !part.is_empty())
        {
            let siblings: Vec<TagId> = match &parent {
                Some(id) => self.store.db().tag_children(id).to_vec(),
                None => self.store.db().tag_roots().to_vec(),
            };
            let existing = siblings.into_iter().find(|id| {
                self.store
                    .db()
                    .tags
                    .get(id)
                    .is_some_and(|tag| tag.name.eq_ignore_ascii_case(part))
            });
            parent = Some(match existing {
                Some(id) => id,
                None => {
                    let outcome = self.store.execute(CoreCommand::CreateTag {
                        name: part.to_string(),
                        parent: parent.clone(),
                        status: TagStatus::Available,
                        location: None,
                        position: Position::End,
                    })?;
                    let created = outcome.created.first().cloned().unwrap_or_default();
                    self.store.db().resolve_tag(&created)?
                }
            });
        }
        parent.ok_or_else(|| anyhow!("empty tag path"))
    }

    fn read_resource(&mut self, params: &Value) -> Result<Value> {
        let uri = params
            .get("uri")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("resources/read requires a uri"))?;
        match uri {
            "flowlist://library/summary" => {
                self.store.refresh()?;
                let db = self.store.db();
                let counts = stats::compute(db, now());
                let summary = json!({
                    "root": self.store.paths().root.display().to_string(),
                    "revision": self.store.revision(),
                    "counts": render::stats_value(&counts),
                    "review": query::review_projects(db, now()).iter().map(|id| render::project_value(db, id)).collect::<Vec<_>>(),
                });
                Ok(json!({
                    "contents": [{
                        "uri": uri,
                        "mimeType": "application/json",
                        "text": serde_json::to_string_pretty(&summary)?,
                    }]
                }))
            }
            other => bail!("unknown resource: {other}"),
        }
    }
}

fn is_modern(params: &Value) -> bool {
    params
        .get("_meta")
        .and_then(|meta| meta.get("io.modelcontextprotocol/protocolVersion"))
        .is_some()
        || params
            .get("protocolVersion")
            .and_then(Value::as_str)
            .is_some_and(|version| version >= MODERN_PROTOCOL)
}

fn capabilities() -> Value {
    json!({
        "tools": {"listChanged": false},
        "resources": {"subscribe": false, "listChanged": false},
        "prompts": {"listChanged": false},
        "logging": {},
    })
}

fn discover() -> Value {
    json!({
        "supportedVersions": SUPPORTED_PROTOCOLS,
        "capabilities": capabilities(),
        "serverInfo": {"name": SERVER_NAME, "version": SERVER_VERSION},
    })
}

fn resources_list() -> Vec<Value> {
    vec![json!({
        "uri": "flowlist://library/summary",
        "name": "Library summary",
        "description": "Counts, review queue and library location",
        "mimeType": "application/json",
    })]
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message},
    })
}

// ------------------------------------------------------------------- schemas

fn tool(name: &str, description: &str, input_schema: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema,
    })
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn s(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

fn b(description: &str) -> Value {
    json!({"type": "boolean", "description": description})
}

fn n(description: &str) -> Value {
    json!({"type": "integer", "description": description})
}

fn arr(description: &str) -> Value {
    json!({"type": "array", "items": {"type": "string"}, "description": description})
}

fn obj(description: &str) -> Value {
    json!({
        "type": "object",
        "additionalProperties": {"type": "string"},
        "description": description
    })
}

fn tool_definitions() -> Vec<Value> {
    vec![
        tool(
            "capture",
            "Add a task. Supports quick-entry text in `title`, or explicit project/tags/due/defer/estimate fields.",
            schema(
                json!({
                    "title": s("Task title (quick-entry syntax allowed: #tag ::Project @1 due:tomorrow planned:(next monday) est:30m !; @1/@2/@3 set priority)"),
                    "notes": s("Notes"),
                    "project": s("Project or Folder/Project path; created when missing"),
                    "tags": arr("Tag paths such as [\"Errands\", \"Errands/Phone\"]"),
                    "parent": s("Parent task id"),
                    "due": s("Natural-language due date, e.g. tomorrow, next friday 5pm, 2026-12-01; append an IANA zone such as America/New_York to fix the moment (dates float by default)"),
                    "defer": s("Natural-language defer date; append an IANA zone to fix the moment"),
                    "planned": s("Natural-language planned date (never changes availability); append an IANA zone to fix the moment"),
                    "estimate_min": n("Estimated minutes"),
                    "flagged": b("Flag the task"),
                    "priority": s("low | medium | high, or null to clear"),
                    "alerts": s("Alerts such as due:-15m, defer, planned:+1h"),
                    "removed_notifications": arr("Default notification types to remove: defer, planned, latest_start, due"),
                    "custom_notifications": arr("Absolute custom notification dates"),
                    "repeat": s("Repeat rule, e.g. every 2 weeks after completion"),
                    "sequential": b("Work through subtasks in order"),
                    "fullscreen_reminder": b("Opt this task into full-screen reminders"),
                    "attachments": arr("Local file paths or http(s) links to reference"),
                    "depends": arr("Task ids this task depends on"),
                    "udas": obj("User-defined attribute values, e.g. {\"size\": \"L\"}"),
                    "assignee": s("Workspace assignee: actor object, actor id/provider:id, or \"me\""),
                    "created_by": s("Optional workspace creator actor object or id (defaults to actor/workspace me)"),
                    "external_ref": s("Link to an external record: object with provider, workspace_id, entity_type, entity_id (optional company_id, url, summary) or compact provider:workspace:type:id string"),
                    "actor": s("Acting workspace actor object or id; defaults to workspace me"),
                }),
                &["title"],
            ),
        ),
        tool(
            "add_task",
            "Alias of capture.",
            schema(
                json!({
                    "title": s("Task title (quick-entry syntax allowed)"),
                    "notes": s("Notes"),
                    "project": s("Project path"),
                    "project_path": s("Alias of project"),
                    "tags": arr("Tag paths"),
                    "parent": s("Parent task id"),
                    "due": s("Due date"),
                    "defer": s("Defer date"),
                    "planned": s("Planned date"),
                    "estimate_min": n("Estimated minutes"),
                    "flagged": b("Flag the task"),
                    "priority": s("low | medium | high"),
                    "alerts": s("Extra relative alerts such as due:-15m, defer"),
                    "removed_notifications": arr("Default notification types to remove: defer, planned, latest_start, due"),
                    "custom_notifications": arr("Absolute custom notification dates"),
                    "repeat": s("Repeat rule"),
                    "sequential": b("Sequential children"),
                    "fullscreen_reminder": b("Opt this task into full-screen reminders"),
                    "attachments": arr("Local file paths or http(s) links to reference"),
                    "depends": arr("Task ids this task depends on"),
                    "udas": obj("User-defined attribute values, e.g. {\"size\": \"L\"}"),
                    "assignee": s("Workspace assignee: actor object, actor id/provider:id, or \"me\""),
                    "created_by": s("Optional workspace creator actor object or id (defaults to actor/workspace me)"),
                    "external_ref": s("Link to an external record: object with provider, workspace_id, entity_type, entity_id (optional company_id, url, summary) or compact string"),
                    "actor": s("Acting workspace actor object or id; defaults to workspace me"),
                }),
                &["title"],
            ),
        ),
        tool(
            "get_task",
            "Fetch one task by id or unique id prefix.",
            schema(json!({"id": s("Task id or prefix")}), &["id"]),
        ),
        tool(
            "annotate_task",
            "Append a timestamped annotation to a task.",
            schema(
                json!({"id": s("Task id or prefix"), "text": s("Annotation text")}),
                &["id", "text"],
            ),
        ),
        tool(
            "denotate_task",
            "Remove an annotation by exact text or substring, or all annotations with all=true.",
            schema(
                json!({"id": s("Task id or prefix"), "text": s("Annotation text to remove"), "all": b("Remove every annotation")}),
                &["id"],
            ),
        ),
        tool(
            "start_task",
            "Mark a task as active (started now).",
            schema(json!({"id": s("Task id or prefix")}), &["id"]),
        ),
        tool(
            "stop_task",
            "Clear the active marker from a task.",
            schema(json!({"id": s("Task id or prefix")}), &["id"]),
        ),
        tool(
            "claim_task",
            "Atomically claim an unassigned shared-workspace task as the current actor.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "actor": s("Acting workspace actor object or id; defaults to workspace me"),
                }),
                &["id"],
            ),
        ),
        tool(
            "duplicate_task",
            "Clone a task with a fresh id; completion, Trash and active state reset.",
            schema(json!({"id": s("Task id or prefix")}), &["id"]),
        ),
        tool(
            "update_task",
            "Update a task. Omit a field to leave it unchanged; send null (or \"none\") to clear a date, estimate, project or parent.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "title": s("New title"),
                    "notes": s("New notes"),
                    "due": s("Due date, or null to clear"),
                    "defer": s("Defer date, or null to clear"),
                    "planned": s("Planned date, or null to clear"),
                    "estimate_min": n("Estimated minutes, or null to clear"),
                    "estimate": s("Duration string such as 1h30m"),
                    "flagged": b("Flag state"),
                    "priority": s("low | medium | high, or null to clear"),
                    "alerts": s("Extra relative alerts such as due:-15m, defer; none clears them"),
                    "removed_notifications": arr("Default notification types to remove: defer, planned, latest_start, due"),
                    "custom_notifications": arr("Absolute custom notification dates, or null/[] to clear"),
                    "repeat": s("Repeat rule, or null to clear"),
                    "project": s("Project name, Folder/Project path or id, or null to move to the inbox"),
                    "project_path": s("Alias of project"),
                    "parent": s("Parent task id, or null to clear"),
                    "sequential": b("Sequential children"),
                    "step_mode": s("parallel | sequential | one_off"),
                    "fullscreen_reminder": b("Opt this task into full-screen reminders"),
                    "attachments": arr("Replace the task's attachment paths and links"),
                    "clear_attachments": b("Remove every attachment"),
                    "depends": arr("Replace dependencies with these task ids; null clears them"),
                    "depends_add": arr("Add dependencies on these task ids"),
                    "depends_remove": arr("Remove dependencies on these task ids"),
                    "udas": obj("Set user-defined attribute values, e.g. {\"size\": \"L\"}"),
                    "remove_udas": arr("Clear user-defined attributes by name"),
                    "assignee": s("Workspace assignee: actor object, actor id/provider:id, \"me\", or null/\"none\" to clear"),
                    "external_ref": s("External record link object/compact string, or null/\"none\" to clear"),
                    "actor": s("Acting workspace actor object or id; defaults to workspace me"),
                }),
                &["id"],
            ),
        ),
        tool(
            "complete_task",
            "Complete a task (or reopen it with completed=false). Completing a repeating task creates its next occurrence.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "completed": b("Defaults to true; false reopens the task"),
                }),
                &["id"],
            ),
        ),
        tool(
            "delete_task",
            "Move a task and all of its subtasks to Trash. Set series to move every occurrence of a repeating task too. Use purge_tasks to delete permanently.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "series": b("Move the whole repeating series to Trash"),
                }),
                &["id"],
            ),
        ),
        tool(
            "list_trash",
            "List tasks currently in Trash.",
            schema(json!({}), &[]),
        ),
        tool(
            "restore_tasks",
            "Restore one or more tasks (and their subtrees) from Trash.",
            schema(json!({"ids": arr("Task ids or prefixes")}), &["ids"]),
        ),
        tool(
            "purge_tasks",
            "Permanently delete one or more tasks from Trash.",
            schema(json!({"ids": arr("Task ids or prefixes")}), &["ids"]),
        ),
        tool(
            "empty_trash",
            "Permanently delete every task currently in Trash.",
            schema(json!({}), &[]),
        ),
        tool(
            "list_archive",
            "List and search compacted archived projects and completed tasks. Use compact_archive to move old resolved items in, restore_archive to bring them back, and delete_archive to remove them permanently.",
            schema(
                json!({"query": s("Optional text to filter titles, notes, project paths and tags")}),
                &[],
            ),
        ),
        tool(
            "search_archive",
            "Search compacted archived projects and completed tasks. Alias of list_archive with a query.",
            schema(
                json!({"query": s("Text to filter titles, notes, project paths and tags")}),
                &[],
            ),
        ),
        tool(
            "compact_archive",
            "Move archived projects and/or completed tasks older than N days into the compacted archive (undoable).",
            schema(
                json!({
                    "projects_days": n("Compact archived projects older than this many days"),
                    "tasks_days": n("Compact completed tasks older than this many days"),
                }),
                &[],
            ),
        ),
        tool(
            "restore_archive",
            "Restore compacted projects or completed tasks to the active library.",
            schema(
                json!({"ids": arr("Compacted project or task ids or prefixes")}),
                &["ids"],
            ),
        ),
        tool(
            "delete_archive",
            "Permanently delete compacted projects or completed tasks.",
            schema(
                json!({"ids": arr("Compacted project or task ids or prefixes")}),
                &["ids"],
            ),
        ),
        tool(
            "move_task",
            "Move a task to the inbox, a project or another task.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "project": s("Destination project path"),
                    "parent": s("Destination parent task id"),
                    "inbox": b("Move to the inbox"),
                    "before": s("Place before this sibling task id"),
                    "after": s("Place after this sibling task id"),
                }),
                &["id"],
            ),
        ),
        tool(
            "convert_task_to_project",
            "Turn a task and its top-level subtasks into a project, in one undoable step.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "folder": s("Folder path for the new project"),
                }),
                &["id"],
            ),
        ),
        tool(
            "set_task_tags",
            "Add or remove tags on a task.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "add": arr("Tag paths to add"),
                    "remove": arr("Tag paths or ids to remove"),
                }),
                &["id"],
            ),
        ),
        tool(
            "list_checklist",
            "List the checklist items of a task with their ids and completion state.",
            schema(json!({"id": s("Task id or prefix")}), &["id"]),
        ),
        tool(
            "add_checklist_item",
            "Append a checklist item to a task. Checklist items are lightweight steps and never appear as tasks.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "title": s("Checklist item title"),
                    "position": n("Insert before this zero-based index; omit to append"),
                }),
                &["id", "title"],
            ),
        ),
        tool(
            "update_checklist_item",
            "Rename a checklist item or mark it complete/incomplete.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "item": s("Checklist item id or prefix"),
                    "title": s("New title"),
                    "completed": b("Completion state"),
                }),
                &["id", "item"],
            ),
        ),
        tool(
            "delete_checklist_item",
            "Remove a checklist item from a task.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "item": s("Checklist item id or prefix"),
                }),
                &["id", "item"],
            ),
        ),
        tool(
            "move_checklist_item",
            "Move a checklist item to a zero-based index.",
            schema(
                json!({
                    "id": s("Task id or prefix"),
                    "item": s("Checklist item id or prefix"),
                    "to": n("Destination index"),
                }),
                &["id", "item", "to"],
            ),
        ),
        tool(
            "list_tasks",
            "List tasks using a built-in view (inbox, today, projects, forecast, flagged, tags, completed, archive, changed, attachments, nearby, fullscreen, review, trash) or a filter.",
            schema(
                json!({
                    "view": s("all | inbox | today | projects | forecast | flagged | tags | completed | archive | changed | attachments | nearby | fullscreen | review | trash | custom"),
                    "perspective": s("Custom perspective name or id (with view=custom, or omit view)"),
                    "project": s("Project path filter"),
                    "folder": s("Folder path filter (includes child folders)"),
                    "tags": arr("Tag paths; all must match"),
                    "search": s("Text search filter"),
                    "available": b("Only currently available tasks"),
                    "flagged": b("Only flagged tasks"),
                    "inbox": b("Only inbox tasks"),
                    "completed": b("Only completed tasks"),
                    "priority": s("low | medium | high"),
                    "due": s("Due window: today, overdue, tomorrow, next7, next30, none, or a date"),
                    "planned": s("Planned window: today, overdue, tomorrow, next7, next30, none, or a date"),
                    "filter": s("A JSON FilterNode tree, used instead of the shorthand filters"),
                    "sort": s("manual | due | defer | planned | name | priority | flagged | estimate | created | completed | due_flagged | tag | added | changed | dropped | review | urgency | uda.<name>"),
                    "group": s("none | project | folder | tag | tags_combined | due | defer | planned | completed | dropped | added | changed | review | flagged | estimate"),
                    "show_completed": b("Include completed tasks"),
                    "active": b("Only started tasks"),
                    "ready": b("Only available open tasks"),
                    "assignee": s("Workspace assignee filter: \"me\", \"unassigned\", \"none\", or an actor id/provider:id"),
                    "actor": s("Acting workspace actor object or id for assignee=me; defaults to workspace me"),
                    "limit": n("Maximum number of rows"),
                }),
                &[],
            ),
        ),
        tool(
            "search",
            "Search tasks, projects, folders, tags and perspectives.",
            schema(
                json!({
                    "query": s("Search text"),
                    "limit": n("Maximum hits (default 25)"),
                }),
                &["query"],
            ),
        ),
        tool(
            "list_projects",
            "List projects in library order.",
            schema(
                json!({"include_closed": b("Include done, dropped and archived projects")}),
                &[],
            ),
        ),
        tool(
            "create_project",
            "Create a project, optionally inside a folder path.",
            schema(
                json!({
                    "name": s("Project name or Folder/Project path"),
                    "folder": s("Folder path; created when missing"),
                    "notes": s("Project notes"),
                    "due": s("Due date"),
                    "defer": s("Defer date"),
                    "planned": s("Planned date; never changes availability"),
                    "review_interval_days": n("Review interval in days"),
                    "kind": s("parallel | sequential | single_actions"),
                    "sequential": b("Work through top-level tasks in order"),
                    "complete_with_last_action": b("Mark the project done when its last task is completed"),
                    "archived": b("Hide the project in Archive; false restores it"),
                    "fullscreen_reminder": b("Opt the project into full-screen reminders"),
                    "icon": s("project | folder | star | briefcase | home | heart | book | code | rocket | coffee, or one emoji"),
                    "attachments": arr("Local file paths or http(s) links to reference"),
                    "alerts": s("Extra relative alerts such as due:-15m, defer; none clears them"),
                    "removed_notifications": arr("Default notification types to remove: defer, planned, latest_start, due"),
                    "custom_notifications": arr("Absolute custom notification dates"),
                }),
                &["name"],
            ),
        ),
        tool(
            "update_project",
            "Update a project.",
            schema(
                json!({
                    "id": s("Project id or prefix"),
                    "name": s("New name"),
                    "notes": s("New notes"),
                    "folder": s("Folder path, or null to move to the root"),
                    "due": s("Due date, or null"),
                    "defer": s("Defer date, or null"),
                    "planned": s("Planned date, or null"),
                    "review_interval_days": n("Review interval in days"),
                    "next_review": s("Next review date"),
                    "kind": s("parallel | sequential | single_actions"),
                    "sequential": b("Sequential tasks"),
                    "complete_with_last_action": b("Mark the project done when its last task is completed"),
                    "fullscreen_reminder": b("Opt the project into full-screen reminders"),
                    "icon": s("project | folder | star | briefcase | home | heart | book | code | rocket | coffee, or one emoji"),
                    "attachments": arr("Replace the project's attachment paths and links"),
                    "clear_attachments": b("Remove every attachment"),
                    "alerts": s("Extra relative alerts such as due:-15m, defer; none clears them"),
                    "removed_notifications": arr("Default notification types to remove: defer, planned, latest_start, due"),
                    "custom_notifications": arr("Absolute custom notification dates, or null/[] to clear"),
                }),
                &["id"],
            ),
        ),
        tool(
            "set_project_status",
            "Set a project to active, on-hold, done or dropped.",
            schema(
                json!({
                    "id": s("Project id or prefix"),
                    "status": s("active | on-hold | done | dropped"),
                }),
                &["id", "status"],
            ),
        ),
        tool(
            "archive_projects",
            "Archive projects, or unarchive them with archived: false.",
            schema(
                json!({
                    "ids": arr("Project ids or unambiguous prefixes"),
                    "archived": b("true archives (default), false unarchives"),
                }),
                &["ids"],
            ),
        ),
        tool(
            "archive_folder",
            "Archive every project inside a folder, or unarchive them with archived: false.",
            schema(
                json!({
                    "folder": s("Folder id, prefix or path"),
                    "archived": b("true archives (default), false unarchives"),
                }),
                &["folder"],
            ),
        ),
        tool(
            "delete_project",
            "Delete a project and move its tasks to Trash.",
            schema(
                json!({
                    "id": s("Project id or prefix"),
                }),
                &["id"],
            ),
        ),
        tool(
            "list_tags",
            "List tags with usage counts.",
            schema(json!({}), &[]),
        ),
        tool(
            "create_tag",
            "Create a tag (nested paths supported).",
            schema(
                json!({
                    "path": s("Tag path such as Errands/Phone"),
                    "status": s("available | blocked | on-hold"),
                    "lat": json!({"type": "number", "description": "Latitude"}),
                    "lon": json!({"type": "number", "description": "Longitude"}),
                }),
                &["path"],
            ),
        ),
        tool(
            "update_tag",
            "Rename a tag or change its parent, status or location.",
            schema(
                json!({
                    "id": s("Tag id or path"),
                    "name": s("New tag name"),
                    "parent": s("Parent tag path, or null/none for the root"),
                    "status": s("available | blocked | on-hold"),
                    "lat": json!({"type": "number", "description": "Latitude"}),
                    "lon": json!({"type": "number", "description": "Longitude"}),
                    "clear_location": b("Remove the stored location"),
                }),
                &["id"],
            ),
        ),
        tool(
            "delete_tag",
            "Delete a tag and remove it from tasks.",
            schema(json!({"id": s("Tag id or path")}), &["id"]),
        ),
        tool(
            "list_folders",
            "List folders and their project counts.",
            schema(json!({}), &[]),
        ),
        tool(
            "create_folder",
            "Create a folder (nested paths supported).",
            schema(
                json!({
                    "path": s("Folder path"),
                    "fullscreen_reminder": b("Opt every project and task in the folder into full-screen reminders"),
                }),
                &["path"],
            ),
        ),
        tool(
            "rename_folder",
            "Rename a folder without moving it.",
            schema(
                json!({
                    "id": s("Folder id, prefix or path"),
                    "name": s("New folder name"),
                }),
                &["id", "name"],
            ),
        ),
        tool(
            "move_folder",
            "Move or reorder a folder in the container tree.",
            schema(
                json!({
                    "id": s("Folder id, prefix or path"),
                    "parent": s("Destination parent folder path, or null/none for the root"),
                    "before": s("Place before this sibling folder id"),
                    "after": s("Place after this sibling folder id"),
                    "start": b("Place first in the destination"),
                }),
                &["id"],
            ),
        ),
        tool(
            "delete_folder",
            "Delete a folder, its nested folders and their projects; tasks move to Trash.",
            schema(json!({"id": s("Folder id, prefix or path")}), &["id"]),
        ),
        tool(
            "list_reports",
            "List saved report definitions (summary, list, history or burndown).",
            schema(json!({}), &[]),
        ),
        tool(
            "run_report",
            "Run a saved report by name or id. Summary reports return rows; history/burndown return time-series points with open counts; flow reports return board WIP aging, cycle time and cumulative-flow points; list reports return grouped tasks.",
            schema(
                json!({
                    "name": s("Saved report name or id"),
                    "limit": n("Optional row limit for list reports"),
                }),
                &["name"],
            ),
        ),
        tool(
            "ledger_info",
            "Show raw lifecycle event counts, daily rollup counts, compaction boundary and carried replay/board state.",
            schema(json!({}), &[]),
        ),
        tool(
            "compact_ledger",
            "Fold ledger events older than a cutoff into daily rollups while keeping recent raw events and carried state, so history, burndown and flow reports stay exact.",
            schema(
                json!({
                    "days": n("Keep raw events from the last N days including today (default 90)"),
                    "before": s("Compact events before this local date (YYYY-MM-DD or date phrase)"),
                    "dry_run": b("Report what would be compacted without writing"),
                }),
                &[],
            ),
        ),
        tool(
            "sync_init",
            "Enable opt-in multi-replica sync on this library and record a baseline snapshot.",
            schema(json!({}), &[]),
        ),
        tool(
            "sync_status",
            "Show local replica sync status and optional file-store or HTTPS-store status.",
            schema(
                json!({
                    "store": s("Shared sync store directory"),
                    "url": s("HTTPS sync server base URL (https://...)"),
                    "token": s("Bearer token for an HTTPS sync server"),
                    "ca_cert": s("PEM CA certificate path for an HTTPS sync server"),
                    "fingerprint": s("Expected CA certificate SHA-256 fingerprint"),
                }),
                &[],
            ),
        ),
        tool(
            "sync_push",
            "Send local sync operations to a file store directory or HTTPS sync server.",
            schema(
                json!({
                    "store": s("Shared sync store directory"),
                    "url": s("HTTPS sync server base URL (https://...)"),
                    "token": s("Bearer token for an HTTPS sync server"),
                    "ca_cert": s("PEM CA certificate path for an HTTPS sync server"),
                    "fingerprint": s("Expected CA certificate SHA-256 fingerprint"),
                }),
                &[],
            ),
        ),
        tool(
            "sync_pull",
            "Apply remote sync operations from a file store directory or HTTPS sync server.",
            schema(
                json!({
                    "store": s("Shared sync store directory"),
                    "url": s("HTTPS sync server base URL (https://...)"),
                    "token": s("Bearer token for an HTTPS sync server"),
                    "ca_cert": s("PEM CA certificate path for an HTTPS sync server"),
                    "fingerprint": s("Expected CA certificate SHA-256 fingerprint"),
                }),
                &[],
            ),
        ),
        tool(
            "sync_compact",
            "Prune local sync operations already delivered to every known sync store.",
            schema(json!({}), &[]),
        ),
        tool(
            "sync_compact_store",
            "Replace a sync store's old operations with one baseline snapshot once every known replica has caught up.",
            schema(
                json!({
                    "store": s("Shared sync store directory"),
                    "url": s("HTTPS sync server base URL (https://...)"),
                    "token": s("Bearer token for an HTTPS sync server"),
                    "ca_cert": s("PEM CA certificate path for an HTTPS sync server"),
                    "fingerprint": s("Expected CA certificate SHA-256 fingerprint"),
                }),
                &[],
            ),
        ),
        tool(
            "list_perspectives",
            "List custom saved perspectives with their filter, grouping, sort and presentation.",
            schema(json!({}), &[]),
        ),
        tool(
            "create_perspective",
            "Create a custom saved perspective.",
            schema(
                json!({
                    "name": s("Perspective name"),
                    "filter": s("A JSON FilterNode tree"),
                    "group_by": s("none | project | folder | tag | tags_combined | due | defer | planned | completed | dropped | added | changed | review | flagged | estimate"),
                    "sort": s("manual | due | defer | planned | name | priority | flagged | estimate | created | completed | due_flagged | tag | added | changed | dropped | review | urgency"),
                    "project_group_by": s("How matching projects group"),
                    "project_sort": s("How matching projects sort"),
                    "show_completed": b("Include completed tasks"),
                    "position": n("Rail position"),
                    "pinned": b("Keep this view above the saved views"),
                    "icon": s("A named icon or one emoji, or null to clear"),
                    "description": s("One-line description shown under the view title"),
                }),
                &["name"],
            ),
        ),
        tool(
            "update_perspective",
            "Update a saved perspective. Omit a field to leave it unchanged.",
            schema(
                json!({
                    "id": s("Perspective id, short id or name"),
                    "name": s("New name"),
                    "filter": s("A JSON FilterNode tree"),
                    "group_by": s("Grouping"),
                    "sort": s("Sort order"),
                    "project_group_by": s("How matching projects group"),
                    "project_sort": s("How matching projects sort"),
                    "show_completed": b("Include completed tasks"),
                    "position": n("Rail position"),
                    "pinned": b("Pin the view"),
                    "icon": s("A named icon or one emoji, or null to clear"),
                    "description": s("One-line description"),
                }),
                &["id"],
            ),
        ),
        tool(
            "delete_perspective",
            "Delete a saved perspective.",
            schema(
                json!({"id": s("Perspective id, short id or name")}),
                &["id"],
            ),
        ),
        tool(
            "list_boards",
            "List kanban boards with column and card counts.",
            schema(
                json!({"include_archived": b("Include archived boards")}),
                &[],
            ),
        ),
        tool(
            "show_board",
            "Show a board's ordered columns, WIP state and cards with per-board placements.",
            schema(
                json!({"board": s("Board id, short id or name")}),
                &["board"],
            ),
        ),
        tool(
            "create_board",
            "Create a kanban board with columns and an optional task filter.",
            schema(
                json!({
                    "name": s("Board name"),
                    "description": s("Board description"),
                    "filter": s("Filter expression or JSON FilterNode tree; omitted means every task"),
                    "columns": json!({
                        "type": "array",
                        "description": "Column names or objects {name, kind, wip_limit, wip_policy, color, description}; defaults to Backlog, Doing, Done",
                        "items": {"type": ["string", "object"]}
                    }),
                    "done_column": s("Column name to mark Done, or none"),
                    "swimlane_by": s("project | folder | tag | priority | flag | none"),
                    "card_fields": arr("Card fields: project, tags, due, defer, planned, priority, flag, estimate, checklist, attachments, description, created, changed, urgency"),
                    "icon": s("A named icon or one emoji"),
                }),
                &["name"],
            ),
        ),
        tool(
            "update_board",
            "Update board metadata, filter, swimlanes, card fields or archive state.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "name": s("New name"),
                    "description": s("New description"),
                    "filter": s("Filter expression or JSON FilterNode tree"),
                    "swimlane_by": s("project | folder | tag | priority | flag | none"),
                    "card_fields": arr("Replacement card fields; [] clears them"),
                    "archived": b("Archive or restore the board"),
                    "position": n("Board order position"),
                    "icon": s("Named icon, emoji, or none"),
                }),
                &["board"],
            ),
        ),
        tool(
            "delete_board",
            "Delete a kanban board and its per-board card placements.",
            schema(
                json!({"board": s("Board id, short id or name")}),
                &["board"],
            ),
        ),
        tool(
            "add_board_column",
            "Add a column to a board.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "name": s("Column name"),
                    "wip_limit": n("WIP limit; omit for unlimited"),
                    "wip_policy": s("block | warn"),
                    "color": s("Colour token"),
                    "description": s("Column description or policy"),
                    "done": b("Mark this as the board's Done column"),
                    "before": s("Insert before this column"),
                    "after": s("Insert after this column"),
                    "start": b("Insert first"),
                }),
                &["board", "name"],
            ),
        ),
        tool(
            "update_board_column",
            "Update a board column's name, WIP limit/policy, colour or description.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "column": s("Column id, short id or name"),
                    "name": s("New column name"),
                    "wip_limit": n("New WIP limit, or null to clear"),
                    "wip_policy": s("block | warn"),
                    "color": s("Colour token, or null to clear"),
                    "description": s("Column description or policy"),
                }),
                &["board", "column"],
            ),
        ),
        tool(
            "move_board_column",
            "Reorder a board column.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "column": s("Column id, short id or name"),
                    "before": s("Place before this column"),
                    "after": s("Place after this column"),
                    "start": b("Move to the first position"),
                }),
                &["board", "column"],
            ),
        ),
        tool(
            "remove_board_column",
            "Remove a column; pass move_to when it still has cards.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "column": s("Column id, short id or name"),
                    "move_to": s("Column to receive existing cards; required when the column is not empty"),
                }),
                &["board", "column"],
            ),
        ),
        tool(
            "move_card",
            "Move a task to a board column and/or position; moving into Done completes the task, moving out reopens it.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "task": s("Task id or prefix"),
                    "column": s("Destination column id or name"),
                    "top": b("Place at the top of the column"),
                    "before": s("Place before this task id"),
                    "after": s("Place after this task id"),
                    "force": b("Exceed a Block WIP limit deliberately"),
                }),
                &["board", "task", "column"],
            ),
        ),
        tool(
            "add_tasks_to_board",
            "Add existing tasks from anywhere in the library to a board column. Added cards are explicit manual cards that stay on the board until removed, even if they later leave the board filter.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "column": s("Destination column id or name"),
                    "ids": arr("Task ids or prefixes (alias: tasks)"),
                    "top": b("Place at the top of the column"),
                    "before": s("Place before this task id"),
                    "after": s("Place after this task id"),
                    "force": b("Exceed a Block WIP limit deliberately"),
                }),
                &["board", "column", "ids"],
            ),
        ),
        tool(
            "add_cards_to_board",
            "Alias of add_tasks_to_board.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "column": s("Destination column id or name"),
                    "ids": arr("Task ids or prefixes (alias: tasks)"),
                    "top": b("Place at the top of the column"),
                    "before": s("Place before this task id"),
                    "after": s("Place after this task id"),
                    "force": b("Exceed a Block WIP limit deliberately"),
                }),
                &["board", "column", "ids"],
            ),
        ),
        tool(
            "remove_card",
            "Remove a task's explicit placement from a board.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "task": s("Task id or prefix"),
                }),
                &["board", "task"],
            ),
        ),
        tool(
            "set_card_color",
            "Set or clear a card's colour on a board. Tokens: red, orange, amber, green, teal, blue, indigo, purple, pink, gray, or #RRGGBB; none clears it.",
            schema(
                json!({
                    "board": s("Board id, short id or name"),
                    "task": s("Task id or prefix"),
                    "color": s("Colour token, #RRGGBB, or none"),
                }),
                &["board", "task", "color"],
            ),
        ),
        tool(
            "get_settings",
            "Read library-wide settings.",
            schema(json!({}), &[]),
        ),
        tool(
            "update_settings",
            "Change library-wide settings. Omit a field to leave it unchanged.",
            schema(
                json!({
                    "default_review_days": n("Default project review interval"),
                    "show_completed_days": n("Days completed tasks stay in the Completed view"),
                    "changed_days": n("Days the Changed view looks back"),
                    "week_starts_on": n("0 = Monday … 6 = Sunday"),
                    "due_soon_days": n("Days ahead that count as Due Soon"),
                    "default_due_time": s("HH:MM or null"),
                    "default_defer_time": s("HH:MM or null"),
                    "current_location": s("lat,lon or an object with lat and lon, or null"),
                    "current_location_name": s("Display name for the current location, or null"),
                    "home_tag": s("Tag path whose location is home, or null"),
                    "nearby_radius_km": json!({"type": "number", "description": "Nearby radius in kilometres"}),
                    "nearby_map_provider": json!({"type": "string", "enum": ["apple", "maptiler", "mapbox"], "description": "Nearby base map service; API keys stay in the device credential store"}),
                    "trash_retention_days": n("0 keeps Trash forever"),
                    "forecast_due_counts": b("Count only due work in Forecast badges"),
                    "forecast_tag": s("Tag path whose undated actions enter Forecast, or null"),
                    "forecast_flagged": b("Show flagged undated actions in Forecast"),
                    "default_defer_notification": b("Notify on defer dates by default"),
                    "default_planned_notification": b("Notify on planned dates by default"),
                    "default_latest_start_notification": b("Notify at the latest start time by default"),
                    "default_due_notification": b("Notify on due dates by default"),
                    "default_custom_notification_time": s("HH:MM used by date-only custom notifications, or null"),
                    "auto_archive_closed_projects": b("Move done/dropped projects to Archive"),
                    "column_header_align": s("Columns header alignment: left, center or right"),
                    "column_value_align": s("Columns value alignment: left, center or right"),
                    "urgency": json!({
                        "type": "object",
                        "additionalProperties": {"type": "number"},
                        "description": "Urgency weight overrides, e.g. {\"due\": 1.5, \"flagged\": 0.5}",
                    }),
                }),
                &[],
            ),
        ),
        tool(
            "review_list",
            "List projects that are due for review.",
            schema(json!({}), &[]),
        ),
        tool(
            "complete_review",
            "Mark a project reviewed and schedule the next review.",
            schema(
                json!({
                    "id": s("Project id or prefix"),
                    "on": s("Review date (defaults to today)"),
                }),
                &["id"],
            ),
        ),
        tool(
            "stats",
            "Library counters: open, available, flagged, due, overdue, projects and review queue.",
            schema(json!({}), &[]),
        ),
        tool(
            "undo",
            "Undo the most recent change(s).",
            schema(json!({"steps": n("Number of undo steps (default 1)")}), &[]),
        ),
        tool(
            "redo",
            "Redo undone change(s).",
            schema(json!({"steps": n("Number of redo steps (default 1)")}), &[]),
        ),
        tool(
            "export_library",
            "Export the whole library as JSON or TaskPaper.",
            schema(json!({"format": s("json | taskpaper")}), &[]),
        ),
        tool(
            "import_library",
            "Import a JSON or TaskPaper library, replacing or merging.",
            schema(
                json!({
                    "data": s("Document contents"),
                    "format": s("auto | json | taskpaper"),
                    "merge": b("Merge instead of replacing"),
                }),
                &["data"],
            ),
        ),
        tool(
            "library_info",
            "Paths, schema revision, undo state, counters and built-in perspectives.",
            schema(json!({}), &[]),
        ),
    ]
}

// ------------------------------------------------------------------- helpers

fn workspace_config_for_store(store: &Store) -> Option<crate::workspace_config::WorkspaceConfig> {
    crate::workspace_config::WorkspaceConfig::load_if_exists(&store.paths().workspace_config())
        .ok()
        .flatten()
}

fn ensure_active_actor(
    config: Option<&crate::workspace_config::WorkspaceConfig>,
    actor: Actor,
) -> Result<Actor> {
    match config {
        Some(config) => {
            let Some(member) = config.active_member(&actor) else {
                bail!(
                    "actor {} ({}) is not an active workspace member",
                    actor.id,
                    actor.provider
                );
            };
            Ok(member.actor.clone())
        }
        None => Ok(actor),
    }
}

fn actor_from_json(value: &Value, key: &str) -> Result<Actor> {
    match value {
        Value::String(spec) => crate::workspace_config::parse_actor_spec(spec, None, None),
        Value::Object(map) => {
            let id = map
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| anyhow!("{key}.id is required"))?;
            let provider = map
                .get("provider")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or(crate::workspace_config::DEFAULT_ACTOR_PROVIDER);
            let name = map.get("name").and_then(Value::as_str).unwrap_or("");
            let actor = Actor::new(provider, id, name);
            actor.validate()?;
            Ok(actor)
        }
        _ => bail!("{key} must be an actor object or string"),
    }
}

fn resolve_actor_json(
    value: &Value,
    config: Option<&crate::workspace_config::WorkspaceConfig>,
    current: Option<&Actor>,
    key: &str,
) -> Result<Actor> {
    if let Value::String(spec) = value {
        let clean = spec.trim();
        if clean.is_empty() {
            bail!("{key} actor id cannot be empty");
        }
        if clean.eq_ignore_ascii_case("me") {
            return current.cloned().ok_or_else(|| {
                anyhow!("no workspace actor selected; configure `flowlist workspace me`")
            });
        }
        let actor = match config {
            Some(config) => config.resolve_actor(clean, None, None)?,
            None => crate::workspace_config::parse_actor_spec(clean, None, None)?,
        };
        return ensure_active_actor(config, actor);
    }
    let actor = actor_from_json(value, key)?;
    ensure_active_actor(config, actor)
}

fn is_none_string(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| matches!(text.trim().to_ascii_lowercase().as_str(), "none" | "null"))
}

fn external_ref_from_json(value: &Value) -> Result<ExternalRef> {
    let reference: ExternalRef = match value {
        Value::String(spec) => {
            let clean = spec.trim();
            if clean.starts_with('{') {
                serde_json::from_str(clean).context("external_ref must be a JSON object")?
            } else {
                let mut parts = clean.splitn(4, ':');
                let provider = parts.next().unwrap_or("").trim();
                let workspace_id = parts.next().unwrap_or("").trim();
                let entity_type = parts.next().unwrap_or("").trim();
                let entity_id = parts.next().unwrap_or("").trim();
                if provider.is_empty()
                    || workspace_id.is_empty()
                    || entity_type.is_empty()
                    || entity_id.is_empty()
                {
                    bail!(
                        "external_ref expects a JSON object or provider:workspace_id:entity_type:entity_id"
                    );
                }
                ExternalRef {
                    provider: provider.to_string(),
                    workspace_id: workspace_id.to_string(),
                    company_id: None,
                    entity_type: entity_type.to_string(),
                    entity_id: entity_id.to_string(),
                    url: None,
                    summary: None,
                }
            }
        }
        Value::Object(_) => {
            serde_json::from_value(value.clone()).context("invalid external_ref object")?
        }
        _ => bail!("external_ref must be an object, string or null"),
    };
    reference.validate()?;
    Ok(reference)
}

fn filter_groups_by_assignee(
    db: &Db,
    groups: Vec<Group>,
    spec: &str,
    config: Option<&crate::workspace_config::WorkspaceConfig>,
    current: Option<&Actor>,
) -> Result<Vec<Group>> {
    let spec = spec.trim();
    enum Filter {
        Unassigned,
        Actor(Actor),
    }
    let filter = if spec.eq_ignore_ascii_case("unassigned") || spec.eq_ignore_ascii_case("none") {
        Filter::Unassigned
    } else if spec.eq_ignore_ascii_case("me") {
        let actor = current.cloned().ok_or_else(|| {
            anyhow!("no workspace actor selected; configure `flowlist workspace me` or pass actor")
        })?;
        Filter::Actor(actor)
    } else {
        let actor = match config {
            Some(config) => config.resolve_actor(spec, None, None)?,
            None => crate::workspace_config::parse_actor_spec(spec, None, None)?,
        };
        Filter::Actor(ensure_active_actor(config, actor)?)
    };
    Ok(groups
        .into_iter()
        .filter_map(|mut group| {
            group.rows.retain(|row| {
                db.tasks.get(&row.id).is_some_and(|task| match &filter {
                    Filter::Unassigned => task.assignee.is_none(),
                    Filter::Actor(actor) => task
                        .assignee
                        .as_ref()
                        .is_some_and(|value| value.same_actor(actor)),
                })
            });
            (!group.rows.is_empty()).then_some(group)
        })
        .collect())
}

fn require_string(args: &Value, key: &str) -> Result<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| anyhow!("missing required argument: {key}"))
}

fn string_arg(args: &Value, key: &str) -> Result<Option<String>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        _ => bail!("{key} must be a string or null"),
    }
}

fn bool_arg(args: &Value, key: &str) -> Result<Option<bool>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        _ => bail!("{key} must be true, false or null"),
    }
}

fn string_array(args: &Value, key: &str) -> Result<Vec<String>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(values)) => values
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| anyhow!("{key} values must be strings"))
            })
            .collect(),
        _ => bail!("{key} must be an array of strings"),
    }
}

fn optional_u32(args: &Value, key: &str) -> Result<Option<u32>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => {
            let value = number
                .as_u64()
                .ok_or_else(|| anyhow!("{key} must be a whole number"))?;
            u32::try_from(value)
                .map(Some)
                .map_err(|_| anyhow!("{key} is too large"))
        }
        _ => bail!("{key} must be a whole number or null"),
    }
}

fn id_list(args: &Value, key: &str) -> Result<Vec<String>> {
    match args.get(key) {
        Some(Value::String(value)) => Ok(vec![value.clone()]),
        Some(Value::Array(values)) => values
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| anyhow!("{key} values must be strings"))
            })
            .collect(),
        _ => bail!("missing required argument: {key}"),
    }
}

fn stamp_patch(
    args: &Value,
    key: &str,
    reference: chrono::DateTime<chrono::Utc>,
) -> Result<Option<Option<Stamp>>> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) if value.eq_ignore_ascii_case("none") => Ok(Some(None)),
        Some(Value::String(value)) => Ok(Some(Some(parse_stamp(value, reference)?))),
        _ => bail!("{key} must be a date string or null"),
    }
}

fn repeat_patch(
    args: &Value,
    reference: chrono::DateTime<chrono::Utc>,
) -> Result<Option<Option<flowlist_core::model::RepeatRule>>> {
    match args.get("repeat") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) if value.eq_ignore_ascii_case("none") => Ok(Some(None)),
        Some(Value::String(value)) => Ok(Some(Some(parse_repeat(value, reference)?))),
        _ => bail!("repeat must be a string or null"),
    }
}

fn estimate_patch(args: &Value) -> Result<Option<Option<u32>>> {
    match args.get("estimate_min") {
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::Number(number)) => {
            let value = number
                .as_u64()
                .ok_or_else(|| anyhow!("estimate_min must be a whole number of minutes"))?;
            let value = u32::try_from(value).map_err(|_| anyhow!("estimate_min is too large"))?;
            if value == 0 {
                bail!("estimate_min must be greater than zero");
            }
            Ok(Some(Some(value)))
        }
        Some(Value::String(value)) => {
            if value.eq_ignore_ascii_case("none") {
                Ok(Some(None))
            } else {
                Ok(Some(Some(parse_duration(value)?)))
            }
        }
        None => match args.get("estimate") {
            Some(Value::String(value)) => {
                if value.eq_ignore_ascii_case("none") {
                    Ok(Some(None))
                } else {
                    Ok(Some(Some(parse_duration(value)?)))
                }
            }
            _ => Ok(None),
        },
        _ => bail!("estimate_min must be a number or null"),
    }
}

fn resolve_project_spec(db: &Db, spec: &str) -> Result<ProjectId> {
    db.find_project_by_path(spec)
        .or_else(|| db.find_project_by_name(spec))
        .or_else(|| db.resolve_project(spec).ok())
        .ok_or_else(|| anyhow!("project not found: {spec}"))
}

fn project_patch(db: &Db, args: &Value) -> Result<Option<Option<ProjectId>>> {
    let raw = match args.get("project") {
        Some(value) => Some(value),
        None => args.get("project_path"),
    };
    match raw {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value))
            if value.eq_ignore_ascii_case("inbox") || value.eq_ignore_ascii_case("none") =>
        {
            Ok(Some(None))
        }
        Some(Value::String(value)) => Ok(Some(Some(resolve_project_spec(db, value)?))),
        _ => bail!("project must be a path or null"),
    }
}

fn parent_patch(db: &Db, args: &Value) -> Result<Option<Option<TaskId>>> {
    match args.get("parent") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) if value.eq_ignore_ascii_case("none") => Ok(Some(None)),
        Some(Value::String(value)) => Ok(Some(Some(db.resolve_task(value)?))),
        _ => bail!("parent must be a task id or null"),
    }
}

fn parse_custom_notification(
    db: &Db,
    text: &str,
    reference: chrono::DateTime<chrono::Utc>,
) -> Result<Stamp> {
    let stamp = parse_stamp(text, reference)?;
    if stamp.has_time {
        return Ok(stamp);
    }
    let time = db
        .settings
        .default_custom_notification_time
        .unwrap_or_else(|| chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap());
    Ok(stamp.with_time(time))
}

fn folder_patch(args: &Value) -> Result<Option<Option<String>>> {
    match args.get("folder") {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) => Ok(Some(Some(value.clone()))),
        _ => bail!("folder must be a path or null"),
    }
}

fn optional_stamp(
    args: &Value,
    key: &str,
    reference: chrono::DateTime<chrono::Utc>,
) -> Result<Option<Stamp>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(parse_stamp(value, reference)?)),
        _ => bail!("{key} must be a date string"),
    }
}

fn perspective_value(perspective: &Perspective) -> Value {
    render::perspective_value(perspective)
}

fn apply_perspective_args(perspective: &mut Perspective, args: &Value) -> Result<()> {
    if let Some(name) = string_arg(args, "name")? {
        perspective.name = name;
    }
    if let Some(filter) = args.get("filter") {
        perspective.filter = match filter {
            Value::Null => FilterNode::All(Vec::new()),
            Value::String(value) => {
                serde_json::from_str(value).context("filter must be a JSON filter tree")?
            }
            value => serde_json::from_value(value.clone())
                .context("filter must be a JSON filter tree")?,
        };
    }
    if let Some(group) = string_arg(args, "group_by")? {
        perspective.group_by = parse_group(&group)?;
    }
    if let Some(sort) = string_arg(args, "sort")? {
        perspective.sort = parse_sort(&sort)?;
    }
    if let Some(group) = string_arg(args, "project_group_by")? {
        perspective.project_group_by = parse_group(&group)?;
    }
    if let Some(sort) = string_arg(args, "project_sort")? {
        perspective.project_sort = parse_sort(&sort)?;
    }
    if let Some(show_completed) = bool_arg(args, "show_completed")? {
        perspective.show_completed = show_completed;
    }
    if let Some(pinned) = bool_arg(args, "pinned")? {
        perspective.pinned = pinned;
    }
    if let Some(position) = optional_u32(args, "position")? {
        perspective.position = position;
    }
    if let Some(description) = string_arg(args, "description")? {
        perspective.description = description;
    }
    match args.get("icon") {
        None => {}
        Some(Value::Null) => perspective.icon = None,
        Some(Value::String(value)) if value.eq_ignore_ascii_case("none") => {
            perspective.icon = None;
        }
        Some(Value::String(value)) => perspective.icon = Some(parse_project_icon(value)?),
        _ => bail!("icon must be a string or null"),
    }
    Ok(())
}

fn settings_patch(args: &Value, db: &Db) -> Result<SettingsPatch> {
    const ALLOWED: &[&str] = &[
        "default_review_days",
        "show_completed_days",
        "changed_days",
        "week_starts_on",
        "due_soon_days",
        "trash_retention_days",
        "column_header_align",
        "column_value_align",
        "default_due_time",
        "default_defer_time",
        "default_custom_notification_time",
        "current_location",
        "current_location_name",
        "home_tag",
        "nearby_radius_km",
        "nearby_map_provider",
        "forecast_tag",
        "forecast_due_counts",
        "forecast_flagged",
        "default_defer_notification",
        "default_planned_notification",
        "default_latest_start_notification",
        "default_due_notification",
        "auto_archive_closed_projects",
        "urgency",
    ];
    if let Some(object) = args.as_object() {
        for key in object.keys() {
            if !ALLOWED.contains(&key.as_str()) {
                bail!("unknown setting: {key}");
            }
        }
    }
    let mut patch = SettingsPatch::default();
    patch.default_review_days = optional_u32(args, "default_review_days")?;
    patch.show_completed_days = optional_u32(args, "show_completed_days")?;
    patch.changed_days = optional_u32(args, "changed_days")?;
    patch.due_soon_days = optional_u32(args, "due_soon_days")?;
    patch.trash_retention_days = optional_u32(args, "trash_retention_days")?;
    for (key, target) in [("column_header_align", 0), ("column_value_align", 1)] {
        if let Some(value) = args.get(key) {
            let text = value
                .as_str()
                .ok_or_else(|| anyhow!("{key} must be left, center or right"))?;
            let align = flowlist_core::model::ColumnAlign::from_slug(text)
                .ok_or_else(|| anyhow!("{key} must be left, center or right"))?;
            if target == 0 {
                patch.column_header_align = Some(align);
            } else {
                patch.column_value_align = Some(align);
            }
        }
    }
    if let Some(value) = args.get("week_starts_on") {
        let week = value
            .as_u64()
            .ok_or_else(|| anyhow!("week_starts_on must be 0–6"))?;
        if week > 6 {
            bail!("week_starts_on must be 0–6");
        }
        patch.week_starts_on = Some(week as u8);
    }
    patch.default_due_time = optional_time_arg(args, "default_due_time")?;
    patch.default_defer_time = optional_time_arg(args, "default_defer_time")?;
    patch.default_custom_notification_time =
        optional_time_arg(args, "default_custom_notification_time")?;
    if args.get("current_location").is_some() {
        patch.current_location = Some(match args.get("current_location") {
            Some(Value::Null) => None,
            Some(Value::String(value)) if value.eq_ignore_ascii_case("none") => None,
            Some(Value::String(value)) => {
                let (lat, lon) = value
                    .split_once(',')
                    .ok_or_else(|| anyhow!("current_location must be lat,lon or null"))?;
                Some(Geo {
                    lat: lat.trim().parse()?,
                    lon: lon.trim().parse()?,
                })
            }
            Some(Value::Object(map)) => Some(Geo {
                lat: map
                    .get("lat")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| anyhow!("current_location.lat is required"))?,
                lon: map
                    .get("lon")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| anyhow!("current_location.lon is required"))?,
            }),
            _ => bail!("current_location must be lat,lon or null"),
        });
    }
    if let Some(radius) = args.get("nearby_radius_km") {
        let radius = radius
            .as_f64()
            .ok_or_else(|| anyhow!("nearby_radius_km must be a number"))?;
        if radius <= 0.0 {
            bail!("nearby_radius_km must be greater than zero");
        }
        patch.nearby_radius_km = Some(radius);
    }
    if let Some(value) = args
        .get("nearby_map_provider")
        .filter(|value| !value.is_null())
    {
        let slug = value
            .as_str()
            .ok_or_else(|| anyhow!("nearby_map_provider must be a string"))?;
        patch.nearby_map_provider = Some(
            flowlist_core::model::MapProvider::from_slug(slug)
                .ok_or_else(|| anyhow!("nearby_map_provider must be apple, maptiler or mapbox"))?,
        );
    }
    if args.get("forecast_tag").is_some() {
        patch.forecast_tag = Some(match string_arg(args, "forecast_tag")? {
            Some(value) if !value.eq_ignore_ascii_case("none") => Some(resolve_tag(db, &value)?),
            _ => None,
        });
    }
    if args.get("home_tag").is_some() {
        patch.home_tag = Some(match string_arg(args, "home_tag")? {
            Some(value) if !value.eq_ignore_ascii_case("none") => Some(resolve_tag(db, &value)?),
            _ => None,
        });
    }
    if args.get("current_location_name").is_some() {
        patch.current_location_name = Some(match string_arg(args, "current_location_name")? {
            Some(value) if !value.eq_ignore_ascii_case("none") => Some(value),
            _ => None,
        });
    }
    if let Some(value) = args.get("urgency") {
        let mut weights = db.settings.urgency.clone();
        let object = value
            .as_object()
            .ok_or_else(|| anyhow!("urgency must be an object of numeric weights"))?;
        for (key, weight) in object {
            let number = weight
                .as_f64()
                .ok_or_else(|| anyhow!("urgency.{key} must be a number"))?;
            if !weights.set_key(key, number) {
                bail!("unknown setting: urgency.{key}");
            }
        }
        patch.urgency = Some(weights);
    }
    patch.forecast_due_counts = bool_arg(args, "forecast_due_counts")?;
    patch.forecast_flagged = bool_arg(args, "forecast_flagged")?;
    patch.default_defer_notification = bool_arg(args, "default_defer_notification")?;
    patch.default_planned_notification = bool_arg(args, "default_planned_notification")?;
    patch.default_latest_start_notification = bool_arg(args, "default_latest_start_notification")?;
    patch.default_due_notification = bool_arg(args, "default_due_notification")?;
    patch.auto_archive_closed_projects = bool_arg(args, "auto_archive_closed_projects")?;
    Ok(patch)
}

fn optional_time_arg(args: &Value, key: &str) -> Result<Option<Option<chrono::NaiveTime>>> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) if value.eq_ignore_ascii_case("none") => Ok(Some(None)),
        Some(Value::String(value)) => {
            let time = chrono::NaiveTime::parse_from_str(value.trim(), "%H:%M")
                .map_err(|_| anyhow!("{key} must be HH:MM or null"))?;
            Ok(Some(Some(time)))
        }
        _ => bail!("{key} must be HH:MM or null"),
    }
}

fn find_perspective(db: &Db, spec: &str) -> Result<flowlist_core::ids::PerspectiveId> {
    if let Some(perspective) = db
        .perspectives
        .values()
        .find(|perspective| perspective.name.eq_ignore_ascii_case(spec))
    {
        return Ok(perspective.id.clone());
    }
    db.resolve_perspective(spec)
        .map_err(|error| anyhow!("{error}"))
}

fn resolve_folder(db: &Db, spec: &str) -> Result<FolderId> {
    if let Ok(id) = db.resolve_folder(spec) {
        return Ok(id);
    }
    db.find_folder_path(spec)
        .ok_or_else(|| anyhow!("folder not found: {spec}"))
}

fn resolve_tag(db: &Db, spec: &str) -> Result<TagId> {
    if let Some(id) = db.find_tag_path(spec) {
        return Ok(id);
    }
    db.resolve_tag(spec).map_err(|error| anyhow!("{error}"))
}

fn compare_uda(
    db: &Db,
    left: &TaskId,
    right: &TaskId,
    name: &str,
    at: chrono::DateTime<chrono::Utc>,
) -> std::cmp::Ordering {
    let left = db.tasks.get(left).and_then(|task| task.udas.get(name));
    let right = db.tasks.get(right).and_then(|task| task.udas.get(name));
    let kind = db
        .settings
        .udas
        .get(name)
        .map(|definition| definition.kind)
        .unwrap_or(UdaType::String);
    match (left, right) {
        (None, None) => std::cmp::Ordering::Equal,
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(left), Some(right)) => match kind {
            UdaType::Numeric | UdaType::Duration => {
                let left: f64 = left.trim().parse().unwrap_or(f64::MAX);
                let right: f64 = right.trim().parse().unwrap_or(f64::MAX);
                left.total_cmp(&right)
            }
            UdaType::Date => {
                let left = flowlist_core::parse::parse_stamp(left, at)
                    .map(|stamp| stamp.instant())
                    .unwrap_or(at);
                let right = flowlist_core::parse::parse_stamp(right, at)
                    .map(|stamp| stamp.instant())
                    .unwrap_or(at);
                left.cmp(&right)
            }
            _ => left.to_lowercase().cmp(&right.to_lowercase()),
        },
    }
}

fn parse_sort(value: &str) -> Result<SortBy> {
    match value.to_lowercase().as_str() {
        "manual" | "none" => Ok(SortBy::Manual),
        "due" => Ok(SortBy::Due),
        "defer" => Ok(SortBy::Defer),
        "planned" => Ok(SortBy::Planned),
        "name" | "title" => Ok(SortBy::Name),
        "priority" => Ok(SortBy::Priority),
        "flagged" | "flag" => Ok(SortBy::Flagged),
        "estimate" => Ok(SortBy::Estimate),
        "created" => Ok(SortBy::Created),
        "completed" | "completed-at" => Ok(SortBy::CompletedAt),
        "due_flagged" | "due-flagged" | "due+flagged" => Ok(SortBy::DueFlagged),
        "tag" | "tags" => Ok(SortBy::Tag),
        "added" | "added-date" => Ok(SortBy::AddedDate),
        "changed" | "changed-date" => Ok(SortBy::ChangedDate),
        "dropped" | "dropped-date" => Ok(SortBy::DroppedDate),
        "review" | "next-review" => Ok(SortBy::NextReview),
        "latest_start" | "latest-start" => Ok(SortBy::LatestStart),
        "urgency" | "urg" => Ok(SortBy::Urgency),
        other => bail!("unknown sort: {other}"),
    }
}

fn parse_group(value: &str) -> Result<GroupBy> {
    match value.to_lowercase().as_str() {
        "none" | "manual" => Ok(GroupBy::None),
        "project" => Ok(GroupBy::Project),
        "folder" => Ok(GroupBy::Folder),
        "tag" | "context" => Ok(GroupBy::Tag),
        "tags_combined" | "tags-combined" | "tags" => Ok(GroupBy::TagsCombined),
        "completed" | "completed-date" => Ok(GroupBy::CompletedDate),
        "dropped" | "dropped-date" => Ok(GroupBy::DroppedDate),
        "added" | "added-date" => Ok(GroupBy::AddedDate),
        "changed" | "changed-date" => Ok(GroupBy::ChangedDate),
        "review" | "next-review" => Ok(GroupBy::NextReview),
        "due" | "due-date" => Ok(GroupBy::DueDate),
        "defer" | "defer-date" => Ok(GroupBy::DeferDate),
        "planned" | "planned-date" => Ok(GroupBy::PlannedDate),
        "flagged" | "flag" => Ok(GroupBy::Flagged),
        "estimate" => Ok(GroupBy::Estimate),
        other => bail!("unknown group: {other}"),
    }
}

fn parse_priority(value: &str) -> Result<Priority> {
    Priority::from_slug(&value.trim().to_lowercase())
        .or_else(|| {
            Priority::ALL
                .into_iter()
                .find(|priority| priority.label().eq_ignore_ascii_case(value.trim()))
        })
        .ok_or_else(|| anyhow!("priority must be low, medium or high"))
}

fn resolve_board_id(db: &Db, spec: &str) -> Result<BoardId> {
    db.resolve_board(spec).map_err(|error| anyhow!("{error}"))
}

fn resolve_board_column_id(db: &Db, board: &BoardId, spec: &str) -> Result<ColumnId> {
    db.board(board)?
        .resolve_column(spec)
        .map_err(|error| anyhow!("{error}"))
}

fn parse_board_filter(
    db: &Db,
    value: &str,
    at: chrono::DateTime<chrono::Utc>,
) -> Result<FilterNode> {
    if value.trim_start().starts_with('{') {
        serde_json::from_str(value)
            .context("filter must be a JSON FilterNode tree or filter expression")
    } else {
        flowlist_core::query::filter::parse_filter(value, db, at)
            .map_err(|error| anyhow!("{error}"))
    }
}

fn parse_board_swimlane_arg(value: &str) -> Result<Option<BoardSwimlane>> {
    if value.trim().eq_ignore_ascii_case("none") {
        return Ok(None);
    }
    BoardSwimlane::from_slug(value)
        .map(Some)
        .ok_or_else(|| anyhow!("swimlane_by must be project, folder, tag, priority, flag or none"))
}

fn parse_board_wip_policy(value: &str) -> Result<WipPolicy> {
    match value.trim().to_ascii_lowercase().as_str() {
        "block" | "blocking" | "hard" => Ok(WipPolicy::Block),
        "warn" | "warning" | "soft" => Ok(WipPolicy::Warn),
        other => bail!("wip_policy must be block or warn, not {other}"),
    }
}

fn mcp_board_card_fields(value: &Value) -> Result<Vec<BoardCardField>> {
    let names: Vec<String> = match value {
        Value::Array(items) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| anyhow!("card_fields entries must be strings"))
            })
            .collect::<Result<Vec<_>>>()?,
        Value::String(text) => text
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect(),
        Value::Null => Vec::new(),
        _ => bail!("card_fields must be an array of strings or a comma-separated string"),
    };
    if names.len() == 1 && names[0].eq_ignore_ascii_case("none") {
        return Ok(Vec::new());
    }
    let mut fields = Vec::new();
    for name in names {
        let field = BoardCardField::from_slug(&name)
            .ok_or_else(|| anyhow!("unknown card_field: {name}"))?;
        if !fields.contains(&field) {
            fields.push(field);
        }
    }
    Ok(fields)
}

fn mcp_board_columns(args: &Value) -> Result<Vec<BoardColumn>> {
    let columns_value = args.get("columns");
    let done_arg = args
        .get("done_column")
        .and_then(Value::as_str)
        .map(str::trim)
        .map(str::to_string);
    let mut result: Vec<BoardColumn> = Vec::new();
    if let Some(value) = columns_value {
        let entries: Vec<Value> = match value {
            Value::Array(items) => items.clone(),
            Value::String(text) => text
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(|name| Value::String(name.to_string()))
                .collect(),
            _ => bail!("columns must be an array of names/objects or a comma-separated string"),
        };
        for entry in entries {
            match entry {
                Value::String(name) => {
                    let lower = name.to_ascii_lowercase();
                    let done = match done_arg.as_deref() {
                        Some(done) if done.eq_ignore_ascii_case("none") => false,
                        Some(done) => done.eq_ignore_ascii_case(&name),
                        None => matches!(lower.as_str(), "done" | "complete" | "completed"),
                    };
                    result.push(if done {
                        BoardColumn::done(name)
                    } else {
                        BoardColumn::new(name)
                    });
                }
                Value::Object(map) => {
                    let name = map
                        .get("name")
                        .and_then(Value::as_str)
                        .ok_or_else(|| anyhow!("column object needs a name"))?;
                    let done = map.get("done").and_then(Value::as_bool).unwrap_or(false)
                        || map.get("kind").and_then(Value::as_str).is_some_and(|kind| {
                            BoardColumnKind::from_slug(kind) == Some(BoardColumnKind::Done)
                        })
                        || done_arg.as_deref().is_some_and(|done| {
                            !done.eq_ignore_ascii_case("none") && done.eq_ignore_ascii_case(name)
                        });
                    let mut column = if done {
                        BoardColumn::done(name)
                    } else {
                        BoardColumn::new(name)
                    };
                    if let Some(limit) = map.get("wip_limit").and_then(Value::as_u64) {
                        column.wip_limit = Some(limit as u32);
                    }
                    if let Some(policy) = map.get("wip_policy").and_then(Value::as_str) {
                        column.wip_policy = parse_board_wip_policy(policy)?;
                    }
                    if let Some(color) = map.get("color").and_then(Value::as_str) {
                        column.color = Some(color.to_string());
                    }
                    if let Some(description) = map.get("description").and_then(Value::as_str) {
                        column.description = description.to_string();
                    }
                    result.push(column);
                }
                _ => bail!("columns entries must be strings or objects"),
            }
        }
    } else {
        let done = done_arg
            .as_deref()
            .is_none_or(|value| !value.eq_ignore_ascii_case("none"));
        result.push(BoardColumn::new("Backlog"));
        result.push(BoardColumn::new("Doing"));
        result.push(if done {
            BoardColumn::done("Done")
        } else {
            BoardColumn::new("Done")
        });
    }
    if result.is_empty() {
        bail!("a board needs at least one column");
    }
    Ok(result)
}

fn parse_project_icon(value: &str) -> Result<IconSpec> {
    IconSpec::parse(value).map_err(|message| anyhow!(message))
}

fn parse_project_kind(value: &str) -> Result<ProjectKind> {
    ProjectKind::from_slug(value.trim())
        .ok_or_else(|| anyhow!("project kind must be parallel, sequential or single_actions"))
}

fn parse_project_status(value: &str) -> Result<ProjectStatus> {
    match value.to_lowercase().as_str() {
        "active" | "open" => Ok(ProjectStatus::Active),
        "on-hold" | "on_hold" | "hold" => Ok(ProjectStatus::OnHold),
        "done" | "complete" | "completed" => Ok(ProjectStatus::Done),
        "dropped" | "drop" => Ok(ProjectStatus::Dropped),
        other => bail!("unknown project status: {other}"),
    }
}

fn parse_tag_status(value: &str) -> Result<TagStatus> {
    match value.to_lowercase().as_str() {
        "available" | "active" => Ok(TagStatus::Available),
        "blocked" => Ok(TagStatus::Blocked),
        "on-hold" | "on_hold" | "hold" => Ok(TagStatus::OnHold),
        "dropped" | "drop" => Ok(TagStatus::Dropped),
        other => bail!("unknown tag status: {other}"),
    }
}

fn due_window(
    value: &str,
    at: chrono::DateTime<chrono::Utc>,
) -> Result<flowlist_core::model::DueWindow> {
    let today = local_date(at);
    if let Some(window) = query::perspective::window_from_keyword(value, today) {
        return Ok(window);
    }
    Ok(flowlist_core::model::DueWindow::On(
        parse_stamp(value, at)?.local_date(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn server() -> (TempDir, Server) {
        let dir = tempfile::tempdir().unwrap();
        let paths = DataPaths::new(dir.path().join("library"));
        let store = Store::open(paths).unwrap();
        (
            dir,
            Server {
                store,
                protocol: MODERN_PROTOCOL.to_string(),
                shutting_down: false,
            },
        )
    }

    #[test]
    fn modern_tools_list_carries_cache_hints() {
        let (_dir, mut server) = server();
        let response = server
            .handle(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
            .unwrap();
        let result = &response["result"];
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["ttlMs"], 0);
        assert_eq!(result["cacheScope"], "private");
        assert_eq!(
            result["tools"].as_array().unwrap().len(),
            tool_definitions().len()
        );
    }

    #[test]
    fn add_task_rejects_invalid_estimate_types() {
        let (_dir, mut server) = server();
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "estimate_min": "abc"}))
                .is_err()
        );
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "estimate_min": 1e30}))
                .is_err()
        );
    }

    #[test]
    fn add_task_rejects_wrong_scalar_types() {
        let (_dir, mut server) = server();
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "project": 5}))
                .is_err()
        );
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "flagged": "yes"}))
                .is_err()
        );
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "due": 123}))
                .is_err()
        );
    }

    #[test]
    fn add_task_rejects_invalid_repeat_shapes_and_ranges() {
        let (_dir, mut server) = server();
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "repeat": {"every": 0}}))
                .is_err()
        );
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "repeat": "every 0 days"}))
                .is_err()
        );
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "repeat": "every 1000 days"}))
                .is_err()
        );
    }

    #[test]
    fn project_tools_reject_bad_review_ranges() {
        let (_dir, mut server) = server();
        assert!(
            server
                .tool_create_project(&json!({
                    "name": "P",
                    "review_interval_days": 4_294_967_297u64,
                }))
                .is_err()
        );
        assert!(
            server
                .tool_create_project(&json!({
                    "name": "P",
                    "review_interval_days": "weekly",
                }))
                .is_err()
        );
    }

    #[test]
    fn add_task_rejects_wrong_array_element_types() {
        let (_dir, mut server) = server();
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "tags": ["ok", 4]}))
                .is_err()
        );
        assert!(
            server
                .tool_add_task(&json!({"title": "Bad", "attachments": "not-an-array"}))
                .is_err()
        );
    }

    #[test]
    fn archive_tools_hide_and_restore_projects() {
        let (_dir, mut server) = server();
        server.tool_create_folder(&json!({"path": "Work"})).unwrap();
        let alpha = server
            .tool_create_project(&json!({"name": "Alpha", "folder": "Work"}))
            .unwrap();
        let beta = server
            .tool_create_project(&json!({"name": "Beta", "folder": "Work"}))
            .unwrap();
        let alpha_id = alpha["id"].as_str().unwrap().to_string();
        let beta_id = beta["id"].as_str().unwrap().to_string();

        let archived = server
            .tool_archive_projects(&json!({
                "ids": [alpha_id.clone(), beta_id.clone()],
                "archived": true,
            }))
            .unwrap();
        assert_eq!(archived["archived"], true);
        assert_eq!(archived["projects"].as_array().unwrap().len(), 2);
        let alpha_key = server.store.db().resolve_project(&alpha_id).unwrap();
        assert!(server.store.db().projects[&alpha_key].is_archived());

        let restored = server
            .tool_update_project(&json!({"id": alpha_id.clone(), "archived": false}))
            .unwrap();
        assert_eq!(restored["archived"], false);
        assert!(!server.store.db().projects[&alpha_key].is_archived());

        let folder = server
            .tool_archive_folder(&json!({"folder": "Work", "archived": true}))
            .unwrap();
        assert_eq!(folder["projects"].as_array().unwrap().len(), 2);
        let beta_key = server.store.db().resolve_project(&beta_id).unwrap();
        assert!(server.store.db().projects[&beta_key].is_archived());

        let folder = server
            .tool_archive_folder(&json!({"folder": "Work", "archived": false}))
            .unwrap();
        assert_eq!(folder["projects"].as_array().unwrap().len(), 2);
        assert!(!server.store.db().projects[&beta_key].is_archived());
    }
    #[test]
    fn report_tools_list_and_run_saved_reports() {
        let (_dir, mut server) = server();
        server
            .tool_add_task(&json!({"title": "Open item", "due": "today"}))
            .unwrap();
        let done = server
            .tool_add_task(&json!({"title": "Done item"}))
            .unwrap();
        let done_id = done["id"].as_str().unwrap().to_string();
        let done_id = server.store.db().resolve_task(&done_id).unwrap();
        server
            .store
            .execute(CoreCommand::CompleteTasks {
                ids: vec![done_id],
                completed: true,
            })
            .unwrap();

        let summary = flowlist_core::model::ReportDef {
            id: flowlist_core::ids::ReportId::new(),
            name: "Open by project".to_string(),
            description: "Open work".to_string(),
            kind: flowlist_core::model::ReportKind::Summary {
                by: flowlist_core::model::SummaryBy::Project,
            },
            filter: flowlist_core::model::FilterNode::All(Vec::new()),
        };
        let summary_id = summary.id.to_string();
        server
            .store
            .execute(CoreCommand::SaveReport { report: summary })
            .unwrap();
        let list = flowlist_core::model::ReportDef {
            id: flowlist_core::ids::ReportId::new(),
            name: "Open list".to_string(),
            description: String::new(),
            kind: flowlist_core::model::ReportKind::List {
                group_by: flowlist_core::model::GroupBy::None,
                sort: flowlist_core::model::SortBy::Priority,
                show_completed: false,
                columns: vec!["task".to_string(), "due".to_string()],
            },
            filter: flowlist_core::model::FilterNode::All(Vec::new()),
        };
        server
            .store
            .execute(CoreCommand::SaveReport { report: list })
            .unwrap();
        let history = flowlist_core::model::ReportDef {
            id: flowlist_core::ids::ReportId::new(),
            name: "Weekly activity".to_string(),
            description: String::new(),
            kind: flowlist_core::model::ReportKind::History {
                by: flowlist_core::model::ReportPeriod::Week,
                periods: 2,
            },
            filter: flowlist_core::model::FilterNode::All(Vec::new()),
        };
        server
            .store
            .execute(CoreCommand::SaveReport { report: history })
            .unwrap();

        let listed = server.tool_list_reports(&json!({})).unwrap();
        let reports = listed["reports"].as_array().unwrap();
        assert_eq!(reports.len(), 3);
        assert_eq!(reports[0]["name"], "Open by project");
        assert_eq!(reports[0]["id"], summary_id);

        let ran_summary = server
            .tool_run_report(&json!({"name": "Open by project"}))
            .unwrap();
        assert_eq!(ran_summary["kind"], "summary");
        assert_eq!(ran_summary["by"], "project");
        let rows = ran_summary["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["name"], "Inbox");
        assert_eq!(rows[0]["open"], 1);
        assert_eq!(rows[0]["completed"], 1);

        let ran_list = server
            .tool_run_report(&json!({"name": "Open list", "limit": 1}))
            .unwrap();
        assert_eq!(ran_list["kind"], "list");
        assert_eq!(ran_list["columns"][1], "due");
        assert_eq!(ran_list["count"], 1);
        assert_eq!(ran_list["groups"][0]["tasks"][0]["title"], "Open item");

        let ran_history = server
            .tool_run_report(&json!({"name": "Weekly activity"}))
            .unwrap();
        assert_eq!(ran_history["kind"], "history");
        assert_eq!(ran_history["by"], "week");
        assert_eq!(ran_history["points"].as_array().unwrap().len(), 2);

        assert!(
            server
                .tool_run_report(&json!({"name": "No such report"}))
                .is_err()
        );
    }

    #[test]
    fn perspective_tools_round_trip() {
        let (_dir, mut server) = server();
        let created = server
            .tool_create_perspective(&json!({
                "name": "Bugs",
                "filter": {"type": "condition", "condition": {"type": "flagged", "value": true}},
                "group_by": "project",
                "sort": "priority",
            }))
            .unwrap();
        let id = created["id"].as_str().unwrap().to_string();
        assert_eq!(created["name"], "Bugs");
        assert_eq!(created["group_by"], "project");

        let updated = server
            .tool_update_perspective(&json!({
                "id": id.clone(),
                "name": "Open bugs",
                "pinned": true,
                "description": "Flagged work",
            }))
            .unwrap();
        assert_eq!(updated["name"], "Open bugs");
        assert_eq!(updated["pinned"], true);
        assert_eq!(updated["description"], "Flagged work");

        let listed = server.tool_list_perspectives(&json!({})).unwrap();
        assert!(
            listed["perspectives"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["id"] == id)
        );

        server.tool_delete_perspective(&json!({"id": id})).unwrap();
        assert!(
            !server.tool_list_perspectives(&json!({})).unwrap()["perspectives"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["name"] == "Open bugs")
        );
    }

    #[test]
    fn tag_and_folder_management_tools_work() {
        let (_dir, mut server) = server();
        let tag = server
            .tool_create_tag(&json!({"path": "area/alpha"}))
            .unwrap();
        let tag_id = tag["id"].as_str().unwrap().to_string();
        let renamed = server
            .tool_update_tag(&json!({"id": tag_id, "name": "beta", "status": "blocked"}))
            .unwrap();
        assert_eq!(renamed["name"], "beta");
        assert_eq!(renamed["status_key"], "blocked");

        server.tool_create_folder(&json!({"path": "Work"})).unwrap();
        server
            .tool_create_folder(&json!({"path": "Work/Client"}))
            .unwrap();
        let renamed = server
            .tool_rename_folder(&json!({"id": "Work/Client", "name": "Client2"}))
            .unwrap();
        assert_eq!(renamed["path"], "Work / Client2");
        let moved = server
            .tool_move_folder(&json!({"id": "Work/Client2", "parent": "none"}))
            .unwrap();
        assert_eq!(moved["path"], "Client2");
        server
            .tool_delete_folder(&json!({"id": "Client2"}))
            .unwrap();
        assert!(
            !server.tool_list_folders(&json!({})).unwrap()["folders"]
                .as_array()
                .unwrap()
                .iter()
                .any(|folder| folder["path"] == "Client2")
        );
    }

    #[test]
    fn settings_tool_round_trip() {
        let (_dir, mut server) = server();
        let updated = server
            .tool_update_settings(&json!({
                "trash_retention_days": 30,
                "forecast_flagged": true,
                "default_due_time": "17:00",
                "week_starts_on": 0,
                "column_header_align": "left",
                "column_value_align": "right",
            }))
            .unwrap();
        assert_eq!(updated["trash_retention_days"], 30);
        assert_eq!(updated["forecast_flagged"], true);
        assert_eq!(updated["default_due_time"], "17:00");
        assert_eq!(updated["column_header_align"], "left");
        assert_eq!(updated["column_value_align"], "right");
        let read = server.tool_get_settings(&json!({})).unwrap();
        assert_eq!(read["trash_retention_days"], 30);
        assert_eq!(read["column_value_align"], "right");
        let rejected = server.tool_update_settings(&json!({"column_header_align": "diagonal"}));
        assert!(rejected.is_err());
    }

    #[test]
    fn task_step_mode_and_fullscreen_round_trip() {
        let (_dir, mut server) = server();
        let task = server
            .tool_add_task(&json!({"title": "Mode", "fullscreen_reminder": true}))
            .unwrap();
        assert_eq!(task["fullscreen_reminder"], true);
        let id = task["id"].as_str().unwrap().to_string();
        let updated = server
            .tool_update_task(&json!({"id": id, "step_mode": "one_off"}))
            .unwrap();
        assert_eq!(updated["sequential"], false);
        assert_eq!(updated["one_off"], true);
    }

    #[test]
    fn list_tasks_accepts_planned_and_filter_trees() {
        let (_dir, mut server) = server();
        server
            .tool_add_task(&json!({"title": "Planned", "planned": "today"}))
            .unwrap();
        let planned = server
            .tool_list_tasks(&json!({"planned": "today"}))
            .unwrap();
        assert!(planned.to_string().contains("Planned"));

        let filtered = server
            .tool_list_tasks(&json!({
                "filter": {"type": "condition", "condition": {"type": "flagged", "value": true}}
            }))
            .unwrap();
        assert!(filtered.to_string().contains("groups"));
    }

    #[test]
    fn board_tools_create_show_move_wip_and_done() {
        let (_dir, mut server) = server();
        let task = server
            .tool_add_task(&json!({"title": "MCP board task"}))
            .unwrap();
        let task_id = task["id"].as_str().unwrap().to_string();
        let board = server
            .tool_create_board(&json!({
                "name": "MCP Board",
                "columns": [
                    {"name": "Backlog"},
                    {"name": "Doing", "wip_limit": 1, "wip_policy": "block"},
                    {"name": "Done", "kind": "done"}
                ],
                "card_fields": ["project", "due"]
            }))
            .unwrap();
        assert_eq!(board["name"], "MCP Board");
        assert_eq!(board["card_count"], 1);
        let board_id = board["id"].as_str().unwrap().to_string();
        let moved = server
            .tool_move_card(&json!({
                "board": board_id,
                "task": task_id,
                "column": "Doing",
                "top": true
            }))
            .unwrap();
        assert!(moved["message"].as_str().unwrap().contains("Doing"));
        assert_eq!(moved["board"]["columns"][1]["count"], 1);
        let colored = server
            .tool_set_card_color(&json!({
                "board": board_id,
                "task": task_id,
                "color": "teal"
            }))
            .unwrap();
        assert_eq!(colored["board"]["columns"][1]["cards"][0]["color"], "teal");
        let cleared = server
            .tool_set_card_color(&json!({
                "board": board_id,
                "task": task_id,
                "color": "none"
            }))
            .unwrap();
        assert!(cleared["board"]["columns"][1]["cards"][0]["color"].is_null());

        let second = server.tool_add_task(&json!({"title": "Second"})).unwrap();
        let second_id = second["id"].as_str().unwrap().to_string();
        let blocked = server.tool_move_card(&json!({
            "board": board_id,
            "task": second_id,
            "column": "Doing"
        }));
        assert!(blocked.is_err());
        let forced = server
            .tool_move_card(&json!({
                "board": board_id,
                "task": second_id,
                "column": "Doing",
                "force": true
            }))
            .unwrap();
        assert_eq!(forced["board"]["columns"][1]["over_wip"], true);

        // Done completes; moving out reopens.
        let done = server
            .tool_move_card(&json!({
                "board": board_id,
                "task": task_id,
                "column": "Done"
            }))
            .unwrap();
        assert_eq!(done["board"]["columns"][2]["count"], 1);
        let task_after = server.tool_get_task(&json!({"id": task_id})).unwrap();
        assert_eq!(task_after["completed"], true);
        server
            .tool_move_card(&json!({
                "board": board_id,
                "task": task_id,
                "column": "Backlog"
            }))
            .unwrap();
        let task_after = server.tool_get_task(&json!({"id": task_id})).unwrap();
        assert_eq!(task_after["completed"], false);

        // Columns can be edited, reordered and removed with move_to.
        let updated = server
            .tool_update_board_column(&json!({
                "board": board_id,
                "column": "Doing",
                "wip_limit": 2,
                "wip_policy": "warn"
            }))
            .unwrap();
        assert_eq!(updated["columns"][1]["wip_limit"], 2);
        let moved_col = server
            .tool_move_board_column(&json!({
                "board": board_id,
                "column": "Doing",
                "start": true
            }))
            .unwrap();
        assert_eq!(moved_col["columns"][0]["name"], "Doing");
        let removed = server
            .tool_remove_board_column(&json!({
                "board": board_id,
                "column": "Doing",
                "move_to": "Backlog"
            }))
            .unwrap();
        assert_eq!(removed["board"]["columns"].as_array().unwrap().len(), 2);
        let listed = server.tool_list_boards(&json!({})).unwrap();
        assert_eq!(listed["boards"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn ledger_tools_report_and_compact_old_events() {
        let (_dir, mut server) = server();
        server
            .tool_add_task(&json!({"title": "Ledger task"}))
            .unwrap();
        let paths = server.store.paths().clone();
        let old_task = flowlist_core::ids::TaskId::new();
        let mut ledger = persist::load_ledger(&paths);
        ledger.events.push(flowlist_core::ledger::LedgerEvent {
            at: now() - chrono::Duration::days(5),
            revision: 1,
            kind: flowlist_core::ledger::LedgerEventKind::Created,
            task: old_task,
            board: None,
            column: None,
        });
        persist::save_ledger(&paths, &ledger).unwrap();
        let mut server = Server {
            store: Store::open(paths).unwrap(),
            protocol: MODERN_PROTOCOL.to_string(),
            shutting_down: false,
        };
        let info = server.tool_ledger_info(&json!({})).unwrap();
        assert_eq!(info["events"].as_u64(), Some(2));
        assert_eq!(info["rollups"].as_u64(), Some(0));
        let before = (local_date(now()) - chrono::Duration::days(2)).to_string();
        let preview = server
            .tool_compact_ledger(&json!({"before": before, "dry_run": true}))
            .unwrap();
        assert_eq!(preview["dry_run"], true);
        assert_eq!(preview["removed_events"].as_u64(), Some(1));
        assert_eq!(
            server.tool_ledger_info(&json!({})).unwrap()["events"].as_u64(),
            Some(2)
        );
        let outcome = server
            .tool_compact_ledger(&json!({"before": before}))
            .unwrap();
        assert_eq!(outcome["changed"], true);
        assert_eq!(outcome["removed_events"].as_u64(), Some(1));
        let info = server.tool_ledger_info(&json!({})).unwrap();
        assert_eq!(info["events"].as_u64(), Some(1));
        assert_eq!(info["rollups"].as_u64(), Some(1));
        let library = server.tool_library_info(&json!({})).unwrap();
        assert_eq!(library["ledger"]["rollups"].as_u64(), Some(1));
        assert!(server.tool_compact_ledger(&json!({"days": 0})).is_err());
        assert!(
            server
                .tool_compact_ledger(&json!({"days": 5, "before": before}))
                .is_err()
        );
    }

    #[test]
    fn sync_tools_initialize_push_and_compact_local_log() {
        let (dir, mut server) = server();
        server
            .tool_add_task(&json!({"title": "Sync via MCP"}))
            .unwrap();
        let store = dir.path().join("sync-store");
        let init = server.tool_sync_init(&json!({})).unwrap();
        assert_eq!(init["already_enabled"], false);
        assert_eq!(init["local_ops"], 1);
        let push = server.tool_sync_push(&json!({"store": store})).unwrap();
        assert_eq!(push["accepted"], 1);
        let status = server.tool_sync_status(&json!({"store": store})).unwrap();
        assert_eq!(status["enabled"], true);
        assert_eq!(status["store"]["latest_order"], 1);
        let compact = server.tool_sync_compact(&json!({})).unwrap();
        assert_eq!(compact["removed"], 1);
        assert_eq!(compact["kept"], 0);
        assert!(server.tool_sync_push(&json!({})).is_err());
        assert!(
            server
                .tool_sync_push(&json!({"url": "http://127.0.0.1:1", "token": "x"}))
                .is_err()
        );
    }

    #[test]
    fn board_tools_add_existing_task_as_manual_card() {
        let (_dir, mut server) = server();
        let task = server
            .tool_add_task(&json!({"title": "Inbox errand"}))
            .unwrap();
        let task_id = task["id"].as_str().unwrap().to_string();
        let board = server
            .tool_create_board(&json!({
                "name": "Filtered",
                "filter": "project:Missing",
                "columns": [{"name": "Backlog"}, {"name": "Done", "kind": "done"}]
            }))
            .unwrap();
        assert_eq!(board["card_count"], 0);
        let board_id = board["id"].as_str().unwrap().to_string();
        let added = server
            .tool_add_tasks_to_board(&json!({
                "board": board_id,
                "column": "Backlog",
                "ids": [task_id]
            }))
            .unwrap();
        assert_eq!(added["board"]["columns"][0]["count"], 1);
        assert_eq!(added["board"]["columns"][0]["cards"][0]["manual"], true);
        let removed = server
            .tool_remove_card(&json!({"board": board_id, "task": task_id}))
            .unwrap();
        assert_eq!(removed["board"]["columns"][0]["count"], 0);
    }
    #[test]
    fn every_advertised_tool_dispatches_and_aliases_are_listed() {
        let (_dir, mut server) = server();
        let definitions = tool_definitions();
        let names: std::collections::BTreeSet<String> = definitions
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_string())
            .collect();
        assert!(names.contains("search_archive"));
        assert!(names.contains("add_cards_to_board"));
        for name in &names {
            match server.dispatch(name, &json!({})) {
                Ok(_) => {}
                Err(error) => {
                    let text = format!("{error:#}");
                    assert!(!text.contains("unknown tool"), "{name}: {text}");
                }
            }
        }
    }

    #[test]
    fn list_tasks_search_returns_more_than_one_thousand_matches() {
        let (_dir, mut server) = server();
        let tasks: Vec<NewTask> = (0..1005)
            .map(|index| NewTask::new(format!("Searchable needle {index}")))
            .collect();
        server
            .store
            .execute(CoreCommand::CreateTasks(tasks))
            .unwrap();
        let listed = server
            .tool_list_tasks(&json!({"view": "all", "search": "needle", "group": "none"}))
            .unwrap();
        assert_eq!(listed["count"], 1005);
    }
}
