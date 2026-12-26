//! The store: one library on disk, serialized through a cross-process lock.
//!
//! Every mutation follows the same protocol:
//! lock → reload latest → apply → validate → append history → atomic save.
//! That makes the GUI, CLI and MCP server safe to run at the same time.

use std::time::{Duration, SystemTime};

use chrono::{DateTime, NaiveDate, Utc};

use crate::archive::{ArchiveDb, ArchiveFile};
use crate::command::{Command, Outcome};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::ledger::{LedgerCompaction, LedgerFile};
use crate::lock as vault_lock;
use crate::model::{
    Condition, DueWindow, FilterNode, GroupBy, IconSpec, Perspective, ProjectIcon, SortBy,
    TaskStatus,
};
use crate::paths::DataPaths;
use crate::persist::lock::StoreGuard;
use crate::persist::{self, DataFile, HistoryEntry, HistoryFile, SCHEMA_VERSION};
use crate::time::now;
use crate::vault::{Vault, VaultKey};

pub const HISTORY_LIMIT: usize = 40 * 2; // 40 undo steps plus redo states
const LOCK_TIMEOUT: Duration = Duration::from_secs(5);

/// The shipped view kept its own shape, so a user-created view that happens
/// to be called Running is left alone.
fn is_shipped_running_view(perspective: &Perspective) -> bool {
    perspective.name == "Running"
        && perspective.pinned
        && perspective.group_by == GroupBy::Project
        && perspective.sort == SortBy::Planned
}

/// Rename the old shipped view without touching any other saved view.
fn rename_running_views(db: &mut Db) -> bool {
    let mut changed = false;
    for perspective in db.perspectives.values_mut() {
        if is_shipped_running_view(perspective) {
            perspective.name = "Running tasks".to_string();
            changed = true;
        }
    }
    changed
}

pub struct Store {
    paths: DataPaths,
    data: DataFile,
    archive: ArchiveFile,
    history: HistoryFile,
    ledger: LedgerFile,
    last_mtime: Option<SystemTime>,
    warning: Option<String>,
    /// Present only while the vault is unlocked for this process. The key is
    /// zeroized on drop and never persisted to the library or session.
    vault_key: Option<VaultKey>,
    /// Key material for a first lock waiting on recovery-key confirmation.
    /// Nothing is written until `commit_prepared_lock`.
    pending_first_lock: Option<PendingFirstLock>,
    /// Vault setup from Settings, waiting on recovery-key confirmation.
    pending_vault_setup: Option<PendingVaultSetup>,
    /// Fresh recovery code waiting on confirmation before old recovery keys
    /// are invalidated.
    pending_recovery_code: Option<String>,
    /// Keep UI-thread command execution fast by writing files on a worker.
    defer_writes: bool,
    pending_write: std::sync::Mutex<Option<std::thread::JoinHandle<Result<()>>>>,
}

struct PendingFirstLock {
    target: crate::ids::ContainerId,
    show_names: bool,
    vault: Vault,
    key: VaultKey,
}

struct PendingVaultSetup {
    vault: Vault,
    key: VaultKey,
}

/// Summary returned after locking one folder or project.
#[derive(Clone, Debug, Default)]
pub struct LockOutcome {
    pub recovery_key: Option<String>,
    pub containers: usize,
    pub tasks: usize,
}

/// Recovery key generated for the first lock before anything is persisted.
#[derive(Clone, Debug)]
pub struct PreparedLockOutcome {
    pub recovery_key: String,
}

/// Summary returned after unlocking the vault in this process.
#[derive(Clone, Debug, Default)]
pub struct UnlockOutcome {
    pub folders: usize,
    pub projects: usize,
    pub tasks: usize,
}

impl Store {
    pub fn open(paths: DataPaths) -> Result<Self> {
        paths.ensure()?;
        let guard = StoreGuard::acquire(&paths.lock(), LOCK_TIMEOUT)?;

        // Preserve the pre-migration document before loading.
        if let Ok(raw) = persist::atomic::read_json_value(&paths.data()) {
            let version = raw
                .get("schema_version")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as u32;
            if version < SCHEMA_VERSION {
                let _ = persist::save_migration_backup(&paths, version, &raw);
            }
        }

        let replayed = replay_pending_transaction(&paths)?;
        let (mut data, mut warning) = match persist::load_data(&paths) {
            Ok(pair) => pair,
            Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                let data = DataFile::new(Db::new());
                persist::save_data(&paths, &data)?;
                persist::save_history(&paths, &HistoryFile::new(&data.db, data.revision))?;
                (data, None)
            }
            Err(error) => return Err(error),
        };
        if let Some(message) = replayed {
            warning = Some(match warning.take() {
                Some(existing) => format!("{existing} {message}"),
                None => message,
            });
        }
        let (mut archive, archive_warning) = persist::load_archive(&paths)?;
        if let Some(bundled) = data.archive.take() {
            archive = bundled;
            archive.schema_version = crate::archive::ARCHIVE_SCHEMA_VERSION;
            persist::save_archive_clean(&paths, &archive)?;
        }

        let recovered = warning.is_some();
        let lost = if recovered {
            persist::journal_since(&paths, data.revision)
        } else {
            Vec::new()
        };
        if let Some(message) = warning.as_mut() {
            if !lost.is_empty() {
                let listed = lost
                    .iter()
                    .take(5)
                    .map(|entry| entry.label.as_str())
                    .collect::<Vec<_>>()
                    .join("; ");
                message.push_str(&format!(" Lost after that snapshot: {listed}"));
                if lost.len() > 5 {
                    message.push_str(&format!("; and {} more", lost.len() - 5));
                }
            }
            data.recovered_from = Some(message.clone());
        }

        if let Err(problem) = data.db.validate() {
            let mut repaired = data.db.clone();
            let fixes = repaired.repair();
            if repaired.validate().is_ok() {
                data.db = repaired;
                data.revision = data.revision.saturating_add(1);
                data.updated_at = now();
                persist::save_data(&paths, &data)?;
                let _ = persist::append_journal(
                    &paths,
                    &persist::JournalEntry {
                        revision: data.revision,
                        at: data.updated_at,
                        label: "Repaired library".to_string(),
                    },
                );
                let repair_message = format!(
                    "Library repaired ({problem}); applied: {}",
                    fixes.join(", ")
                );
                warning = Some(match warning.take() {
                    Some(existing) => format!("{existing} {repair_message}"),
                    None => repair_message,
                });
            } else {
                return Err(Error::Corrupt(format!(
                    "library invariants failed: {problem}"
                )));
            }
        }

        // A recovered state becomes the primary file immediately, with its
        // recovered_from marker, so a later launch cannot silently fall back
        // to the same stale snapshot again.
        if recovered {
            data.revision = data.revision.saturating_add(1);
            data.updated_at = now();
            persist::save_data(&paths, &data)?;
            let _ = persist::append_journal(
                &paths,
                &persist::JournalEntry {
                    revision: data.revision,
                    at: data.updated_at,
                    label: "Recovered from backup".to_string(),
                },
            );
        }

