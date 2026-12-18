//! The compacted archive database.
//!
//! Old archived projects and completed tasks are moved out of the active
//! library into `archive.json`. They keep their records, ordering inside a
//! project and tag snapshots so they can be listed, searched, restored or
//! permanently deleted without touching the working set.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::command::Outcome;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::ids::{ContainerId, ProjectId, TagId, TaskId};
use crate::model::{Project, Tag, Task};
use crate::time::now;

pub const ARCHIVE_SCHEMA_VERSION: u32 = 1;

fn archive_schema() -> u32 {
    ARCHIVE_SCHEMA_VERSION
}

/// The whole compacted archive as stored in `archive.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArchiveFile {
    #[serde(default = "archive_schema")]
    pub schema_version: u32,
    #[serde(default = "now")]
    pub updated_at: DateTime<Utc>,
    #[serde(default)]
    pub db: ArchiveDb,
}

impl Default for ArchiveFile {
    fn default() -> Self {
        Self {
            schema_version: ARCHIVE_SCHEMA_VERSION,
            updated_at: now(),
            db: ArchiveDb::default(),
        }
    }
}

impl ArchiveFile {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.db.is_empty()
    }
}

/// The contents of the compacted archive.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ArchiveDb {
    #[serde(default)]
    pub projects: Vec<ArchivedProject>,
    #[serde(default)]
    pub tasks: Vec<ArchivedTask>,
    /// Tag snapshots used by archived items so names and paths survive even if
    /// the active tag is deleted later.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tags: BTreeMap<TagId, Tag>,
}

/// An archived project together with every task it owned at compaction time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArchivedProject {
    pub archived_at: DateTime<Utc>,
    pub project: Project,
    #[serde(default)]
    pub tasks: Vec<Task>,
    /// Display path of the folder the project was filed in; empty for root.
    #[serde(default)]
    pub folder_path: String,
    #[serde(default)]
    pub tag_names: Vec<String>,
}

/// A completed task compacted out of the active library, with its subtree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArchivedTask {
    pub archived_at: DateTime<Utc>,
    pub task: Task,
    #[serde(default)]
    pub descendants: Vec<Task>,
    /// Human-readable project path snapshot for browsing and searching.
    #[serde(default)]
    pub project_path: Option<String>,
    #[serde(default)]
    pub tag_names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArchiveItem {
    Project(ProjectId),
    Task(TaskId),
}

impl ArchiveItem {
    pub fn id(&self) -> String {
        match self {
            Self::Project(id) => id.to_string(),
            Self::Task(id) => id.to_string(),
        }
    }
}

impl ArchiveDb {
    pub fn is_empty(&self) -> bool {
        self.projects.is_empty() && self.tasks.is_empty()
    }

    pub fn project(&self, id: &ProjectId) -> Option<&ArchivedProject> {
        self.projects.iter().find(|entry| &entry.project.id == id)
    }

    pub fn task(&self, id: &TaskId) -> Option<&ArchivedTask> {
        self.tasks.iter().find(|entry| &entry.task.id == id)
    }

    pub fn resolve_project(&self, spec: &str) -> Result<ProjectId> {
        let matches: Vec<ProjectId> = self
            .projects
            .iter()
            .filter(|entry| entry.project.id.matches_spec(spec))
            .map(|entry| entry.project.id.clone())
            .collect();
        resolve_one(matches, "archived project", spec)
    }

    pub fn resolve_task(&self, spec: &str) -> Result<TaskId> {
        let matches: Vec<TaskId> = self
            .tasks
            .iter()
            .filter(|entry| {
                entry.task.id.matches_spec(spec)
                    || entry
                        .descendants
                        .iter()
                        .any(|task| task.id.matches_spec(spec))
            })
            .map(|entry| entry.task.id.clone())
            .collect();
        resolve_one(matches, "archived task", spec)
    }

