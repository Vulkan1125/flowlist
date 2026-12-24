//! Locking and unlocking folders and projects.
//!
//! While locked, the clear `Db` contains no records for a locked subtree: only
//! a `Locked` container placeholder and its position in the parent order list.
//! Everything else lives in the encrypted vault payload.

use std::collections::BTreeSet;

use crate::db::Db;
use crate::error::{Error, Result};
use crate::ids::{ContainerId, FolderId, ProjectId, TagId, TaskId};
use crate::model::{Folder, Project};
use crate::vault::VaultPayload;

/// The top-level locked containers that are present as real records in `db`.
/// A locked folder containing other locked items covers them, so nested
/// entries in `db.locked` are normalized away when locking.
pub fn locked_root_ids(db: &Db) -> Vec<ContainerId> {
    let mut roots = Vec::new();
    for container in &db.locked {
        if roots.contains(container) {
            continue;
        }
        if let ContainerId::Project(id) = container {
            if db.projects.get(id).is_some_and(|project| {
                project
                    .folder
                    .as_ref()
                    .is_some_and(|folder| folder_under_locked_folder(db, folder, &db.locked))
            }) {
                continue;
            }
        }
        if let ContainerId::Folder(id) = container {
            if let Some(folder) = db.folders.get(id) {
                if folder
                    .parent
                    .as_ref()
                    .is_some_and(|parent| folder_under_locked_folder(db, parent, &db.locked))
                {
                    continue;
                }
            }
        }
        roots.push(container.clone());
    }
    roots
}

fn folder_under_locked_folder(db: &Db, folder: &FolderId, locked: &[ContainerId]) -> bool {
    let mut current = Some(folder.clone());
    let mut guard = 0;
    while let Some(id) = current {
        guard += 1;
        if guard > 128 {
            break;
        }
        if locked.contains(&ContainerId::Folder(id.clone())) {
            return true;
        }
        current = db.folders.get(&id).and_then(|folder| folder.parent.clone());
    }
    false
}

/// True when a folder is inside a locked folder (including itself).
pub fn folder_is_locked(db: &Db, folder: &FolderId) -> bool {
    folder_under_locked_folder(db, folder, &db.locked)
}

/// True when a project is locked directly or through its folder.
pub fn project_is_locked(db: &Db, project: &ProjectId) -> bool {
    if db.locked.contains(&ContainerId::Project(project.clone())) {
        return true;
    }
    db.projects
        .get(project)
        .and_then(|project| project.folder.as_ref())
        .is_some_and(|folder| folder_under_locked_folder(db, folder, &db.locked))
}

/// True when a task belongs to a locked project or a locked folder.
pub fn task_is_locked(db: &Db, task: &TaskId) -> bool {
    if db.locked.is_empty() {
        return false;
    }
    match db.effective_project(task) {
        Some(project) => project_is_locked(db, &project),
        None => db
            .tasks
            .get(task)
            .and_then(|task| task.project.as_ref())
            .is_some_and(|project| project_is_locked(db, project)),
    }
}

/// Add a container to the locked set, dropping any descendants that it now
/// covers. Callers must have the full records available (unlocked session).
pub fn mark_locked(db: &mut Db, container: ContainerId) -> Result<()> {
    match &container {
        ContainerId::Folder(id) => {
            if db.folders.get(id).is_none() {
                return Err(Error::invalid("That folder is already locked or missing"));
            }
            let descendants = db.folder_containers(id);
            db.locked
                .retain(|entry| entry != &container && !descendants.contains(entry));
            db.locked.push(container);
        }
        ContainerId::Project(id) => {
            if db.projects.get(id).is_none() {
                return Err(Error::invalid("That project is already locked or missing"));
            }
            db.locked.retain(|entry| entry != &container);
            db.locked.push(container);
        }
    }
    Ok(())
}

