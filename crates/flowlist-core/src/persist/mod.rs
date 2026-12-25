//! On-disk schema, migration entry point and history file.

pub mod atomic;
pub mod lock;
pub mod migrate;

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::archive::{ARCHIVE_SCHEMA_VERSION, ArchiveFile};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::paths::DataPaths;
use crate::time::now;
use crate::vault::Vault;

pub const SCHEMA_VERSION: u32 = 1;

/// The whole library as stored in `data.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataFile {
    #[serde(default = "current_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub revision: u64,
    #[serde(default = "now")]
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub db: Db,
    /// Encrypted locked folders/projects. Absent for libraries with no lock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<Vault>,
    /// Set when the primary data file could not be read and this state came
    /// from a backup snapshot. It stays in the recovered file so a later
    /// reader can tell that the state is a recovery, not a normal save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovered_from: Option<String>,
    /// The compacted archive bundled into exported documents. Live
    /// libraries keep it in `archive.json` and leave this empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive: Option<ArchiveFile>,
}

fn current_schema() -> u32 {
    SCHEMA_VERSION
}

impl DataFile {
    pub fn new(db: Db) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            revision: 1,
            updated_at: now(),
            db,
            vault: None,
            recovered_from: None,
            archive: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub label: String,
    #[serde(default = "now")]
    pub at: DateTime<Utc>,
    /// The library revision this entry produced. Zero for the initial
    /// snapshot and for histories written before revisions were recorded.
    #[serde(default)]
    pub revision: u64,
    /// Clear database with locked items replaced by opaque placeholders.
    pub state: Db,
    /// Encrypted locked records for this snapshot. History never stores
    /// plaintext for locked items, even while the session is unlocked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<Vault>,
    /// Compacted archive snapshot for undo/redo. Omitted while empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive: Option<ArchiveFile>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryFile {
    #[serde(default = "current_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub entries: Vec<HistoryEntry>,
    #[serde(default)]
    pub cursor: usize,
}

impl HistoryFile {
    pub fn new(db: &Db, revision: u64) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            entries: vec![HistoryEntry {
                label: "Initial state".to_string(),
                at: now(),
                revision,
                state: db.clone(),
                vault: None,
                archive: None,
            }],
            cursor: 0,
        }
    }

    pub fn from_snapshot(label: &str, state: Db, vault: Option<Vault>, revision: u64) -> Self {
        Self::from_snapshot_with_archive(label, state, vault, None, revision)
    }

    pub fn from_snapshot_with_archive(
        label: &str,
        state: Db,
        vault: Option<Vault>,
        archive: Option<ArchiveFile>,
        revision: u64,
    ) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            entries: vec![HistoryEntry {
                label: label.to_string(),
                at: now(),
                revision,
                state,
                vault,
                archive,
            }],
            cursor: 0,
        }
    }

    pub fn current(&self) -> Option<&Db> {
        self.entries.get(self.cursor).map(|entry| &entry.state)
    }

    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    pub fn label_for_undo(&self) -> Option<&str> {
        self.can_undo()
            .then(|| {
                self.entries
                    .get(self.cursor)
                    .map(|entry| entry.label.as_str())
            })
            .flatten()
    }

    pub fn label_for_redo(&self) -> Option<&str> {
        self.can_redo()
            .then(|| {
                self.entries
                    .get(self.cursor + 1)
                    .map(|entry| entry.label.as_str())
            })
            .flatten()
    }
}

/// One mutation, written to `journal.jsonl`. Recovery uses the revision to
/// list the commands applied after the snapshot it fell back to.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JournalEntry {
    pub revision: u64,
    #[serde(default = "now")]
    pub at: DateTime<Utc>,
    pub label: String,
}

pub fn append_journal(paths: &DataPaths, entry: &JournalEntry) -> Result<()> {
    paths.ensure()?;
    let path = paths.journal();
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    writeln!(file, "{}", serde_json::to_string(entry)?)?;
    file.sync_data()?;
    drop(file);
    if fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0) > 1_000_000 {
        trim_journal(&path)?;
    }
    Ok(())
}