    pub fn resolve_item(&self, spec: &str) -> Result<ArchiveItem> {
        let projects: Vec<ProjectId> = self
            .projects
            .iter()
            .filter(|entry| entry.project.id.matches_spec(spec))
            .map(|entry| entry.project.id.clone())
            .collect();
        let tasks: Vec<TaskId> = self
            .tasks
            .iter()
            .filter(|entry| {
                entry.task.id.matches_spec(spec)
                    || entry
                        .descendants
                        .iter()
                        .any(|task| task.id.matches_spec(spec))
            })
            .map(|entry| entry.task.id.clone())
            .collect();
        match projects.len() + tasks.len() {
            0 => Err(Error::not_found("archived item", spec.to_string())),
            1 if projects.len() == 1 => Ok(ArchiveItem::Project(projects[0].clone())),
            1 => Ok(ArchiveItem::Task(tasks[0].clone())),
            count => Err(Error::Ambiguous {
                prefix: spec.to_string(),
                matches: count,
            }),
        }
    }

    /// Search archived projects and completed task entries for a word or
    /// phrase. An empty query matches everything.
    pub fn search(&self, query: &str) -> (Vec<ArchivedProject>, Vec<ArchivedTask>) {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return (self.projects.clone(), self.tasks.clone());
        }
        let project_entries = self
            .projects
            .iter()
            .filter(|entry| project_matches(entry, &needle))
            .cloned()
            .collect();
        let task_entries = self
            .tasks
            .iter()
            .filter(|entry| task_matches(entry, &needle))
            .cloned()
            .collect();
        (project_entries, task_entries)
    }

    pub fn project_progress(entry: &ArchivedProject) -> (usize, usize) {
        let done = entry
            .tasks
            .iter()
            .filter(|task| task.completed && task.trashed_at.is_none())
            .count();
        (done, entry.tasks.len())
    }

    pub fn project_finished_at(entry: &ArchivedProject) -> DateTime<Utc> {
        entry
            .project
            .completed_at
            .or(entry.project.dropped_at)
            .unwrap_or(entry.archived_at)
    }

    pub fn task_finished_at(entry: &ArchivedTask) -> DateTime<Utc> {
        entry.task.completed_at.unwrap_or(entry.archived_at)
    }
}

fn project_matches(entry: &ArchivedProject, needle: &str) -> bool {
    if entry.project.name.to_lowercase().contains(needle)
        || entry.project.notes.to_lowercase().contains(needle)
        || entry.folder_path.to_lowercase().contains(needle)
        || entry
            .tag_names
            .iter()
            .any(|name| name.to_lowercase().contains(needle))
    {
        return true;
    }
    entry.tasks.iter().any(|task| {
        task.title.to_lowercase().contains(needle) || task.notes.to_lowercase().contains(needle)
    })
}

fn task_matches(entry: &ArchivedTask, needle: &str) -> bool {
    if entry.task.title.to_lowercase().contains(needle)
        || entry.task.notes.to_lowercase().contains(needle)
        || entry
            .project_path
            .as_deref()
            .is_some_and(|path| path.to_lowercase().contains(needle))
        || entry
            .tag_names
            .iter()
            .any(|name| name.to_lowercase().contains(needle))
    {
        return true;
    }
    entry.descendants.iter().any(|task| {
        task.title.to_lowercase().contains(needle) || task.notes.to_lowercase().contains(needle)
    })
}

fn resolve_one<T: Clone>(matches: Vec<T>, kind: &'static str, spec: &str) -> Result<T> {
    match matches.len() {
        0 => Err(Error::not_found(kind, spec.to_string())),
        1 => Ok(matches.into_iter().next().unwrap()),
        count => Err(Error::Ambiguous {
            prefix: spec.to_string(),
            matches: count,
        }),
    }
}