/// Split a runtime database into the clear placeholder database and the
/// encrypted vault payload. Records not present in `db` (an already-locked
/// session) are simply left alone.
pub fn extract_locked(db: &Db) -> Result<(Db, VaultPayload)> {
    let mut clear = db.clone();
    let roots = locked_root_ids(db);
    clear.locked = roots.clone();
    let mut payload = VaultPayload::default();

    for root in &roots {
        match root {
            ContainerId::Folder(id) => {
                let Some(folder) = db.folders.get(id).cloned() else {
                    continue;
                };
                collect_folder(db, &folder, &mut payload, &mut clear);
                clear.folders.remove(id);
            }
            ContainerId::Project(id) => {
                let Some(project) = db.projects.get(id).cloned() else {
                    continue;
                };
                collect_project(db, &project, &mut payload, &mut clear);
                clear.projects.remove(id);
            }
        }
    }

    // Move tags that only locked items reference into the vault. Clear tasks,
    // projects and settings keep their tags visible; everything in an
    // exclusively locked tag subtree moves with the vault.
    let mut required: BTreeSet<TagId> = BTreeSet::new();
    for task in clear.tasks.values() {
        required.extend(task.tags.iter().cloned());
    }
    for project in clear.projects.values() {
        required.extend(project.tags.iter().cloned());
    }
    if let Some(tag) = &clear.settings.home_tag {
        required.insert(tag.clone());
    }
    if let Some(tag) = &clear.settings.forecast_tag {
        required.insert(tag.clone());
    }
    let mut queue: Vec<TagId> = required.iter().cloned().collect();
    while let Some(id) = queue.pop() {
        if let Some(parent) = clear.tags.get(&id).and_then(|tag| tag.parent.clone()) {
            if required.insert(parent.clone()) {
                queue.push(parent);
            }
        }
    }
    let mut locked_tags: BTreeSet<TagId> = BTreeSet::new();
    let referenced_by_payload: BTreeSet<TagId> = payload
        .tasks
        .values()
        .flat_map(|task| task.tags.iter().cloned())
        .chain(
            payload
                .projects
                .values()
                .flat_map(|project| project.tags.iter().cloned()),
        )
        .collect();
    for tag_id in referenced_by_payload {
        if required.contains(&tag_id) {
            continue;
        }
        // Climb to the topmost ancestor that clear work does not reference,
        // then move that whole subtree into the vault. If an ancestor were
        // referenced by clear work it would already be in `required`.
        let mut top = tag_id.clone();
        let mut guard = 0;
        while guard < 64 {
            guard += 1;
            let Some(parent) = clear.tags.get(&top).and_then(|tag| tag.parent.clone()) else {
                break;
            };
            if required.contains(&parent) {
                break;
            }
            top = parent;
        }
        let mut stack = vec![top];
        while let Some(id) = stack.pop() {
            if required.contains(&id) || !locked_tags.insert(id.clone()) {
                continue;
            }
            if let Some(tag) = clear.tags.get(&id) {
                stack.extend(tag.child_order.iter().cloned());
            }
        }
    }
    for id in &locked_tags {
        if let Some(tag) = clear.tags.remove(id) {
            payload.tags.insert(id.clone(), tag);
        }
    }
    if !locked_tags.is_empty() {
        clear.tag_roots.retain(|id| !locked_tags.contains(id));
        for tag in clear.tags.values_mut() {
            tag.child_order.retain(|id| !locked_tags.contains(id));
        }
    }

    // Board placements for locked tasks move into the vault too, so clear
    // snapshots never reveal which board columns hidden cards occupy.
    let locked_tasks: Vec<TaskId> = payload.tasks.keys().cloned().collect();
    if !locked_tasks.is_empty() {
        for board in clear.boards.values_mut() {
            for task_id in &locked_tasks {
                if let Some(placement) = board.placements.remove(task_id) {
                    payload
                        .board_placements
                        .entry(task_id.clone())
                        .or_default()
                        .insert(board.id.clone(), placement);
                }
            }
        }
    }

    clear.validate()?;
    Ok((clear, payload))
}

fn collect_project(db: &Db, project: &Project, payload: &mut VaultPayload, clear: &mut Db) {
    payload.projects.insert(project.id.clone(), project.clone());
    for task_id in &project.task_order {
        collect_task(db, task_id, payload, clear);
    }
    for heading in &project.headings {
        let _ = heading;
    }
}