fn trim_journal(path: &std::path::Path) -> Result<()> {
    let text = fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().rev().take(500).collect();
    let mut kept = String::new();
    for line in lines.into_iter().rev() {
        kept.push_str(line);
        kept.push('\n');
    }
    atomic::atomic_write(path, kept.as_bytes())
}

/// Commands applied after the snapshot revision, oldest first.
pub fn journal_since(paths: &DataPaths, revision: u64) -> Vec<JournalEntry> {
    let mut text = fs::read_to_string(paths.journal()).unwrap_or_default();
    if text.trim().is_empty() {
        // The journal itself is gone or empty; use the newest sidecar copied
        // with a backup snapshot.
        let dir = paths.backups_dir();
        if let Ok(entries) = fs::read_dir(dir) {
            let mut sidecars: Vec<std::path::PathBuf> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|entry| {
                    entry
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| {
                            name.starts_with("journal-") && name.ends_with(".jsonl")
                        })
                })
                .collect();
            sidecars.sort_by(|a, b| b.cmp(a));
            if let Some(path) = sidecars.first() {
                text = fs::read_to_string(path).unwrap_or_default();
            }
        }
    }
    text.lines()
        .filter_map(|line| serde_json::from_str::<JournalEntry>(line).ok())
        .filter(|entry| entry.revision > revision)
        .collect()
}

pub fn load_data(paths: &DataPaths) -> Result<(DataFile, Option<String>)> {
    let (value, warning) =
        atomic::read_with_backup_validated::<serde_json::Value, _>(&paths.data(), |value| {
            // A bare pre-release database has `tasks`; a normal data file has
            // `db` plus its envelope. `{}` or `{"db":{}}` must not be taken as
            // a valid empty library when a real snapshot exists. The document
            // must also survive migration and typed deserialization.
            let shaped = value.get("tasks").is_some()
                || (value.get("db").is_some()
                    && (value.get("revision").is_some()
                        || value.get("schema_version").is_some()
                        || value.get("updated_at").is_some()));
            shaped && migrate::prepare(value.clone()).is_ok()
        })?;
    let file = migrate::prepare(value)?;
    Ok((file, warning))
}

pub fn save_data(paths: &DataPaths, file: &DataFile) -> Result<()> {
    atomic::write_json(&paths.data(), file)
}