/// Move the requested archived projects and completed tasks into the
/// compacted archive. The caller passes ids from `archive_rules::plan` or a
/// direct selection; missing or ineligible ids are rejected so a stale plan
/// cannot silently archive the wrong item.
pub fn compact(
    db: &mut Db,
    archive: &mut ArchiveDb,
    project_ids: &[ProjectId],
    task_ids: &[TaskId],
    at: DateTime<Utc>,
) -> Result<Outcome> {
    let mut projects_to_move: Vec<ProjectId> = Vec::new();
    for id in project_ids {
        if projects_to_move.contains(id) {
            continue;
        }
        let project = db.project(id)?;
        if !project.is_archived() {
            return Err(Error::invalid(format!(
                "Project “{}” is not archived; archive it before compacting",
                project.name
            )));
        }
        if crate::lock::container_contains_locked(db, &ContainerId::Project(id.clone())) {
            return Err(Error::invalid(
                "Unlock locked items before moving them to the compacted archive",
            ));
        }
        projects_to_move.push(id.clone());
    }
    let mut tasks_to_move: Vec<TaskId> = Vec::new();
    for id in task_ids {
        if tasks_to_move.contains(id) {
            continue;
        }
        let task = db
            .tasks
            .get(id)
            .ok_or_else(|| Error::not_found("task", id.to_string()))?;
        if !task.completed || task.is_trashed() {
            return Err(Error::invalid(format!(
                "Task “{}” is not a completed task that can be compacted",
                task.title
            )));
        }
        if crate::lock::task_is_locked(db, id) {
            return Err(Error::invalid(
                "Unlock locked items before moving them to the compacted archive",
            ));
        }
        tasks_to_move.push(id.clone());
    }

    let mut moved_projects = 0usize;
    let mut moved_tasks = 0usize;
    let mut affected: Vec<String> = Vec::new();

    for id in &projects_to_move {
        if archive.projects.iter().any(|entry| &entry.project.id == id) {
            return Err(Error::invalid(
                "That project is already in the compacted archive",
            ));
        }
        let project = db
            .projects
            .get(id)
            .cloned()
            .ok_or_else(|| Error::not_found("project", id.to_string()))?;
        let folder_path = project
            .folder
            .as_ref()
            .map(|folder| db.folder_path(folder))
            .unwrap_or_default();
        let mut task_ids_in_project: Vec<TaskId> = Vec::new();
        for root in &project.task_order {
            collect_task_tree(db, root, &mut task_ids_in_project);
        }
        for task in db.tasks.values() {
            if task.project.as_ref() == Some(id) {
                collect_task_tree(db, &task.id, &mut task_ids_in_project);
            }
        }
        let tasks: Vec<Task> = task_ids_in_project
            .iter()
            .filter_map(|task_id| db.tasks.get(task_id).cloned())
            .collect();
        let mut tag_ids: BTreeSet<TagId> = project.tags.iter().cloned().collect();
        for task in &tasks {
            tag_ids.extend(task.tags.iter().cloned());
        }
        snapshot_tags(db, &tag_ids, &mut archive.tags);
        let tag_names = tag_paths(db, &tag_ids);
        for task_id in &task_ids_in_project {
            db.detach_task(task_id);
        }
        for task_id in &task_ids_in_project {
            db.tasks.remove(task_id);
        }
        let container = ContainerId::Project(id.clone());
        db.detach_container(&container);
        db.projects.remove(id);
        archive.projects.push(ArchivedProject {
            archived_at: at,
            project,
            tasks,
            folder_path,
            tag_names,
        });
        moved_projects += 1;
        affected.push(id.to_string());
    }

    // Compute the task closure after projects were moved so tasks that went
    // with an archived project are not archived twice.
    let requested: Vec<TaskId> = tasks_to_move
        .into_iter()
        .filter(|id| db.tasks.contains_key(id))
        .collect();
    let mut closure: Vec<TaskId> = Vec::new();
    for id in &requested {
        collect_task_tree(db, id, &mut closure);
    }
    let closure_set: BTreeSet<TaskId> = closure.iter().cloned().collect();
    let roots: Vec<TaskId> = requested
        .iter()
        .filter(|id| {
            db.tasks
                .get(*id)
                .and_then(|task| task.parent.as_ref())
                .is_none_or(|parent| !closure_set.contains(parent))
        })
        .cloned()
        .collect();

    for root in &roots {
        if archive.tasks.iter().any(|entry| &entry.task.id == root) {
            return Err(Error::invalid(
                "That task is already in the compacted archive",
            ));
        }
        let subtree_ids = {
            let mut ids = Vec::new();
            collect_task_tree(db, root, &mut ids);
            ids
        };
        let task = db
            .tasks
            .get(root)
            .cloned()
            .ok_or_else(|| Error::not_found("task", root.to_string()))?;
        let descendants: Vec<Task> = subtree_ids
            .iter()
            .skip(1)
            .filter_map(|id| db.tasks.get(id).cloned())
            .collect();
        let project_id = db.effective_project(root);
        let project_path = project_id
            .as_ref()
            .map(|id| db.project_path(id))
            .filter(|path| !path.is_empty());
        let mut tag_ids: BTreeSet<TagId> = task.tags.iter().cloned().collect();
        for child in &descendants {
            tag_ids.extend(child.tags.iter().cloned());
        }
        snapshot_tags(db, &tag_ids, &mut archive.tags);
        let tag_names = tag_paths(db, &tag_ids);
        for id in &subtree_ids {
            db.detach_task(id);
        }
        for id in &subtree_ids {
            db.tasks.remove(id);
        }
        archive.tasks.push(ArchivedTask {
            archived_at: at,
            task,
            descendants,
            project_path,
            tag_names,
        });
        moved_tasks += 1;
        affected.push(root.to_string());
    }
    db.touch();

    let mut parts = Vec::new();
    if moved_projects > 0 {
        parts.push(format!(
            "{moved_projects} archived {}",
            if moved_projects == 1 {
                "project"
            } else {
                "projects"
            }
        ));
    }
    if moved_tasks > 0 {
        parts.push(format!(
            "{moved_tasks} completed {}",
            if moved_tasks == 1 { "task" } else { "tasks" }
        ));
    }
    let message = if parts.is_empty() {
        "Nothing to compact right now".to_string()
    } else {
        format!("Moved {} to the compacted archive", parts.join(" and "))
    };
    Ok(Outcome {
        label: "Move to the compacted archive".to_string(),
        affected,
        message: Some(message),
        ..Outcome::default()
    })
}

