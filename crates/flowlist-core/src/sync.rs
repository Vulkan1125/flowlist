//! Multi-replica sync foundation: a local operation log per library replica
//! and a file-backed sync store (mailbox) that assigns one global order to
//! every operation.
//!
//! The first slice syncs the active library (`Db`) and the compacted archive
//! snapshot at init time. Each local mutation records the entities, ordering
//! lists and settings that changed. Remote operations are applied with a
//! Lamport-versioned last-writer-wins rule per entity/collection, then missing
//! order entries are repaired deterministically, so replicas converge even
//! when offline edits arrive in different local orders.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::archive::ArchiveDb;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::ids::{
    BoardId, ContainerId, FolderId, PerspectiveId, ProjectId, ReplicaId, ReportId, SyncStoreId,
    TagId, TaskId,
};
use crate::paths::DataPaths;
use crate::persist::atomic::write_json;
use crate::persist::lock::StoreGuard;
use crate::time::now;

pub const SYNC_SCHEMA_VERSION: u32 = 1;
const SYNC_LOCK_TIMEOUT: Duration = Duration::from_secs(5);

/// Causal version for one operation. Comparing these is deterministic and
/// independent of wall-clock skew: Lamport order first, then replica id and
/// the replica's local sequence as a tie-break for concurrent edits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SyncVersion {
    pub lamport: u64,
    pub replica: ReplicaId,
    pub seq: u64,
}

/// Entity/collection changes produced by one local mutation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SyncChanges {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tasks: BTreeMap<TaskId, Option<crate::model::Task>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub projects: BTreeMap<ProjectId, Option<crate::model::Project>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub folders: BTreeMap<FolderId, Option<crate::model::Folder>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tags: BTreeMap<TagId, Option<crate::model::Tag>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub perspectives: BTreeMap<PerspectiveId, Option<crate::model::Perspective>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reports: BTreeMap<ReportId, Option<crate::model::ReportDef>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub boards: BTreeMap<BoardId, Option<crate::model::Board>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<Vec<ContainerId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_roots: Option<Vec<TagId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inbox_order: Option<Vec<TaskId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<Vec<ContainerId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<crate::model::Settings>,
}