fn collect_task(db: &Db, task_id: &TaskId, payload: &mut VaultPayload, clear: &mut Db) {
    let Some(task) = db.tasks.get(task_id).cloned() else {
        return;
    };
    if payload.tasks.contains_key(task_id) {
        return;
    }
    payload.tasks.insert(task_id.clone(), task.clone());
    clear.tasks.remove(task_id);
    for child in &task.child_order {
        collect_task(db, child, payload, clear);
    }
}

fn collect_folder(db: &Db, folder: &Folder, payload: &mut VaultPayload, clear: &mut Db) {
    if payload.folders.contains_key(&folder.id) {
        return;
    }
    payload.folders.insert(folder.id.clone(), folder.clone());
    for child in &folder.child_order {
        match child {
            ContainerId::Folder(id) => {
                if let Some(child_folder) = db.folders.get(id) {
                    collect_folder(db, child_folder, payload, clear);
                    clear.folders.remove(id);
                }
            }
            ContainerId::Project(id) => {
                if let Some(project) = db.projects.get(id) {
                    collect_project(db, project, payload, clear);
                    clear.projects.remove(id);
                }
            }
        }
    }
}

/// Merge a decrypted vault payload back into the clear database while
/// keeping `db.locked` as the list of locked roots for the UI's lock badges.
pub fn merge_vault(db: &Db, payload: &VaultPayload) -> Result<Db> {
    let mut merged = db.clone();
    for (id, folder) in &payload.folders {
        merged.folders.insert(id.clone(), folder.clone());
    }
    for (id, project) in &payload.projects {
        merged.projects.insert(id.clone(), project.clone());
    }
    for (id, task) in &payload.tasks {
        merged.tasks.insert(id.clone(), task.clone());
    }
    for (id, tag) in &payload.tags {
        merged.tags.insert(id.clone(), tag.clone());
    }
    // Reattach tags that were removed from a clear parent's child_order.
    for (id, tag) in &payload.tags {
        if let Some(parent) = &tag.parent {
            if let Some(parent_tag) = merged.tags.get_mut(parent)
                && !parent_tag.child_order.contains(id)
            {
                parent_tag.child_order.push(id.clone());
            }
        } else if !merged.tag_roots.contains(id) {
            merged.tag_roots.push(id.clone());
        }
    }
    for (task_id, boards) in &payload.board_placements {
        for (board_id, placement) in boards {
            let Some(board) = merged.boards.get_mut(board_id) else {
                continue;
            };
            let mut placement = placement.clone();
            if board.column(&placement.column).is_err() {
                let Some(first) = board.columns.first() else {
                    continue;
                };
                placement.column = first.id.clone();
                placement.previous = None;
            }
            if let Some(previous) = &placement.previous
                && board.column(&previous.column).is_err()
            {
                placement.previous = None;
            }
            board.placements.insert(task_id.clone(), placement);
        }
    }
    Ok(merged)
}

/// Remove locked placeholders from the clear tree (used by reset lock).
pub fn remove_locked_placeholders(db: &mut Db) -> usize {
    let locked = std::mem::take(&mut db.locked);
    if locked.is_empty() {
        return 0;
    }
    let set: BTreeSet<ContainerId> = locked.into_iter().collect();
    let count = set.len();
    db.root.retain(|id| !set.contains(id));
    for folder in db.folders.values_mut() {
        folder.child_order.retain(|id| !set.contains(id));
    }
    count
}

/// True when a clear folder or project has a locked item inside it (or is
/// itself a locked placeholder). Deleting such a parent would orphan the
/// placeholder, so commands refuse until the library is unlocked.
pub fn container_contains_locked(db: &Db, container: &ContainerId) -> bool {
    if db.locked.contains(container) {
        return true;
    }
    match container {
        ContainerId::Project(_) => false,
        ContainerId::Folder(id) => {
            let Some(folder) = db.folders.get(id) else {
                return false;
            };
            folder
                .child_order
                .iter()
                .any(|child| db.locked.contains(child) || container_contains_locked(db, child))
        }
    }
}