/// Move compacted projects and tasks back into the active library.
pub fn restore(
    db: &mut Db,
    archive: &mut ArchiveDb,
    project_ids: &[ProjectId],
    task_ids: &[TaskId],
    at: DateTime<Utc>,
) -> Result<Outcome> {
    let mut restored_projects = 0usize;
    let mut restored_tasks = 0usize;
    let mut affected: Vec<String> = Vec::new();
    let archive_snapshot = archive.clone();

    for id in project_ids {
        let Some(index) = archive
            .projects
            .iter()
            .position(|entry| &entry.project.id == id)
        else {
            continue;
        };
        if db.projects.contains_key(id) {
            return Err(Error::invalid(format!(
                "Project {} is already in the active library",
                id
            )));
        }
        let entry = archive.projects.remove(index);
        restore_project(db, &archive_snapshot, entry, at)?;
        restored_projects += 1;
        affected.push(id.to_string());
    }
    for id in task_ids {
        let Some(index) = archive.tasks.iter().position(|entry| &entry.task.id == id) else {
            continue;
        };
        if db.tasks.contains_key(id) {
            return Err(Error::invalid(format!(
                "Task {} is already in the active library",
                id
            )));
        }
        let entry = archive.tasks.remove(index);
        restore_task(db, &archive_snapshot, entry, at)?;
        restored_tasks += 1;
        affected.push(id.to_string());
    }
    db.touch();

    let mut parts = Vec::new();
    if restored_projects > 0 {
        parts.push(format!(
            "{restored_projects} archived {}",
            if restored_projects == 1 {
                "project"
            } else {
                "projects"
            }
        ));
    }
    if restored_tasks > 0 {
        parts.push(format!(
            "{restored_tasks} completed {}",
            if restored_tasks == 1 { "task" } else { "tasks" }
        ));
    }
    let message = if parts.is_empty() {
        "Nothing to restore from the compacted archive".to_string()
    } else {
        format!("Restored {} to the library", parts.join(" and "))
    };
    Ok(Outcome {
        label: "Restore from the compacted archive".to_string(),
        affected,
        message: Some(message),
        ..Outcome::default()
    })
}

