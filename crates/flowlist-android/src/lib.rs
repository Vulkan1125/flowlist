//! JSON-over-JNI bridge for the standalone Android app.
//!
//! Android keeps one local Flowlist library in the app's private files. The
//! Kotlin repository sends JSON requests here; every mutation runs through
//! `flowlist_core::Store`, so undo, validation, repeat rules, ordering, trash
//! and every query match the desktop, CLI and MCP implementations.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use flowlist_core::command::{Command, ImportMode};
use flowlist_core::db::Db;
use flowlist_core::ids::TaskId;
use flowlist_core::paths::DataPaths;
use flowlist_core::persist::SCHEMA_VERSION;
use flowlist_core::store::Store;
use flowlist_core::time::now;
use serde::Deserialize;
use serde_json::{Value, json};

const RECENT_OPS: usize = 500;
const OPS_FILE: &str = "android-ops.json";

struct CoreState {
    store: Store,
    root: PathBuf,
    recent_ops: VecDeque<String>,
}

static CORE: OnceLock<Mutex<Option<CoreState>>> = OnceLock::new();

fn core() -> &'static Mutex<Option<CoreState>> {
    CORE.get_or_init(|| Mutex::new(None))
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Open { path: String },
    Snapshot,
    Ops {
        #[serde(default)]
        ops: Vec<OpInput>,
        #[serde(default)]
        base_revision: Option<u64>,
        #[serde(default)]
        snapshot: Option<bool>,
    },
    Undo,
    Redo,
    Export,
    Import {
        text: String,
        #[serde(default)]
        merge: bool,
    },
    Db,
    Replace {
        db: Db,
    },
}

#[derive(Deserialize)]
struct OpInput {
    id: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    task_id: Option<TaskId>,
    #[serde(default)]
    command: Option<Command>,
}

#[derive(Default, serde::Deserialize, serde::Serialize)]
struct RecentOps {
    #[serde(default)]
    recent_ops: Vec<String>,
}

fn error_text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn history_json(store: &Store) -> Value {
    json!({
        "can_undo": store.can_undo(),
        "can_redo": store.can_redo(),
        "undo_label": store.undo_label(),
        "redo_label": store.redo_label(),
    })
}

fn snapshot_json(store: &Store) -> Value {
    json!({
        "revision": store.revision(),
        "schema_version": SCHEMA_VERSION,
        "generated_at": now().to_rfc3339(),
        "history": history_json(store),
        "db": flowlist_core::lock::without_locked_placeholders(&store.data().db),
    })
}

