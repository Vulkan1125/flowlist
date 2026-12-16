//! Atomic file writes with a single rolling backup.
//!
//! The write sequence is:
//!   1. serialize into a sibling temp file and fsync it,
//!   2. copy the current file to `<name>.bak`,
//!   3. rename the temp file over the real path,
//!   4. fsync the containing directory.
//!
//! Readers therefore always see either the old or the new complete file.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::invalid(format!("{} has no parent directory", path.display())))?;
    fs::create_dir_all(parent)?;

    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("data.json");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let tmp: PathBuf = parent.join(format!(".{file_name}.tmp-{}-{stamp}", std::process::id()));

    {
        let mut file = OpenOptions::new().create_new(true).write(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }

    let backup = path.with_file_name(format!("{file_name}.bak"));
    if path.exists() {
        rotate_backup(&backup, 3);
        // A failed copy is not fatal: the rename below still preserves the
        // new data, and the old backup may still be usable.
        let _ = fs::copy(path, &backup);
        maybe_snapshot(path, parent, file_name);
    }

    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(error.into());
    }
    sync_dir(parent);
    Ok(())
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    atomic_write(path, &bytes)
}

/// Atomically replace a file without saving its previous contents as a
/// backup or snapshot. Used by privacy-critical writes so plaintext is not
/// copied into `.bak` files.
pub fn write_json_clean<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    atomic_write_clean(path, &bytes)
}

pub fn atomic_write_clean(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::invalid(format!("{} has no parent directory", path.display())))?;
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("data.json");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let tmp: PathBuf = parent.join(format!(".{file_name}.tmp-{}-{stamp}", std::process::id()));
    {
        let mut file = OpenOptions::new().create_new(true).write(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(error.into());
    }
    sync_dir(parent);
    Ok(())
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn read_json_value(path: &Path) -> Result<serde_json::Value> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn sync_dir(parent: &Path) {
    #[cfg(unix)]
    {
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    #[cfg(not(unix))]
    {
        let _ = parent;
    }
}

/// Load a JSON file, falling back to its `.bak` sibling when the primary
/// file is missing or unreadable. Returns the value plus an optional warning
/// describing what was recovered.
pub fn read_with_backup<T: DeserializeOwned>(path: &Path) -> Result<(T, Option<String>)> {
    read_with_backup_validated(path, |_| true)
}

/// Like `read_with_backup`, but a parsed value that fails `valid` is treated as
/// corrupt. This lets `data.json` reject a valid-but-wrong document such as
/// `{}` and fall back to a real snapshot.
pub fn read_with_backup_validated<T, F>(
    path: &Path,
    valid: F,
) -> Result<(T, Option<String>)>
where
    T: DeserializeOwned,
    F: Fn(&T) -> bool,
{
    let parsed = |bytes: &[u8]| -> Option<T> {
        serde_json::from_slice::<T>(bytes)
            .ok()
            .filter(|value| valid(value))
    };
    match fs::read(path) {
        Ok(bytes) => {
            if let Some(value) = parsed(&bytes) {
                return Ok((value, None));
            }
            let reason = serde_json::from_slice::<T>(&bytes)
                .err()
                .map(|error| error.to_string())
                .unwrap_or_else(|| "unexpected library shape".to_string());
            for backup in backup_candidates(path) {
                if let Some(value) = fs::read(&backup)
                    .ok()
                    .and_then(|bytes| parsed(&bytes))
                {
                    return Ok((
                        value,
                        Some(format!(
                            "{} was corrupt ({}); recovered from {}. Changes made after that snapshot were not recovered.",
                            path.display(),
                            reason,
                            backup.display()
                        )),
                    ));
                }
            }
            Err(Error::Corrupt(format!("{}: {reason}", path.display())))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            for backup in backup_candidates(path) {
                if let Some(value) = fs::read(&backup)
                    .ok()
                    .and_then(|bytes| parsed(&bytes))
                {
                    return Ok((
                        value,
                        Some(format!(
                            "{} was missing; recovered from {}. Changes made after that snapshot were not recovered.",
                            path.display(),
                            backup.display()
                        )),
                    ));
                }
            }
            Err(error.into())
        }
        Err(error) => Err(error.into()),
    }
}

/// The current backup, the rotating snapshots behind it, then the
/// time-based snapshots in `backups/`.
pub(crate) fn backup_candidates(path: &Path) -> Vec<PathBuf> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("data.json");
    let mut out = vec![path.with_file_name(format!("{name}.bak"))];
    for index in 1..=3 {
        out.push(path.with_file_name(format!("{name}.bak.{index}")));
    }
    let prefix = match name {
        "data.json" => Some("data-"),
        "history.json" => Some("history-"),
        _ => None,
    };
    if let (Some(prefix), Some(parent)) = (prefix, path.parent())
        && let Ok(entries) = fs::read_dir(parent.join("backups"))
    {
        let mut snapshots: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|entry| {
                entry.file_name().and_then(|name| name.to_str()).is_some_and(
                    |name| name.starts_with(prefix) && name.ends_with(".json"),
                )
            })
            .collect();
        snapshots.sort_by(|a, b| b.cmp(a));
        out.extend(snapshots.into_iter().take(12));
    }
    out
}