const HISTORY_MANIFEST_FORMAT: &str = "snapshots-v1";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct HistoryManifest {
    format: String,
    schema_version: u32,
    cursor: usize,
    next_seq: u64,
    entries: Vec<HistoryManifestEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct HistoryManifestEntry {
    seq: u64,
    revision: u64,
    at: DateTime<Utc>,
    label: String,
}

pub fn history_manifest_missing(paths: &DataPaths) -> bool {
    read_manifest(paths).is_none()
}

fn read_manifest(paths: &DataPaths) -> Option<HistoryManifest> {
    let bytes = fs::read(paths.history()).ok()?;
    // A manifest is a few KB; skip large legacy all-in-one history files.
    if bytes.len() > 512 * 1024 {
        return None;
    }
    let manifest: HistoryManifest = serde_json::from_slice(&bytes).ok()?;
    (manifest.format == HISTORY_MANIFEST_FORMAT).then_some(manifest)
}

pub fn load_history(
    paths: &DataPaths,
    current: &Db,
    archive: Option<&ArchiveFile>,
    revision: u64,
) -> HistoryFile {
    // Per-entry snapshot history (small manifest + history.d/*.json).
    if let Some(manifest) = read_manifest(paths) {
        let dir = paths.history_dir();
        let mut entries = Vec::with_capacity(manifest.entries.len());
        let mut complete = true;
        for item in &manifest.entries {
            let path = dir.join(format!("{}.json", item.seq));
            match fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<HistoryEntry>(&bytes).ok())
            {
                Some(entry) => entries.push(entry),
                None => {
                    complete = false;
                    break;
                }
            }
        }
        if complete && !entries.is_empty() {
            let mut history = HistoryFile {
                schema_version: manifest.schema_version,
                cursor: manifest.cursor.min(entries.len().saturating_sub(1)),
                entries,
            };
            if history.current() != Some(current)
                && let Some(index) = history
                    .entries
                    .iter()
                    .rposition(|entry| &entry.state == current)
            {
                history.cursor = index;
            }
            if history.current() == Some(current) {
                if let Some(entry) = history.entries.get_mut(history.cursor)
                    && entry.archive.is_none()
                    && let Some(archive) = archive.filter(|archive| !archive.is_empty())
                {
                    entry.archive = Some(archive.clone());
                }
                return history;
            }
        }
    }
    // Legacy all-in-one history files and their backups.
    let history_path = paths.history();
    let mut candidates = vec![history_path.clone()];
    candidates.extend(atomic::backup_candidates(&history_path));
    for path in candidates {
        let Ok(bytes) = fs::read(&path) else {
            continue;
        };
        let Ok(mut history) = serde_json::from_slice::<HistoryFile>(&bytes) else {
            continue;
        };
        if history.entries.is_empty() {
            continue;
        }
        if history.cursor >= history.entries.len() {
            history.cursor = history.entries.len() - 1;
        }
        if history.current() != Some(current)
            && let Some(index) = history
                .entries
                .iter()
                .rposition(|entry| &entry.state == current)
        {
            history.cursor = index;
        }
        if history.current() == Some(current) {
            if let Some(entry) = history.entries.get_mut(history.cursor)
                && entry.archive.is_none()
                && let Some(archive) = archive.filter(|archive| !archive.is_empty())
            {
                entry.archive = Some(archive.clone());
            }
            return history;
        }
    }
    let mut history = HistoryFile::new(current, revision);
    if let Some(entry) = history.entries.get_mut(history.cursor)
        && let Some(archive) = archive.filter(|archive| !archive.is_empty())
    {
        entry.archive = Some(archive.clone());
    }
    history
}

/// Prepared file writes for one history update. Built on the UI thread
/// (serialising only the new snapshot) and written later, possibly on a
/// background thread.
pub struct HistoryWritePlan {
    manifest_path: std::path::PathBuf,
    manifest_bytes: Vec<u8>,
    entry_files: Vec<(std::path::PathBuf, Vec<u8>, bool)>,
    remove: Vec<std::path::PathBuf>,
}

impl HistoryWritePlan {
    pub fn write(self) -> Result<()> {
        for (path, bytes, direct) in self.entry_files {
            if direct {
                fs::write(&path, &bytes)?;
            } else {
                atomic::atomic_write_clean(&path, &bytes)?;
            }
        }
        for path in self.remove {
            let _ = fs::remove_file(path);
        }
        atomic::atomic_write_clean(&self.manifest_path, &self.manifest_bytes)
    }
}

/// Persist history incrementally: each snapshot is stored as its own file
/// and the manifest points at them, so a normal edit writes only the new
/// snapshot (~hundreds of KB) instead of rewriting the whole undo log.
pub fn save_history(paths: &DataPaths, history: &HistoryFile) -> Result<()> {
    prepare_history(paths, history)?.write()
}

/// Rewrite every snapshot file. Used after lock/import/sync rewrites history
/// states that incremental saves would otherwise leave on disk.
pub fn save_history_full(paths: &DataPaths, history: &HistoryFile) -> Result<()> {
    prepare_history_full(paths, history)?.write()
}

pub fn prepare_history(paths: &DataPaths, history: &HistoryFile) -> Result<HistoryWritePlan> {
    prepare_history_inner(paths, history, true)
}

pub fn prepare_history_full(paths: &DataPaths, history: &HistoryFile) -> Result<HistoryWritePlan> {
    prepare_history_inner(paths, history, false)
}

