//! JSON-over-JNI bridge for the standalone Android app.
//!
//! Android keeps one local Flowlist library in the app's private files. The
//! Kotlin repository sends JSON requests here; every mutation runs through
//! `flowlist_core::Store`, so undo, validation, repeat rules, ordering, trash
//! and every query match the desktop, CLI and MCP implementations.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use base64::Engine as _;
use flowlist_core::command::{Command, ImportMode};
use flowlist_core::db::Db;
use flowlist_core::ids::{ContainerId, FolderId, ProjectId, TaskId};
use flowlist_core::paths::DataPaths;
use flowlist_core::persist::SCHEMA_VERSION;
use flowlist_core::store::Store;
use flowlist_core::time::now;
use serde::Deserialize;
use serde_json::{Value, json};

mod sync_http;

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
    Open {
        path: String,
    },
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
    Export {
        #[serde(default)]
        format: Option<String>,
    },
    Import {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        bytes_base64: Option<String>,
        #[serde(default)]
        format: Option<String>,
        #[serde(default)]
        merge: bool,
    },
    Db,
    CleanupPlan {
        #[serde(default)]
        project_days: Option<u32>,
        #[serde(default)]
        task_days: Option<u32>,
    },
    PrepareVault {
        passphrase: String,
    },
    CommitVault,
    CancelVault,
    PrepareLock {
        kind: String,
        id: String,
        passphrase: String,
        #[serde(default)]
        show_names: bool,
    },
    CommitLock,
    CancelLock,
    LockItem {
        kind: String,
        id: String,
        #[serde(default)]
        passphrase: Option<String>,
        #[serde(default)]
        show_names: bool,
    },
    Unlock {
        passphrase: String,
    },
    UnlockWithKey {
        key: String,
    },
    UnlockRecovery {
        recovery: String,
    },
    VaultKey,
    LockNow,
    RemoveLock,
    Replace {
        db: Db,
    },
    SyncInit,
    SyncStatus {
        #[serde(default)]
        target: String,
        #[serde(default)]
        token: String,
        #[serde(default)]
        ca_cert: String,
        #[serde(default)]
        fingerprint: String,
    },
    SyncPush {
        target: String,
        #[serde(default)]
        token: String,
        #[serde(default)]
        ca_cert: String,
        #[serde(default)]
        fingerprint: String,
    },
    SyncPull {
        target: String,
        #[serde(default)]
        token: String,
        #[serde(default)]
        ca_cert: String,
        #[serde(default)]
        fingerprint: String,
    },
    SyncRun {
        target: String,
        #[serde(default)]
        token: String,
        #[serde(default)]
        ca_cert: String,
        #[serde(default)]
        fingerprint: String,
    },
    SyncCompact,
    SyncCompactStore {
        target: String,
        #[serde(default)]
        token: String,
        #[serde(default)]
        ca_cert: String,
        #[serde(default)]
        fingerprint: String,
    },
}