        if let Some(message) = archive_warning {
            warning = joined_warning(warning, Some(format!("Compacted archive: {message}")));
        }
        let history = persist::load_history(&paths, &data.db, Some(&archive), data.revision);
        // Migrate a legacy all-in-one history file into per-entry snapshots
        // once, at open, so the next edit does not rewrite the whole log.
        if history.entries.len() > 1 && persist::history_manifest_missing(&paths) {
            let _ = persist::save_history(&paths, &history);
        }
        if recovered && history.entries.len() <= 1 {
            if let Some(message) = warning.as_mut() {
                message.push_str(" Undo history starts fresh at the recovered state.");
            }
        }
        let recovery_warning = warning.clone();
        let mut ledger = persist::load_ledger(&paths);
        ledger.ensure_bootstrapped(&data.db);
        if ledger.ensure_board_events(&data.db) {
            let _ = persist::save_ledger(&paths, &ledger);
        }
        // A fresh history is written by the first mutation. Rewriting the whole
        // undo log on every launch was a needless write (and it can be large).
        let last_mtime = mtime(&paths.data());
        drop(guard);
        let mut store = Self {
            paths,
            data,
            archive,
            history,
            ledger,
            last_mtime,
            warning,
            vault_key: None,
            pending_first_lock: None,
            pending_vault_setup: None,
            pending_recovery_code: None,
            defer_writes: false,
            pending_write: std::sync::Mutex::new(None),
        };
        // The shipped view is called Running tasks now. Rename it before the
        // seed check so an older library keeps its one saved view.
        store.rename_running_view()?;
        // Offer the shipped views once. The marker makes deletion and
        // renaming permanent instead of re-seeding on every launch.
        store.seed_shipped_views()?;
        // Trash that outlived the retention setting is permanently removed on
        // open. The purge is a normal command, so it stays in history and can
        // be undone.
        store.sweep_trash()?;
        // Seeding and sweeping are mutations of their own; a recovery warning
        // from this launch still has to reach the user.
        if store.warning.is_none() {
            store.warning = recovery_warning;
        }
        crate::hooks::run_launch(&store.paths.root)?;
        Ok(store)
    }

    /// Rename the shipped Running view that older libraries already hold.
    /// This is a migration, not an undoable command: it updates every history
    /// snapshot in step so a later Undo cannot bring the old name back.
    fn rename_running_view(&mut self) -> Result<()> {
        if !self
            .data
            .db
            .perspectives
            .values()
            .any(is_shipped_running_view)
        {
            return Ok(());
        }
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (mut data, warning) = self.load_latest_locked()?;
        let archive_snapshot = (!self.archive.is_empty()).then(|| self.archive.clone());
        let mut history = persist::load_history(
            &self.paths,
            &data.db,
            archive_snapshot.as_ref(),
            data.revision,
        );
        if history.current() != Some(&data.db) {
            history = HistoryFile::from_snapshot_with_archive(
                "Initial state",
                data.db.clone(),
                data.vault.clone(),
                archive_snapshot,
                data.revision,
            );
        }
        if !rename_running_views(&mut data.db) {
            return Ok(());
        }
        let at = now();
        data.db.modified_at = at;
        for entry in &mut history.entries {
            rename_running_views(&mut entry.state);
        }
        if let Some(entry) = history.entries.get_mut(history.cursor) {
            entry.state.modified_at = at;
        }
        data.db.validate()?;
        data.revision = data.revision.saturating_add(1);
        data.updated_at = now();
        let transaction = persist::TransactionFile {
            schema_version: persist::SCHEMA_VERSION,
            data: data.clone(),
            history: None,
            archive: None,
            ledger: None,
        };
        persist::save_transaction(&self.paths, &transaction)?;
        persist::save_data(&self.paths, &data)?;
        persist::save_history_clean(&self.paths, &history)?;
        let _ = persist::clear_transaction(&self.paths);
        let journal_warning = persist::append_journal(
            &self.paths,
            &persist::JournalEntry {
                revision: data.revision,
                at: data.updated_at,
                label: "Rename Running saved view".to_string(),
            },
        )
        .err()
        .map(|error| format!("change journal could not be written: {error}"));
        self.data = data;
        self.history = history;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = joined_warning(warning, journal_warning);
        Ok(())
    }

    /// Add the saved views Flowlist ships with. They are ordinary records, so
    /// the user can edit, rename or delete them; the settings marker only
    /// stops them from coming back.
    fn seed_shipped_views(&mut self) -> Result<()> {
        if self.data.db.settings.seeded_running_view && self.data.db.settings.cleared_running_icon {
            return Ok(());
        }
        // Never append a seed step to an existing undo trail. A fresh library
        // has only its initial history entry; after an import or any real
        // change, seeding would become the top Undo target instead of the
        // user's last action.
        if self.history.entries.len() > 1 {
            return Ok(());
        }
        self.mutate(|db, _at| {
            db.settings.seeded_running_view = true;
            if !db
                .perspectives
                .values()
                .any(|perspective| perspective.name.eq_ignore_ascii_case("Running tasks"))
            {
                let mut perspective = Perspective::new("Running tasks");
                perspective.filter = FilterNode::All(vec![
                    FilterNode::Condition(Condition::Status {
                        value: TaskStatus::Available,
                    }),
                    FilterNode::Condition(Condition::Due {
                        window: DueWindow::Later,
                    }),
                    FilterNode::Any(vec![
                        FilterNode::Condition(Condition::Planned {
                            window: DueWindow::Overdue,
                        }),
                        FilterNode::Condition(Condition::Planned {
                            window: DueWindow::Today,
                        }),
                    ]),
                ]);
                perspective.group_by = GroupBy::Project;
                perspective.sort = SortBy::Planned;
                perspective.pinned = true;
                perspective.icon = None;
                perspective.position = db
                    .perspectives
                    .values()
                    .map(|existing| existing.position)
                    .max()
                    .unwrap_or(0)
                    + 1;
                db.perspectives.insert(perspective.id.clone(), perspective);
            }
            // Retire the old running figure from libraries that saw it. It is
            // kept as a legacy ProjectIcon value only so old data can load.
            if !db.settings.cleared_running_icon {
                for perspective in db.perspectives.values_mut() {
                    if perspective.icon == Some(IconSpec::builtin(ProjectIcon::Running)) {
                        perspective.icon = None;
                    }
                }
                for project in db.projects.values_mut() {
                    if project.icon == IconSpec::builtin(ProjectIcon::Running) {
                        project.icon = IconSpec::default();
                    }
                }
                db.settings.cleared_running_icon = true;
            }
            let mut outcome = Outcome::new("Seed shipped views");
            outcome.message = Some("Added the Running tasks saved view".to_string());
            Ok(outcome)
        })?;
        Ok(())
    }

    /// Permanently remove Trash older than `settings.trash_retention_days`.
    /// A retention of `0` keeps trash forever.
    pub fn sweep_trash(&mut self) -> Result<()> {
        let days = self.data.db.settings.trash_retention_days;
        if days == 0 {
            return Ok(());
        }
        let before = now() - chrono::Duration::days(i64::from(days));
        let expired = self
            .data
            .db
            .tasks
            .values()
            .any(|task| task.trashed_at.is_some_and(|at| at < before));
        if expired {
            self.execute(Command::PurgeExpiredTrash { before })?;
        }
        Ok(())
    }

    pub fn paths(&self) -> &DataPaths {
        &self.paths
    }

    pub fn db(&self) -> &Db {
        &self.data.db
    }

    pub fn archive(&self) -> &ArchiveFile {
        &self.archive
    }

    pub fn archive_db(&self) -> &ArchiveDb {
        &self.archive.db
    }

    pub fn is_unlocked(&self) -> bool {
        self.vault_key.is_some()
    }

    pub fn has_vault(&self) -> bool {
        self.data.vault.is_some()
    }

    pub fn vault(&self) -> Option<&Vault> {
        self.data.vault.as_ref()
    }

    pub fn vault_key(&self) -> Option<&VaultKey> {
        self.vault_key.as_ref()
    }

    /// A disk-shaped copy: clear database with locked placeholders and the
    /// encrypted vault. Safe to write to a backup or export while unlocked.
    pub fn sealed_data(&self) -> Result<DataFile> {
        if self.vault_key.is_some() {
            self.seal_runtime(&self.data)
        } else {
            Ok(self.data.clone())
        }
    }

    pub fn export_json(&self) -> Result<String> {
        let mut sealed = self.sealed_data()?;
        sealed.archive = (!self.archive.is_empty()).then(|| self.archive.clone());
        Ok(serde_json::to_string_pretty(&sealed)?)
    }

    fn reveal_with_key(disk: &DataFile, key: &VaultKey) -> Result<DataFile> {
        let Some(vault) = &disk.vault else {
            return Ok(disk.clone());
        };
        let payload = vault.decrypt_payload(key)?;
        let db = vault_lock::merge_vault(&disk.db, &payload)?;
        db.validate()?;
        let mut runtime = disk.clone();
        runtime.db = db;
        Ok(runtime)
    }

    fn reveal_runtime(&self, disk: &DataFile) -> Result<DataFile> {
        match &self.vault_key {
            Some(key) => Self::reveal_with_key(disk, key),
            None => Ok(disk.clone()),
        }
    }

    fn seal_runtime(&self, runtime: &DataFile) -> Result<DataFile> {
        Self::seal_with_key(runtime, self.vault_key.as_ref())
    }

    fn seal_with_key(runtime: &DataFile, key: Option<&VaultKey>) -> Result<DataFile> {
        let Some(key) = key else {
            return Ok(runtime.clone());
        };
        let (clear_db, payload) = vault_lock::extract_locked(&runtime.db)?;
        let mut sealed = runtime.clone();
        sealed.db = clear_db;
        let mut vault = runtime.vault.clone().ok_or_else(|| {
            Error::invalid("The library has no encrypted vault for its locked items")
        })?;
        vault.encrypt_payload(key, &payload)?;
        sealed.vault = Some(vault);
        Ok(sealed)
    }

    pub fn unlock(&mut self, passphrase: &str) -> Result<UnlockOutcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        let vault = disk
            .vault
            .as_ref()
            .ok_or_else(|| Error::invalid("No locked folders or projects are set up"))?;
        let key = vault.unlock_passphrase(passphrase)?;
        let payload = vault.decrypt_payload(&key)?;
        let runtime = Self::reveal_with_key(&disk, &key)?;
        self.history = persist::load_history(
            &self.paths,
            &disk.db,
            (!self.archive.is_empty()).then_some(&self.archive),
            disk.revision,
        );
        self.vault_key = Some(key);
        self.data = runtime;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(UnlockOutcome {
            folders: payload.folders.len(),
            projects: payload.projects.len(),
            tasks: payload.tasks.len(),
        })
    }

    pub fn unlock_recovery(&mut self, code: &str) -> Result<UnlockOutcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        let vault = disk
            .vault
            .as_ref()
            .ok_or_else(|| Error::invalid("No locked folders or projects are set up"))?;
        let key = vault.unlock_recovery(code)?;
        let payload = vault.decrypt_payload(&key)?;
        let runtime = Self::reveal_with_key(&disk, &key)?;
        self.history = persist::load_history(
            &self.paths,
            &disk.db,
            (!self.archive.is_empty()).then_some(&self.archive),
            disk.revision,
        );
        self.vault_key = Some(key);
        self.data = runtime;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(UnlockOutcome {
            folders: payload.folders.len(),
            projects: payload.projects.len(),
            tasks: payload.tasks.len(),
        })
    }

    pub fn unlock_with_key(&mut self, key: &VaultKey) -> Result<UnlockOutcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        let vault = disk
            .vault
            .as_ref()
            .ok_or_else(|| Error::invalid("No locked folders or projects are set up"))?;
        let payload = vault.decrypt_payload(key)?;
        let runtime = Self::reveal_with_key(&disk, key)?;
        self.history = persist::load_history(
            &self.paths,
            &disk.db,
            (!self.archive.is_empty()).then_some(&self.archive),
            disk.revision,
        );
        self.vault_key = Some(key.clone());
        self.data = runtime;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(UnlockOutcome {
            folders: payload.folders.len(),
            projects: payload.projects.len(),
            tasks: payload.tasks.len(),
        })
    }

    /// Lock this process again and drop the decrypted key. Changes were
    /// already sealed on every save.
    pub fn lock_now(&mut self) -> Result<()> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        let history = persist::load_history(
            &self.paths,
            &disk.db,
            (!self.archive.is_empty()).then_some(&self.archive),
            disk.revision,
        );
        self.vault_key = None;
        self.data = disk;
        self.history = history;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(())
    }

    /// Lock one folder or project. The first lock creates the vault from
    /// `passphrase` and returns a one-time recovery key.
    pub fn lock_item(
        &mut self,
        container: crate::ids::ContainerId,
        passphrase: Option<&str>,
    ) -> Result<LockOutcome> {
        self.lock_item_with_names(container, passphrase, false)
    }

    pub fn lock_item_with_names(
        &mut self,
        container: crate::ids::ContainerId,
        passphrase: Option<&str>,
        show_names: bool,
    ) -> Result<LockOutcome> {
        self.lock_item_with_names_inner(container, passphrase, show_names, false)
    }

    /// Like `lock_item_with_names`, but keep the already-unlocked vault
    /// session open. Android uses this while the app is in the foreground so
    /// locking one item does not make the next lock ask for the passphrase
    /// again; the session locks when the app goes to the background.
    pub fn lock_item_with_names_keeping_session(
        &mut self,
        container: crate::ids::ContainerId,
        passphrase: Option<&str>,
        show_names: bool,
    ) -> Result<LockOutcome> {
        self.lock_item_with_names_inner(container, passphrase, show_names, true)
    }

    fn lock_item_with_names_inner(
        &mut self,
        container: crate::ids::ContainerId,
        passphrase: Option<&str>,
        show_names: bool,
        keep_unlocked: bool,
    ) -> Result<LockOutcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        let (key, recovery_key, runtime) = if disk.vault.is_some() {
            let key = self.vault_key.clone().ok_or_else(|| {
                Error::invalid("Unlock the library before locking another folder or project")
            })?;
            let runtime = Self::reveal_with_key(&disk, &key)?;
            (key, None, runtime)
        } else {
            let passphrase = passphrase
                .ok_or_else(|| Error::invalid("Set a passphrase to lock the first item"))?;
            let (vault, key, recovery) = Vault::setup(passphrase, true)?;
            let mut runtime = disk.clone();
            runtime.vault = Some(vault);
            (key, recovery, runtime)
        };
        let mut outcome = self.finish_lock(
            disk,
            warning,
            runtime,
            &key,
            container,
            show_names,
            keep_unlocked,
        )?;
        outcome.recovery_key = recovery_key;
        Ok(outcome)
    }

    /// Build the vault for the first lock without writing anything. The GUI
    /// shows the recovery key first; `commit_prepared_lock` finishes the lock
    /// and `cancel_prepared_lock` leaves the library untouched.
    pub fn prepare_first_lock(
        &mut self,
        container: crate::ids::ContainerId,
        passphrase: &str,
        show_names: bool,
    ) -> Result<PreparedLockOutcome> {
        crate::vault::check_passphrase(passphrase)?;
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, _warning) = self.load_latest_locked()?;
        if disk.vault.is_some() {
            return Err(Error::invalid(
                "Unlock the library before locking another folder or project",
            ));
        }
        // Validate the target before paying for the KDF.
        let mut probe = disk.db.clone();
        vault_lock::mark_locked(&mut probe, container.clone())?;
        let (vault, key, recovery) = Vault::setup(passphrase, true)?;
        let recovery_key =
            recovery.ok_or_else(|| Error::invalid("Could not create a recovery key"))?;
        self.pending_first_lock = Some(PendingFirstLock {
            target: container,
            show_names,
            vault,
            key,
        });
        Ok(PreparedLockOutcome { recovery_key })
    }

    /// Build a vault from Settings before any folder or project is locked.
    /// Nothing is written until `commit_prepared_vault`; the session starts
    /// unlocked so the first Lock action needs no passphrase prompt.
    pub fn prepare_vault(&mut self, passphrase: &str) -> Result<PreparedLockOutcome> {
        crate::vault::check_passphrase(passphrase)?;
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, _warning) = self.load_latest_locked()?;
        if disk.vault.is_some() {
            return Err(Error::invalid("A vault is already set up"));
        }
        let (vault, key, recovery) = Vault::setup(passphrase, true)?;
        let recovery_key =
            recovery.ok_or_else(|| Error::invalid("Could not create a recovery key"))?;
        self.pending_vault_setup = Some(PendingVaultSetup { vault, key });
        Ok(PreparedLockOutcome { recovery_key })
    }

    pub fn cancel_prepared_vault(&mut self) {
        self.pending_vault_setup = None;
    }

    pub fn commit_prepared_vault(&mut self) -> Result<()> {
        let Some(pending) = self.pending_vault_setup.as_ref() else {
            return Err(Error::invalid("No vault setup is waiting to finish"));
        };
        let vault = pending.vault.clone();
        let key = pending.key.clone();
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        if disk.vault.is_some() {
            return Err(Error::invalid(
                "The library was locked elsewhere. Close this sheet and try again.",
            ));
        }
        let mut runtime = disk.clone();
        runtime.vault = Some(vault);
        runtime.db.touch();
        runtime.db.validate()?;
        runtime.revision = disk.revision.saturating_add(1);
        runtime.updated_at = now();
        let sealed = Self::seal_with_key(&runtime, Some(&key))?;
        sealed.db.validate()?;
        let history = HistoryFile::from_snapshot_with_archive(
            "Set up vault",
            sealed.db.clone(),
            sealed.vault.clone(),
            (!self.archive.is_empty()).then(|| self.archive.clone()),
            sealed.revision,
        );
        persist::save_data_clean(&self.paths, &sealed)?;
        persist::save_history_clean(&self.paths, &history)?;
        persist::scrub_plaintext_copies(&self.paths);
        self.vault_key = Some(key);
        self.data = runtime;
        self.history = history;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        self.pending_vault_setup = None;
        Ok(())
    }

    /// Discard a prepared vault setup if the recovery sheet is cancelled.
    pub fn cancel_prepared_lock(&mut self) {
        self.pending_first_lock = None;
    }

    /// Persist a first lock after the recovery key was shown and confirmed.
    pub fn commit_prepared_lock(&mut self) -> Result<LockOutcome> {
        let Some(pending) = self.pending_first_lock.as_ref() else {
            return Err(Error::invalid("No lock is waiting to finish"));
        };
        let target = pending.target.clone();
        let show_names = pending.show_names;
        let vault = pending.vault.clone();
        let key = pending.key.clone();
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        if disk.vault.is_some() {
            return Err(Error::invalid(
                "The library was locked elsewhere. Close this sheet and try again.",
            ));
        }
        let mut runtime = disk.clone();
        runtime.vault = Some(vault);
        let outcome = self.finish_lock(disk, warning, runtime, &key, target, show_names, false)?;
        self.pending_first_lock = None;
        Ok(outcome)
    }

    fn finish_lock(
        &mut self,
        disk: DataFile,
        warning: Option<String>,
        mut runtime: DataFile,
        key: &VaultKey,
        container: crate::ids::ContainerId,
        show_names: bool,
        keep_unlocked: bool,
    ) -> Result<LockOutcome> {
        vault_lock::mark_locked(&mut runtime.db, container)?;
        if let Some(vault) = runtime.vault.as_mut() {
            if show_names {
                let roots = vault_lock::locked_root_ids(&runtime.db);
                vault.public_names.clear();
                for id in roots {
                    let name = match &id {
                        crate::ids::ContainerId::Folder(id) => {
                            runtime.db.folders.get(id).map(|f| f.name.clone())
                        }
                        crate::ids::ContainerId::Project(id) => {
                            runtime.db.projects.get(id).map(|p| p.name.clone())
                        }
                    };
                    if let Some(name) = name {
                        vault.public_names.insert(id.to_string(), name);
                    }
                }
            } else {
                vault.public_names.clear();
            }
        }
        runtime.db.touch();
        runtime.db.validate()?;
        runtime.revision = disk.revision.saturating_add(1);
        runtime.updated_at = now();
        let sealed = Self::seal_with_key(&runtime, Some(key))?;
        sealed.db.validate()?;
        let payload = sealed
            .vault
            .as_ref()
            .ok_or_else(|| Error::invalid("The vault is missing"))?
            .decrypt_payload(key)?;
        let outcome = LockOutcome {
            recovery_key: None,
            containers: vault_lock::locked_containers(&payload).len(),
            tasks: payload.tasks.len(),
        };
        let history = HistoryFile::from_snapshot_with_archive(
            "Locked item",
            sealed.db.clone(),
            sealed.vault.clone(),
            (!self.archive.is_empty()).then(|| self.archive.clone()),
            sealed.revision,
        );
        persist::save_data_clean(&self.paths, &sealed)?;
        persist::save_history_clean(&self.paths, &history)?;
        persist::scrub_plaintext_copies(&self.paths);
        if keep_unlocked {
            // Android keeps an explicitly unlocked vault open while the app
            // stays in the foreground. The sealed copy is on disk; the runtime
            // copy stays decrypted and keeps every locked root marked so later
            // saves encrypt them all again.
            runtime.vault = sealed.vault.clone();
            runtime.revision = sealed.revision;
            runtime.updated_at = sealed.updated_at;
            runtime.db.locked = sealed.db.locked.clone();
            self.vault_key = Some(key.clone());
            self.data = runtime;
        } else {
            // Locking ends the unlocked session so the newly locked item (and
            // any previously locked ones) immediately becomes an opaque placeholder.
            self.vault_key = None;
            self.data = sealed;
        }
        self.history = history;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(outcome)
    }

    pub fn public_locked_name(&self, id: &crate::ids::ContainerId) -> Option<&str> {
        self.data
            .vault
            .as_ref()?
            .public_names
            .get(&id.to_string())
            .map(String::as_str)
    }

    /// Persist or clear clear-text titles for locked rows. Enabling needs an
    /// unlocked session so the names can be read from the vault; disabling
    /// works locked and scrubs old copies that carried titles.
    pub fn set_public_locked_names(&mut self, enabled: bool) -> Result<bool> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        let Some(_) = disk.vault.as_ref() else {
            return Ok(false);
        };
        if !enabled {
            let mut sealed = disk.clone();
            if let Some(vault) = sealed.vault.as_mut() {
                vault.public_names.clear();
            }
            let mut history = persist::load_history(
                &self.paths,
                &disk.db,
                (!self.archive.is_empty()).then_some(&self.archive),
                disk.revision,
            );
            for entry in &mut history.entries {
                if let Some(vault) = entry.vault.as_mut() {
                    vault.public_names.clear();
                }
            }
            sealed.revision = disk.revision.saturating_add(1);
            sealed.updated_at = now();
            persist::save_data_clean(&self.paths, &sealed)?;
            persist::save_history_clean(&self.paths, &history)?;
            persist::scrub_plaintext_copies(&self.paths);
            if self.vault_key.is_some() {
                self.data = self.reveal_runtime(&sealed)?;
            } else {
                self.data = sealed;
            }
            self.history = history;
            self.last_mtime = mtime(&self.paths.data());
            self.warning = warning;
            return Ok(true);
        }
        let Some(key) = self.vault_key.clone() else {
            // Cannot read the titles while locked. Report whether titles are
            // already available from an earlier unlocked session.
            let roots = disk.db.locked.clone();
            let have_all = !roots.is_empty()
                && disk.vault.as_ref().is_some_and(|vault| {
                    roots
                        .iter()
                        .all(|id| vault.public_names.contains_key(&id.to_string()))
                });
            return Ok(have_all);
        };
        let runtime = Self::reveal_with_key(&disk, &key)?;
        let mut sealed = disk.clone();
        let roots = runtime.db.locked.clone();
        let mut names = std::collections::BTreeMap::new();
        for id in roots {
            let name = match &id {
                crate::ids::ContainerId::Folder(id) => {
                    runtime.db.folders.get(id).map(|f| f.name.clone())
                }
                crate::ids::ContainerId::Project(id) => {
                    runtime.db.projects.get(id).map(|p| p.name.clone())
                }
            };
            if let Some(name) = name {
                names.insert(id.to_string(), name);
            }
        }
        if let Some(vault) = sealed.vault.as_mut() {
            vault.public_names = names;
        }
        sealed.revision = disk.revision.saturating_add(1);
        sealed.updated_at = now();
        persist::save_data_clean(&self.paths, &sealed)?;
        // History snapshots do not need titles; keep them clean.
        let mut history = persist::load_history(
            &self.paths,
            &disk.db,
            (!self.archive.is_empty()).then_some(&self.archive),
            disk.revision,
        );
        for entry in &mut history.entries {
            if let Some(vault) = entry.vault.as_mut() {
                vault.public_names.clear();
            }
        }
        persist::save_history_clean(&self.paths, &history)?;
        let mut runtime = runtime;
        runtime.vault = sealed.vault;
        runtime.revision = sealed.revision;
        runtime.updated_at = sealed.updated_at;
        self.data = runtime;
        self.history = history;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(true)
    }

    /// Permanently decrypt everything and remove the lock. Requires an
    /// unlocked session because it exposes the formerly locked records.
    pub fn remove_lock(&mut self) -> Result<()> {
        if self.vault_key.is_none() {
            return Err(Error::invalid("Unlock the library first"));
        }
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        if disk.vault.is_none() {
            return Err(Error::invalid("No locked folders or projects are set up"));
        }
        let key = self.vault_key.clone().expect("checked above");
        let mut runtime = Self::reveal_with_key(&disk, &key)?;
        runtime.db.locked.clear();
        runtime.db.touch();
        runtime.db.validate()?;
        runtime.vault = None;
        runtime.revision = disk.revision.saturating_add(1);
        runtime.updated_at = now();
        let history = HistoryFile::from_snapshot_with_archive(
            "Removed lock",
            runtime.db.clone(),
            None,
            (!self.archive.is_empty()).then(|| self.archive.clone()),
            runtime.revision,
        );
        persist::save_data_clean(&self.paths, &runtime)?;
        persist::save_history_clean(&self.paths, &history)?;
        persist::scrub_plaintext_copies(&self.paths);
        self.vault_key = None;
        self.data = runtime;
        self.history = history;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(())
    }

    /// Forget-lock path: permanently delete every locked item and remove the
    /// vault. Works while locked and needs no passphrase.
    pub fn reset_lock(&mut self) -> Result<usize> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (mut disk, warning) = self.load_latest_locked()?;
        if disk.vault.is_none() && disk.db.locked.is_empty() {
            return Err(Error::invalid("No locked folders or projects are set up"));
        }
        let removed = vault_lock::remove_locked_placeholders(&mut disk.db);
        disk.vault = None;
        if let Err(problem) = disk.db.validate() {
            let fixes = disk.db.repair();
            if disk.db.validate().is_err() {
                return Err(Error::Corrupt(format!(
                    "could not clean up the library after resetting the lock: {problem} ({})",
                    fixes.join(", ")
                )));
            }
        }
        disk.db.touch();
        disk.revision = disk.revision.saturating_add(1);
        disk.updated_at = now();
        let history = HistoryFile::from_snapshot_with_archive(
            "Reset lock",
            disk.db.clone(),
            None,
            (!self.archive.is_empty()).then(|| self.archive.clone()),
            disk.revision,
        );
        persist::save_data_clean(&self.paths, &disk)?;
        persist::save_history_clean(&self.paths, &history)?;
        persist::scrub_plaintext_copies(&self.paths);
        self.vault_key = None;
        self.data = disk;
        self.history = history;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(removed)
    }

    /// Re-wrap the vault key with a new passphrase. History snapshots are
    /// re-wrapped too so the old passphrase cannot open old snapshots.
    pub fn change_passphrase(&mut self, new_passphrase: &str) -> Result<()> {
        let Some(key) = self.vault_key.clone() else {
            return Err(Error::invalid("Unlock the library first"));
        };
        crate::vault::check_passphrase(new_passphrase)?;
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        if disk.vault.is_none() {
            return Err(Error::invalid("No locked folders or projects are set up"));
        }
        let mut runtime = Self::reveal_with_key(&disk, &key)?;
        let mut history = persist::load_history(
            &self.paths,
            &disk.db,
            (!self.archive.is_empty()).then_some(&self.archive),
            disk.revision,
        );
        if history.current() != Some(&disk.db) {
            history = HistoryFile::from_snapshot_with_archive(
                "Initial state",
                disk.db.clone(),
                disk.vault.clone(),
                (!self.archive.is_empty()).then(|| self.archive.clone()),
                disk.revision,
            );
        }
        runtime.revision = disk.revision.saturating_add(1);
        runtime.updated_at = now();
        let mut sealed = Self::seal_with_key(&runtime, Some(&key))?;
        sealed
            .vault
            .as_mut()
            .ok_or_else(|| Error::invalid("No locked folders or projects are set up"))?
            .rewrap_passphrase(&key, new_passphrase)?;
        for entry in &mut history.entries {
            if let Some(vault) = entry.vault.as_mut() {
                vault.rewrap_passphrase(&key, new_passphrase)?;
            }
        }
        persist::save_data_clean(&self.paths, &sealed)?;
        persist::save_history_clean(&self.paths, &history)?;
        persist::scrub_plaintext_copies(&self.paths);
        self.data = runtime;
        self.data.vault = sealed.vault;
        self.data.revision = sealed.revision;
        self.data.updated_at = sealed.updated_at;
        self.history = history;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(())
    }

    /// Generate a fresh recovery code without invalidating the current key.
    /// The GUI shows it first and calls `commit_prepared_recovery` on Done.
    pub fn prepare_recovery_regeneration(&mut self) -> Result<String> {
        let Some(key) = self.vault_key.clone() else {
            return Err(Error::invalid("Unlock the library first"));
        };
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, _warning) = self.load_latest_locked()?;
        if disk.vault.is_none() {
            return Err(Error::invalid("No locked folders or projects are set up"));
        }
        // Make sure the in-memory key still opens the latest vault before
        // promising a replacement recovery key.
        let _ = Self::reveal_with_key(&disk, &key)?;
        let code = crate::vault::generate_recovery_code()?;
        self.pending_recovery_code = Some(code.clone());
        Ok(code)
    }

    pub fn cancel_prepared_recovery(&mut self) {
        self.pending_recovery_code = None;
    }

    /// Install the recovery key shown by `prepare_recovery_regeneration`.
    pub fn commit_prepared_recovery(&mut self) -> Result<()> {
        let Some(key) = self.vault_key.clone() else {
            return Err(Error::invalid("Unlock the library first"));
        };
        let Some(code) = self.pending_recovery_code.clone() else {
            return Err(Error::invalid("No recovery key is waiting to finish"));
        };
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        if disk.vault.is_none() {
            return Err(Error::invalid("No locked folders or projects are set up"));
        }
        let mut runtime = Self::reveal_with_key(&disk, &key)?;
        let mut history = persist::load_history(
            &self.paths,
            &disk.db,
            (!self.archive.is_empty()).then_some(&self.archive),
            disk.revision,
        );
        if history.current() != Some(&disk.db) {
            history = HistoryFile::from_snapshot_with_archive(
                "Initial state",
                disk.db.clone(),
                disk.vault.clone(),
                (!self.archive.is_empty()).then(|| self.archive.clone()),
                disk.revision,
            );
        }
        runtime.revision = disk.revision.saturating_add(1);
        runtime.updated_at = now();
        let mut sealed = Self::seal_with_key(&runtime, Some(&key))?;
        sealed
            .vault
            .as_mut()
            .ok_or_else(|| Error::invalid("No locked folders or projects are set up"))?
            .rewrap_recovery_code(&key, &code)?;
        for entry in &mut history.entries {
            if let Some(vault) = entry.vault.as_mut() {
                vault.rewrap_recovery_code(&key, &code)?;
            }
        }
        persist::save_data_clean(&self.paths, &sealed)?;
        persist::save_history_clean(&self.paths, &history)?;
        persist::scrub_plaintext_copies(&self.paths);
        self.data = runtime;
        self.data.vault = sealed.vault;
        self.data.revision = sealed.revision;
        self.data.updated_at = sealed.updated_at;
        self.history = history;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        self.pending_recovery_code = None;
        Ok(())
    }

    /// Generate a new one-time recovery key and invalidate the old one.
    pub fn regenerate_recovery(&mut self) -> Result<String> {
        let code = self.prepare_recovery_regeneration()?;
        self.commit_prepared_recovery()?;
        Ok(code)
    }

    pub fn data(&self) -> &DataFile {
        &self.data
    }

    pub fn history(&self) -> &HistoryFile {
        &self.history
    }

    pub fn ledger(&self) -> &LedgerFile {
        &self.ledger
    }

    /// Fold ledger events older than `cutoff` (a local date) into daily
    /// rollups. With `dry_run` the outcome is computed but nothing is saved.
    pub fn compact_ledger(&mut self, cutoff: NaiveDate, dry_run: bool) -> Result<LedgerCompaction> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, _warning) = self.load_latest_locked()?;
        if let Err(problem) = disk.db.validate() {
            return Err(Error::Corrupt(format!(
                "library on disk is invalid: {problem}"
            )));
        }
        if cutoff > crate::time::local_date(crate::time::now()) {
            return Err(Error::invalid("compaction cutoff cannot be in the future"));
        }
        let runtime = self.reveal_runtime(&disk).unwrap_or_else(|_| disk.clone());
        let mut ledger = persist::load_ledger(&self.paths);
        ledger.ensure_bootstrapped(&runtime.db);
        ledger.ensure_board_events(&runtime.db);
        let outcome = ledger.compact(&runtime.db, cutoff);
        if !dry_run && outcome.changed {
            persist::save_ledger(&self.paths, &ledger)?;
            self.ledger = ledger;
        }
        Ok(outcome)
    }

    /// Enable multi-replica sync on this library, recording a baseline
    /// snapshot so another replica can seed itself from the sync store.
    pub fn sync_init(&mut self) -> Result<crate::sync::SyncInitOutcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, _warning) = self.load_latest_locked()?;
        let runtime = self.reveal_runtime(&disk).unwrap_or(disk);
        let archive = match persist::load_archive(&self.paths) {
            Ok((archive, _)) => archive,
            Err(_) => self.archive.clone(),
        };
        crate::sync::init_state(&self.paths, &runtime.db, &archive.db)
    }

    pub fn sync_status(&self, store: Option<&std::path::Path>) -> Result<crate::sync::SyncStatus> {
        self.flush_writes()?;
        crate::sync::local_status(&self.paths, store)
    }

    pub fn sync_push(
        &mut self,
        store_dir: &std::path::Path,
    ) -> Result<crate::sync::SyncPushOutcome> {
        let backend = crate::sync::SyncStore::open(store_dir)?;
        self.sync_push_backend(&backend)
    }

    pub fn sync_push_backend(
        &mut self,
        backend: &dyn crate::sync::SyncTransport,
    ) -> Result<crate::sync::SyncPushOutcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        self.flush_writes()?;
        replay_pending_transaction(&self.paths)?;
        let mut state = crate::sync::load_state(&self.paths)?
            .ok_or_else(|| Error::invalid("sync is not enabled; run `flowlist sync init` first"))?;
        let meta = backend.meta()?;
        let store_key = meta.store_id.to_string();
        if state.pruned_through > 0 && !state.pushed.contains_key(&store_key) {
            return Err(Error::invalid(
                "the local sync log was compacted; use an existing store or start a fresh replica",
            ));
        }
        let ops = crate::sync::read_local_ops(&self.paths)?;
        let outcome = backend.push(&ops)?;
        state
            .pushed
            .insert(store_key.clone(), state.next_seq.saturating_sub(1));
        let cursor = *state.cursors.get(&store_key).unwrap_or(&0);
        crate::sync::save_state(&self.paths, &state)?;
        backend.ack(&state.replica, cursor)?;
        Ok(outcome)
    }

    pub fn sync_pull(
        &mut self,
        store_dir: &std::path::Path,
    ) -> Result<crate::sync::SyncPullOutcome> {
        let backend = crate::sync::SyncStore::open(store_dir)?;
        self.sync_pull_backend(&backend)
    }

    pub fn sync_pull_backend(
        &mut self,
        backend: &dyn crate::sync::SyncTransport,
    ) -> Result<crate::sync::SyncPullOutcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        self.flush_writes()?;
        replay_pending_transaction(&self.paths)?;
        let mut state = crate::sync::load_state(&self.paths)?
            .ok_or_else(|| Error::invalid("sync is not enabled; run `flowlist sync init` first"))?;
        let meta = backend.meta()?;
        let store_key = meta.store_id.to_string();
        let cursor = *state.cursors.get(&store_key).unwrap_or(&0);
        let stored = backend.ops_after(cursor)?;
        let mut outcome = crate::sync::SyncPullOutcome {
            store_id: meta.store_id.clone(),
            applied: 0,
            skipped_own: 0,
            skipped_stale: 0,
            conflicts: Vec::new(),
            latest_order: cursor,
            cursor,
        };
        for entry in stored {
            let op = entry.op.clone();
            if op.replica == state.replica {
                outcome.skipped_own += 1;
                state.cursors.insert(store_key.clone(), entry.order);
                outcome.cursor = entry.order;
                crate::sync::save_state(&self.paths, &state)?;
                continue;
            }
            let version = op.version();
            let mut conflict = None;
            match &op.kind {
                crate::sync::SyncOpKind::Snapshot {
                    db: snapshot_db,
                    archive: snapshot_archive,
                } => {
                    let (latest, _) = self.load_latest_locked()?;
                    let latest_runtime = self.reveal_runtime(&latest).unwrap_or(latest);
                    let latest_archive = match persist::load_archive(&self.paths) {
                        Ok((archive, _)) => archive,
                        Err(_) => self.archive.clone(),
                    };
                    if !crate::sync::can_apply_snapshot(&latest_runtime.db, &latest_archive.db) {
                        conflict = Some(format!(
                            "snapshot from {} skipped: the local library is not empty",
                            op.replica
                        ));
                    } else {
                        let mut trial = state.versions.clone();
                        let snapshot_db = snapshot_db.clone();
                        let snapshot_archive = snapshot_archive.clone();
                        let operation = op.clone();
                        let result = self.mutate_locked(
                            |db, archive, _at| {
                                crate::sync::apply_snapshot(
                                    &mut trial,
                                    db,
                                    archive,
                                    &snapshot_db,
                                    snapshot_archive.as_deref(),
                                    &version,
                                );
                                Ok(Outcome::new(format!(
                                    "Sync snapshot from {}",
                                    operation.replica
                                )))
                            },
                            false,
                            false,
                        );
                        match result {
                            Ok(_) => {
                                state.versions = trial;
                                state.lamport = state.lamport.max(op.lamport);
                                outcome.applied += 1;
                            }
                            Err(error) => {
                                conflict =
                                    Some(format!("snapshot from {} skipped: {error}", op.replica));
                            }
                        }
                    }
                }
                crate::sync::SyncOpKind::Changes { changes } => {
                    if !crate::sync::changes_would_apply(&state.versions, changes, &version) {
                        outcome.skipped_stale += 1;
                        state.lamport = state.lamport.max(op.lamport);
                    } else {
                        let mut trial = state.versions.clone();
                        let changes = changes.clone();
                        let operation = op.clone();
                        let result = self.mutate_locked(
                            |db, archive, _at| {
                                crate::sync::apply_changes(
                                    &mut trial, db, archive, &changes, &version,
                                );
                                Ok(Outcome::new(format!("Sync from {}", operation.replica)))
                            },
                            false,
                            false,
                        );
                        match result {
                            Ok(_) => {
                                state.versions = trial;
                                state.lamport = state.lamport.max(op.lamport);
                                outcome.applied += 1;
                            }
                            Err(error) => {
                                conflict = Some(format!(
                                    "operation {}:{} skipped: {error}",
                                    op.replica, op.seq
                                ));
                                state.lamport = state.lamport.max(op.lamport);
                            }
                        }
                    }
                }
            }
            if let Some(message) = conflict {
                outcome.conflicts.push(message);
            }
            state.cursors.insert(store_key.clone(), entry.order);
            outcome.cursor = entry.order;
            crate::sync::save_state(&self.paths, &state)?;
        }
        crate::sync::save_state(&self.paths, &state)?;
        backend.ack(&state.replica, outcome.cursor)?;
        outcome.latest_order = backend.status()?.latest_order.max(outcome.cursor);
        Ok(outcome)
    }

    pub fn sync_run(&mut self, store_dir: &std::path::Path) -> Result<crate::sync::SyncRunOutcome> {
        let backend = crate::sync::SyncStore::open(store_dir)?;
        self.sync_run_backend(&backend)
    }

    pub fn sync_run_backend(
        &mut self,
        backend: &dyn crate::sync::SyncTransport,
    ) -> Result<crate::sync::SyncRunOutcome> {
        let pull = self.sync_pull_backend(backend)?;
        let push = self.sync_push_backend(backend)?;
        Ok(crate::sync::SyncRunOutcome { pull, push })
    }

    pub fn sync_compact(&mut self) -> Result<crate::sync::SyncCompactOutcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        self.flush_writes()?;
        replay_pending_transaction(&self.paths)?;
        crate::sync::compact_local(&self.paths)
    }

    /// Compact a sync store to one baseline snapshot. The caller must already
    /// have pulled/pushed this library to the store's latest order.
    pub fn sync_compact_store_backend(
        &mut self,
        backend: &dyn crate::sync::SyncTransport,
    ) -> Result<crate::sync::SyncStoreCompactOutcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        self.flush_writes()?;
        replay_pending_transaction(&self.paths)?;
        let state = crate::sync::load_state(&self.paths)?
            .ok_or_else(|| Error::invalid("sync is not enabled; run `flowlist sync init` first"))?;
        let meta = backend.meta()?;
        let store_key = meta.store_id.to_string();
        let status = backend.status()?;
        let cursor = *state.cursors.get(&store_key).unwrap_or(&0);
        if cursor < status.latest_order {
            return Err(Error::invalid(
                "pull to the latest store order before compacting the store",
            ));
        }
        let (disk, _) = self.load_latest_locked()?;
        let runtime = self.reveal_runtime(&disk).unwrap_or(disk);
        let archive = match persist::load_archive(&self.paths) {
            Ok((archive, _)) => archive,
            Err(_) => self.archive.clone(),
        };
        let (snapshot_db, snapshot_archive) = crate::sync::snapshot_parts(&runtime.db, &archive.db);
        let snapshot = crate::sync::SyncOp {
            replica: state.replica.clone(),
            seq: 0,
            lamport: state.lamport.max(1),
            at: now(),
            kind: crate::sync::SyncOpKind::Snapshot {
                db: Box::new(snapshot_db),
                archive: snapshot_archive.map(Box::new),
            },
        };
        backend.compact_store(snapshot)
    }

    pub fn revision(&self) -> u64 {
        self.data.revision
    }

    pub fn warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    pub fn clear_warning(&mut self) {
        self.warning = None;
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Resolve old ULID-bearing history labels against the snapshots, so the
    /// log and the GUI undo menu agree.
    pub fn history_label(&self, label: &str) -> String {
        self.humanize_history_label(label)
    }

    pub fn undo_label(&self) -> Option<String> {
        self.history
            .label_for_undo()
            .map(|label| format!("Undo {}", self.humanize_history_label(label)))
    }

    pub fn redo_label(&self) -> Option<String> {
        self.history
            .label_for_redo()
            .map(|label| format!("Redo {}", self.humanize_history_label(label)))
    }

    /// Older history entries were written with raw ULIDs. Resolve what we can
    /// against the current and neighbouring snapshots so the undo menu keeps
    /// showing names even for work done before the labels changed.
    fn humanize_history_label(&self, label: &str) -> String {
        let mut candidates: Vec<(String, String)> = Vec::new();
        let mut collect = |db: &Db| {
            for (id, task) in &db.tasks {
                candidates.push((id.to_string(), task.title.clone()));
            }
            for (id, project) in &db.projects {
                candidates.push((id.to_string(), project.name.clone()));
            }
            for (id, folder) in &db.folders {
                candidates.push((id.to_string(), folder.name.clone()));
            }
            for (id, tag) in &db.tags {
                candidates.push((id.to_string(), tag.name.clone()));
            }
            for (id, perspective) in &db.perspectives {
                candidates.push((id.to_string(), perspective.name.clone()));
            }
        };
        collect(&self.data.db);
        if let Some(entry) = self
            .history
            .cursor
            .checked_sub(1)
            .and_then(|index| self.history.entries.get(index))
        {
            collect(&entry.state);
        }
        if let Some(entry) = self.history.entries.get(self.history.cursor + 1) {
            collect(&entry.state);
        }

        let mut text = label.to_string();
        for (id, name) in candidates {
            if text.contains(&id) {
                text = text.replace(&id, &format!("“{name}”"));
            }
        }
        // Drop any id that no snapshot can name, rather than showing a ULID.
        text.split_whitespace()
            .filter(|token| !is_ulid_token(token))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Reload from disk when another process has written. Returns whether the
    /// in-memory snapshot changed.
    pub fn reload_if_changed(&mut self) -> Result<bool> {
        self.flush_writes()?;
        if self.paths.transaction().exists() {
            let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
            replay_pending_transaction(&self.paths)?;
        }
        let current = mtime(&self.paths.data());
        if current.is_some() && current == self.last_mtime {
            return Ok(false);
        }
        let (data, warning) = match persist::load_data(&self.paths) {
            Ok(pair) => pair,
            Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        if data.revision == self.data.revision {
            self.last_mtime = current;
            return Ok(false);
        }
        if let Err(problem) = data.db.validate() {
            return Err(Error::Corrupt(format!(
                "library changed on disk but is invalid: {problem}"
            )));
        }
        let mut data = data;
        if warning.is_some() {
            data.recovered_from = warning.clone();
        }
        let (mut archive, archive_warning) = match persist::load_archive(&self.paths) {
            Ok((archive, warning)) => (archive, warning),
            Err(_) => (
                (!self.archive.is_empty())
                    .then(|| self.archive.clone())
                    .unwrap_or_default(),
                None,
            ),
        };
        if let Some(bundled) = data.archive.take() {
            archive = bundled;
            archive.schema_version = crate::archive::ARCHIVE_SCHEMA_VERSION;
        }
        let runtime = match self.reveal_runtime(&data) {
            Ok(runtime) => runtime,
            Err(_) => {
                self.vault_key = None;
                data.clone()
            }
        };
        self.history = persist::load_history(
            &self.paths,
            &data.db,
            (!archive.is_empty()).then_some(&archive),
            data.revision,
        );
        let mut ledger = persist::load_ledger(&self.paths);
        ledger.ensure_bootstrapped(&runtime.db);
        self.archive = archive;
        self.data = runtime;
        self.ledger = ledger;
        self.last_mtime = current;
        self.warning = joined_warning(
            warning,
            archive_warning.map(|message| format!("Compacted archive: {message}")),
        );
        Ok(true)
    }

    pub fn execute(&mut self, command: Command) -> Result<Outcome> {
        match command {
            Command::CompactArchive { projects, tasks } => {
                return self.mutate_inner(
                    |db, archive, at| crate::archive::compact(db, archive, &projects, &tasks, at),
                    false,
                    true,
                );
            }
            Command::RestoreArchive { projects, tasks } => {
                return self.mutate_inner(
                    |db, archive, at| crate::archive::restore(db, archive, &projects, &tasks, at),
                    false,
                    true,
                );
            }
            Command::DeleteArchive { projects, tasks } => {
                return self.mutate_inner(
                    |_db, archive, _at| crate::archive::delete(archive, &projects, &tasks),
                    false,
                    true,
                );
            }
            command => {
                let replace = matches!(
                    &command,
                    Command::Import {
                        mode: crate::command::ImportMode::Replace,
                        ..
                    }
                );
                if replace {
                    let clear_vault = self.data.vault.is_some();
                    return self.mutate_inner(
                        |db, archive, at| {
                            *archive = ArchiveDb::default();
                            command.apply(db, at)
                        },
                        clear_vault,
                        true,
                    );
                }
                self.mutate(|db, at| command.apply(db, at))
            }
        }
    }

    /// Replace the whole library with a parsed JSON file, including an
    /// encrypted vault and any bundled compacted archive.
    pub fn import_data_file(&mut self, mut file: DataFile) -> Result<Outcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        file.db.validate()?;
        if file.db.tasks.is_empty()
            && file.db.projects.is_empty()
            && file.db.folders.is_empty()
            && file.db.tags.is_empty()
            && file.db.perspectives.is_empty()
            && file.db.locked.is_empty()
        {
            return Err(Error::Import(
                "not a Flowlist library: no importable items".to_string(),
            ));
        }
        let mut archive = file.archive.take().unwrap_or_default();
        archive.schema_version = crate::archive::ARCHIVE_SCHEMA_VERSION;
        archive.updated_at = now();
        file.schema_version = SCHEMA_VERSION;
        file.revision = disk.revision.saturating_add(1);
        file.updated_at = now();
        let history = HistoryFile::from_snapshot_with_archive(
            "Imported library",
            file.db.clone(),
            file.vault.clone(),
            (!archive.is_empty()).then(|| archive.clone()),
            file.revision,
        );
        persist::save_data_clean(&self.paths, &file)?;
        persist::save_history_clean(&self.paths, &history)?;
        persist::save_archive_clean(&self.paths, &archive)?;
        let mut ledger = LedgerFile::default();
        ledger.ensure_bootstrapped(&file.db);
        persist::save_ledger(&self.paths, &ledger)?;
        persist::remove_archive_backups(&self.paths);
        persist::scrub_plaintext_copies(&self.paths);
        self.vault_key = None;
        self.data = file;
        self.archive = archive;
        self.history = history;
        self.ledger = ledger;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(Outcome {
            label: "Import library".to_string(),
            message: Some(if self.data.vault.is_some() {
                "Library imported with a locked vault; unlock it with the original passphrase"
                    .to_string()
            } else {
                "Library imported".to_string()
            }),
            ..Outcome::default()
        })
    }

    /// Replace the library with a synced peer snapshot. Unlike an import this
    /// accepts an empty library and starts a fresh undo history at the synced
    /// state, so a pull from the Mac does not become something to undo.
    /// A vault with no locked items is kept as-is so setting up the vault does
    /// not stop Mac sync; a vault that actually hides locked items still stays
    /// local and pauses sync until the lock is removed.
    pub fn replace_synced(&mut self, db: Db) -> Result<Outcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        let vault = disk.vault.clone();
        if vault.is_some() && !disk.db.locked.is_empty() {
            return Err(Error::invalid(
                "Unlock the vault and remove its lock on this phone before syncing with a Mac.",
            ));
        }
        let keep_unlocked = vault.is_some() && self.vault_key.is_some();
        db.validate()?;
        let revision = disk.revision.saturating_add(1);
        let data = DataFile {
            schema_version: SCHEMA_VERSION,
            revision,
            updated_at: now(),
            db: db.clone(),
            vault: vault.clone(),
            recovered_from: None,
            archive: None,
        };
        let archive = ArchiveFile::new();
        let history = HistoryFile::from_snapshot("Synced with Mac", db.clone(), vault, revision);
        let mut ledger = LedgerFile::default();
        ledger.ensure_bootstrapped(&db);
        persist::save_data_clean(&self.paths, &data)?;
        persist::save_history_clean(&self.paths, &history)?;
        persist::save_archive_clean(&self.paths, &archive)?;
        persist::save_ledger(&self.paths, &ledger)?;
        persist::remove_archive_backups(&self.paths);
        if !keep_unlocked {
            self.vault_key = None;
        }
        self.data = data;
        self.archive = archive;
        self.history = history;
        self.ledger = ledger;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = warning;
        Ok(Outcome {
            label: "Synced with Mac".to_string(),
            ..Outcome::default()
        })
    }

    pub fn undo(&mut self) -> Result<Outcome> {
        self.time_travel(Travel::Undo)
    }

    pub fn redo(&mut self) -> Result<Outcome> {
        self.time_travel(Travel::Redo)
    }

    fn mutate<F>(&mut self, apply: F) -> Result<Outcome>
    where
        F: FnOnce(&mut Db, DateTime<Utc>) -> Result<Outcome>,
    {
        self.mutate_inner(|db, _archive, at| apply(db, at), false, true)
    }

    fn mutate_inner<F>(&mut self, apply: F, clear_vault: bool, record_sync: bool) -> Result<Outcome>
    where
        F: FnOnce(&mut Db, &mut ArchiveDb, DateTime<Utc>) -> Result<Outcome>,
    {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        self.mutate_locked(apply, clear_vault, record_sync)
    }

    fn mutate_locked<F>(
        &mut self,
        apply: F,
        clear_vault: bool,
        record_sync: bool,
    ) -> Result<Outcome>
    where
        F: FnOnce(&mut Db, &mut ArchiveDb, DateTime<Utc>) -> Result<Outcome>,
    {
        let (disk, warning) = self.load_latest_locked()?;
        let mut archive = match persist::load_archive(&self.paths) {
            Ok((archive, _)) => archive,
            Err(_) => self.archive.clone(),
        };
        let archive_before = archive.clone();
        let mut history =
            if disk.revision == self.data.revision && self.history.current() == Some(&disk.db) {
                self.history.clone()
            } else {
                let mut loaded = persist::load_history(
                    &self.paths,
                    &disk.db,
                    (!archive.is_empty()).then_some(&archive),
                    disk.revision,
                );
                if loaded.current() != Some(&disk.db) {
                    loaded = HistoryFile::from_snapshot_with_archive(
                        "Initial state",
                        disk.db.clone(),
                        disk.vault.clone(),
                        (!archive.is_empty()).then(|| archive.clone()),
                        disk.revision,
                    );
                }
                loaded
            };
        let mut runtime = self.reveal_runtime(&disk)?;
        if warning.is_some() {
            runtime.recovered_from = warning.clone();
        }
        let sync_active = record_sync && crate::sync::enabled(&self.paths);
        let before_sync_db = sync_active.then(|| runtime.db.clone());
        let at = now();
        let mut label_terms = if self.vault_key.is_some() {
            vault_lock::locked_label_terms(&runtime.db)
        } else {
            std::collections::BTreeSet::new()
        };
        let hooks_present = crate::hooks::has_hooks(&self.paths.root);
        let before_tasks = runtime.db.tasks.clone();
        let before_boards = runtime.db.boards.clone();
        let mut ledger = persist::load_ledger(&self.paths);
        ledger.ensure_bootstrapped(&disk.db);
        ledger.ensure_board_events(&runtime.db);
        let outcome = apply(&mut runtime.db, &mut archive.db, at)?;
        if hooks_present {
            crate::hooks::after_mutation(
                &self.paths.root,
                &mut runtime.db,
                &before_tasks,
                &outcome,
                at,
            )?;
        }
        if self.vault_key.is_some() {
            label_terms.extend(vault_lock::locked_label_terms(&runtime.db));
        }
        let persisted_label = vault_lock::sanitize_label(&outcome.label, &label_terms);
        if clear_vault {
            runtime.db.locked.clear();
            runtime.vault = None;
            archive = ArchiveFile::new();
        }
        runtime.db.touch();
        runtime.db.validate()?;
        runtime.revision = disk.revision.saturating_add(1);
        runtime.updated_at = now();
        let archive_changed = archive != archive_before;
        if archive_changed {
            archive.updated_at = now();
        }
        let sealed = Self::seal_with_key(
            &runtime,
            if clear_vault {
                None
            } else {
                self.vault_key.as_ref()
            },
        )?;
        sealed.db.validate()?;
        // Keep the human-friendly label for the caller, but never persist
        // private titles or ids in the plain-text history/journal labels.
        push_history(
            &mut history,
            persisted_label.clone(),
            runtime.revision,
            sealed.db.clone(),
            sealed.vault.clone(),
            (!archive.is_empty()).then(|| archive.clone()),
        );
        let mut events =
            crate::ledger::diff_events(&before_tasks, &runtime.db.tasks, at, runtime.revision);
        events.extend(crate::ledger::diff_board_events(
            &before_boards,
            &runtime.db.boards,
            at,
            runtime.revision,
        ));
        events.sort_by_key(|event| event.at);
        ledger.append(events);

        let journal_warning = self.write_persisted(
            &sealed,
            &history,
            archive_changed.then_some(&archive),
            &ledger,
            persisted_label,
        )?;
        let sync_warning = before_sync_db.as_ref().and_then(|before| {
            crate::sync::record_changes(
                &self.paths,
                before,
                &runtime.db,
                Some(&archive_before.db),
                Some(&archive.db),
            )
            .err()
            .map(|error| format!("sync log: {error}"))
        });

        runtime.vault = sealed.vault;
        self.data = runtime;
        self.archive = archive;
        if clear_vault {
            self.vault_key = None;
        }
        self.history = history;
        self.ledger = ledger;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = joined_warning(warning, joined_warning(journal_warning, sync_warning));
        Ok(outcome)
    }

    fn time_travel(&mut self, direction: Travel) -> Result<Outcome> {
        let _guard = StoreGuard::acquire(&self.paths.lock(), LOCK_TIMEOUT)?;
        let (disk, warning) = self.load_latest_locked()?;
        let (disk_archive, _) = match persist::load_archive(&self.paths) {
            Ok((archive, warning)) => (archive, warning),
            Err(_) => (self.archive.clone(), None),
        };
        let mut history = persist::load_history(
            &self.paths,
            &disk.db,
            (!disk_archive.is_empty()).then_some(&disk_archive),
            disk.revision,
        );
        if history.current() != Some(&disk.db) {
            history = HistoryFile::from_snapshot_with_archive(
                "Initial state",
                disk.db.clone(),
                disk.vault.clone(),
                (!disk_archive.is_empty()).then(|| disk_archive.clone()),
                disk.revision,
            );
        }

        let (label, target_index) = match direction {
            Travel::Undo => {
                if !history.can_undo() {
                    return Err(Error::invalid("nothing to undo"));
                }
                let label = history.label_for_undo().unwrap_or("change").to_string();
                history.cursor -= 1;
                (label, history.cursor)
            }
            Travel::Redo => {
                if !history.can_redo() {
                    return Err(Error::invalid("nothing to redo"));
                }
                let label = history.label_for_redo().unwrap_or("change").to_string();
                history.cursor += 1;
                (label, history.cursor)
            }
        };

        let Some(entry) = history.entries.get(target_index).cloned() else {
            return Err(Error::invalid("history is empty"));
        };
        entry.state.validate()?;
        let mut data = disk.clone();
        data.db = entry.state;
        data.vault = entry.vault;
        if warning.is_some() {
            data.recovered_from = warning.clone();
        }
        data.revision = disk.revision.saturating_add(1);
        data.updated_at = now();
        let mut target_archive = entry.archive.unwrap_or_default();
        target_archive.schema_version = crate::archive::ARCHIVE_SCHEMA_VERSION;
        if target_archive != disk_archive {
            target_archive.updated_at = now();
        }
        let before_travel_db = if crate::sync::enabled(&self.paths) {
            self.reveal_runtime(&disk).ok().map(|runtime| runtime.db)
        } else {
            None
        };
        let runtime = self.reveal_runtime(&data)?;
        let mut ledger = persist::load_ledger(&self.paths);
        ledger.ensure_bootstrapped(&disk.db);
        ledger.ensure_board_events(&disk.db);
        let at = now();
        let mut events =
            crate::ledger::diff_events(&disk.db.tasks, &data.db.tasks, at, data.revision);
        events.extend(crate::ledger::diff_board_events(
            &disk.db.boards,
            &data.db.boards,
            at,
            data.revision,
        ));
        events.sort_by_key(|event| event.at);
        ledger.append(events);

        let journal_warning = self.write_persisted(
            &data,
            &history,
            Some(&target_archive),
            &ledger,
            format!(
                "{} {label}",
                match direction {
                    Travel::Undo => "Undo",
                    Travel::Redo => "Redo",
                }
            ),
        )?;
        let sync_warning = before_travel_db.as_ref().and_then(|before| {
            crate::sync::record_changes(
                &self.paths,
                before,
                &runtime.db,
                Some(&disk_archive.db),
                Some(&target_archive.db),
            )
            .err()
            .map(|error| format!("sync log: {error}"))
        });

        self.data = runtime;
        self.archive = target_archive;
        self.history = history;
        self.ledger = ledger;
        self.last_mtime = mtime(&self.paths.data());
        self.warning = joined_warning(warning, joined_warning(journal_warning, sync_warning));
        Ok(Outcome {
            label: format!(
                "{} {label}",
                match direction {
                    Travel::Undo => "Undo",
                    Travel::Redo => "Redo",
                }
            ),
            ..Outcome::default()
        })
    }

    pub fn set_defer_writes(&mut self, defer: bool) {
        self.defer_writes = defer;
    }

    pub fn flush_writes(&self) -> Result<()> {
        let handle = self
            .pending_write
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        if let Some(handle) = handle {
            match handle.join() {
                Ok(result) => result?,
                Err(_) => return Err(Error::invalid("background save failed")),
            }
        }
        Ok(())
    }

    fn defer_write<F>(&self, write: F) -> Result<()>
    where
        F: FnOnce() -> Result<()> + Send + 'static,
    {
        self.flush_writes()?;
        let handle = std::thread::spawn(write);
        let mut guard = self
            .pending_write
            .lock()
            .map_err(|_| Error::invalid("save lock poisoned"))?;
        *guard = Some(handle);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn write_persisted(
        &self,
        data: &DataFile,
        history: &HistoryFile,
        archive: Option<&ArchiveFile>,
        ledger: &LedgerFile,
        journal_label: String,
    ) -> Result<Option<String>> {
        let transaction = persist::TransactionFile {
            schema_version: persist::SCHEMA_VERSION,
            data: data.clone(),
            history: None,
            archive: archive.cloned(),
            ledger: Some(ledger.clone()),
        };
        if self.defer_writes {
            let history_plan = persist::prepare_history(&self.paths, history)?;
            let paths = self.paths.clone();
            let data_write = data.clone();
            let archive_write = archive.cloned();
            let ledger_write = ledger.clone();
            let journal_entry = persist::JournalEntry {
                revision: data.revision,
                at: data.updated_at,
                label: journal_label,
            };
            self.defer_write(move || {
                persist::save_transaction(&paths, &transaction)?;
                persist::save_data(&paths, &data_write)?;
                history_plan.write()?;
                if let Some(archive) = &archive_write {
                    persist::save_archive(&paths, archive)?;
                }
                persist::save_ledger(&paths, &ledger_write)?;
                let _ = persist::clear_transaction(&paths);
                let _ = persist::append_journal(&paths, &journal_entry);
                Ok(())
            })?;
            return Ok(None);
        }
        persist::save_transaction(&self.paths, &transaction)?;
        persist::save_data(&self.paths, data)?;
        persist::save_history(&self.paths, history)?;
        if let Some(archive) = archive {
            persist::save_archive(&self.paths, archive)?;
        }
        persist::save_ledger(&self.paths, ledger)?;
        let _ = persist::clear_transaction(&self.paths);
        let journal_warning = persist::append_journal(
            &self.paths,
            &persist::JournalEntry {
                revision: data.revision,
                at: data.updated_at,
                label: journal_label,
            },
        )
        .err()
        .map(|error| format!("change journal could not be written: {error}"));
        Ok(journal_warning)
    }

    fn load_latest_locked(&self) -> Result<(DataFile, Option<String>)> {
        self.flush_writes()?;
        replay_pending_transaction(&self.paths)?;
        match persist::load_data(&self.paths) {
            Ok(pair) => Ok(pair),
            Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok((self.data.clone(), None))
            }
            Err(error) => Err(error),
        }
    }

    /// Compose the current database with disk state without persisting. Used
    /// by read-only commands that still want a fresh view.
    pub fn refresh(&mut self) -> Result<()> {
        self.reload_if_changed().map(|_| ())
    }

    pub fn write_session<T: serde::Serialize>(&self, value: &T) -> Result<()> {
        persist::atomic::write_json(&self.paths.session(), value)
    }

    pub fn read_session<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        persist::atomic::read_json(&self.paths.session()).ok()
    }
}

