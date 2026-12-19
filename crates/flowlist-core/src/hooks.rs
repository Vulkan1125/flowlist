//! Taskwarrior-style executable hooks.
//!
//! Scripts live in `<library>/hooks/` and are named for their event:
//! `on-launch*`, `on-exit*`, `on-add*`, `on-modify*`. A hook must be a file
//! (not a directory) with its executable bit set on Unix. Hooks run in
//! filename order. Task JSON is passed one object per line on stdin; a hook
//! exits 0 and may print an optional modified JSON task on the first line plus
//! optional feedback text. A non-zero exit aborts the command and shows its
//! feedback (or stderr) as the error.
//!
//! `on-add` receives the new task; `on-modify` receives the old task on the
//! first line and the modified task on the second. `on-launch` and `on-exit`
//! receive no stdin and cannot change tasks.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use chrono::{DateTime, Utc};

use crate::command::Outcome;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::ids::TaskId;
use crate::model::Task;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookEvent {
    Launch,
    Exit,
    Add,
    Modify,
}

impl HookEvent {
    fn prefix(self) -> &'static str {
        match self {
            HookEvent::Launch => "on-launch",
            HookEvent::Exit => "on-exit",
            HookEvent::Add => "on-add",
            HookEvent::Modify => "on-modify",
        }
    }

    fn command(self) -> &'static str {
        match self {
            HookEvent::Launch => "launch",
            HookEvent::Exit => "exit",
            HookEvent::Add => "add",
            HookEvent::Modify => "modify",
        }
    }
}

pub fn hooks_dir(root: &Path) -> PathBuf {
    root.join("hooks")
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Every executable hook for `event`, in collating filename order.
fn scripts_for(root: &Path, event: HookEvent) -> Vec<PathBuf> {
    let dir = hooks_dir(root);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let prefix = event.prefix();
    let mut scripts: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(prefix))
                && is_executable(path)
        })
        .collect();
    scripts.sort();
    scripts
}

/// True when any executable hook exists in the library.
pub fn has_hooks(root: &Path) -> bool {
    [
        HookEvent::Launch,
        HookEvent::Exit,
        HookEvent::Add,
        HookEvent::Modify,
    ]
    .into_iter()
    .any(|event| !scripts_for(root, event).is_empty())
}

struct HookReply {
    tasks: Vec<Task>,
    feedback: Vec<String>,
}

fn invoke(root: &Path, event: HookEvent, script: &Path, input_tasks: &[Task]) -> Result<HookReply> {
    let name = script
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("hook");
    let stdin_text = input_tasks
        .iter()
        .map(serde_json::to_string)
        .collect::<std::result::Result<Vec<_>, _>>()?
        .join("\n");
    let mut child = Command::new(script)
        .arg("api:2")
        .arg(format!("command:{}", event.command()))
        .arg(format!("data:{}", root.display()))
        .arg(format!("version:{}", env!("CARGO_PKG_VERSION")))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| Error::invalid(format!("hook {name} could not start: {error}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        if !stdin_text.is_empty() {
            stdin
                .write_all(stdin_text.as_bytes())
                .and_then(|_| stdin.write_all(b"\n"))
                .map_err(|error| Error::invalid(format!("hook {name} stdin failed: {error}")))?;
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|error| Error::invalid(format!("hook {name} failed: {error}")))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let lines: Vec<&str> = stdout.lines().collect();
    let mut tasks = Vec::new();
    let mut feedback = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if index == 0 && line.starts_with('{') && !input_tasks.is_empty() {
            let parsed: Task = serde_json::from_str(line).map_err(|error| {
                Error::invalid(format!("hook {name} returned invalid task JSON: {error}"))
            })?;
            tasks.push(parsed);
        } else {
            feedback.push(line.to_string());
        }
    }
    if !output.status.success() {
        let mut message = feedback.join(" ");
        if message.trim().is_empty() {
            message = stderr.trim().to_string();
        }
        if message.trim().is_empty() {
            message = format!("exited with {}", output.status);
        }
        return Err(Error::invalid(format!("hook {name}: {message}")));
    }
    Ok(HookReply { tasks, feedback })
}

/// Run `on-launch` hooks. A non-zero exit aborts opening the library.
pub fn run_launch(root: &Path) -> Result<()> {
    for script in scripts_for(root, HookEvent::Launch) {
        invoke(root, HookEvent::Launch, &script, &[])?;
    }
    Ok(())
}

/// Run `on-exit` hooks best-effort when a store is dropped.
pub fn run_exit(root: &Path) {
    for script in scripts_for(root, HookEvent::Exit) {
        let _ = invoke(root, HookEvent::Exit, &script, &[]);
    }
}

/// Run `on-add` / `on-modify` hooks after a mutation has been applied and
/// before the database is validated and saved. Tasks returned by a hook
/// replace the task under the same id; hooks may not change ids.
pub fn after_mutation(
    root: &Path,
    db: &mut Db,
    before: &std::collections::BTreeMap<TaskId, Task>,
    outcome: &Outcome,
    at: DateTime<Utc>,
) -> Result<()> {
    let created_ids: Vec<TaskId> = db
        .tasks
        .keys()
        .filter(|id| !before.contains_key(*id))
        .cloned()
        .collect();
    let modified_ids: Vec<TaskId> = db
        .tasks
        .iter()
        .filter(|(id, task)| before.get(*id).is_some_and(|old| old != *task))
        .map(|(id, _)| id.clone())
        .collect();

    for id in created_ids {
        let Some(mut task) = db.tasks.get(&id).cloned() else {
            continue;
        };
        let original_id = task.id.clone();
        for script in scripts_for(root, HookEvent::Add) {
            let reply = invoke(root, HookEvent::Add, &script, std::slice::from_ref(&task))?;
            if let Some(updated) = reply.tasks.into_iter().next() {
                if updated.id != original_id {
                    return Err(Error::invalid("an on-add hook cannot change the task id"));
                }
                task = updated;
            }
        }
        db.tasks.insert(id, task);
    }

    for id in modified_ids {
        let Some(old) = before.get(&id).cloned() else {
            continue;
        };
        let Some(mut task) = db.tasks.get(&id).cloned() else {
            continue;
        };
        let original_id = task.id.clone();
        let mut original = old;
        for script in scripts_for(root, HookEvent::Modify) {
            let reply = invoke(
                root,
                HookEvent::Modify,
                &script,
                &[original.clone(), task.clone()],
            )?;
            if let Some(updated) = reply.tasks.into_iter().next() {
                if updated.id != original_id {
                    return Err(Error::invalid(
                        "an on-modify hook cannot change the task id",
                    ));
                }
                original = task;
                task = updated;
            } else {
                original = task.clone();
            }
        }
        let mut task = task;
        task.modified_at = at;
        db.tasks.insert(id, task);
    }

    let _ = outcome;
    db.touch();
    Ok(())
}