/// Keep frequent snapshots for the last two hours, then one per hour for two
/// days, then one per day for a month. The four `.bak` copies stay immediate.
fn maybe_snapshot(path: &Path, parent: &Path, file_name: &str) {
    if file_name != "data.json" {
        return;
    }
    let dir = parent.join("backups");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default();
    let stamps = snapshot_stamps(&dir);
    let newest = stamps.iter().copied().max();
    // Keep the first dozen writes as snapshots, then one every ten minutes.
    if stamps.len() < 12 || newest.is_none_or(|stamp| now.saturating_sub(stamp) >= 10 * 60 * 1000) {
        // Never preserve a corrupt primary as a "good" snapshot.
        if let Ok(bytes) = fs::read(path)
            && serde_json::from_slice::<serde_json::Value>(&bytes).is_ok()
        {
            let destination = dir.join(format!("data-{now}.json"));
            let _ = fs::write(destination, bytes);
            if let Ok(history) = fs::read(parent.join("history.json")) {
                let _ = fs::write(dir.join(format!("history-{now}.json")), history);
            }
            if let Ok(journal) = fs::read(parent.join("journal.jsonl")) {
                let _ = fs::write(dir.join(format!("journal-{now}.jsonl")), journal);
            }
        }
    }
    prune_snapshots(&dir, now);
}

fn snapshot_stamps(dir: &Path) -> Vec<u64> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            name.strip_prefix("data-")?
                .strip_suffix(".json")?
                .parse::<u64>()
                .ok()
        })
        .collect()
}

fn prune_snapshots(dir: &Path, now: u64) {
    let mut stamps = snapshot_stamps(dir);
    stamps.sort_by(|a, b| b.cmp(a));
    let mut recent = 0usize;
    let mut hours: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut days: std::collections::HashSet<u64> = std::collections::HashSet::new();
    for stamp in stamps {
        let age = now.saturating_sub(stamp);
        let keep = if age <= 2 * 60 * 60 * 1000 && recent < 12 {
            recent += 1;
            true
        } else if age <= 48 * 60 * 60 * 1000 {
            hours.insert(stamp / 3_600_000)
        } else if age <= 30 * 24 * 60 * 60 * 1000 {
            days.insert(stamp / 86_400_000)
        } else {
            false
        };
        if !keep {
            let _ = fs::remove_file(dir.join(format!("data-{stamp}.json")));
            let _ = fs::remove_file(dir.join(format!("history-{stamp}.json")));
            let _ = fs::remove_file(dir.join(format!("journal-{stamp}.jsonl")));
        }
    }
}

/// Shift `.bak` into `.bak.1`, `.bak.1` into `.bak.2`, and so on. The write
/// path copies the current file into `.bak` afterwards.
fn rotate_backup(backup: &Path, keep: usize) {
    for index in (1..keep).rev() {
        let from = PathBuf::from(format!("{}.{index}", backup.display()));
        let to = PathBuf::from(format!("{}.{}", backup.display(), index + 1));
        if from.exists() {
            let _ = fs::remove_file(&to);
            let _ = fs::rename(&from, &to);
        }
    }
    let first = PathBuf::from(format!("{}.1", backup.display()));
    if backup.exists() {
        let _ = fs::remove_file(&first);
        let _ = fs::rename(backup, &first);
    }
}

pub fn copy_backup(paths: &crate::paths::DataPaths, destination: &Path) -> Result<()> {
    let source = paths.data();
    if !source.exists() {
        return Err(Error::not_found("data file", source.display().to_string()));
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(&source, destination)?;
    Ok(())
}