fn load_recent_ops(root: &Path) -> VecDeque<String> {
    std::fs::read_to_string(root.join(OPS_FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<RecentOps>(&text).ok())
        .map(|recent| recent.recent_ops.into_iter().collect())
        .unwrap_or_default()
}

fn save_recent_ops(root: &Path, recent: &VecDeque<String>) {
    let file = RecentOps {
        recent_ops: recent.iter().cloned().collect(),
    };
    if let Ok(text) = serde_json::to_string(&file) {
        let _ = std::fs::write(root.join(OPS_FILE), text);
    }
}

fn with_state<R>(f: impl FnOnce(&mut CoreState) -> Result<R, String>) -> Result<R, String> {
    let mut guard = core()
        .lock()
        .map_err(|_| "The local library is busy. Try again.".to_string())?;
    let state = guard
        .as_mut()
        .ok_or_else(|| "Open the local library first.".to_string())?;
    f(state)
}

fn apply_ops(
    state: &mut CoreState,
    ops: Vec<OpInput>,
    base_revision: Option<u64>,
    include_snapshot: Option<bool>,
) -> Value {
    let stale = base_revision.is_some_and(|base| base != state.store.revision());
    let mut results = Vec::new();
    let mut changed = false;
    let seen: std::collections::HashSet<String> = state.recent_ops.iter().cloned().collect();

    for op in ops {
        let id = op.id.trim().to_string();
        if id.is_empty() {
            results.push(json!({ "id": "", "ok": false, "error": "operation id is empty" }));
            continue;
        }
        if seen.contains(&id) {
            results.push(json!({ "id": id, "ok": true, "duplicate": true }));
            continue;
        }
        let command = match (op.text, op.command) {
            (Some(text), _) => match flowlist_core::parse::parse_quick(&text, now()) {
                Ok(entry) => {
                    let mut task = entry.into_new_task();
                    task.id = op.task_id;
                    Command::CreateTask(task)
                }
                Err(error) => {
                    results.push(json!({
                        "id": id,
                        "ok": false,
                        "error": error_text(error),
                    }));
                    continue;
                }
            },
            (None, Some(command)) => command,
            (None, None) => {
                results.push(json!({
                    "id": id,
                    "ok": false,
                    "error": "an operation needs text or a command",
                }));
                continue;
            }
        };
        match state.store.execute(command) {
            Ok(outcome) => {
                changed = true;
                state.recent_ops.push_back(id.clone());
                results.push(json!({ "id": id, "ok": true, "outcome": outcome }));
            }
            Err(error) => {
                results.push(json!({ "id": id, "ok": false, "error": error_text(error) }));
            }
        }
    }

    while state.recent_ops.len() > RECENT_OPS {
        state.recent_ops.pop_front();
    }
    if changed {
        save_recent_ops(&state.root, &state.recent_ops);
    }
    let db = if include_snapshot.unwrap_or(true) {
        Some(flowlist_core::lock::without_locked_placeholders(
            &state.store.data().db,
        ))
    } else {
        None
    };
    json!({
        "revision": state.store.revision(),
        "stale": stale,
        "results": results,
        "db": db,
    })
}

fn handle(request: Request) -> Result<Value, String> {
    match request {
        Request::Open { path } => {
            let root = PathBuf::from(path);
            let paths = DataPaths::new(root.clone());
            let store = Store::open(paths).map_err(error_text)?;
            let recent_ops = load_recent_ops(&root);
            let snapshot = snapshot_json(&store);
            let mut guard = core()
                .lock()
                .map_err(|_| "The local library is busy. Try again.".to_string())?;
            *guard = Some(CoreState {
                store,
                root,
                recent_ops,
            });
            Ok(snapshot)
        }
        Request::Snapshot => with_state(|state| Ok(snapshot_json(&state.store))),
        Request::Ops {
            ops,
            base_revision,
            snapshot,
        } => with_state(|state| Ok(apply_ops(state, ops, base_revision, snapshot))),
        Request::Undo => with_state(|state| match state.store.undo() {
            Ok(outcome) => Ok(json!({
                "ok": true,
                "label": outcome.label,
                "revision": state.store.revision(),
                "history": history_json(&state.store),
                "db": flowlist_core::lock::without_locked_placeholders(&state.store.data().db),
            })),
            Err(error) => Ok(json!({ "ok": false, "error": error_text(error) })),
        }),
        Request::Redo => with_state(|state| match state.store.redo() {
            Ok(outcome) => Ok(json!({
                "ok": true,
                "label": outcome.label,
                "revision": state.store.revision(),
                "history": history_json(&state.store),
                "db": flowlist_core::lock::without_locked_placeholders(&state.store.data().db),
            })),
            Err(error) => Ok(json!({ "ok": false, "error": error_text(error) })),
        }),
        Request::Export => with_state(|state| {
            let data = state.store.export_json().map_err(error_text)?;
            Ok(json!({ "ok": true, "data": data }))
        }),
        Request::Import { text, merge } => with_state(|state| {
            let file = flowlist_core::export::from_json_file(&text).map_err(error_text)?;
            if file.vault.is_some() {
                if merge {
                    return Err(
                        "Importing a locked library in merge mode is not supported; replace instead."
                            .to_string(),
                    );
                }
                state.store.import_data_file(file).map_err(error_text)?;
            } else {
                let mode = if merge {
                    ImportMode::Merge
                } else {
                    ImportMode::Replace
                };
                state
                    .store
                    .execute(Command::Import { db: file.db, mode })
                    .map_err(error_text)?;
            }
            Ok(snapshot_json(&state.store))
        }),
        Request::Db => with_state(|state| {
            Ok(json!({
                "db": state.store.data().db,
            }))
        }),
        Request::Replace { db } => with_state(|state| {
            state.store.replace_synced(db).map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
    }
}

/// Execute one bridge request. Exposed for host tests and the JNI entry point.
pub fn dispatch(request: &str) -> String {
    let value = match serde_json::from_str::<Request>(request) {
        Ok(parsed) => match handle(parsed) {
            Ok(value) => value,
            Err(error) => json!({ "error": error }),
        },
        Err(error) => json!({ "error": format!("Invalid request: {error}") }),
    };
    value.to_string()
}

#[cfg(target_os = "android")]
mod jni_bridge {
    use jni::JNIEnv;
    use jni::objects::{JObject, JString};
    use jni::sys::jstring;

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_dev_flowlist_android_data_NativeCore_call<'local>(
        mut env: JNIEnv<'local>,
        _this: JObject<'local>,
        request: JString<'local>,
    ) -> jstring {
        let response = match env.get_string(&request) {
            Ok(text) => super::dispatch(&String::from(text)),
            Err(error) => serde_json::json!({
                "error": format!("Could not read the request: {error}")
            })
            .to_string(),
        };
        match env.new_string(response) {
            Ok(text) => text.into_raw(),
            Err(_) => std::ptr::null_mut(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn call(value: Value) -> Value {
        serde_json::from_str(&dispatch(&value.to_string())).expect("response JSON")
    }

    fn task_id() -> &'static str {
        "01ARZ3NDEKTSV4RRFFQ69G5FAV"
    }

    #[test]
    fn local_library_round_trip_survives_reopen_and_undo() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("library").to_string_lossy().to_string();
        let opened = call(json!({ "op": "open", "path": root }));
        assert!(opened["revision"].as_u64().is_some());
        assert!(opened["db"]["tasks"].as_object().unwrap().is_empty());
        assert!(opened.get("error").is_none());

        let created = call(json!({
            "op": "ops",
            "ops": [{
                "id": "op-1",
                "text": "Buy milk due:tomorrow #errand",
                "task_id": task_id()
            }],
            "snapshot": true
        }));
        assert_eq!(created["results"][0]["ok"], true, "{created}");
        let db = &created["db"];
        let task = db["tasks"].get(task_id()).expect("task");
        assert_eq!(task["title"], "Buy milk");
        assert_eq!(task["tags"].as_array().unwrap().len(), 1);

        // Duplicate op ids are ignored instead of creating another change.
        let duplicate = call(json!({
            "op": "ops",
            "ops": [{ "id": "op-1", "text": "Buy milk" }],
            "snapshot": true
        }));
        assert_eq!(duplicate["results"][0]["duplicate"], true);
        assert_eq!(duplicate["revision"], created["revision"]);

        let done = call(json!({
            "op": "ops",
            "ops": [{
                "id": "op-2",
                "command": { "complete_tasks": { "ids": [task_id()], "completed": true } }
            }],
            "snapshot": true
        }));
        assert_eq!(done["db"]["tasks"][task_id()]["completed"], true);

        let undone = call(json!({ "op": "undo" }));
        assert_eq!(undone["ok"], true);
        assert_eq!(undone["db"]["tasks"][task_id()]["completed"], false);
        let redone = call(json!({ "op": "redo" }));
        assert_eq!(redone["ok"], true);
        assert_eq!(redone["db"]["tasks"][task_id()]["completed"], true);

        // Re-open simulates an app restart.
        let reopened = call(json!({ "op": "open", "path": root }));
        assert_eq!(reopened["db"]["tasks"][task_id()]["completed"], true);
        assert_eq!(reopened["history"]["can_undo"], true);
    }

    #[test]
    fn invalid_commands_fail_without_closing_the_library() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("library").to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let failed = call(json!({
            "op": "ops",
            "ops": [{ "id": "bad-1" }],
            "snapshot": true
        }));
        assert_eq!(failed["results"][0]["ok"], false);
        assert!(failed.get("error").is_none());
        let snapshot = call(json!({ "op": "snapshot" }));
        assert!(snapshot.get("db").is_some());
    }

    #[test]
    fn export_and_import_move_a_library_between_phones() {
        let _guard = TEST_LOCK.lock().unwrap();
        let source_dir = tempfile::tempdir().unwrap();
        let source_root = source_dir.path().join("source").to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": source_root }));
        let created = call(json!({
            "op": "ops",
            "ops": [{ "id": "op-1", "text": "Move me due:tomorrow", "task_id": task_id() }],
            "snapshot": true
        }));
        assert_eq!(created["results"][0]["ok"], true);
        let exported = call(json!({ "op": "export" }));
        assert_eq!(exported["ok"], true);
        let data = exported["data"].as_str().expect("exported JSON").to_string();

        let target_dir = tempfile::tempdir().unwrap();
        let target_root = target_dir.path().join("target").to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": target_root }));
        let imported = call(json!({ "op": "import", "text": data }));
        assert_eq!(imported["db"]["tasks"][task_id()]["title"], "Move me");

        // A merge import keeps the imported task alongside existing work.
        let _ = call(json!({
            "op": "ops",
            "ops": [{
                "id": "extra-1",
                "command": {
                    "create_task": {
                        "title": "Keep me",
                        "notes": "",
                        "project": null,
                        "project_path": null,
                        "parent": null,
                        "tags": [],
                        "tag_paths": [],
                        "due": null,
                        "defer": null,
                        "planned": null,
                        "estimate_min": null,
                        "flagged": false,
                        "priority": null,
                        "attachments": [],
                        "repeat": null,
                        "sequential": false,
                        "position": "end"
                    }
                }
            }],
            "snapshot": true
        }));
        let merged = call(json!({ "op": "import", "text": data, "merge": true }));
        assert_eq!(merged["db"]["tasks"].as_object().unwrap().len(), 2);
    }

    #[test]
    fn replace_swaps_in_a_synced_snapshot_and_resets_undo() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("phone").to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let created = call(json!({
            "op": "ops",
            "ops": [{ "id": "op-1", "text": "On the phone", "task_id": task_id() }],
            "snapshot": true
        }));
        assert_eq!(created["results"][0]["ok"], true);
        let after_create = call(json!({ "op": "snapshot" }));
        assert_eq!(after_create["history"]["can_undo"], true);

        let remote_dir = tempfile::tempdir().unwrap();
        let remote_root = remote_dir.path().join("mac").to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": remote_root }));
        let remote = call(json!({
            "op": "ops",
            "ops": [{ "id": "op-2", "text": "From the Mac due:tomorrow" }],
            "snapshot": true
        }));
        let remote_db = remote["db"].clone();

        let replaced = call(json!({ "op": "replace", "db": remote_db }));
        assert!(replaced.get("error").is_none(), "{replaced}");
        assert_eq!(replaced["history"]["can_undo"], false);
        let tasks = replaced["db"]["tasks"].as_object().unwrap();
        assert_eq!(tasks.len(), 1);
        let title = tasks.values().next().unwrap()["title"].as_str().unwrap();
        assert_eq!(title, "From the Mac");

        // An empty remote snapshot is valid and clears the phone library.
        let empty = call(json!({ "op": "replace", "db": {} }));
        assert!(empty.get("error").is_none(), "{empty}");
        assert!(empty["db"]["tasks"].as_object().unwrap().is_empty());

        let exported = call(json!({ "op": "db" }));
        assert!(exported["db"].is_object());
    }

}