enum Travel {
    Undo,
    Redo,
}

fn push_history(
    history: &mut HistoryFile,
    label: String,
    revision: u64,
    state: Db,
    vault: Option<Vault>,
    archive: Option<ArchiveFile>,
) {
    history.entries.truncate(history.cursor + 1);
    history.entries.push(HistoryEntry {
        label,
        at: now(),
        revision,
        state,
        vault,
        archive,
    });
    history.cursor = history.entries.len() - 1;
    if history.entries.len() > HISTORY_LIMIT {
        let remove = history.entries.len() - HISTORY_LIMIT;
        history.entries.drain(0..remove);
        history.cursor = history.cursor.saturating_sub(remove);
    }
}

fn joined_warning(first: Option<String>, second: Option<String>) -> Option<String> {
    match (first, second) {
        (Some(first), Some(second)) => Some(format!("{first} {second}")),
        (Some(first), None) => Some(first),
        (None, Some(second)) => Some(second),
        (None, None) => None,
    }
}

fn replay_pending_transaction(paths: &DataPaths) -> Result<Option<String>> {
    let Some(transaction) = persist::load_transaction(paths)? else {
        return Ok(None);
    };
    transaction.data.db.validate()?;
    if let Some(history) = &transaction.history
        && history.current() != Some(&transaction.data.db)
    {
        return Err(Error::Corrupt(
            "pending save has data and history that do not match".to_string(),
        ));
    }
    persist::apply_transaction(paths, &transaction)?;
    let _ = persist::append_journal(
        paths,
        &persist::JournalEntry {
            revision: transaction.data.revision,
            at: now(),
            label: "Completed interrupted save".to_string(),
        },
    );
    Ok(Some("Completed an interrupted save".to_string()))
}

fn mtime(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
}

/// ULIDs are 26 Crockford-base32 characters. History labels used to embed
/// them directly; this recognizes the token so it can be hidden when no
/// snapshot can supply a name.
fn is_ulid_token(token: &str) -> bool {
    token.len() == 26
        && token
            .chars()
            .all(|ch| ch.is_ascii_digit() || ('A'..='Z').contains(&ch))
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = self.flush_writes();
        if crate::hooks::has_hooks(&self.paths.root) {
            crate::hooks::run_exit(&self.paths.root);
        }
    }
}