/// A copy of the clear database with locked placeholders removed from every
/// order list. Used by network surfaces that should not even see placeholder
/// ids.
pub fn without_locked_placeholders(db: &Db) -> Db {
    let locked: BTreeSet<ContainerId> = db.locked.iter().cloned().collect();
    if locked.is_empty() {
        return db.clone();
    }
    let mut copy = db.clone();
    copy.root.retain(|id| !locked.contains(id));
    for folder in copy.folders.values_mut() {
        folder.child_order.retain(|id| !locked.contains(id));
    }
    copy.locked.clear();
    copy
}

/// Names, titles and tag names that belong to locked items. Used to sanitize
/// persisted history labels and journal entries so editing while unlocked
/// never writes private text into plain-text logs.
pub fn locked_label_terms(db: &Db) -> BTreeSet<String> {
    let mut terms = BTreeSet::new();
    let add_task_subtree = |task_id: &TaskId, terms: &mut BTreeSet<String>| {
        let mut stack = vec![task_id.clone()];
        while let Some(id) = stack.pop() {
            let Some(task) = db.tasks.get(&id) else {
                continue;
            };
            terms.insert(task.title.clone());
            terms.insert(id.to_string());
            for tag in &task.tags {
                if let Some(tag) = db.tags.get(tag) {
                    terms.insert(tag.name.clone());
                }
            }
            stack.extend(task.child_order.iter().cloned());
        }
    };
    let collect_project = |project: &Project, terms: &mut BTreeSet<String>| {
        terms.insert(project.name.clone());
        terms.insert(project.id.to_string());
        for tag in &project.tags {
            if let Some(tag) = db.tags.get(tag) {
                terms.insert(tag.name.clone());
            }
        }
        for task_id in &project.task_order {
            add_task_subtree(task_id, terms);
        }
    };
    let collect_folder = |folder: &Folder, terms: &mut BTreeSet<String>| {
        terms.insert(folder.name.clone());
        terms.insert(folder.id.to_string());
        let mut stack = vec![folder.id.clone()];
        while let Some(id) = stack.pop() {
            let Some(folder) = db.folders.get(&id) else {
                continue;
            };
            for child in &folder.child_order {
                match child {
                    ContainerId::Folder(id) => {
                        if let Some(child_folder) = db.folders.get(id) {
                            terms.insert(child_folder.name.clone());
                            terms.insert(id.to_string());
                            stack.push(id.clone());
                        }
                    }
                    ContainerId::Project(id) => {
                        if let Some(project) = db.projects.get(id) {
                            collect_project(project, terms);
                        }
                    }
                }
            }
        }
    };
    for root in &db.locked {
        match root {
            ContainerId::Folder(id) => {
                if let Some(folder) = db.folders.get(id) {
                    collect_folder(folder, &mut terms);
                }
            }
            ContainerId::Project(id) => {
                if let Some(project) = db.projects.get(id) {
                    collect_project(project, &mut terms);
                }
            }
        }
    }
    terms.retain(|term| term.trim().len() >= 2);
    terms
}

/// Replace any locked title/name in a history or journal label.
pub fn sanitize_label(label: &str, terms: &BTreeSet<String>) -> String {
    if terms.is_empty() {
        return label.to_string();
    }
    let mut out = label.to_string();
    let mut ordered: Vec<&String> = terms.iter().collect();
    ordered.sort_by_key(|term| std::cmp::Reverse(term.len()));
    for term in ordered {
        if !term.is_empty() && out.contains(term.as_str()) {
            out = out.replace(term.as_str(), "locked item");
        }
    }
    out
}

/// Collect every container id in a locked subtree (for labels and tests).
pub fn locked_containers(payload: &VaultPayload) -> BTreeSet<ContainerId> {
    let mut out = BTreeSet::new();
    for id in payload.folders.keys() {
        out.insert(ContainerId::Folder(id.clone()));
    }
    for id in payload.projects.keys() {
        out.insert(ContainerId::Project(id.clone()));
    }
    out
}

/// Project ids inside a locked subtree, used by notifications and exports.
pub fn payload_projects(payload: &VaultPayload) -> Vec<&Project> {
    payload.projects.values().collect()
}