/// Permanently remove entries from the compacted archive.
pub fn delete(
    archive: &mut ArchiveDb,
    project_ids: &[ProjectId],
    task_ids: &[TaskId],
) -> Result<Outcome> {
    let before_projects = archive.projects.len();
    let before_tasks = archive.tasks.len();
    archive
        .projects
        .retain(|entry| !project_ids.contains(&entry.project.id));
    archive
        .tasks
        .retain(|entry| !task_ids.contains(&entry.task.id));
    let removed_projects = before_projects - archive.projects.len();
    let removed_tasks = before_tasks - archive.tasks.len();
    let mut parts = Vec::new();
    if removed_projects > 0 {
        parts.push(format!(
            "{removed_projects} archived {}",
            if removed_projects == 1 {
                "project"
            } else {
                "projects"
            }
        ));
    }
    if removed_tasks > 0 {
        parts.push(format!(
            "{removed_tasks} completed {}",
            if removed_tasks == 1 { "task" } else { "tasks" }
        ));
    }
    let message = if parts.is_empty() {
        "Nothing to delete from the compacted archive".to_string()
    } else {
        format!(
            "Permanently deleted {} from the compacted archive",
            parts.join(" and ")
        )
    };
    Ok(Outcome {
        label: "Delete from the compacted archive".to_string(),
        message: Some(message),
        ..Outcome::default()
    })
}

fn restore_project(
    db: &mut Db,
    archive: &ArchiveDb,
    entry: ArchivedProject,
    at: DateTime<Utc>,
) -> Result<()> {
    let mut project = entry.project;
    let project_id = project.id.clone();
    let mut tag_ids: BTreeSet<TagId> = project.tags.iter().cloned().collect();
    for task in &entry.tasks {
        tag_ids.extend(task.tags.iter().cloned());
    }
    restore_tags(db, archive, &tag_ids);

    let folder = match project.folder.clone() {
        Some(folder) if db.folders.contains_key(&folder) => Some(folder),
        _ if !entry.folder_path.trim().is_empty() => {
            Some(db.ensure_folder_path(&entry.folder_path)?)
        }
        _ => None,
    };
    project.folder = folder.clone();
    project.modified_at = at;

    let known: BTreeSet<TaskId> = entry.tasks.iter().map(|task| task.id.clone()).collect();
    if known.iter().any(|id| db.tasks.contains_key(id)) {
        return Err(Error::invalid(
            "A task in this project is already in the active library",
        ));
    }
    let roots: Vec<TaskId> = entry
        .tasks
        .iter()
        .filter(|task| {
            task.parent
                .as_ref()
                .is_none_or(|parent| !known.contains(parent))
        })
        .map(|task| task.id.clone())
        .collect();
    let mut order: Vec<TaskId> = project
        .task_order
        .iter()
        .filter(|id| known.contains(*id) && roots.contains(id))
        .cloned()
        .collect();
    for root in roots {
        if !order.contains(&root) {
            order.push(root);
        }
    }
    project.task_order = order;

    for mut task in entry.tasks {
        task.child_order.retain(|id| known.contains(id));
        if task
            .parent
            .as_ref()
            .is_some_and(|parent| !known.contains(parent))
        {
            task.parent = None;
        }
        db.tasks.insert(task.id.clone(), task);
    }
    db.projects.insert(project_id.clone(), project);
    db.insert_container(
        folder,
        ContainerId::Project(project_id),
        crate::db::ContainerPosition::End,
    );
    Ok(())
}