#[derive(Deserialize)]
struct OpInput {
    id: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    task_id: Option<TaskId>,
    #[serde(default)]
    project_id: Option<ProjectId>,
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

fn locked_parent(db: &Db, id: &str) -> Option<String> {
    for folder in db.folders.values() {
        let matches = folder.child_order.iter().any(|child| match child {
            ContainerId::Folder(folder) => folder.as_str() == id,
            ContainerId::Project(project) => project.as_str() == id,
        });
        if matches {
            return Some(folder.id.to_string());
        }
    }
    None
}

fn vault_json(store: &Store) -> Value {
    let db = &store.data().db;
    let locked: Vec<Value> = db
        .locked
        .iter()
        .map(|container| match container {
            ContainerId::Folder(id) => json!({
                "kind": "folder",
                "id": id.to_string(),
                "parent": locked_parent(db, id.as_str()),
                "name": store
                    .vault()
                    .and_then(|vault| vault.public_names.get(id.as_str()))
                    .cloned(),
            }),
            ContainerId::Project(id) => json!({
                "kind": "project",
                "id": id.to_string(),
                "parent": locked_parent(db, id.as_str()),
                "name": store
                    .vault()
                    .and_then(|vault| vault.public_names.get(id.as_str()))
                    .cloned(),
            }),
        })
        .collect();
    json!({
        "exists": store.has_vault(),
        "unlocked": store.is_unlocked(),
        "locked": locked,
    })
}

fn snapshot_json(store: &Store) -> Value {
    json!({
        "revision": store.revision(),
        "schema_version": SCHEMA_VERSION,
        "generated_at": now().to_rfc3339(),
        "history": history_json(store),
        "db": flowlist_core::lock::without_locked_placeholders(&store.data().db),
        "vault": vault_json(store),
    })
}

fn container_id(kind: &str, id: &str) -> Result<ContainerId, String> {
    match kind {
        "folder" => Ok(ContainerId::Folder(FolderId::from_string(id))),
        "project" => Ok(ContainerId::Project(ProjectId::from_string(id))),
        other => Err(format!("unknown locked container kind: {other}")),
    }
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
    let mut seen: std::collections::HashSet<String> = state.recent_ops.iter().cloned().collect();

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
        let OpInput {
            id: _,
            text,
            notes,
            task_id,
            project_id,
            command,
        } = op;
        let command = match (text, command) {
            (Some(text), _) => match flowlist_core::parse::parse_quick(&text, now()) {
                Ok(entry) => {
                    let mut task = entry.into_new_task();
                    task.id = task_id;
                    if let Some(notes) = notes {
                        task.notes = notes;
                    }
                    let settings = &state.store.db().settings;
                    if let Some(stamp) = task.due {
                        task.due = Some(flowlist_core::parse::with_default_time(
                            stamp,
                            settings.default_due_time,
                        ));
                    }
                    if let Some(stamp) = task.defer {
                        task.defer = Some(flowlist_core::parse::with_default_time(
                            stamp,
                            settings.default_defer_time,
                        ));
                    }
                    if let Some(project) = project_id {
                        task.project = Some(project);
                        task.project_path = None;
                    }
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
                seen.insert(id.clone());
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
            // Close any existing local store first so its background save
            // flushes before the new instance reads the library.
            if let Ok(mut guard) = core().lock() {
                *guard = None;
            }
            let root = PathBuf::from(path);
            let paths = DataPaths::new(root.clone());
            let mut store = Store::open(paths).map_err(error_text)?;
            // Apply mutations in memory and persist on a worker thread so
            // the Android UI never waits for disk sync after a tap.
            store.set_defer_writes(true);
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
        Request::Export { format } => with_state(|state| {
            let format = format.unwrap_or_else(|| "json".to_string()).to_lowercase();
            let data = match format.as_str() {
                "json" => state.store.export_json().map_err(error_text)?,
                "taskpaper" | "tp" => {
                    let sealed = state.store.sealed_data().map_err(error_text)?;
                    flowlist_core::taskpaper::export(&sealed.db)
                }
                other => return Err(format!("unknown export format: {other}")),
            };
            Ok(json!({ "ok": true, "format": format, "data": data }))
        }),
        Request::Import {
            text,
            bytes_base64,
            format,
            merge,
        } => with_state(|state| {
            let normalised = format.unwrap_or_else(|| "auto".to_string()).to_lowercase();
            if normalised == "eml" {
                let bytes = match bytes_base64 {
                    Some(encoded) => base64::engine::general_purpose::STANDARD
                        .decode(encoded.trim())
                        .map_err(|error| format!("invalid email data: {error}"))?,
                    None => text.unwrap_or_default().into_bytes(),
                };
                let parsed = flowlist_core::email::parse(&bytes).map_err(error_text)?;
                let id = TaskId::new();
                let dir = state.root.join("attachments");
                let task =
                    flowlist_core::email::task_from_email(parsed, &id, &dir).map_err(error_text)?;
                state
                    .store
                    .execute(Command::CreateTask(task))
                    .map_err(error_text)?;
                return Ok(snapshot_json(&state.store));
            }
            let text = text.ok_or_else(|| "import text is missing".to_string())?;
            let resolved = match normalised.as_str() {
                "auto" => {
                    if text.trim_start().starts_with('{') {
                        "json"
                    } else {
                        "taskpaper"
                    }
                }
                other => other,
            };
            let mode = if merge {
                ImportMode::Merge
            } else {
                ImportMode::Replace
            };
            if resolved == "json" {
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
                    state
                        .store
                        .execute(Command::Import { db: file.db, mode })
                        .map_err(error_text)?;
                }
            } else if resolved == "taskpaper" || resolved == "tp" {
                let db = flowlist_core::taskpaper::import(&text).map_err(error_text)?;
                state
                    .store
                    .execute(Command::Import { db, mode })
                    .map_err(error_text)?;
            } else {
                return Err(format!("unknown import format: {resolved}"));
            }
            Ok(snapshot_json(&state.store))
        }),
        Request::Db => with_state(|state| {
            // Sync pushes only the clear library. Locked items and their
            // placeholders never leave this device.
            let (clear, _) =
                flowlist_core::lock::extract_locked(&state.store.data().db).map_err(error_text)?;
            Ok(json!({
                "db": flowlist_core::lock::without_locked_placeholders(&clear),
            }))
        }),
        Request::CleanupPlan {
            project_days,
            task_days,
        } => with_state(|state| {
            let plan = flowlist_core::archive_rules::plan(
                &state.store.data().db,
                now(),
                project_days,
                task_days,
            );
            Ok(json!({
                "projects": plan.projects,
                "tasks": plan.tasks,
            }))
        }),
        Request::PrepareVault { passphrase } => with_state(|state| {
            let outcome = state.store.prepare_vault(&passphrase).map_err(error_text)?;
            Ok(json!({ "recovery_key": outcome.recovery_key }))
        }),
        Request::CommitVault => with_state(|state| {
            state.store.commit_prepared_vault().map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
        Request::CancelVault => with_state(|state| {
            state.store.cancel_prepared_vault();
            Ok(json!({ "ok": true }))
        }),
        Request::PrepareLock {
            kind,
            id,
            passphrase,
            show_names,
        } => with_state(|state| {
            let container = container_id(&kind, &id)?;
            let outcome = state
                .store
                .prepare_first_lock(container, &passphrase, show_names)
                .map_err(error_text)?;
            Ok(json!({ "recovery_key": outcome.recovery_key }))
        }),
        Request::CommitLock => with_state(|state| {
            state.store.commit_prepared_lock().map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
        Request::CancelLock => with_state(|state| {
            state.store.cancel_prepared_lock();
            Ok(json!({ "ok": true }))
        }),
        Request::LockItem {
            kind,
            id,
            passphrase,
            show_names,
        } => with_state(|state| {
            let container = container_id(&kind, &id)?;
            state
                .store
                .lock_item_with_names_keeping_session(container, passphrase.as_deref(), show_names)
                .map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
        Request::Unlock { passphrase } => with_state(|state| {
            state.store.unlock(&passphrase).map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
        Request::UnlockWithKey { key } => with_state(|state| {
            let key = flowlist_core::vault::VaultKey::from_base64(&key).map_err(error_text)?;
            state.store.unlock_with_key(&key).map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
        Request::UnlockRecovery { recovery } => with_state(|state| {
            state.store.unlock_recovery(&recovery).map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
        Request::VaultKey => with_state(|state| {
            let key = state
                .store
                .vault_key()
                .map(|key| key.to_base64())
                .ok_or_else(|| "Unlock the vault first.".to_string())?;
            Ok(json!({ "key": key }))
        }),
        Request::LockNow => with_state(|state| {
            state.store.lock_now().map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
        Request::RemoveLock => with_state(|state| {
            state.store.remove_lock().map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
        Request::Replace { db } => with_state(|state| {
            state.store.replace_synced(db).map_err(error_text)?;
            Ok(snapshot_json(&state.store))
        }),
        Request::SyncInit => with_state(|state| {
            let outcome = state.store.sync_init().map_err(error_text)?;
            serde_json::to_value(outcome).map_err(error_text)
        }),
        Request::SyncStatus {
            target,
            token,
            ca_cert,
            fingerprint,
        } => with_state(|state| {
            let mut status = state.store.sync_status(None).map_err(error_text)?;
            if !target.trim().is_empty() {
                let backend =
                    sync_http::backend_for_target(&target, &token, &ca_cert, &fingerprint)?;
                status.store = Some(backend.status().map_err(error_text)?);
            }
            serde_json::to_value(status).map_err(error_text)
        }),
        Request::SyncPush {
            target,
            token,
            ca_cert,
            fingerprint,
        } => with_state(|state| {
            let backend = sync_http::backend_for_target(&target, &token, &ca_cert, &fingerprint)?;
            let outcome = state
                .store
                .sync_push_backend(&*backend)
                .map_err(error_text)?;
            Ok(json!({ "outcome": outcome, "snapshot": snapshot_json(&state.store) }))
        }),
        Request::SyncPull {
            target,
            token,
            ca_cert,
            fingerprint,
        } => with_state(|state| {
            let backend = sync_http::backend_for_target(&target, &token, &ca_cert, &fingerprint)?;
            let outcome = state
                .store
                .sync_pull_backend(&*backend)
                .map_err(error_text)?;
            Ok(json!({ "outcome": outcome, "snapshot": snapshot_json(&state.store) }))
        }),
        Request::SyncRun {
            target,
            token,
            ca_cert,
            fingerprint,
        } => with_state(|state| {
            let backend = sync_http::backend_for_target(&target, &token, &ca_cert, &fingerprint)?;
            let outcome = state
                .store
                .sync_run_backend(&*backend)
                .map_err(error_text)?;
            Ok(json!({ "outcome": outcome, "snapshot": snapshot_json(&state.store) }))
        }),
        Request::SyncCompact => with_state(|state| {
            let outcome = state.store.sync_compact().map_err(error_text)?;
            serde_json::to_value(outcome).map_err(error_text)
        }),
        Request::SyncCompactStore {
            target,
            token,
            ca_cert,
            fingerprint,
        } => with_state(|state| {
            let backend = sync_http::backend_for_target(&target, &token, &ca_cert, &fingerprint)?;
            state
                .store
                .sync_pull_backend(&*backend)
                .map_err(error_text)?;
            state
                .store
                .sync_push_backend(&*backend)
                .map_err(error_text)?;
            state
                .store
                .sync_pull_backend(&*backend)
                .map_err(error_text)?;
            let outcome = state
                .store
                .sync_compact_store_backend(&*backend)
                .map_err(error_text)?;
            Ok(json!({ "outcome": outcome, "snapshot": snapshot_json(&state.store) }))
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
                "notes": "From the shared email",
                "task_id": task_id()
            }],
            "snapshot": true
        }));
        assert_eq!(created["results"][0]["ok"], true, "{created}");
        let db = &created["db"];
        let task = db["tasks"].get(task_id()).expect("task");
        assert_eq!(task["title"], "Buy milk");
        assert_eq!(task["notes"], "From the shared email");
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
    fn capture_project_id_files_the_task_in_the_same_undoable_step() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("library").to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let seeded = call(json!({
            "op": "ops",
            "ops": [{ "id": "seed", "text": "Seed ::Phone/Project" }],
            "snapshot": true
        }));
        assert_eq!(seeded["results"][0]["ok"], true, "{seeded}");
        let project_id = seeded["db"]["projects"]
            .as_object()
            .unwrap()
            .keys()
            .next()
            .cloned()
            .unwrap();
        let before = seeded["revision"].as_u64().unwrap();
        let captured = call(json!({
            "op": "ops",
            "ops": [{
                "id": "op-project",
                "text": "Filed capture",
                "task_id": task_id(),
                "project_id": project_id
            }],
            "snapshot": true
        }));
        assert_eq!(captured["results"][0]["ok"], true, "{captured}");
        assert_eq!(captured["revision"].as_u64().unwrap(), before + 1);
        assert_eq!(captured["db"]["tasks"][task_id()]["project"], project_id);
        let undone = call(json!({ "op": "undo" }));
        assert!(undone["db"]["tasks"].get(task_id()).is_none(), "{undone}");
    }

    #[test]
    fn create_task_honours_a_client_supplied_id() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("library").to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let created = call(json!({
            "op": "ops",
            "ops": [{
                "id": "op-id",
                "command": {
                    "create_task": {
                        "id": task_id(),
                        "title": "Shared attachment note",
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
                        "attachments": ["/tmp/a.pdf"],
                        "repeat": null,
                        "sequential": false,
                        "position": "end"
                    }
                }
            }],
            "snapshot": true
        }));
        assert_eq!(created["results"][0]["ok"], true, "{created}");
        assert_eq!(
            created["db"]["tasks"][task_id()]["title"],
            "Shared attachment note"
        );
    }

    #[test]
    fn duplicate_operation_ids_in_one_batch_run_once() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("library").to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let response = call(json!({
            "op": "ops",
            "ops": [
                { "id": "same-op", "text": "Only once" },
                { "id": "same-op", "text": "Only once" }
            ],
            "snapshot": true
        }));
        assert_eq!(response["results"][0]["ok"], true, "{response}");
        assert_eq!(response["results"][1]["duplicate"], true, "{response}");
        assert_eq!(response["db"]["tasks"].as_object().unwrap().len(), 1);
    }

    #[test]
    fn multi_replica_sync_requests_round_trip_via_file_store() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root_a = dir.path().join("library-a").to_string_lossy().to_string();
        let root_b = dir.path().join("library-b").to_string_lossy().to_string();
        let store = dir.path().join("sync-store").to_string_lossy().to_string();

        let _ = call(json!({ "op": "open", "path": root_a }));
        let created = call(json!({
            "op": "ops",
            "ops": [{
                "id": "op-1",
                "text": "Phone sync task",
                "task_id": task_id()
            }],
            "snapshot": true
        }));
        assert_eq!(created["results"][0]["ok"], true);

        let init = call(json!({ "op": "sync_init" }));
        assert_eq!(init["already_enabled"], false);
        let run = call(json!({ "op": "sync_run", "target": store }));
        assert!(run.get("error").is_none(), "{run}");
        assert_eq!(run["outcome"]["push"]["accepted"], 1);
        assert_eq!(run["snapshot"]["db"]["tasks"].as_object().unwrap().len(), 1);

        let status = call(json!({ "op": "sync_status", "target": store }));
        assert_eq!(status["enabled"], true);
        assert_eq!(status["store"]["latest_order"], 1);

        let compacted = call(json!({ "op": "sync_compact_store", "target": store }));
        assert!(compacted.get("error").is_none(), "{compacted}");
        assert_eq!(compacted["outcome"]["snapshot_order"], 1);

        let _ = call(json!({ "op": "open", "path": root_b }));
        let init_b = call(json!({ "op": "sync_init" }));
        assert_eq!(init_b["already_enabled"], false);
        let run_b = call(json!({ "op": "sync_run", "target": store }));
        assert!(run_b.get("error").is_none(), "{run_b}");
        assert_eq!(
            run_b["snapshot"]["db"]["tasks"]
                .get(task_id())
                .expect("task")["title"],
            "Phone sync task"
        );
    }

    #[test]
    fn sync_http_rejects_plain_http_and_requires_ca() {
        let err = sync_http::backend_for_target("http://127.0.0.1:1", "token", "", "")
            .err()
            .unwrap();
        assert!(err.contains("https://"), "{err}");
        let err = sync_http::backend_for_target("https://127.0.0.1:1", "token", "", "")
            .err()
            .unwrap();
        assert!(err.contains("CA certificate"), "{err}");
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
        let source_root = source_dir
            .path()
            .join("source")
            .to_string_lossy()
            .to_string();
        let _ = call(json!({ "op": "open", "path": source_root }));
        let created = call(json!({
            "op": "ops",
            "ops": [{ "id": "op-1", "text": "Move me due:tomorrow", "task_id": task_id() }],
            "snapshot": true
        }));
        assert_eq!(created["results"][0]["ok"], true);
        let exported = call(json!({ "op": "export" }));
        assert_eq!(exported["ok"], true);
        let data = exported["data"]
            .as_str()
            .expect("exported JSON")
            .to_string();

        let target_dir = tempfile::tempdir().unwrap();
        let target_root = target_dir
            .path()
            .join("target")
            .to_string_lossy()
            .to_string();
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
    fn taskpaper_export_and_import_round_trip() {
        let _guard = TEST_LOCK.lock().unwrap();
        let source_dir = tempfile::tempdir().unwrap();
        let source_root = source_dir
            .path()
            .join("source")
            .to_string_lossy()
            .to_string();
        let _ = call(json!({ "op": "open", "path": source_root }));
        let created = call(json!({
            "op": "ops",
            "ops": [{ "id": "op-1", "text": "Draft launch brief due:tomorrow", "task_id": task_id() }],
            "snapshot": true
        }));
        assert_eq!(created["results"][0]["ok"], true);
        let exported = call(json!({ "op": "export", "format": "taskpaper" }));
        assert_eq!(exported["format"], "taskpaper");
        let data = exported["data"].as_str().expect("TaskPaper export");
        assert!(data.contains("# Flowlist TaskPaper"), "{data}");
        assert!(data.contains("Draft launch brief"), "{data}");

        let target_dir = tempfile::tempdir().unwrap();
        let target_root = target_dir
            .path()
            .join("target")
            .to_string_lossy()
            .to_string();
        let _ = call(json!({ "op": "open", "path": target_root }));
        let imported = call(json!({
            "op": "import",
            "text": data,
            "format": "taskpaper"
        }));
        assert!(imported.get("error").is_none(), "{imported}");
        let tasks = imported["db"]["tasks"].as_object().unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(
            tasks.values().next().unwrap()["title"],
            "Draft launch brief"
        );
    }

    #[test]
    fn eml_import_adds_one_task_and_saves_its_attachment() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root.clone() }));
        let raw = concat!(
            "From: Sam <sam@example.com>\r\n",
            "To: me@example.com\r\n",
            "Subject: Review the proposal\r\n",
            "MIME-Version: 1.0\r\n",
            "Content-Type: multipart/mixed; boundary=\"b\"\r\n",
            "\r\n",
            "--b\r\n",
            "Content-Type: text/plain; charset=utf-8\r\n",
            "\r\n",
            "Please review the attached brief.\r\n",
            "--b\r\n",
            "Content-Type: text/plain; name=\"brief.txt\"\r\n",
            "Content-Disposition: attachment; filename=\"brief.txt\"\r\n",
            "\r\n",
            "Attached brief\r\n",
            "--b--\r\n"
        );
        let encoded = base64::engine::general_purpose::STANDARD.encode(raw);
        let imported = call(json!({
            "op": "import",
            "format": "eml",
            "bytes_base64": encoded
        }));
        assert!(imported.get("error").is_none(), "{imported}");
        let tasks = imported["db"]["tasks"].as_object().unwrap();
        assert_eq!(tasks.len(), 1);
        let task = tasks.values().next().unwrap();
        assert_eq!(task["title"], "Review the proposal");
        assert_eq!(task["notes"], "Please review the attached brief.");
        let attachments = task["attachments"].as_array().unwrap();
        assert_eq!(attachments.len(), 1);
        let path = attachments[0].as_str().unwrap();
        assert!(Path::new(path).exists(), "attachment missing at {path}");
        assert_eq!(std::fs::read_to_string(path).unwrap(), "Attached brief");
    }

    #[test]
    fn cleanup_plan_uses_the_shared_archive_rules() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("phone").to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let _ = call(json!({
            "op": "ops",
            "ops": [{ "id": "op-1", "text": "Finished thing", "task_id": task_id() }],
            "snapshot": true
        }));
        let done = call(json!({
            "op": "ops",
            "ops": [{
                "id": "op-2",
                "command": { "complete_tasks": { "ids": [task_id()], "completed": true } }
            }],
            "snapshot": true
        }));
        assert_eq!(done["results"][0]["ok"], true);
        let plan = call(json!({
            "op": "cleanup_plan",
            "project_days": null,
            "task_days": 0
        }));
        assert_eq!(plan["tasks"], json!([task_id()]));
        let disabled = call(json!({ "op": "cleanup_plan" }));
        assert_eq!(disabled["tasks"], json!([]));
        assert_eq!(disabled["projects"], json!([]));
    }

    #[test]
    fn vault_can_be_set_up_before_locking_an_item() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let prepared = call(json!({
            "op": "prepare_vault",
            "passphrase": "correct horse battery"
        }));
        assert!(!prepared["recovery_key"].as_str().unwrap().is_empty());
        let _ = call(json!({ "op": "cancel_vault" }));
        let cancelled = call(json!({ "op": "commit_vault" }));
        assert!(cancelled.get("error").is_some(), "{cancelled}");

        let prepared = call(json!({
            "op": "prepare_vault",
            "passphrase": "correct horse battery"
        }));
        let recovery = prepared["recovery_key"].as_str().unwrap().to_string();
        let committed = call(json!({ "op": "commit_vault" }));
        assert_eq!(committed["vault"]["exists"], true);
        assert_eq!(committed["vault"]["unlocked"], true);
        assert_eq!(committed["vault"]["locked"], json!([]));
        let locked = call(json!({ "op": "lock_now" }));
        assert_eq!(locked["vault"]["unlocked"], false);
        let unlocked = call(json!({ "op": "unlock_recovery", "recovery": recovery }));
        assert_eq!(unlocked["vault"]["unlocked"], true);
    }

    #[test]
    fn replace_keeps_an_empty_vault_across_synced_snapshots() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let prepared = call(json!({
            "op": "prepare_vault",
            "passphrase": "correct horse battery"
        }));
        assert!(!prepared["recovery_key"].as_str().unwrap().is_empty());
        let committed = call(json!({ "op": "commit_vault" }));
        assert_eq!(committed["vault"]["exists"], true);

        let replaced = call(json!({ "op": "replace", "db": {} }));
        assert!(replaced.get("error").is_none(), "{replaced}");
        assert_eq!(replaced["vault"]["exists"], true);
        assert_eq!(replaced["vault"]["unlocked"], true);
        assert!(replaced["db"]["tasks"].as_object().unwrap().is_empty());
        assert_eq!(replaced["history"]["can_undo"], false);

        let locked = call(json!({ "op": "lock_now" }));
        assert_eq!(locked["vault"]["unlocked"], false);
        let replaced_locked = call(json!({ "op": "replace", "db": {} }));
        assert!(replaced_locked.get("error").is_none(), "{replaced_locked}");
        assert_eq!(replaced_locked["vault"]["exists"], true);
        assert_eq!(replaced_locked["vault"]["unlocked"], false);
    }

    #[test]
    fn vault_locks_and_unlocks_a_project_with_recovery_key() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let created = call(json!({
            "op": "ops",
            "ops": [{
                "id": "op-project",
                "command": {
                    "create_project": {
                        "name": "Secret project",
                        "notes": "",
                        "folder": null,
                        "tags": [],
                        "due": null,
                        "defer": null,
                        "planned": null,
                        "review_interval_days": null,
                        "next_review": null,
                        "sequential": false,
                        "kind": "parallel",
                        "complete_with_last_action": true,
                        "icon": "project",
                        "attachments": [],
                        "fullscreen_reminder": false,
                        "alerts": [],
                        "removed_notifications": [],
                        "custom_notifications": [],
                        "position": "end"
                    }
                }
            }],
            "snapshot": true
        }));
        assert_eq!(created["results"][0]["ok"], true, "{created}");
        let project_id = created["db"]["projects"]
            .as_object()
            .unwrap()
            .keys()
            .next()
            .unwrap()
            .clone();

        let prepared = call(json!({
            "op": "prepare_lock",
            "kind": "project",
            "id": project_id,
            "passphrase": "correct horse battery"
        }));
        let recovery = prepared["recovery_key"].as_str().unwrap().to_string();
        assert!(!recovery.is_empty());
        let committed = call(json!({ "op": "commit_lock" }));
        assert_eq!(committed["vault"]["exists"], true);
        assert_eq!(committed["vault"]["unlocked"], false);
        assert_eq!(committed["vault"]["locked"].as_array().unwrap().len(), 1);
        assert!(
            !committed["db"]["projects"]
                .as_object()
                .unwrap()
                .contains_key(&project_id)
        );

        let wrong = call(json!({ "op": "unlock", "passphrase": "nope" }));
        assert!(wrong.get("error").is_some(), "{wrong}");
        let unlocked = call(json!({ "op": "unlock", "passphrase": "correct horse battery" }));
        assert_eq!(unlocked["vault"]["unlocked"], true);
        assert!(
            unlocked["db"]["projects"]
                .as_object()
                .unwrap()
                .contains_key(&project_id)
        );
        // Even while unlocked, the sync export never carries locked records or
        // their placeholders.
        let exported = call(json!({ "op": "db" }));
        assert!(
            !exported["db"]["projects"]
                .as_object()
                .unwrap()
                .contains_key(&project_id),
            "{exported}"
        );
        assert!(
            !exported["db"].as_object().unwrap().contains_key("locked"),
            "{exported}"
        );

        let locked_again = call(json!({ "op": "lock_now" }));
        assert_eq!(locked_again["vault"]["unlocked"], false);
        let recovered = call(json!({ "op": "unlock_recovery", "recovery": recovery }));
        assert_eq!(recovered["vault"]["unlocked"], true);
        let removed = call(json!({ "op": "remove_lock" }));
        assert_eq!(removed["vault"]["exists"], false);
        assert_eq!(removed["vault"]["locked"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn locked_placeholders_report_their_folder_parent() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_string_lossy().to_string();
        let _ = call(json!({ "op": "open", "path": root }));
        let folder_created = call(json!({
            "op": "ops",
            "ops": [{
                "id": "op-folder",
                "command": {
                    "create_folder": { "name": "Work", "parent": null, "position": "end" }
                }
            }],
            "snapshot": true
        }));
        assert_eq!(folder_created["results"][0]["ok"], true, "{folder_created}");
        let folder_id = folder_created["db"]["folders"]
            .as_object()
            .unwrap()
            .keys()
            .next()
            .unwrap()
            .clone();
        let project_created = call(json!({
            "op": "ops",
            "ops": [{
                "id": "op-project",
                "command": {
                    "create_project": {
                        "name": "Tax records",
                        "notes": "",
                        "folder": folder_id,
                        "tags": [],
                        "due": null,
                        "defer": null,
                        "planned": null,
                        "review_interval_days": null,
                        "next_review": null,
                        "sequential": false,
                        "kind": "parallel",
                        "complete_with_last_action": true,
                        "icon": "project",
                        "attachments": [],
                        "fullscreen_reminder": false,
                        "alerts": [],
                        "removed_notifications": [],
                        "custom_notifications": [],
                        "position": "end"
                    }
                }
            }],
            "snapshot": true
        }));
        assert_eq!(
            project_created["results"][0]["ok"], true,
            "{project_created}"
        );
        let project_id = project_created["db"]["projects"]
            .as_object()
            .unwrap()
            .keys()
            .next()
            .unwrap()
            .clone();
        let _ = call(json!({
            "op": "prepare_lock",
            "kind": "project",
            "id": project_id,
            "passphrase": "correct horse battery"
        }));
        let committed = call(json!({ "op": "commit_lock" }));
        assert_eq!(committed["vault"]["locked"][0]["kind"], "project");
        assert_eq!(committed["vault"]["locked"][0]["parent"], folder_id);
        // The unlocked folder stays in the tree; the project is a placeholder.
        assert!(
            committed["db"]["folders"]
                .as_object()
                .unwrap()
                .contains_key(&folder_id)
        );
        assert!(
            !committed["db"]["projects"]
                .as_object()
                .unwrap()
                .contains_key(&project_id)
        );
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