fn prepare_history_inner(
    paths: &DataPaths,
    history: &HistoryFile,
    incremental: bool,
) -> Result<HistoryWritePlan> {
    let old = if incremental {
        read_manifest(paths)
    } else {
        None
    };
    let full_write = old.is_none();
    let dir = paths.history_dir();
    fs::create_dir_all(&dir)?;
    let mut next_seq = old
        .as_ref()
        .map(|manifest| {
            manifest.next_seq.max(
                manifest
                    .entries
                    .iter()
                    .map(|entry| entry.seq + 1)
                    .max()
                    .unwrap_or(0),
            )
        })
        .unwrap_or(0);
    let key = |entry: &HistoryEntry| (entry.revision, entry.at.to_rfc3339(), entry.label.clone());
    let old_by_key: HashMap<_, u64> = old
        .iter()
        .flat_map(|manifest| manifest.entries.iter())
        .map(|item| {
            (
                (item.revision, item.at.to_rfc3339(), item.label.clone()),
                item.seq,
            )
        })
        .collect();
    let mut used = HashSet::new();
    let mut manifest_entries = Vec::with_capacity(history.entries.len());
    let mut entry_files = Vec::new();
    for entry in &history.entries {
        let seq = match old_by_key.get(&key(entry)).copied() {
            Some(seq) => seq,
            None => {
                let seq = next_seq;
                next_seq += 1;
                let bytes = serde_json::to_vec(entry)?;
                entry_files.push((dir.join(format!("{seq}.json")), bytes, full_write));
                seq
            }
        };
        used.insert(seq);
        manifest_entries.push(HistoryManifestEntry {
            seq,
            revision: entry.revision,
            at: entry.at,
            label: entry.label.clone(),
        });
    }
    let mut remove = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(stem) = name.strip_suffix(".json") else {
                continue;
            };
            let Ok(seq) = stem.parse::<u64>() else {
                continue;
            };
            if !used.contains(&seq) {
                remove.push(entry.path());
            }
        }
    }
    let manifest = HistoryManifest {
        format: HISTORY_MANIFEST_FORMAT.to_string(),
        schema_version: history.schema_version,
        cursor: history.cursor,
        next_seq,
        entries: manifest_entries,
    };
    let manifest_bytes = serde_json::to_vec(&manifest)?;
    Ok(HistoryWritePlan {
        manifest_path: paths.history(),
        manifest_bytes,
        entry_files,
        remove,
    })
}

/// A data+history pair that must land together. Written first, replayed on
/// the next open if the process stops between the two file renames.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransactionFile {
    #[serde(default = "current_schema")]
    pub schema_version: u32,
    pub data: DataFile,
    /// Undo history. Normal mutations omit it because the history file can be
    /// large and is written separately right after; recovery still accepts a
    /// transaction that carries it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<HistoryFile>,
    /// The compacted archive when this transaction changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive: Option<ArchiveFile>,
    /// The task lifecycle ledger when this transaction changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledger: Option<crate::ledger::LedgerFile>,
}

pub fn save_transaction(paths: &DataPaths, transaction: &TransactionFile) -> Result<()> {
    atomic::write_json(&paths.transaction(), transaction)
}

pub fn load_transaction(paths: &DataPaths) -> Result<Option<TransactionFile>> {
    let path = paths.transaction();
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path)?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| Error::Corrupt(format!("{}: {error}", path.display())))
}