fn restore_task(
    db: &mut Db,
    archive: &ArchiveDb,
    entry: ArchivedTask,
    at: DateTime<Utc>,
) -> Result<()> {
    let mut root = entry.task;
    let root_id = root.id.clone();
    let mut tasks = Vec::with_capacity(entry.descendants.len() + 1);
    let known: BTreeSet<TaskId> = std::iter::once(root.id.clone())
        .chain(entry.descendants.iter().map(|task| task.id.clone()))
        .collect();
    if known.iter().any(|id| db.tasks.contains_key(id)) {
        return Err(Error::invalid(
            "A task from this archive entry is already in the active library",
        ));
    }
    let mut tag_ids: BTreeSet<TagId> = root.tags.iter().cloned().collect();
    for child in &entry.descendants {
        tag_ids.extend(child.tags.iter().cloned());
    }
    restore_tags(db, archive, &tag_ids);

    root.child_order.retain(|id| known.contains(id));
    root.modified_at = at;
    if root.completed {
        root.completed_at = Some(at);
    }
    let parent_exists = root
        .parent
        .as_ref()
        .is_some_and(|parent| db.tasks.contains_key(parent));
    if !parent_exists {
        root.parent = None;
    }
    if root
        .project
        .as_ref()
        .is_some_and(|project| !db.projects.contains_key(project))
    {
        root.project = None;
    }
    if root.parent.is_none() && root.project.is_none() {
        // It has nowhere else to live; treat it as an Inbox root.
    }
    for mut child in entry.descendants {
        child.child_order.retain(|id| known.contains(id));
        if child
            .project
            .as_ref()
            .is_some_and(|project| !db.projects.contains_key(project))
        {
            child.project = None;
        }
        if child.id != root_id
            && child
                .parent
                .as_ref()
                .is_none_or(|parent| !known.contains(parent))
        {
            child.parent = Some(root_id.clone());
            if !root.child_order.contains(&child.id) {
                root.child_order.push(child.id.clone());
            }
        }
        tasks.push(child);
    }
    let root_parent = root.parent.clone();
    let root_project = root.project.clone();
    db.tasks.insert(root_id.clone(), root);
    for task in tasks {
        db.tasks.insert(task.id.clone(), task);
    }
    if let Some(parent) = root_parent {
        if let Some(parent_task) = db.tasks.get_mut(&parent)
            && !parent_task.child_order.contains(&root_id)
        {
            parent_task.child_order.push(root_id);
        }
    } else if let Some(project_id) = root_project {
        if let Some(project) = db.projects.get_mut(&project_id) {
            if !project.task_order.contains(&root_id) {
                project.task_order.push(root_id);
            }
        } else if !db.inbox_order.contains(&root_id) {
            db.inbox_order.push(root_id);
        }
    } else if !db.inbox_order.contains(&root_id) {
        db.inbox_order.push(root_id);
    }
    Ok(())
}

fn collect_task_tree(db: &Db, id: &TaskId, out: &mut Vec<TaskId>) {
    if out.contains(id) {
        return;
    }
    let Some(task) = db.tasks.get(id) else {
        return;
    };
    out.push(id.clone());
    for child in &task.child_order {
        collect_task_tree(db, child, out);
    }
}

fn snapshot_tags(db: &Db, ids: &BTreeSet<TagId>, snapshots: &mut BTreeMap<TagId, Tag>) {
    for id in ids {
        let mut current = Some(id.clone());
        let mut guard = 0;
        while let Some(tag_id) = current {
            guard += 1;
            if guard > 64 {
                break;
            }
            let Some(tag) = db.tags.get(&tag_id) else {
                break;
            };
            snapshots.insert(tag_id.clone(), tag.clone());
            current = tag.parent.clone();
        }
    }
}

fn tag_paths(db: &Db, ids: &BTreeSet<TagId>) -> Vec<String> {
    let mut names: Vec<String> = ids
        .iter()
        .map(|id| db.tag_path(id))
        .filter(|path| !path.is_empty())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn restore_tags(db: &mut Db, archive: &ArchiveDb, ids: &BTreeSet<TagId>) {
    let mut ordered: Vec<TagId> = Vec::new();
    for id in ids {
        let mut chain = Vec::new();
        let mut current = Some(id.clone());
        let mut guard = 0;
        while let Some(tag_id) = current {
            guard += 1;
            if guard > 64 {
                break;
            }
            let Some(tag) = archive.tags.get(&tag_id) else {
                break;
            };
            chain.push(tag_id.clone());
            current = tag.parent.clone();
        }
        chain.reverse();
        for tag_id in chain {
            if !ordered.contains(&tag_id) {
                ordered.push(tag_id);
            }
        }
    }
    for id in ordered {
        if db.tags.contains_key(&id) {
            continue;
        }
        let Some(snapshot) = archive.tags.get(&id) else {
            continue;
        };
        let parent = snapshot
            .parent
            .clone()
            .filter(|parent| db.tags.contains_key(parent));
        let mut tag = snapshot.clone();
        tag.parent = parent.clone();
        tag.child_order.clear();
        db.tags.insert(id.clone(), tag);
        if let Some(parent_id) = parent {
            if let Some(parent_tag) = db.tags.get_mut(&parent_id)
                && !parent_tag.child_order.contains(&id)
            {
                parent_tag.child_order.push(id);
            }
        } else if !db.tag_roots.contains(&id) {
            db.tag_roots.push(id);
        }
    }
}