impl SyncChanges {
    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
            && self.projects.is_empty()
            && self.folders.is_empty()
            && self.tags.is_empty()
            && self.perspectives.is_empty()
            && self.reports.is_empty()
            && self.boards.is_empty()
            && self.root.is_none()
            && self.tag_roots.is_none()
            && self.inbox_order.is_none()
            && self.locked.is_none()
            && self.settings.is_none()
    }

    pub fn keys(&self) -> Vec<String> {
        let mut keys = Vec::new();
        for id in self.tasks.keys() {
            keys.push(format!("task:{id}"));
        }
        for id in self.projects.keys() {
            keys.push(format!("project:{id}"));
        }
        for id in self.folders.keys() {
            keys.push(format!("folder:{id}"));
        }
        for id in self.tags.keys() {
            keys.push(format!("tag:{id}"));
        }
        for id in self.perspectives.keys() {
            keys.push(format!("perspective:{id}"));
        }
        for id in self.reports.keys() {
            keys.push(format!("report:{id}"));
        }
        for id in self.boards.keys() {
            keys.push(format!("board:{id}"));
        }
        if self.root.is_some() {
            keys.push("root".to_string());
        }
        if self.tag_roots.is_some() {
            keys.push("tag_roots".to_string());
        }
        if self.inbox_order.is_some() {
            keys.push("inbox_order".to_string());
        }
        if self.locked.is_some() {
            keys.push("locked".to_string());
        }
        if self.settings.is_some() {
            keys.push("settings".to_string());
        }
        keys
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SyncOpKind {
    /// Initial full-library baseline created when sync is enabled.
    Snapshot {
        db: Box<Db>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        archive: Option<Box<ArchiveDb>>,
    },
    /// Incremental entity/collection changes from one mutation.
    Changes { changes: SyncChanges },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SyncOp {
    pub replica: ReplicaId,
    pub seq: u64,
    pub lamport: u64,
    pub at: DateTime<Utc>,
    pub kind: SyncOpKind,
}

impl SyncOp {
    pub fn version(&self) -> SyncVersion {
        SyncVersion {
            lamport: self.lamport,
            replica: self.replica.clone(),
            seq: self.seq,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SyncState {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    pub replica: ReplicaId,
    pub next_seq: u64,
    #[serde(default)]
    pub lamport: u64,
    /// Last global store order processed, keyed by sync store id.
    #[serde(default)]
    pub cursors: BTreeMap<String, u64>,
    /// Winning operation version per synced entity or collection key.
    #[serde(default)]
    pub versions: BTreeMap<String, SyncVersion>,
}

fn schema_version() -> u32 {
    SYNC_SCHEMA_VERSION
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStoreMeta {
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    pub store_id: SyncStoreId,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoredSyncOp {
    /// Global order assigned by the sync store; every replica applies remote
    /// operations in this order.
    pub order: u64,
    pub op: SyncOp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStoreStatus {
    pub store_id: SyncStoreId,
    pub ops: usize,
    pub latest_order: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncPushOutcome {
    pub store_id: SyncStoreId,
    pub accepted: usize,
    pub duplicates: usize,
    pub local_ops: usize,
    pub latest_order: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncPullOutcome {
    pub store_id: SyncStoreId,
    pub applied: usize,
    pub skipped_own: usize,
    pub skipped_stale: usize,
    pub conflicts: Vec<String>,
    pub latest_order: u64,
    pub cursor: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRunOutcome {
    pub pull: SyncPullOutcome,
    pub push: SyncPushOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncInitOutcome {
    pub replica: ReplicaId,
    pub already_enabled: bool,
    pub local_ops: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStatus {
    pub enabled: bool,
    pub replica: Option<ReplicaId>,
    pub next_seq: u64,
    pub lamport: u64,
    pub local_ops: usize,
    pub cursors: BTreeMap<String, u64>,
    pub store: Option<SyncStoreStatus>,
}

// ---------------------------------------------------------------------------
// Local replica state and op log

pub fn enabled(paths: &DataPaths) -> bool {
    paths.sync_state().exists()
}

pub fn load_state(paths: &DataPaths) -> Result<Option<SyncState>> {
    let path = paths.sync_state();
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(&path)?;
    let mut state: SyncState = serde_json::from_slice(&bytes)
        .map_err(|error| Error::Corrupt(format!("{}: {error}", path.display())))?;
    state.schema_version = SYNC_SCHEMA_VERSION;
    Ok(Some(state))
}

pub fn save_state(paths: &DataPaths, state: &SyncState) -> Result<()> {
    std::fs::create_dir_all(paths.sync_dir())?;
    write_json(&paths.sync_state(), state)
}

pub fn read_local_ops(paths: &DataPaths) -> Result<Vec<SyncOp>> {
    let path = paths.sync_ops();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let file = std::fs::File::open(&path)?;
    let reader = BufReader::new(file);
    let mut ops = Vec::new();
    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let op: SyncOp = serde_json::from_str(trimmed).map_err(|error| {
            Error::Corrupt(format!("{}:{}: {error}", path.display(), index + 1))
        })?;
        ops.push(op);
    }
    ops.sort_by_key(|op| op.seq);
    Ok(ops)
}

fn append_local_op(paths: &DataPaths, op: &SyncOp) -> Result<()> {
    std::fs::create_dir_all(paths.sync_dir())?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(paths.sync_ops())?;
    let line = serde_json::to_string(op)?;
    file.write_all(line.as_bytes())?;
    file.write_all(b"\n")?;
    Ok(())
}

fn populate_versions(versions: &mut BTreeMap<String, SyncVersion>, db: &Db, version: &SyncVersion) {
    versions.clear();
    for id in db.tasks.keys() {
        versions.insert(format!("task:{id}"), version.clone());
    }
    for id in db.projects.keys() {
        versions.insert(format!("project:{id}"), version.clone());
    }
    for id in db.folders.keys() {
        versions.insert(format!("folder:{id}"), version.clone());
    }
    for id in db.tags.keys() {
        versions.insert(format!("tag:{id}"), version.clone());
    }
    for id in db.perspectives.keys() {
        versions.insert(format!("perspective:{id}"), version.clone());
    }
    for id in db.reports.keys() {
        versions.insert(format!("report:{id}"), version.clone());
    }
    for id in db.boards.keys() {
        versions.insert(format!("board:{id}"), version.clone());
    }
    for key in ["root", "tag_roots", "inbox_order", "locked", "settings"] {
        versions.insert(key.to_string(), version.clone());
    }
}

fn update_versions_for_changes(
    versions: &mut BTreeMap<String, SyncVersion>,
    changes: &SyncChanges,
    version: &SyncVersion,
) {
    for key in changes.keys() {
        versions.insert(key, version.clone());
    }
}

/// Enable multi-replica sync on a local library and record a baseline snapshot
/// so other replicas can start from the same state.
pub fn init_state(paths: &DataPaths, db: &Db, archive: &ArchiveDb) -> Result<SyncInitOutcome> {
    if let Some(state) = load_state(paths)? {
        return Ok(SyncInitOutcome {
            replica: state.replica,
            already_enabled: true,
            local_ops: read_local_ops(paths)?.len(),
        });
    }
    std::fs::create_dir_all(paths.sync_dir())?;
    let replica = ReplicaId::new();
    let has_baseline = library_has_data(db) || !archive.is_empty();
    let mut state = SyncState {
        schema_version: SYNC_SCHEMA_VERSION,
        replica: replica.clone(),
        next_seq: 1,
        lamport: 0,
        cursors: BTreeMap::new(),
        versions: BTreeMap::new(),
    };
    if has_baseline {
        let version = SyncVersion {
            lamport: 1,
            replica: replica.clone(),
            seq: 1,
        };
        let op = SyncOp {
            replica: replica.clone(),
            seq: 1,
            lamport: 1,
            at: now(),
            kind: SyncOpKind::Snapshot {
                db: Box::new(db.clone()),
                archive: (!archive.is_empty()).then(|| Box::new(archive.clone())),
            },
        };
        state.next_seq = 2;
        state.lamport = 1;
        populate_versions(&mut state.versions, db, &version);
        append_local_op(paths, &op)?;
    }
    save_state(paths, &state)?;
    Ok(SyncInitOutcome {
        replica,
        already_enabled: false,
        local_ops: usize::from(has_baseline),
    })
}

fn diff_map<K, V>(before: &BTreeMap<K, V>, after: &BTreeMap<K, V>, out: &mut BTreeMap<K, Option<V>>)
where
    K: Ord + Clone,
    V: PartialEq + Clone,
{
    let mut keys: BTreeSet<K> = before.keys().cloned().collect();
    keys.extend(after.keys().cloned());
    for id in keys {
        match (before.get(&id), after.get(&id)) {
            (Some(old), Some(new)) if old == new => {}
            (None, Some(new)) => {
                out.insert(id, Some(new.clone()));
            }
            (Some(_), None) => {
                out.insert(id, None);
            }
            (Some(_), Some(new)) => {
                out.insert(id, Some(new.clone()));
            }
            (None, None) => {}
        }
    }
}

pub fn diff_db(before: &Db, after: &Db) -> SyncChanges {
    let mut changes = SyncChanges::default();
    diff_map(&before.tasks, &after.tasks, &mut changes.tasks);
    diff_map(&before.projects, &after.projects, &mut changes.projects);
    diff_map(&before.folders, &after.folders, &mut changes.folders);
    diff_map(&before.tags, &after.tags, &mut changes.tags);
    diff_map(
        &before.perspectives,
        &after.perspectives,
        &mut changes.perspectives,
    );
    diff_map(&before.reports, &after.reports, &mut changes.reports);
    diff_map(&before.boards, &after.boards, &mut changes.boards);
    if before.root != after.root {
        changes.root = Some(after.root.clone());
    }
    if before.tag_roots != after.tag_roots {
        changes.tag_roots = Some(after.tag_roots.clone());
    }
    if before.inbox_order != after.inbox_order {
        changes.inbox_order = Some(after.inbox_order.clone());
    }
    if before.locked != after.locked {
        changes.locked = Some(after.locked.clone());
    }
    if before.settings != after.settings {
        changes.settings = Some(after.settings.clone());
    }
    changes
}

/// Record the diff of one local mutation as the next local operation. No-op
/// when sync has not been enabled on this library.
pub fn record_changes(paths: &DataPaths, before: &Db, after: &Db) -> Result<Option<SyncOp>> {
    let Some(mut state) = load_state(paths)? else {
        return Ok(None);
    };
    let changes = diff_db(before, after);
    if changes.is_empty() {
        return Ok(None);
    }
    let seq = state.next_seq.max(1);
    state.next_seq = seq + 1;
    state.lamport = state.lamport.saturating_add(1);
    let version = SyncVersion {
        lamport: state.lamport,
        replica: state.replica.clone(),
        seq,
    };
    update_versions_for_changes(&mut state.versions, &changes, &version);
    let op = SyncOp {
        replica: state.replica.clone(),
        seq,
        lamport: state.lamport,
        at: now(),
        kind: SyncOpKind::Changes { changes },
    };
    append_local_op(paths, &op)?;
    save_state(paths, &state)?;
    Ok(Some(op))
}

// ---------------------------------------------------------------------------
// Applying remote operations

fn wins(versions: &BTreeMap<String, SyncVersion>, key: &str, version: &SyncVersion) -> bool {
    versions.get(key).is_none_or(|previous| version > previous)
}

pub fn changes_would_apply(
    versions: &BTreeMap<String, SyncVersion>,
    changes: &SyncChanges,
    version: &SyncVersion,
) -> bool {
    changes
        .keys()
        .into_iter()
        .any(|key| wins(versions, &key, version))
}

/// Whether the working library has user content. Seeded shipped views and
/// settings alone do not count, so a fresh second replica can seed itself from
/// the first replica's baseline snapshot.
pub fn library_has_data(db: &Db) -> bool {
    !db.tasks.is_empty()
        || !db.projects.is_empty()
        || !db.folders.is_empty()
        || !db.tags.is_empty()
        || !db.reports.is_empty()
        || !db.boards.is_empty()
        || !db.locked.is_empty()
}

pub fn apply_changes(
    versions: &mut BTreeMap<String, SyncVersion>,
    db: &mut Db,
    changes: &SyncChanges,
    version: &SyncVersion,
) -> bool {
    let mut data_changed = false;
    macro_rules! apply_map {
        ($field:ident, $prefix:literal) => {
            for (id, change) in &changes.$field {
                let key = format!("{}:{}", $prefix, id);
                if !wins(versions, &key, version) {
                    continue;
                }
                match change {
                    Some(entity) => {
                        if db.$field.get(id) != Some(entity) {
                            db.$field.insert(id.clone(), entity.clone());
                            data_changed = true;
                        }
                    }
                    None => {
                        if db.$field.remove(id).is_some() {
                            data_changed = true;
                        }
                    }
                }
                versions.insert(key, version.clone());
            }
        };
    }
    apply_map!(tasks, "task");
    apply_map!(projects, "project");
    apply_map!(folders, "folder");
    apply_map!(tags, "tag");
    apply_map!(perspectives, "perspective");
    apply_map!(reports, "report");
    apply_map!(boards, "board");
    if let Some(root) = &changes.root
        && wins(versions, "root", version)
    {
        if db.root != *root {
            db.root = root.clone();
            data_changed = true;
        }
        versions.insert("root".to_string(), version.clone());
    }
    if let Some(tag_roots) = &changes.tag_roots
        && wins(versions, "tag_roots", version)
    {
        if db.tag_roots != *tag_roots {
            db.tag_roots = tag_roots.clone();
            data_changed = true;
        }
        versions.insert("tag_roots".to_string(), version.clone());
    }
    if let Some(inbox_order) = &changes.inbox_order
        && wins(versions, "inbox_order", version)
    {
        if db.inbox_order != *inbox_order {
            db.inbox_order = inbox_order.clone();
            data_changed = true;
        }
        versions.insert("inbox_order".to_string(), version.clone());
    }
    if let Some(locked) = &changes.locked
        && wins(versions, "locked", version)
    {
        if db.locked != *locked {
            db.locked = locked.clone();
            data_changed = true;
        }
        versions.insert("locked".to_string(), version.clone());
    }
    if let Some(settings) = &changes.settings
        && wins(versions, "settings", version)
    {
        if db.settings != *settings {
            db.settings = settings.clone();
            data_changed = true;
        }
        versions.insert("settings".to_string(), version.clone());
    }
    if data_changed && db.validate().is_err() {
        let _ = db.repair();
    }
    data_changed
}

pub fn apply_snapshot(
    versions: &mut BTreeMap<String, SyncVersion>,
    db: &mut Db,
    archive: &mut ArchiveDb,
    snapshot_db: &Db,
    snapshot_archive: Option<&ArchiveDb>,
    version: &SyncVersion,
) -> Option<bool> {
    if library_has_data(db) || !archive.is_empty() {
        return None;
    }
    *db = snapshot_db.clone();
    if let Some(snapshot_archive) = snapshot_archive {
        *archive = snapshot_archive.clone();
    }
    populate_versions(versions, db, version);
    Some(true)
}

// ---------------------------------------------------------------------------
// File-backed sync store (mailbox)

pub struct SyncStore {
    root: PathBuf,
}

impl SyncStore {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        std::fs::create_dir_all(&root)?;
        let store = Self { root };
        let _guard = StoreGuard::acquire(&store.lock_path(), SYNC_LOCK_TIMEOUT)?;
        store.ensure_meta_locked()?;
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    fn lock_path(&self) -> PathBuf {
        self.root.join("store.lock")
    }

    fn meta_path(&self) -> PathBuf {
        self.root.join("store.json")
    }

    fn ops_path(&self) -> PathBuf {
        self.root.join("ops.jsonl")
    }

    fn ensure_meta_locked(&self) -> Result<SyncStoreMeta> {
        let path = self.meta_path();
        if path.exists() {
            let bytes = std::fs::read(&path)?;
            let mut meta: SyncStoreMeta = serde_json::from_slice(&bytes)
                .map_err(|error| Error::Corrupt(format!("{}: {error}", path.display())))?;
            meta.schema_version = SYNC_SCHEMA_VERSION;
            return Ok(meta);
        }
        let meta = SyncStoreMeta {
            schema_version: SYNC_SCHEMA_VERSION,
            store_id: SyncStoreId::new(),
        };
        write_json(&path, &meta)?;
        Ok(meta)
    }

    pub fn meta(&self) -> Result<SyncStoreMeta> {
        let _guard = StoreGuard::acquire(&self.lock_path(), SYNC_LOCK_TIMEOUT)?;
        self.ensure_meta_locked()
    }

    fn read_ops_unlocked(&self) -> Result<Vec<StoredSyncOp>> {
        let path = self.ops_path();
        if !path.exists() {
            return Ok(Vec::new());
        }
        let file = std::fs::File::open(&path)?;
        let reader = BufReader::new(file);
        let mut ops = Vec::new();
        for (index, line) in reader.lines().enumerate() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let stored: StoredSyncOp = serde_json::from_str(trimmed).map_err(|error| {
                Error::Corrupt(format!("{}:{}: {error}", path.display(), index + 1))
            })?;
            ops.push(stored);
        }
        ops.sort_by_key(|entry| entry.order);
        Ok(ops)
    }

    pub fn ops(&self) -> Result<Vec<StoredSyncOp>> {
        let _guard = StoreGuard::acquire(&self.lock_path(), SYNC_LOCK_TIMEOUT)?;
        self.read_ops_unlocked()
    }

    pub fn ops_after(&self, after: u64) -> Result<Vec<StoredSyncOp>> {
        let _guard = StoreGuard::acquire(&self.lock_path(), SYNC_LOCK_TIMEOUT)?;
        Ok(self
            .read_ops_unlocked()?
            .into_iter()
            .filter(|entry| entry.order > after)
            .collect())
    }

    pub fn push(&self, ops: &[SyncOp]) -> Result<SyncPushOutcome> {
        let _guard = StoreGuard::acquire(&self.lock_path(), SYNC_LOCK_TIMEOUT)?;
        let meta = self.ensure_meta_locked()?;
        let existing = self.read_ops_unlocked()?;
        let mut seen: BTreeSet<(ReplicaId, u64)> = existing
            .iter()
            .map(|entry| (entry.op.replica.clone(), entry.op.seq))
            .collect();
        let mut latest_order = existing.iter().map(|entry| entry.order).max().unwrap_or(0);
        let mut accepted = 0usize;
        let mut duplicates = 0usize;
        let mut lines = String::new();
        for op in ops {
            let key = (op.replica.clone(), op.seq);
            if !seen.insert(key) {
                duplicates += 1;
                continue;
            }
            latest_order = latest_order.saturating_add(1);
            let stored = StoredSyncOp {
                order: latest_order,
                op: op.clone(),
            };
            lines.push_str(&serde_json::to_string(&stored)?);
            lines.push('\n');
            accepted += 1;
        }
        if !lines.is_empty() {
            let mut file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.ops_path())?;
            file.write_all(lines.as_bytes())?;
        }
        Ok(SyncPushOutcome {
            store_id: meta.store_id,
            accepted,
            duplicates,
            local_ops: ops.len(),
            latest_order,
        })
    }

    pub fn status(&self) -> Result<SyncStoreStatus> {
        let _guard = StoreGuard::acquire(&self.lock_path(), SYNC_LOCK_TIMEOUT)?;
        let meta = self.ensure_meta_locked()?;
        let ops = self.read_ops_unlocked()?;
        Ok(SyncStoreStatus {
            store_id: meta.store_id,
            ops: ops.len(),
            latest_order: ops.iter().map(|entry| entry.order).max().unwrap_or(0),
        })
    }
}

pub fn local_status(paths: &DataPaths, store: Option<&Path>) -> Result<SyncStatus> {
    let state = load_state(paths)?;
    let Some(state) = state else {
        return Ok(SyncStatus {
            enabled: false,
            replica: None,
            next_seq: 0,
            lamport: 0,
            local_ops: 0,
            cursors: BTreeMap::new(),
            store: match store {
                Some(path) => Some(SyncStore::open(path)?.status()?),
                None => None,
            },
        });
    };
    let store_status = match store {
        Some(path) => Some(SyncStore::open(path)?.status()?),
        None => None,
    };
    Ok(SyncStatus {
        enabled: true,
        replica: Some(state.replica),
        next_seq: state.next_seq,
        lamport: state.lamport,
        local_ops: read_local_ops(paths)?.len(),
        cursors: state.cursors,
        store: store_status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_order_by_lamport_then_replica_then_seq() {
        let a = ReplicaId::from("01AA");
        let b = ReplicaId::from("01BB");
        let low = SyncVersion {
            lamport: 1,
            replica: b.clone(),
            seq: 9,
        };
        let high = SyncVersion {
            lamport: 2,
            replica: a.clone(),
            seq: 1,
        };
        assert!(high > low);
        let left = SyncVersion {
            lamport: 2,
            replica: a,
            seq: 1,
        };
        let right = SyncVersion {
            lamport: 2,
            replica: b,
            seq: 0,
        };
        assert!(right > left, "replica breaks concurrent ties");
    }
}