pub fn clear_transaction(paths: &DataPaths) -> Result<()> {
    let path = paths.transaction();
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn apply_transaction(paths: &DataPaths, transaction: &TransactionFile) -> Result<()> {
    save_data(paths, &transaction.data)?;
    if let Some(history) = &transaction.history {
        save_history(paths, history)?;
    }
    if let Some(archive) = &transaction.archive {
        save_archive(paths, archive)?;
    }
    if let Some(ledger) = &transaction.ledger {
        save_ledger(paths, ledger)?;
    }
    clear_transaction(paths)?;
    Ok(())
}

/// Load the lifecycle ledger, or an empty ledger when the file is missing or
/// unreadable. Reports bootstrap an empty ledger from task timestamps.
pub fn load_ledger(paths: &DataPaths) -> crate::ledger::LedgerFile {
    let Ok(bytes) = fs::read(paths.ledger()) else {
        return crate::ledger::LedgerFile::default();
    };
    let mut ledger: crate::ledger::LedgerFile = serde_json::from_slice(&bytes).unwrap_or_default();
    ledger.schema_version = crate::ledger::LEDGER_SCHEMA_VERSION;
    ledger
}

pub fn save_ledger(paths: &DataPaths, ledger: &crate::ledger::LedgerFile) -> Result<()> {
    atomic::write_json(&paths.ledger(), ledger)
}

pub fn load_archive(paths: &DataPaths) -> Result<(ArchiveFile, Option<String>)> {
    match atomic::read_with_backup::<ArchiveFile>(&paths.archive()) {
        Ok((mut file, warning)) => {
            file.schema_version = ARCHIVE_SCHEMA_VERSION;
            Ok((file, warning))
        }
        Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok((ArchiveFile::new(), None))
        }
        Err(error) => Err(error),
    }
}

pub fn save_archive(paths: &DataPaths, archive: &ArchiveFile) -> Result<()> {
    atomic::write_json(&paths.archive(), archive)
}

pub fn save_archive_clean(paths: &DataPaths, archive: &ArchiveFile) -> Result<()> {
    atomic::write_json_clean(&paths.archive(), archive)
}

/// Remove old rolling copies of the compacted archive after a full library
/// import or sync, so a later recovery cannot resurrect unrelated entries.
pub fn remove_archive_backups(paths: &DataPaths) {
    if let Ok(entries) = fs::read_dir(&paths.root) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.starts_with("archive.json.bak") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Save the library without copying the previous file into `.bak` or the
/// backup directory. Used when locking an existing item: the previous file is
/// plaintext and must never be preserved as a backup.
pub fn save_data_clean(paths: &DataPaths, file: &DataFile) -> Result<()> {
    atomic::write_json_clean(&paths.data(), file)
}

pub fn save_history_clean(paths: &DataPaths, history: &HistoryFile) -> Result<()> {
    save_history_full(paths, history)
}

/// Delete every local copy that could still contain plaintext for a newly
/// locked item: rolling `.bak` files, automatic snapshots, the journal and a
/// pending transaction. External backups (Time Machine, manual exports) are
/// outside Flowlist's reach.
pub fn scrub_plaintext_copies(paths: &DataPaths) {
    let root = &paths.root;
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.starts_with("data.json.bak")
                || name.starts_with("history.json.bak")
                || name == "journal.jsonl"
                || name == "transaction.json"
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    if let Ok(entries) = fs::read_dir(paths.backups_dir()) {
        for entry in entries.flatten() {
            if entry.path().is_file() {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Preserve the pre-migration document before rewriting it.
pub fn save_migration_backup(
    paths: &DataPaths,
    from_version: u32,
    value: &serde_json::Value,
) -> Result<()> {
    let dir = paths.ensure_backups()?;
    let stamp = now().format("%Y%m%d-%H%M%S");
    let path = dir.join(format!("data-v{from_version}-{stamp}.json"));
    atomic::write_json(&path, value)?;
    clean_backups(&dir, 20);
    Ok(())
}

fn clean_backups(dir: &std::path::Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<_> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort();
    let remove = files.len().saturating_sub(keep);
    for path in files.into_iter().take(remove) {
        let _ = std::fs::remove_file(path);
    }
}

/// Utility used by `flowlist doctor` and tests: serialize and parse a database
/// exactly as the store would.
pub fn roundtrip_db(db: &Db) -> Result<Db> {
    let file = DataFile::new(db.clone());
    let value = serde_json::to_value(&file)?;
    let parsed: DataFile = serde_json::from_value(value)?;
    if parsed.schema_version != SCHEMA_VERSION {
        return Err(Error::invalid("schema version changed during roundtrip"));
    }
    Ok(parsed.db)
}
