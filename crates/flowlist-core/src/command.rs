//! Every mutation goes through a serializable `Command`. The store wraps each
//! command in a snapshot so undo/redo covers all operations, including tree
//! moves and bulk changes.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::db::{ContainerPosition, DateConflict, Db, OrderKey, Position};
use crate::error::{Error, Result};
use crate::ids::{
    AnnotationId, BoardId, ChecklistId, ColumnId, ContainerId, FolderId, HeadingId, PerspectiveId,
    ProjectId, ReportId, TagId, TaskId,
};
use crate::model::{
    Actor, Annotation, Board, BoardCardField, BoardColumn, BoardColumnKind, BoardSwimlane,
    CardPlacement, CardPosition, ChecklistItem, ColumnPosition, DefaultNotification, ExternalRef,
    FilterNode, Folder, Geo, IconSpec, Perspective, PreviousPlacement, Priority, Project,
    ProjectHeading, ProjectKind, ProjectStatus, RepeatEnd, RepeatMode, RepeatRule, ReportDef, Tag,
    TagStatus, Task, TaskAlert, UdaDef, UdaType, WipPolicy, default_card_fields,
    increment_repeat_title, uda::normalize_uda_name,
};
use crate::time::{Stamp, local_date, now};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Outcome {
    pub label: String,
    pub created: Vec<String>,
    pub affected: Vec<String>,
    pub message: Option<String>,
}

impl Outcome {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewTask {
    /// A client-supplied id, used when a phone captures offline so the task
    /// keeps one identity before it ever reaches this library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<TaskId>,
    pub title: String,
    pub notes: String,
    pub project: Option<ProjectId>,
    /// A `Folder/Project` path resolved (and created) while applying. Used by
    /// quick entry so filing a task is a single undoable command.
    pub project_path: Option<String>,
    pub parent: Option<TaskId>,
    pub tags: Vec<TagId>,
    /// `Parent/Child` tag paths resolved (and created) while applying.
    pub tag_paths: Vec<String>,
    pub due: Option<Stamp>,
    pub defer: Option<Stamp>,
    pub planned: Option<Stamp>,
    pub estimate_min: Option<u32>,
    pub flagged: bool,
    /// Opt this task into full-screen reminders.
    #[serde(default)]
    pub fullscreen_reminder: bool,
    /// Independent reminder time; ignored while `reminder_match_due` is true.
    #[serde(default)]
    pub reminder_at: Option<Stamp>,
    /// Follow the due date and time instead of `reminder_at`.
    #[serde(default = "default_true")]
    pub reminder_match_due: bool,
    /// Notification times shown full screen, as UTC unix seconds.
    #[serde(default)]
    pub fullscreen_notifications: std::collections::BTreeSet<i64>,
    #[serde(default)]
    pub alerts: Vec<TaskAlert>,
    #[serde(default)]
    pub removed_notifications: BTreeSet<DefaultNotification>,
    #[serde(default)]
    pub custom_notifications: Vec<Stamp>,
    pub priority: Option<Priority>,
    pub attachments: Vec<String>,
    pub repeat: Option<RepeatRule>,
    pub sequential: bool,
    pub position: Position,
    /// Create the task already completed (`add --completed`, the equivalent
    /// of Taskwarrior's `log` command).
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub completed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub annotations: Vec<Annotation>,
    #[serde(default)]
    pub depends: Vec<TaskId>,
    /// User-defined attribute values keyed by lowercase UDA name.
    #[serde(default)]
    pub udas: BTreeMap<String, String>,
    /// Opt-in workspace collaboration fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<Actor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by: Option<Actor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_by: Option<Actor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_ref: Option<ExternalRef>,
}

impl NewTask {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: None,
            title: title.into(),
            notes: String::new(),
            project: None,
            project_path: None,
            parent: None,
            tags: Vec::new(),
            tag_paths: Vec::new(),
            due: None,
            defer: None,
            planned: None,
            estimate_min: None,
            flagged: false,
            fullscreen_reminder: false,
            reminder_at: None,
            reminder_match_due: true,
            fullscreen_notifications: std::collections::BTreeSet::new(),
            alerts: Vec::new(),
            removed_notifications: BTreeSet::new(),
            custom_notifications: Vec::new(),
            priority: None,
            attachments: Vec::new(),
            repeat: None,
            sequential: false,
            position: Position::End,
            completed: false,
            completed_at: None,
            started_at: None,
            annotations: Vec::new(),
            depends: Vec::new(),
            udas: BTreeMap::new(),
            assignee: None,
            created_by: None,
            updated_by: None,
            external_ref: None,
        }
    }

    pub fn in_project(title: impl Into<String>, project: ProjectId) -> Self {
        Self {
            project: Some(project),
            ..Self::new(title)
        }
    }
}

/// Deserialize an `Option<Option<T>>` so an explicit JSON `null` clears a
/// field while a missing field leaves it untouched. Serde's plain
/// `Option<Option<T>>` collapses both cases to `None`, which made a phone's
/// "priority: null" patch look like it had never been sent.
fn deserialize_double_option<'de, D, T>(
    deserializer: D,
) -> std::result::Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskPatch {
    pub title: Option<String>,
    pub notes: Option<String>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub project: Option<Option<ProjectId>>,
    /// A `Folder / Project` path. Missing projects (and their folders) are
    /// created in the same undoable step.
    #[serde(deserialize_with = "deserialize_double_option")]
    pub project_path: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub parent: Option<Option<TaskId>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub due: Option<Option<Stamp>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub defer: Option<Option<Stamp>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub planned: Option<Option<Stamp>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub estimate_min: Option<Option<u32>>,
    pub flagged: Option<bool>,
    pub fullscreen_reminder: Option<bool>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub reminder_at: Option<Option<Stamp>>,
    pub reminder_match_due: Option<bool>,
    pub fullscreen_notifications: Option<std::collections::BTreeSet<i64>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub priority: Option<Option<Priority>>,
    /// Replace the complete set of dependency task ids when `Some`; `Some(None)`
    /// or `Some(Some(empty))` clears it.
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub depends: Option<Option<BTreeSet<TaskId>>>,
    #[serde(default)]
    pub depends_add: Vec<TaskId>,
    #[serde(default)]
    pub depends_remove: Vec<TaskId>,
    /// Set or replace UDA values by name.
    #[serde(default)]
    pub udas: BTreeMap<String, String>,
    /// Remove UDA values by name.
    #[serde(default)]
    pub remove_udas: Vec<String>,
    /// Replace the task's extra relative notification schedules.
    #[serde(default)]
    pub alerts: Option<Vec<TaskAlert>>,
    #[serde(default)]
    pub removed_notifications: Option<BTreeSet<DefaultNotification>>,
    #[serde(default)]
    pub custom_notifications: Option<Vec<Stamp>>,
    pub attachments: Option<Vec<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub repeat: Option<Option<RepeatRule>>,
    pub sequential: Option<bool>,
    pub steps_one_off: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub assignee: Option<Option<Actor>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub updated_by: Option<Option<Actor>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub external_ref: Option<Option<ExternalRef>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewProject {
    pub name: String,
    pub notes: String,
    pub folder: Option<FolderId>,
    pub tags: Vec<TagId>,
    pub due: Option<Stamp>,
    pub defer: Option<Stamp>,
    pub planned: Option<Stamp>,
    pub review_interval_days: Option<u32>,
    pub next_review: Option<NaiveDate>,
    pub sequential: bool,
    pub kind: ProjectKind,
    pub complete_with_last_action: bool,
    pub icon: IconSpec,
    pub attachments: Vec<String>,
    /// Opt the project's tasks into full-screen reminders.
    #[serde(default)]
    pub fullscreen_reminder: bool,
    #[serde(default)]
    pub alerts: Vec<TaskAlert>,
    #[serde(default)]
    pub removed_notifications: BTreeSet<DefaultNotification>,
    #[serde(default)]
    pub custom_notifications: Vec<Stamp>,
    /// Create the project directly in Archive.
    #[serde(default)]
    pub archived: bool,
    pub position: ContainerPosition,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewBoard {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub filter: FilterNode,
    #[serde(default)]
    pub columns: Vec<BoardColumn>,
    #[serde(default)]
    pub swimlane_by: Option<BoardSwimlane>,
    #[serde(default = "default_card_fields")]
    pub card_fields: Vec<BoardCardField>,
    #[serde(default)]
    pub icon: Option<IconSpec>,
}

impl NewBoard {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: String::new(),
            filter: FilterNode::default(),
            columns: Vec::new(),
            swimlane_by: None,
            card_fields: default_card_fields(),
            icon: None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BoardPatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub filter: Option<FilterNode>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub swimlane_by: Option<Option<BoardSwimlane>>,
    pub card_fields: Option<Vec<BoardCardField>>,
    pub archived: Option<bool>,
    pub position: Option<u32>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub icon: Option<Option<IconSpec>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BoardColumnPatch {
    pub name: Option<String>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub wip_limit: Option<Option<u32>>,
    pub wip_policy: Option<WipPolicy>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub color: Option<Option<String>>,
    pub description: Option<String>,
}

impl NewProject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            notes: String::new(),
            folder: None,
            tags: Vec::new(),
            due: None,
            defer: None,
            planned: None,
            review_interval_days: None,
            next_review: None,
            sequential: false,
            kind: ProjectKind::Parallel,
            complete_with_last_action: true,
            icon: IconSpec::default(),
            attachments: Vec::new(),
            fullscreen_reminder: false,
            alerts: Vec::new(),
            removed_notifications: BTreeSet::new(),
            custom_notifications: Vec::new(),
            archived: false,
            position: ContainerPosition::End,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectPatch {
    pub name: Option<String>,
    pub notes: Option<String>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub folder: Option<Option<FolderId>>,
    pub tags: Option<BTreeSet<TagId>>,
    pub flagged: Option<bool>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub due: Option<Option<Stamp>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub defer: Option<Option<Stamp>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub planned: Option<Option<Stamp>>,
    pub review_interval_days: Option<u32>,
    pub next_review: Option<NaiveDate>,
    pub sequential: Option<bool>,
    pub kind: Option<ProjectKind>,
    pub complete_with_last_action: Option<bool>,
    /// Hide or restore the project in Archive without changing its status.
    pub archived: Option<bool>,
    pub icon: Option<IconSpec>,
    #[serde(default)]
    pub alerts: Option<Vec<TaskAlert>>,
    #[serde(default)]
    pub removed_notifications: Option<BTreeSet<DefaultNotification>>,
    #[serde(default)]
    pub custom_notifications: Option<Vec<Stamp>>,
    pub attachments: Option<Vec<String>>,
    pub fullscreen_reminder: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TagPatch {
    pub name: Option<String>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub parent: Option<Option<TagId>>,
    pub status: Option<TagStatus>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub location: Option<Option<Geo>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsPatch {
    pub default_review_days: Option<u32>,
    pub show_completed_days: Option<u32>,
    pub week_starts_on: Option<u8>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub default_due_time: Option<Option<chrono::NaiveTime>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub default_defer_time: Option<Option<chrono::NaiveTime>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub current_location: Option<Option<Geo>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub current_location_name: Option<Option<String>>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub home_tag: Option<Option<TagId>>,
    pub nearby_radius_km: Option<f64>,
    pub nearby_map_provider: Option<crate::model::MapProvider>,
    pub trash_retention_days: Option<u32>,
    pub changed_days: Option<u32>,
    pub due_soon_days: Option<u32>,
    pub forecast_due_counts: Option<bool>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub forecast_tag: Option<Option<TagId>>,
    pub forecast_flagged: Option<bool>,
    pub default_defer_notification: Option<bool>,
    pub default_planned_notification: Option<bool>,
    pub default_latest_start_notification: Option<bool>,
    pub default_due_notification: Option<bool>,
    #[serde(deserialize_with = "deserialize_double_option")]
    pub default_custom_notification_time: Option<Option<chrono::NaiveTime>>,
    pub auto_archive_closed_projects: Option<bool>,
    pub column_header_align: Option<crate::model::ColumnAlign>,
    pub column_value_align: Option<crate::model::ColumnAlign>,
    pub sidebar: Option<crate::model::SidebarOptions>,
    /// Complete replacement of the urgency weights (the CLI merges partial
    /// keys before sending the patch).
    pub urgency: Option<crate::urgency::UrgencyWeights>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskPlacement {
    Inbox(Position),
    Project {
        project: ProjectId,
        position: Position,
    },
    Parent {
        parent: TaskId,
        position: Position,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContainerPlacement {
    pub parent: Option<FolderId>,
    pub position: ContainerPosition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportMode {
    Replace,
    Merge,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    CreateTask(NewTask),
    /// Create several tasks as one undoable step. A task may name an id from
    /// earlier in the batch so a pasted outline keeps its tree.
    CreateTasks(Vec<NewTask>),
    UpdateTask {
        id: TaskId,
        patch: TaskPatch,
    },
    /// Apply a task patch and explicitly clamp the task's dates to its new
    /// container. Used only after the user confirms the adjustment.
    UpdateTaskAdjusted {
        id: TaskId,
        patch: TaskPatch,
    },
    /// Apply one patch to several tasks as a single undo step. Tag paths are
    /// resolved (and added tags created) inside the same command.
    BatchUpdateTasks {
        ids: Vec<TaskId>,
        patch: TaskPatch,
        #[serde(default)]
        add_tags: Vec<String>,
        #[serde(default)]
        remove_tags: Vec<String>,
    },
    CompleteTasks {
        ids: Vec<TaskId>,
        completed: bool,
    },
    DeleteTasks {
        ids: Vec<TaskId>,
    },
    /// Move a task and every occurrence in its repeating series to Trash.
    DeleteTaskSeries {
        ids: Vec<TaskId>,
    },
    MoveTasks {
        ids: Vec<TaskId>,
        placement: TaskPlacement,
    },
    /// Move tasks and explicitly clamp conflicting stored dates to the new
    /// container. Used only after the user confirms the adjustment.
    MoveTasksAdjusted {
        ids: Vec<TaskId>,
        placement: TaskPlacement,
    },
    /// Move tasks and file them under one project heading in the same undo
    /// step. `heading: None` clears the heading for the project section.
    MoveTasksToHeading {
        ids: Vec<TaskId>,
        placement: TaskPlacement,
        heading: Option<HeadingId>,
    },
    SetTaskTags {
        ids: Vec<TaskId>,
        add: Vec<TagId>,
        remove: Vec<TagId>,
    },
    SetTaskFlag {
        ids: Vec<TaskId>,
        flagged: bool,
    },
    SetTaskPriority {
        ids: Vec<TaskId>,
        priority: Option<Priority>,
        /// Apply the priority to every occurrence in each task's repeating
        /// series, not just the selected occurrence.
        #[serde(default)]
        series: bool,
    },
    /// Move tasks out of Trash without changing their place in the library.
    RestoreTasks {
        ids: Vec<TaskId>,
    },
    /// Permanently remove tasks, including their subtrees.
    PurgeTasks {
        ids: Vec<TaskId>,
    },
    /// Replace a task's child tasks with one-off checklist steps.
    ConvertSubtasksToOneOff {
        id: TaskId,
    },
    /// Turn a task's one-off checklist steps back into child tasks.
    ConvertOneOffToSubtasks {
        id: TaskId,
    },
    /// Switch a task between parallel, sequential and one-off steps. Switching
    /// to one-off converts child tasks into checklist steps; switching back
    /// restores those steps as child tasks. One command keeps the change and
    /// its conversion in a single undo step.
    SetTaskStepMode {
        id: TaskId,
        sequential: bool,
        steps_one_off: bool,
    },
    /// Turn a task (and its subtasks) into a project in the same folder.
    ConvertTaskToProject {
        id: TaskId,
        folder: Option<FolderId>,
    },
    /// Housekeeping: permanently remove trash older than `before`.
    PurgeExpiredTrash {
        before: DateTime<Utc>,
    },
    /// Move archived projects and completed tasks into the compacted archive
    /// database. Handled by the store because the archive lives beside the
    /// active library in `archive.json`.
    CompactArchive {
        projects: Vec<ProjectId>,
        tasks: Vec<TaskId>,
    },
    /// Bring compacted projects or tasks back into the active library.
    RestoreArchive {
        projects: Vec<ProjectId>,
        tasks: Vec<TaskId>,
    },
    /// Permanently remove entries from the compacted archive.
    DeleteArchive {
        projects: Vec<ProjectId>,
        tasks: Vec<TaskId>,
    },
    AddChecklistItem {
        task: TaskId,
        title: String,
        /// Insert before this index; `None` appends.
        position: Option<usize>,
    },
    UpdateChecklistItem {
        task: TaskId,
        item: ChecklistId,
        title: String,
        completed: Option<bool>,
    },
    MoveChecklistItem {
        task: TaskId,
        item: ChecklistId,
        to: usize,
    },
    DeleteChecklistItem {
        task: TaskId,
        item: ChecklistId,
    },
    CreateProject(NewProject),
    UpdateProject {
        id: ProjectId,
        patch: ProjectPatch,
    },
    /// Apply a project patch and explicitly clamp its tasks to the new dates.
    /// Used only after the user confirms the adjustment.
    UpdateProjectAdjusted {
        id: ProjectId,
        patch: ProjectPatch,
    },
    SetProjectStatus {
        id: ProjectId,
        status: ProjectStatus,
    },
    /// Hide or restore projects in Archive without changing their status.
    ArchiveProjects {
        ids: Vec<ProjectId>,
        archived: bool,
    },
    /// Add a named section to one project. Headings are local conveniences;
    /// they do not change queries, dates or availability.
    CreateHeading {
        project: ProjectId,
        title: String,
    },
    RenameHeading {
        project: ProjectId,
        heading: HeadingId,
        title: String,
    },
    DeleteHeading {
        project: ProjectId,
        heading: HeadingId,
    },
    /// Put one task under a project heading, or clear it with `None`.
    SetTaskHeading {
        id: TaskId,
        heading: Option<HeadingId>,
    },
    /// Reorder a project heading before another heading, or to the end.
    MoveHeading {
        project: ProjectId,
        heading: HeadingId,
        before: Option<HeadingId>,
    },
    CompleteReview {
        id: ProjectId,
        reviewed_on: NaiveDate,
    },
    MoveProject {
        id: ProjectId,
        placement: ContainerPlacement,
    },
    /// Remove a project and move everything inside it to Trash. Undo brings
    /// the project and its tasks back in one step.
    DeleteProject {
        id: ProjectId,
    },
    CreateFolder {
        name: String,
        parent: Option<FolderId>,
        position: ContainerPosition,
        #[serde(default)]
        fullscreen_reminder: bool,
    },
    RenameFolder {
        id: FolderId,
        name: String,
    },
    MoveFolder {
        id: FolderId,
        placement: ContainerPlacement,
    },
    DeleteFolder {
        id: FolderId,
    },
    /// Set the same status on several projects in one undo step.
    SetProjectStatuses {
        ids: Vec<ProjectId>,
        status: ProjectStatus,
    },
    /// Delete several projects and folders in one undo step. Nested folders
    /// and projects are removed once, and their tasks move to Trash.
    DeleteContainers {
        projects: Vec<ProjectId>,
        folders: Vec<FolderId>,
    },
    CreateTag {
        name: String,
        parent: Option<TagId>,
        status: TagStatus,
        location: Option<Geo>,
        position: Position,
    },
    UpdateTag {
        id: TagId,
        patch: TagPatch,
    },
    DeleteTag {
        id: TagId,
    },
    SavePerspective {
        perspective: Perspective,
    },
    DeletePerspective {
        id: PerspectiveId,
    },
    CreateBoard(NewBoard),
    UpdateBoard {
        id: BoardId,
        patch: BoardPatch,
    },
    DeleteBoard {
        id: BoardId,
    },
    AddBoardColumn {
        board: BoardId,
        column: BoardColumn,
        #[serde(default = "default_column_position")]
        position: ColumnPosition,
    },
    UpdateBoardColumn {
        board: BoardId,
        column: ColumnId,
        patch: BoardColumnPatch,
    },
    MoveBoardColumn {
        board: BoardId,
        column: ColumnId,
        position: ColumnPosition,
    },
    RemoveBoardColumn {
        board: BoardId,
        column: ColumnId,
        move_to: Option<ColumnId>,
    },
    MoveCard {
        board: BoardId,
        task: TaskId,
        column: ColumnId,
        position: CardPosition,
        #[serde(default)]
        force: bool,
    },
    RemoveCardPlacement {
        board: BoardId,
        task: TaskId,
    },
    /// Set or clear a card's colour on a board.
    SetCardColor {
        board: BoardId,
        task: TaskId,
        color: Option<String>,
    },
    CreateBoardTask {
        board: BoardId,
        column: ColumnId,
        task: NewTask,
        position: CardPosition,
        #[serde(default)]
        force: bool,
    },
    /// Add existing tasks to a board column; explicitly added cards are stored
    /// as manual members so they stay on the board until removed, even when
    /// they later stop matching the board filter.
    AddTasksToBoard {
        board: BoardId,
        column: ColumnId,
        ids: Vec<TaskId>,
        position: CardPosition,
        #[serde(default)]
        force: bool,
    },
    /// Create or replace a named report definition.
    SaveReport {
        report: ReportDef,
    },
    DeleteReport {
        id: ReportId,
    },
    /// Append a timestamped annotation to each task.
    AnnotateTasks {
        ids: Vec<TaskId>,
        text: String,
    },
    /// Remove one matching annotation (exact first, then substring) from each
    /// task, or every annotation when `all` is true.
    DenotateTasks {
        ids: Vec<TaskId>,
        text: Option<String>,
        all: bool,
    },
    /// Mark tasks active (`start`) or clear their active marker (`stop`).
    SetTaskStarted {
        ids: Vec<TaskId>,
        started: bool,
    },
    /// Atomically assign an unassigned shared-workspace task to an actor.
    ClaimTask {
        id: TaskId,
        actor: Actor,
    },
    /// Clone a task with a fresh id and fresh annotations. Completion, Trash
    /// and active state reset; dates, notes, tags, checklist and dependencies
    /// are copied.
    DuplicateTask {
        id: TaskId,
    },
    /// Append or prepend words to several titles in one undo step.
    AppendToTitle {
        ids: Vec<TaskId>,
        text: String,
        prepend: bool,
    },
    /// Create or replace a user-defined attribute definition.
    DefineUda {
        definition: UdaDef,
    },
    /// Remove a UDA definition; `purge` also strips its values from tasks.
    DeleteUda {
        name: String,
        #[serde(default)]
        purge: bool,
    },
    UpdateSettings(SettingsPatch),
    /// Validate and repair the open library in place, as one undoable step.
    RepairLibrary,
    Import {
        db: Db,
        mode: ImportMode,
    },
}

fn normalize_uda_def(definition: UdaDef, at: DateTime<Utc>) -> Result<UdaDef> {
    let name = normalize_uda_name(&definition.name).map_err(Error::invalid)?;
    let mut definition = definition;
    definition.name = name;
    definition.label = definition
        .label
        .map(|label| label.trim().to_string())
        .filter(|label| !label.is_empty());
    if definition.kind != UdaType::String && !definition.values.is_empty() {
        return Err(Error::invalid("allowed values only apply to string UDAs"));
    }
    if definition.kind == UdaType::String {
        let mut values = Vec::new();
        for value in definition.values {
            let value = value.trim().to_string();
            if value.is_empty() {
                continue;
            }
            if !values
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(&value))
            {
                values.push(value);
            }
        }
        definition.values = values;
    }
    if let Some(default) = definition.default.clone() {
        let default = validate_uda_value(&definition, &default, at)?;
        definition.default = Some(default);
    }
    Ok(definition)
}

fn validate_uda_value(definition: &UdaDef, raw: &str, at: DateTime<Utc>) -> Result<String> {
    let name = &definition.name;
    let value = raw.trim();
    if value.is_empty() {
        return Err(Error::invalid(format!("{name} cannot be empty")));
    }
    match definition.kind {
        UdaType::String => {
            if definition.values.is_empty() {
                Ok(value.to_string())
            } else {
                definition
                    .values
                    .iter()
                    .find(|allowed| allowed.eq_ignore_ascii_case(value))
                    .cloned()
                    .ok_or_else(|| {
                        Error::invalid(format!(
                            "{name} must be one of: {}",
                            definition.values.join(", ")
                        ))
                    })
            }
        }
        UdaType::Numeric => {
            let number: f64 = value
                .parse()
                .map_err(|_| Error::invalid(format!("{name} must be a number")))?;
            if !number.is_finite() {
                return Err(Error::invalid(format!("{name} must be a finite number")));
            }
            Ok(value.to_string())
        }
        UdaType::Uuid => {
            let valid = value.len() == 36
                && value.chars().enumerate().all(|(index, ch)| {
                    if matches!(index, 8 | 13 | 18 | 23) {
                        ch == '-'
                    } else {
                        ch.is_ascii_hexdigit()
                    }
                });
            if !valid {
                return Err(Error::invalid(format!(
                    "{name} must be a UUID like 123e4567-e89b-12d3-a456-426614174000"
                )));
            }
            Ok(value.to_ascii_lowercase())
        }
        UdaType::Date => {
            let stamp = crate::parse::parse_stamp(value, at)?;
            Ok(stamp.to_input_string())
        }
        UdaType::Duration => {
            let minutes = crate::parse::parse_duration(value)?;
            Ok(minutes.to_string())
        }
    }
}

/// Validate a map of UDA values and normalise names and values.
fn normalize_uda_values(
    db: &Db,
    values: &BTreeMap<String, String>,
    at: DateTime<Utc>,
) -> Result<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for (key, raw) in values {
        let name = normalize_uda_name(key).map_err(Error::invalid)?;
        let definition = db.settings.udas.get(&name).ok_or_else(|| {
            Error::invalid(format!(
                "unknown UDA “{name}” (define it with `flowlist uda define {name} --type …`)"
            ))
        })?;
        out.insert(name, validate_uda_value(definition, raw, at)?);
    }
    Ok(out)
}

/// Create one task from a `NewTask`. Shared by the single and batch
/// commands so both obey the same validation.
fn create_task(db: &mut Db, mut new_task: NewTask, at: DateTime<Utc>) -> Result<TaskId> {
    let title = new_task.title.trim();
    if title.is_empty() {
        return Err(Error::invalid("task title cannot be empty"));
    }
    if new_task.completed && new_task.repeat.is_some() {
        return Err(Error::invalid("a completed task cannot have a repeat rule"));
    }
    for annotation in &new_task.annotations {
        if annotation.text.trim().is_empty() {
            return Err(Error::invalid("annotation text cannot be empty"));
        }
    }
    if let Some(actor) = &new_task.assignee {
        actor.validate()?;
    }
    if let Some(actor) = &new_task.created_by {
        actor.validate()?;
    }
    if let Some(actor) = &new_task.updated_by {
        actor.validate()?;
    }
    if let Some(reference) = &new_task.external_ref {
        reference.validate()?;
        if db.task_by_external_ref(reference).is_some() {
            return Err(Error::invalid(
                "another task already has this external reference",
            ));
        }
    }
    if let Some(path) = new_task.project_path.clone() {
        new_task.project = Some(db.ensure_project_path(&path)?);
    }
    if !new_task.tag_paths.is_empty() {
        for path in new_task.tag_paths.clone() {
            let tag = db.ensure_tag_path(&path, true)?;
            if !new_task.tags.contains(&tag) {
                new_task.tags.push(tag);
            }
        }
    }
    if new_task.project.is_some() && new_task.parent.is_some() {
        return Err(Error::invalid(
            "a task cannot have both a project and a parent",
        ));
    }
    let (project, parent) = match (&new_task.parent, &new_task.project) {
        (Some(parent), _) => {
            let parent_task = db.task(parent)?;
            (parent_task.project.clone(), Some(parent.clone()))
        }
        (None, Some(project)) => {
            db.project(project)?;
            (Some(project.clone()), None)
        }
        (None, None) => (None, None),
    };
    let mut task = Task::new(title);
    if let Some(id) = new_task.id.clone() {
        if db.tasks.contains_key(&id) {
            return Err(Error::invalid(format!("task {id} already exists")));
        }
        task.id = id;
    }
    task.notes = new_task.notes;
    task.project = project;
    task.parent = parent;
    task.tags = new_task.tags.into_iter().collect();
    task.due = new_task.due;
    task.defer = new_task.defer;
    task.planned = new_task.planned;
    ensure_dates_in_order(task.due, task.defer)?;
    task.estimate_min = new_task.estimate_min;
    task.flagged = new_task.flagged;
    task.fullscreen_reminder = new_task.fullscreen_reminder;
    task.reminder_at = new_task.reminder_at;
    task.reminder_match_due = new_task.reminder_match_due;
    task.fullscreen_notifications = new_task.fullscreen_notifications;
    task.alerts = new_task.alerts;
    task.removed_notifications = new_task.removed_notifications;
    task.custom_notifications = new_task.custom_notifications;
    task.priority = new_task.priority;
    task.attachments = new_task.attachments;
    task.annotations = new_task.annotations;
    task.started_at = new_task.started_at;
    task.completed = new_task.completed;
    task.completed_at = if new_task.completed {
        Some(new_task.completed_at.unwrap_or(at))
    } else {
        None
    };
    let mut depends = BTreeSet::new();
    for dep in &new_task.depends {
        if dep == &task.id {
            return Err(Error::invalid("a task cannot depend on itself"));
        }
        let dependency = db
            .tasks
            .get(dep)
            .ok_or_else(|| Error::not_found("task", dep.to_string()))?;
        if dependency.is_trashed() {
            return Err(Error::invalid(format!(
                "dependency “{}” is in Trash",
                dependency.title
            )));
        }
        depends.insert(dep.clone());
    }
    task.depends = depends;
    let mut udas = normalize_uda_values(db, &new_task.udas, at)?;
    for definition in db.settings.udas.values() {
        if !udas.contains_key(&definition.name) {
            if let Some(default) = &definition.default {
                udas.insert(definition.name.clone(), default.clone());
            }
        }
    }
    task.udas = udas;
    task.assignee = new_task.assignee;
    task.created_by = new_task.created_by.clone();
    task.updated_by = new_task.updated_by.or(new_task.created_by);
    task.external_ref = new_task.external_ref;
    if let Some(rule) = &new_task.repeat {
        ensure_repeat_ranges(rule)?;
    }
    task.repeat = new_task.repeat;
    if task.repeat.is_some() {
        task.repeat_series = Some(task.id.clone());
    }
    ensure_repeat_has_clock(task.repeat.as_ref(), task.due, task.defer)?;
    task.sequential = new_task.sequential;
    task.modified_at = at;
    let id = task.id.clone();
    db.tasks.insert(id.clone(), task);
    let key = match &db.tasks[&id].parent {
        Some(parent) => OrderKey::Parent(parent.clone()),
        None => match &db.tasks[&id].project {
            Some(project) => OrderKey::Project(project.clone()),
            None => OrderKey::Inbox,
        },
    };
    db.insert_task_at(key, id.clone(), new_task.position);
    db.touch();
    Ok(id)
}

/// Reject self-dependencies, unknown or trashed targets and dependency cycles.
fn validate_depends(db: &Db, task_id: &TaskId, depends: &BTreeSet<TaskId>) -> Result<()> {
    for dep in depends {
        if dep == task_id {
            return Err(Error::invalid("a task cannot depend on itself"));
        }
        let dependency = db
            .tasks
            .get(dep)
            .ok_or_else(|| Error::not_found("task", dep.to_string()))?;
        if dependency.is_trashed() {
            return Err(Error::invalid(format!(
                "dependency “{}” is in Trash",
                dependency.title
            )));
        }
    }
    let mut stack: Vec<TaskId> = depends.iter().cloned().collect();
    let mut seen: BTreeSet<TaskId> = BTreeSet::new();
    while let Some(current) = stack.pop() {
        if current == *task_id {
            return Err(Error::invalid(
                "dependency cycle: those tasks already depend on this one",
            ));
        }
        if !seen.insert(current.clone()) {
            continue;
        }
        if let Some(task) = db.tasks.get(&current) {
            for next in &task.depends {
                stack.push(next.clone());
            }
        }
    }
    Ok(())
}

impl Command {
    pub fn label(&self) -> String {
        self.label_with(None)
    }

    /// A history label that prefers human names over opaque ids. Callers pass
    /// the database state from *before* the command, which is also the state
    /// an Undo restores, so deleted entities still have a readable name.
    pub fn label_with(&self, db: Option<&Db>) -> String {
        let task_name = |id: &TaskId| {
            db.and_then(|db| db.tasks.get(id))
                .map(|task| task.title.clone())
        };
        let project_name = |id: &ProjectId| {
            db.and_then(|db| db.projects.get(id))
                .map(|project| project.name.clone())
        };
        let folder_name = |id: &FolderId| {
            db.and_then(|db| db.folders.get(id))
                .map(|folder| folder.name.clone())
        };
        let tag_name = |id: &TagId| {
            db.and_then(|db| db.tags.get(id))
                .map(|tag| tag.name.clone())
        };
        let perspective_name = |id: &PerspectiveId| {
            db.and_then(|db| db.perspectives.get(id))
                .map(|perspective| perspective.name.clone())
        };
        let board_name = |id: &BoardId| {
            db.and_then(|db| db.boards.get(id))
                .map(|board| board.name.clone())
        };
        let column_name = |board: &BoardId, column: &ColumnId| {
            db.and_then(|db| db.boards.get(board))
                .and_then(|board| board.columns.iter().find(|entry| &entry.id == column))
                .map(|column| column.name.clone())
        };

        match self {
            Command::CreateTask(task) => format!("Add task “{}”", task.title),
            Command::CreateTasks(tasks) => format!("Add {}", task_count(tasks.len())),
            Command::UpdateTask { id, .. } => match task_name(id) {
                Some(name) => format!("Edit task “{name}”"),
                None => "Edit task".to_string(),
            },
            Command::CompleteTasks { ids, completed } => {
                let verb = if *completed { "Complete" } else { "Reopen" };
                if ids.len() == 1 {
                    match task_name(&ids[0]) {
                        Some(name) => format!("{verb} task “{name}”"),
                        None => format!("{verb} task"),
                    }
                } else {
                    format!("{verb} {} tasks", ids.len())
                }
            }
            Command::DeleteTasks { ids } => {
                format!("Move {} to Trash", task_count(ids.len()))
            }
            Command::DeleteTaskSeries { ids } => {
                format!("Move {} in the series to Trash", task_count(ids.len()))
            }
            Command::MoveTasks { ids, .. }
            | Command::MoveTasksAdjusted { ids, .. }
            | Command::MoveTasksToHeading { ids, .. } => {
                format!("Move {}", task_count(ids.len()))
            }
            Command::UpdateTaskAdjusted { .. } => "Change task".to_string(),
            Command::BatchUpdateTasks { ids, .. } => {
                format!("Edit {}", task_count(ids.len()))
            }
            Command::UpdateProjectAdjusted { .. } => "Change project".to_string(),
            Command::SetTaskTags { ids, .. } => format!("Tag {}", task_count(ids.len())),
            Command::SetTaskFlag { ids, flagged } => {
                format!(
                    "{} {}",
                    if *flagged { "Flag" } else { "Unflag" },
                    task_count(ids.len())
                )
            }
            Command::SetTaskPriority {
                ids,
                priority,
                series,
            } => format!(
                "Set {} to {} priority{}",
                task_count(ids.len()),
                priority.map(|p| p.label()).unwrap_or("no"),
                if *series { " across the series" } else { "" }
            ),
            Command::RestoreTasks { ids } => format!("Restore {}", task_count(ids.len())),
            Command::PurgeTasks { ids } => {
                format!("Permanently delete {}", task_count(ids.len()))
            }
            Command::ConvertSubtasksToOneOff { .. } => {
                "Convert subtasks to one-off steps".to_string()
            }
            Command::ConvertOneOffToSubtasks { .. } => {
                "Restore one-off steps as subtasks".to_string()
            }
            Command::SetTaskStepMode { steps_one_off, .. } => {
                if *steps_one_off {
                    "Switch to one-off steps".to_string()
                } else {
                    "Switch to subtasks".to_string()
                }
            }
            Command::ConvertTaskToProject { .. } => "Convert task to project".to_string(),
            Command::PurgeExpiredTrash { .. } => "Empty expired trash".to_string(),
            Command::CompactArchive { .. } => "Move to the compacted archive".to_string(),
            Command::RestoreArchive { .. } => "Restore from the compacted archive".to_string(),
            Command::DeleteArchive { .. } => "Delete from the compacted archive".to_string(),
            Command::AddChecklistItem { .. } => "Add checklist step".to_string(),
            Command::UpdateChecklistItem { .. } => "Update checklist step".to_string(),
            Command::MoveChecklistItem { .. } => "Reorder checklist step".to_string(),
            Command::DeleteChecklistItem { .. } => "Delete checklist step".to_string(),
            Command::CreateProject(project) => format!("Add project “{}”", project.name),
            Command::UpdateProject { id, .. } => match project_name(id) {
                Some(name) => format!("Edit project “{name}”"),
                None => "Edit project".to_string(),
            },
            Command::SetProjectStatus { id, status } => match project_name(id) {
                Some(name) => format!("Set project “{name}” to {}", status.label()),
                None => format!("Set project status to {}", status.label()),
            },
            Command::ArchiveProjects { ids, archived } => format!(
                "{} {}",
                if *archived { "Archive" } else { "Unarchive" },
                item_count(ids.len(), "project", "projects")
            ),
            Command::CreateHeading { project, .. } => match project_name(project) {
                Some(name) => format!("Add heading to “{name}”"),
                None => "Add heading".to_string(),
            },
            Command::RenameHeading { project, .. } => match project_name(project) {
                Some(name) => format!("Rename heading in “{name}”"),
                None => "Rename heading".to_string(),
            },
            Command::DeleteHeading { project, .. } => match project_name(project) {
                Some(name) => format!("Delete heading in “{name}”"),
                None => "Delete heading".to_string(),
            },
            Command::SetTaskHeading { id, .. } => match task_name(id) {
                Some(name) => format!("Move “{name}” to a heading"),
                None => "Move task to a heading".to_string(),
            },
            Command::MoveHeading { project, .. } => match project_name(project) {
                Some(name) => format!("Move heading in “{name}”"),
                None => "Move heading".to_string(),
            },
            Command::CompleteReview { id, .. } => match project_name(id) {
                Some(name) => format!("Review project “{name}”"),
                None => "Review project".to_string(),
            },
            Command::MoveProject { id, .. } => match project_name(id) {
                Some(name) => format!("Move project “{name}”"),
                None => "Move project".to_string(),
            },
            Command::DeleteProject { id } => match project_name(id) {
                Some(name) => format!("Delete project “{name}”"),
                None => "Delete project".to_string(),
            },
            Command::CreateFolder { name, .. } => format!("Add folder “{name}”"),
            Command::RenameFolder { id, .. } => match folder_name(id) {
                Some(name) => format!("Rename folder “{name}”"),
                None => "Rename folder".to_string(),
            },
            Command::MoveFolder { id, .. } => match folder_name(id) {
                Some(name) => format!("Move folder “{name}”"),
                None => "Move folder".to_string(),
            },
            Command::DeleteFolder { id } => match folder_name(id) {
                Some(name) => format!("Delete folder “{name}”"),
                None => "Delete folder".to_string(),
            },
            Command::SetProjectStatuses { ids, status } => {
                format!(
                    "Set {} to {}",
                    item_count(ids.len(), "project", "projects"),
                    status.label()
                )
            }
            Command::DeleteContainers { projects, folders } => {
                format!(
                    "Delete {}",
                    item_count(projects.len() + folders.len(), "item", "items")
                )
            }
            Command::CreateTag { name, .. } => format!("Add tag “{name}”"),
            Command::UpdateTag { id, .. } => match tag_name(id) {
                Some(name) => format!("Edit tag “{name}”"),
                None => "Edit tag".to_string(),
            },
            Command::DeleteTag { id } => match tag_name(id) {
                Some(name) => format!("Delete tag “{name}”"),
                None => "Delete tag".to_string(),
            },
            Command::SavePerspective { perspective } => {
                format!("Save perspective “{}”", perspective.name)
            }
            Command::DeletePerspective { id } => match perspective_name(id) {
                Some(name) => format!("Delete perspective “{name}”"),
                None => "Delete perspective".to_string(),
            },
            Command::CreateBoard(board) => format!("Add board “{}”", board.name),
            Command::UpdateBoard { id, .. } => match board_name(id) {
                Some(name) => format!("Edit board “{name}”"),
                None => "Edit board".to_string(),
            },
            Command::DeleteBoard { id } => match board_name(id) {
                Some(name) => format!("Delete board “{name}”"),
                None => "Delete board".to_string(),
            },
            Command::AddBoardColumn { board, column, .. } => format!(
                "Add column “{}” to board “{}”",
                column.name,
                board_name(board).unwrap_or_else(|| "board".to_string())
            ),
            Command::UpdateBoardColumn { board, column, .. } => format!(
                "Edit column “{}” on board “{}”",
                column_name(board, column).unwrap_or_else(|| "column".to_string()),
                board_name(board).unwrap_or_else(|| "board".to_string())
            ),
            Command::MoveBoardColumn { board, column, .. } => format!(
                "Move column “{}” on board “{}”",
                column_name(board, column).unwrap_or_else(|| "column".to_string()),
                board_name(board).unwrap_or_else(|| "board".to_string())
            ),
            Command::RemoveBoardColumn { board, column, .. } => format!(
                "Remove column “{}” from board “{}”",
                column_name(board, column).unwrap_or_else(|| "column".to_string()),
                board_name(board).unwrap_or_else(|| "board".to_string())
            ),
            Command::MoveCard {
                board,
                task,
                column,
                ..
            } => format!(
                "Move “{}” to “{}” on board “{}”",
                task_name(task).unwrap_or_else(|| "task".to_string()),
                column_name(board, column).unwrap_or_else(|| "column".to_string()),
                board_name(board).unwrap_or_else(|| "board".to_string())
            ),
            Command::RemoveCardPlacement { board, task } => format!(
                "Remove “{}” from board “{}”",
                task_name(task).unwrap_or_else(|| "task".to_string()),
                board_name(board).unwrap_or_else(|| "board".to_string())
            ),
            Command::SetCardColor { board, task, .. } => format!(
                "Colour “{}” on board “{}”",
                task_name(task).unwrap_or_else(|| "task".to_string()),
                board_name(board).unwrap_or_else(|| "board".to_string())
            ),
            Command::CreateBoardTask {
                board,
                column,
                task,
                ..
            } => format!(
                "Add task “{}” to “{}” on board “{}”",
                task.title,
                column_name(board, column).unwrap_or_else(|| "column".to_string()),
                board_name(board).unwrap_or_else(|| "board".to_string())
            ),
            Command::AddTasksToBoard {
                board, column, ids, ..
            } => format!(
                "Add {} to “{}” on board “{}”",
                task_count(ids.len()),
                column_name(board, column).unwrap_or_else(|| "column".to_string()),
                board_name(board).unwrap_or_else(|| "board".to_string())
            ),
            Command::AnnotateTasks { ids, .. } => format!("Annotate {}", task_count(ids.len())),
            Command::DenotateTasks { ids, .. } => {
                format!("Remove annotation from {}", task_count(ids.len()))
            }
            Command::SetTaskStarted { ids, started } => format!(
                "{} {}",
                if *started { "Start" } else { "Stop" },
                task_count(ids.len())
            ),
            Command::ClaimTask { id, .. } => match task_name(id) {
                Some(name) => format!("Claim “{name}”"),
                None => "Claim task".to_string(),
            },
            Command::DuplicateTask { id } => match task_name(id) {
                Some(name) => format!("Duplicate task “{name}”"),
                None => "Duplicate task".to_string(),
            },
            Command::AppendToTitle { ids, prepend, .. } => format!(
                "{} {}",
                if *prepend { "Prepend to" } else { "Append to" },
                task_count(ids.len())
            ),
            Command::SaveReport { report } => format!("Save report “{}”", report.name),
            Command::DeleteReport { id } => db
                .and_then(|db| db.reports.get(id))
                .map(|report| format!("Delete report “{}”", report.name))
                .unwrap_or_else(|| "Delete report".to_string()),
            Command::DefineUda { definition } => {
                format!("Define UDA “{}”", definition.name)
            }
            Command::DeleteUda { name, .. } => format!("Delete UDA “{name}”"),
            Command::UpdateSettings(_) => "Change settings".to_string(),
            Command::RepairLibrary => "Repair library".to_string(),
            Command::Import { mode, .. } => match mode {
                ImportMode::Replace => "Import library".to_string(),
                ImportMode::Merge => "Import and merge".to_string(),
            },
        }
    }

    pub fn apply(self, db: &mut Db, at: DateTime<Utc>) -> Result<Outcome> {
        if matches!(
            self,
            Command::CompactArchive { .. }
                | Command::RestoreArchive { .. }
                | Command::DeleteArchive { .. }
        ) {
            return Err(Error::invalid(
                "Archive commands are applied by the store, not directly to a database",
            ));
        }
        let label = self.label_with(Some(&*db));
        let mut outcome = Outcome::new(label);
        match self {
            Command::CreateTask(new_task) => {
                let id = create_task(db, new_task, at)?;
                outcome.created.push(id.to_string());
                outcome.message = Some(format!(
                    "Task “{}” added",
                    db.tasks
                        .get(&id)
                        .map(|task| task.title.clone())
                        .unwrap_or_default()
                ));
            }
            Command::CreateTasks(tasks) => {
                if tasks.is_empty() {
                    return Ok(outcome);
                }
                for task in tasks {
                    outcome.created.push(create_task(db, task, at)?.to_string());
                }
                outcome.message = Some(format!("Added {}", task_count(outcome.created.len())));
            }
            Command::UpdateTaskAdjusted { id, patch } => {
                Command::UpdateTask {
                    id: id.clone(),
                    patch,
                }
                .apply(db, at)?;
                let adjusted = db.clamp_task_to_container(&id);
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(if adjusted {
                    "Task updated; dates adjusted".to_string()
                } else {
                    "Task updated".to_string()
                });
            }
            Command::BatchUpdateTasks {
                ids,
                patch,
                add_tags,
                remove_tags,
            } => {
                if ids.is_empty() {
                    return Ok(outcome);
                }
                for id in ids.iter() {
                    Command::UpdateTask {
                        id: id.clone(),
                        patch: patch.clone(),
                    }
                    .apply(db, at)?;
                }
                let add: Vec<TagId> = add_tags
                    .iter()
                    .map(|path| path.trim())
                    .filter(|path| !path.is_empty())
                    .map(|path| db.ensure_tag_path(path, true))
                    .collect::<Result<Vec<_>>>()?;
                let remove: Vec<TagId> = remove_tags
                    .iter()
                    .filter_map(|path| db.find_tag_path(path.trim()))
                    .collect();
                if !add.is_empty() || !remove.is_empty() {
                    Command::SetTaskTags {
                        ids: ids.clone(),
                        add,
                        remove,
                    }
                    .apply(db, at)?;
                }
                outcome.affected.extend(ids.iter().map(|id| id.to_string()));
                outcome.message = Some(format!("Edited {}", task_count(ids.len())));
            }
            Command::UpdateTask { id, patch } => {
                // Resolve or create a project path before borrowing the task so
                // a brand-new project and the assignment share one history step.
                let path_project = match &patch.project_path {
                    Some(Some(path)) if !path.trim().is_empty() => {
                        Some(Some(db.ensure_project_path(path)?))
                    }
                    Some(_) => Some(None),
                    None => None,
                };
                let mut moved: Option<(Option<ProjectId>, Option<TaskId>)> = None;
                let desired_udas = if !patch.udas.is_empty() || !patch.remove_udas.is_empty() {
                    let mut udas = normalize_uda_values(db, &patch.udas, at)?;
                    let existing = db
                        .tasks
                        .get(&id)
                        .map(|task| task.udas.clone())
                        .unwrap_or_default();
                    let mut merged = existing;
                    for remove in &patch.remove_udas {
                        let name = normalize_uda_name(remove).map_err(Error::invalid)?;
                        merged.remove(&name);
                    }
                    for (key, value) in udas {
                        merged.insert(key, value);
                    }
                    Some(merged)
                } else {
                    None
                };
                let desired_depends = if patch.depends.is_some()
                    || !patch.depends_add.is_empty()
                    || !patch.depends_remove.is_empty()
                {
                    let mut desired = match &patch.depends {
                        Some(Some(set)) => set.clone(),
                        Some(None) => BTreeSet::new(),
                        None => db
                            .tasks
                            .get(&id)
                            .map(|task| task.depends.clone())
                            .unwrap_or_default(),
                    };
                    for remove in &patch.depends_remove {
                        desired.remove(remove);
                    }
                    for add in &patch.depends_add {
                        desired.insert(add.clone());
                    }
                    validate_depends(db, &id, &desired)?;
                    Some(desired)
                } else {
                    None
                };
                if let Some(Some(actor)) = &patch.assignee {
                    actor.validate()?;
                }
                if let Some(Some(actor)) = &patch.updated_by {
                    actor.validate()?;
                }
                let desired_external_ref = if let Some(external_ref) = patch.external_ref.clone() {
                    if let Some(reference) = &external_ref {
                        reference.validate()?;
                        if db
                            .task_by_external_ref(reference)
                            .is_some_and(|existing| existing.id != id)
                        {
                            return Err(Error::invalid(
                                "another task already has this external reference",
                            ));
                        }
                    }
                    Some(external_ref)
                } else {
                    None
                };
                let dates_changed =
                    patch.due.is_some() || patch.defer.is_some() || patch.planned.is_some();
                let fullscreen_touched =
                    patch.fullscreen_notifications.is_some() || patch.fullscreen_reminder.is_some();
                {
                    let task = db.task_mut(&id)?;
                    if let Some(title) = patch.title {
                        let title = title.trim();
                        if title.is_empty() {
                            return Err(Error::invalid("task title cannot be empty"));
                        }
                        task.title = title.to_string();
                    }
                    if let Some(notes) = patch.notes {
                        task.notes = notes;
                    }
                    if let Some(due) = patch.due {
                        task.due = due;
                    }
                    if let Some(defer) = patch.defer {
                        task.defer = defer;
                    }
                    if let Some(planned) = patch.planned {
                        task.planned = planned;
                    }
                    if let Some(estimate) = patch.estimate_min {
                        task.estimate_min = estimate;
                    }
                    if let Some(flagged) = patch.flagged {
                        task.flagged = flagged;
                    }
                    if let Some(fullscreen) = patch.fullscreen_reminder {
                        task.fullscreen_reminder = fullscreen;
                    }
                    if let Some(reminder_at) = patch.reminder_at {
                        task.reminder_at = reminder_at;
                    }
                    if let Some(match_due) = patch.reminder_match_due {
                        task.reminder_match_due = match_due;
                    }
                    if let Some(times) = patch.fullscreen_notifications {
                        task.fullscreen_notifications = times;
                    }
                    if dates_changed && !fullscreen_touched {
                        // Moving a date moves the notifications derived from
                        // it. Drop selected times instead of firing at the
                        // old clock time; the user can re-check the new row.
                        task.fullscreen_notifications.clear();
                        task.fullscreen_reminder = false;
                    }
                    if let Some(priority) = patch.priority {
                        task.priority = priority;
                    }
                    if let Some(depends) = desired_depends {
                        task.depends = depends;
                    }
                    if let Some(udas) = desired_udas {
                        task.udas = udas;
                    }
                    if let Some(alerts) = patch.alerts {
                        task.alerts = alerts;
                    }
                    if let Some(removed) = patch.removed_notifications {
                        task.removed_notifications = removed;
                    }
                    if let Some(custom) = patch.custom_notifications {
                        task.custom_notifications = custom;
                    }
                    if let Some(attachments) = patch.attachments {
                        task.attachments = attachments
                            .into_iter()
                            .map(|path| path.trim().to_string())
                            .filter(|path| !path.is_empty())
                            .collect();
                    }
                    if let Some(repeat) = patch.repeat {
                        if let Some(rule) = &repeat {
                            ensure_repeat_ranges(rule)?;
                        }
                        task.repeat = repeat;
                    }
                    // The first occurrence owns the series id; every spawned
                    // occurrence inherits it so it can be found later.
                    if task.repeat.is_some() && task.repeat_series.is_none() {
                        task.repeat_series = Some(task.id.clone());
                    } else if task.repeat.is_none() {
                        task.repeat_series = None;
                    }
                    if let Some(assignee) = patch.assignee {
                        task.assignee = assignee;
                    }
                    if let Some(updated_by) = patch.updated_by {
                        task.updated_by = updated_by;
                    }
                    if let Some(external_ref) = desired_external_ref {
                        task.external_ref = external_ref;
                    }
                    if let Some(sequential) = patch.sequential {
                        task.sequential = sequential;
                    }
                    if let Some(one_off) = patch.steps_one_off {
                        task.steps_one_off = one_off;
                    }
                    if let Some(project) = path_project {
                        moved = Some((project, None));
                    } else if let Some(project) = patch.project {
                        moved = Some((project, None));
                    }
                    if let Some(parent) = patch.parent {
                        moved = Some((None, parent));
                    }
                    ensure_repeat_has_clock(task.repeat.as_ref(), task.due, task.defer)?;
                    task.modified_at = at;
                    ensure_dates_in_order(task.due, task.defer)?;
                }
                if let Some((project, parent)) = moved {
                    if parent.is_some() && project.is_some() {
                        return Err(Error::invalid("choose either a project or a parent task"));
                    }
                    let placement = if let Some(parent) = parent {
                        TaskPlacement::Parent {
                            parent,
                            position: Position::End,
                        }
                    } else if let Some(project) = project {
                        TaskPlacement::Project {
                            project,
                            position: Position::End,
                        }
                    } else {
                        TaskPlacement::Inbox(Position::End)
                    };
                    move_tasks(db, &[id.clone()], placement)?;
                }
                db.touch();
                outcome.affected.push(id.to_string());
                let title = db
                    .tasks
                    .get(&id)
                    .map(|task| task.title.clone())
                    .unwrap_or_default();
                outcome.message = Some(if title.is_empty() {
                    "Task updated".to_string()
                } else {
                    format!("Task “{title}” updated")
                });
            }
            Command::CompleteTasks { ids, completed } => {
                let completing_ids: Vec<TaskId> = if completed {
                    ids.iter()
                        .filter(|id| db.tasks.get(*id).is_some_and(|task| !task.completed))
                        .cloned()
                        .collect()
                } else {
                    Vec::new()
                };
                let board_targets = board_targets_for_completion(db, &completing_ids, at);
                let reopened_ids: Vec<TaskId> = if completed {
                    Vec::new()
                } else {
                    ids.iter()
                        .filter(|id| db.tasks.get(*id).is_some_and(|task| task.completed))
                        .cloned()
                        .collect()
                };
                for id in &ids {
                    let Some(task) = db.tasks.get(id) else {
                        continue;
                    };
                    if task.completed == completed {
                        continue;
                    }
                    if let Some(project_id) = db.effective_project(id)
                        && let Some(project) = db.projects.get(&project_id)
                        && project.status == ProjectStatus::OnHold
                    {
                        let message = if completed {
                            "Set it active before completing tasks."
                        } else {
                            "Set it active to edit the task."
                        };
                        return Err(Error::invalid(format!(
                            "Project “{}” is on hold. {message}",
                            project.name
                        )));
                    }
                }
                let mut changed = 0usize;
                let mut first_title: Option<String> = None;
                let mut completed_projects: BTreeSet<ProjectId> = BTreeSet::new();
                for id in ids {
                    let Some(task) = db.tasks.get(&id) else {
                        continue;
                    };
                    if task.completed == completed {
                        continue;
                    }
                    if completed {
                        if let Some(blocker) = crate::query::availability::sequence_blocker(db, &id)
                        {
                            let title = db
                                .tasks
                                .get(&blocker)
                                .map(|task| task.title.clone())
                                .unwrap_or_default();
                            return Err(Error::invalid(format!(
                                "Finish “{title}” first — this is a sequential list"
                            )));
                        }
                    }
                    let repeat = task.repeat.clone();
                    let removed_notifications = task.removed_notifications.clone();
                    let due = task.due;
                    let defer = task.defer;
                    let planned = task.planned;
                    let key = db.order_key_for(&id);
                    let project = task.project.clone();
                    let parent = task.parent.clone();
                    let tags = task.tags.clone();
                    let title = task.title.clone();
                    let series = task
                        .repeat_series
                        .clone()
                        .unwrap_or_else(|| task.id.clone());
                    // Priority belongs to the series unless it was changed on
                    // this occurrence alone. The first occurrence owns it.
                    let series_priority = match db.tasks.get(&series) {
                        Some(root) => root.priority,
                        None => task.priority,
                    };
                    let notes = task.notes.clone();
                    let estimate = task.estimate_min;
                    let flagged = task.flagged;
                    let fullscreen_reminder = task.fullscreen_reminder;
                    let reminder_at = task.reminder_at;
                    let reminder_match_due = task.reminder_match_due;
                    let alerts = task.alerts.clone();
                    let sequential = task.sequential;
                    let depends = task.depends.clone();
                    let annotations = task.annotations.clone();
                    let udas = task.udas.clone();
                    let assignee = task.assignee.clone();
                    let created_by = task.created_by.clone();
                    {
                        let task = db.task_mut(&id)?;
                        task.completed = completed;
                        task.completed_at = completed.then_some(at);
                        if !completed {
                            task.started_at = None;
                        }
                        if task.repeat.is_some() {
                            task.repeat_series = Some(series.clone());
                        }
                        task.modified_at = at;
                    }
                    changed += 1;
                    if first_title.is_none() {
                        first_title = Some(title.clone());
                    }
                    if completed {
                        if let Some(project) = &project {
                            completed_projects.insert(project.clone());
                        }
                        if let Some(rule) = repeat {
                            if let Some(next) = rule.next_occurrence(due, defer, at) {
                                let mut spawned = Task::new(increment_repeat_title(&title));
                                spawned.repeat_series = Some(series.clone());
                                spawned.notes = notes;
                                spawned.project = project;
                                spawned.parent = parent;
                                spawned.tags = tags;
                                spawned.due = next.due;
                                spawned.defer = next.defer;
                                spawned.planned = match (planned, due, next.due) {
                                    (Some(planned), Some(old_due), Some(new_due)) => {
                                        let days = (new_due.local_date() - old_due.local_date())
                                            .num_days();
                                        let date =
                                            planned.local_date() + chrono::Duration::days(days);
                                        Some(if planned.has_time {
                                            Stamp::on(date, planned.local_time())
                                        } else {
                                            Stamp::date_only(date)
                                        })
                                    }
                                    (planned, _, _) => planned,
                                };
                                spawned.estimate_min = estimate;
                                spawned.flagged = flagged;
                                spawned.fullscreen_reminder = fullscreen_reminder;
                                spawned.reminder_at = reminder_at;
                                spawned.reminder_match_due = reminder_match_due;
                                spawned.alerts = alerts.clone();
                                spawned.removed_notifications = removed_notifications.clone();
                                spawned.priority = series_priority;
                                spawned.sequential = sequential;
                                spawned.depends = depends.clone();
                                spawned.annotations = annotations.clone();
                                spawned.udas = udas.clone();
                                spawned.assignee = assignee.clone();
                                spawned.created_by = created_by.clone();
                                spawned.checklist = db
                                    .tasks
                                    .get(&id)
                                    .map(|task| {
                                        task.checklist
                                            .iter()
                                            .map(|item| {
                                                let mut copy = item.clone();
                                                copy.completed = false;
                                                copy
                                            })
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                let mut next_rule = rule;
                                next_rule.completed_count = next.completed_count;
                                spawned.repeat = Some(next_rule);
                                let spawned_id = spawned.id.clone();
                                db.tasks.insert(spawned_id.clone(), spawned);
                                if let Some(key) = key {
                                    db.insert_task_at(
                                        key,
                                        spawned_id.clone(),
                                        Position::After(id.clone()),
                                    );
                                }
                                outcome.created.push(spawned_id.to_string());
                            }
                        }
                    }
                    outcome.affected.push(id.to_string());
                }
                move_cards_to_done(db, board_targets, at);
                restore_cards_from_done(db, &reopened_ids, at);
                let mut auto_done: Vec<ProjectId> = Vec::new();
                if completed {
                    for project_id in completed_projects {
                        let Some(project) = db.projects.get(&project_id) else {
                            continue;
                        };
                        if !project.status.is_open()
                            || !project.complete_with_last_action
                            || project.effective_kind() == ProjectKind::SingleActions
                        {
                            continue;
                        }
                        let (done, total) = db.project_progress(&project_id);
                        if total == 0 || done != total {
                            continue;
                        }
                        let auto_archive = db.settings.auto_archive_closed_projects;
                        if let Some(project) = db.projects.get_mut(&project_id) {
                            project.status = ProjectStatus::Done;
                            project.completed_at = Some(at);
                            project.dropped_at = None;
                            project.archived = Some(auto_archive);
                            project.modified_at = at;
                        }
                        outcome.affected.push(project_id.to_string());
                        auto_done.push(project_id);
                    }
                }
                db.touch();
                let verb = if completed { "Completed" } else { "Reopened" };
                let mut message = if changed == 1 {
                    format!(
                        "{verb} task “{}”",
                        first_title.unwrap_or_else(|| "task".to_string())
                    )
                } else if changed > 1 {
                    format!("{verb} {}", task_count(changed))
                } else {
                    "Nothing to change".to_string()
                };
                if let Some(project_id) = auto_done.first() {
                    let name = db
                        .projects
                        .get(project_id)
                        .map(|project| project.name.clone())
                        .unwrap_or_default();
                    if !name.is_empty() {
                        message.push_str(&format!(" · project “{name}” done"));
                        if db.settings.auto_archive_closed_projects {
                            message.push_str(" and archived");
                        }
                    }
                }
                outcome.message = Some(message);
            }
            Command::DeleteTasks { ids } => {
                let trashed = trash_tasks(db, &ids, at);
                outcome.message = Some(format!("Moved {} to Trash", task_count(trashed.len())));
                db.touch();
            }
            Command::DeleteTaskSeries { ids } => {
                let mut members: Vec<TaskId> = Vec::new();
                for id in &ids {
                    for member in db.series_task_ids(id) {
                        let already_trashed = db
                            .tasks
                            .get(&member)
                            .is_some_and(|task| task.trashed_at.is_some());
                        if !already_trashed && !members.contains(&member) {
                            members.push(member);
                        }
                    }
                }
                let trashed = trash_tasks(db, &members, at);
                outcome.message = Some(format!(
                    "Moved {} in the series to Trash",
                    task_count(trashed.len())
                ));
                db.touch();
            }
            Command::RestoreTasks { ids } => {
                let mut restored: BTreeSet<TaskId> = BTreeSet::new();
                for id in &ids {
                    if db.tasks.contains_key(id) {
                        for descendant in db.task_subtree(id) {
                            restored.insert(descendant);
                        }
                    }
                }
                for id in &restored {
                    if let Some(task) = db.tasks.get_mut(id) {
                        task.trashed_at = None;
                        task.modified_at = at;
                    }
                }
                outcome.message = Some(format!("Restored {}", task_count(restored.len())));
                outcome.affected.extend(ids.iter().map(|id| id.to_string()));
                db.touch();
            }
            Command::PurgeTasks { ids } => {
                let removed = purge_tasks(db, &ids);
                outcome.message =
                    Some(format!("Permanently deleted {}", task_count(removed.len())));
                outcome
                    .affected
                    .extend(removed.iter().map(ToString::to_string));
                db.touch();
            }
            Command::PurgeExpiredTrash { before } => {
                let ids: Vec<TaskId> = db
                    .tasks
                    .values()
                    .filter(|task| task.trashed_at.is_some_and(|at| at < before))
                    .map(|task| task.id.clone())
                    .collect();
                let removed = purge_tasks(db, &ids);
                outcome.message = Some(if removed.is_empty() {
                    "No expired tasks to empty".to_string()
                } else {
                    format!("Emptied {} from Trash", task_count(removed.len()))
                });
                outcome
                    .affected
                    .extend(removed.iter().map(ToString::to_string));
                db.touch();
            }
            Command::ConvertOneOffToSubtasks { id } => {
                let created = convert_one_off_to_subtasks(db, &id, at)?;
                outcome
                    .created
                    .extend(created.iter().map(|id| id.to_string()));
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(if created.is_empty() {
                    "Switched to subtasks".to_string()
                } else {
                    format!("Restored {} as subtasks", task_count(created.len()))
                });
            }
            Command::SetTaskStepMode {
                id,
                sequential,
                steps_one_off,
            } => {
                let current_one_off = db.task(&id)?.steps_one_off;
                let mut converted = 0usize;
                if steps_one_off && !current_one_off {
                    converted = convert_subtasks_to_one_off(db, &id, at)?;
                } else if !steps_one_off && current_one_off {
                    let created = convert_one_off_to_subtasks(db, &id, at)?;
                    converted = created.len();
                    outcome
                        .created
                        .extend(created.iter().map(|id| id.to_string()));
                }
                {
                    let task = db.task_mut(&id)?;
                    task.sequential = sequential && !steps_one_off;
                    task.steps_one_off = steps_one_off;
                    task.modified_at = at;
                }
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(match (steps_one_off, converted) {
                    (true, 0) => "Switched to one-off steps".to_string(),
                    (true, count) => {
                        format!("Converted {} to one-off steps", task_count(count))
                    }
                    (false, 0) if sequential => "Switched to sequential".to_string(),
                    (false, 0) => "Switched to parallel".to_string(),
                    (false, count) => {
                        format!("Restored {} as subtasks", task_count(count))
                    }
                });
            }
            Command::ConvertSubtasksToOneOff { id } => {
                let count = convert_subtasks_to_one_off(db, &id, at)?;
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(if count == 0 {
                    "Switched to one-off steps".to_string()
                } else {
                    format!("Converted {} to one-off steps", task_count(count))
                });
            }
            Command::ConvertTaskToProject { id, folder } => {
                let task = db.task(&id)?.clone();
                let project_folder = folder.clone().or_else(|| {
                    task.project
                        .as_ref()
                        .and_then(|project| db.projects.get(project))
                        .and_then(|project| project.folder.clone())
                });
                if let Some(folder) = &project_folder {
                    db.folder(folder)?;
                }
                ensure_unique_project_name(db, project_folder.as_ref(), &task.title, None)?;
                let mut project = Project::new(task.title.clone());
                project.notes = task.notes.clone();
                project.folder = project_folder.clone();
                project.tags = task.tags.clone();
                project.due = task.due;
                project.defer = task.defer;
                project.planned = task.planned;
                project.flagged = task.flagged;
                project.fullscreen_reminder = task.fullscreen_reminder;
                project.alerts = task.alerts.clone();
                project.removed_notifications = task.removed_notifications.clone();
                project.custom_notifications = task.custom_notifications.clone();
                project.icon = IconSpec::default();
                project.attachments = clean_attachments(task.attachments.clone());
                project.created_at = task.created_at;
                if task.sequential {
                    project.kind = ProjectKind::Sequential;
                    project.sequential = true;
                }
                project.modified_at = at;
                // The task's top-level subtasks become the project's tasks.
                project.task_order = task.child_order.clone();
                for child in &task.child_order {
                    if let Some(child) = db.tasks.get_mut(child) {
                        child.parent = None;
                        child.project = Some(project.id.clone());
                        child.modified_at = at;
                    }
                }
                let project_id = project.id.clone();
                db.projects.insert(project_id.clone(), project);
                db.insert_container(
                    project_folder,
                    ContainerId::Project(project_id.clone()),
                    ContainerPosition::End,
                );
                // Projects have no checklist, so any remaining items become
                // tasks instead of silently disappearing.
                for item in &task.checklist {
                    let mut step = Task::new(item.title.clone());
                    step.project = Some(project_id.clone());
                    step.completed = item.completed;
                    if item.completed {
                        step.completed_at = Some(at);
                    }
                    step.modified_at = at;
                    let step_id = step.id.clone();
                    db.tasks.insert(step_id.clone(), step);
                    if let Some(project) = db.projects.get_mut(&project_id) {
                        project.task_order.push(step_id);
                    }
                }
                db.detach_task(&id);
                db.tasks.remove(&id);
                remove_task_placements(db, std::slice::from_ref(&id));
                outcome.created.push(project_id.to_string());
                let name = db
                    .projects
                    .get(&project_id)
                    .map(|project| project.name.clone())
                    .unwrap_or_default();
                outcome.message = Some(if name.is_empty() {
                    "Converted to a project".to_string()
                } else {
                    format!("Converted to project “{name}”")
                });
                db.touch();
            }
            Command::MoveTasks { ids, placement } => {
                move_tasks(db, &ids, placement)?;
                outcome.affected.extend(ids.iter().map(|id| id.to_string()));
                db.touch();
                outcome.message = Some(format!("Moved {}", task_count(ids.len())));
            }
            Command::MoveTasksToHeading {
                ids,
                placement,
                heading,
            } => {
                let project = match &placement {
                    TaskPlacement::Project { project, .. } => Some(project.clone()),
                    _ => None,
                };
                if let (Some(project), Some(heading)) = (&project, &heading) {
                    let project = db.project(project)?;
                    if !project.headings.iter().any(|item| &item.id == heading) {
                        return Err(Error::invalid("heading does not belong to this project"));
                    }
                }
                move_tasks(db, &ids, placement)?;
                if project.is_some() {
                    for id in &ids {
                        let task = db.task_mut(id)?;
                        task.heading = heading.clone();
                        task.modified_at = at;
                    }
                }
                outcome.affected.extend(ids.iter().map(|id| id.to_string()));
                db.touch();
                outcome.message = Some(format!("Moved {} to a heading", task_count(ids.len())));
            }
            Command::MoveTasksAdjusted { ids, placement } => {
                let conflicts = date_conflicts_for_move(db, &ids, &placement);
                for conflict in &conflicts {
                    let task = db.task_mut(&conflict.task)?;
                    if let Some((_, to)) = conflict.due {
                        task.due = Some(to);
                    }
                    if let Some((_, to)) = conflict.defer {
                        task.defer = Some(to);
                    }
                }
                move_tasks(db, &ids, placement)?;
                outcome.affected.extend(ids.iter().map(|id| id.to_string()));
                db.touch();
                outcome.message = Some(if conflicts.is_empty() {
                    format!("Moved {}", task_count(ids.len()))
                } else {
                    format!(
                        "Moved {}; adjusted {} date(s)",
                        task_count(ids.len()),
                        conflicts.len()
                    )
                });
            }
            Command::SetTaskTags { ids, add, remove } => {
                for id in &ids {
                    let task = db.task_mut(id)?;
                    for tag in &add {
                        task.tags.insert(tag.clone());
                    }
                    for tag in &remove {
                        task.tags.remove(tag);
                    }
                    task.modified_at = at;
                }
                outcome.affected.extend(ids.iter().map(|id| id.to_string()));
                db.touch();
                outcome.message = Some(format!("Tagged {}", task_count(ids.len())));
            }
            Command::SetTaskFlag { ids, flagged } => {
                for id in &ids {
                    let task = db.task_mut(id)?;
                    task.flagged = flagged;
                    task.modified_at = at;
                }
                outcome.affected.extend(ids.iter().map(|id| id.to_string()));
                db.touch();
                outcome.message = Some(format!(
                    "{} {}",
                    if flagged { "Flagged" } else { "Unflagged" },
                    task_count(ids.len())
                ));
            }
            Command::SetTaskPriority {
                ids,
                priority,
                series,
            } => {
                let mut targets: Vec<TaskId> = Vec::new();
                for id in &ids {
                    let members = if series {
                        db.series_task_ids(id)
                    } else {
                        vec![id.clone()]
                    };
                    for member in members {
                        if !targets.contains(&member) {
                            targets.push(member);
                        }
                    }
                }
                for id in &targets {
                    let task = db.task_mut(id)?;
                    task.priority = priority;
                    task.modified_at = at;
                }
                outcome
                    .affected
                    .extend(targets.iter().map(|id| id.to_string()));
                db.touch();
                outcome.message = Some(match priority {
                    Some(priority) => format!(
                        "Priority set to {} for {}{}",
                        priority.label().to_lowercase(),
                        task_count(targets.len()),
                        if series { " in the series" } else { "" }
                    ),
                    None => format!(
                        "Priority cleared for {}{}",
                        task_count(targets.len()),
                        if series { " in the series" } else { "" }
                    ),
                });
            }
            Command::AddChecklistItem {
                task: task_id,
                title,
                position,
            } => {
                let title = title.trim();
                if title.is_empty() {
                    return Err(Error::invalid("checklist item cannot be empty"));
                }
                let task = db.task_mut(&task_id)?;
                let item = ChecklistItem::new(title);
                let index = position.unwrap_or(task.checklist.len());
                let index = index.min(task.checklist.len());
                task.checklist.insert(index, item.clone());
                task.modified_at = at;
                outcome.created.push(item.id.to_string());
                outcome.affected.push(task_id.to_string());
                db.touch();
                outcome.message = Some(format!("Checklist step “{title}” added"));
            }
            Command::UpdateChecklistItem {
                task: task_id,
                item,
                title,
                completed,
            } => {
                let title = title.trim();
                if title.is_empty() {
                    return Err(Error::invalid("checklist item cannot be empty"));
                }
                let task = db.task_mut(&task_id)?;
                let Some(item) = task.checklist.iter_mut().find(|entry| entry.id == item) else {
                    return Err(Error::invalid("checklist item not found"));
                };
                item.title = title.to_string();
                if let Some(completed) = completed {
                    item.completed = completed;
                }
                task.modified_at = at;
                outcome.affected.push(task_id.to_string());
                db.touch();
                outcome.message = Some(match completed {
                    Some(true) => format!("Checklist step “{title}” completed"),
                    Some(false) => format!("Checklist step “{title}” reopened"),
                    None => format!("Checklist step “{title}” updated"),
                });
            }
            Command::MoveChecklistItem {
                task: task_id,
                item,
                to,
            } => {
                let task = db.task_mut(&task_id)?;
                let Some(index) = task.checklist.iter().position(|entry| entry.id == item) else {
                    return Err(Error::invalid("checklist item not found"));
                };
                let entry = task.checklist.remove(index);
                let target = to.min(task.checklist.len());
                task.checklist.insert(target, entry);
                task.modified_at = at;
                outcome.affected.push(task_id.to_string());
                db.touch();
                outcome.message = Some("Checklist step reordered".to_string());
            }
            Command::DeleteChecklistItem {
                task: task_id,
                item,
            } => {
                let task = db.task_mut(&task_id)?;
                let before = task.checklist.len();
                task.checklist.retain(|entry| entry.id != item);
                if task.checklist.len() == before {
                    return Err(Error::invalid("checklist item not found"));
                }
                task.modified_at = at;
                outcome.affected.push(task_id.to_string());
                db.touch();
                outcome.message = Some("Checklist step deleted".to_string());
            }
            Command::CreateProject(new_project) => {
                let name = new_project.name.trim();
                if name.is_empty() {
                    return Err(Error::invalid("project name cannot be empty"));
                }
                if let Some(folder) = &new_project.folder {
                    db.folder(folder)?;
                }
                ensure_unique_project_name(db, new_project.folder.as_ref(), name, None)?;
                let mut project = Project::new(name);
                project.notes = new_project.notes;
                project.folder = new_project.folder.clone();
                project.tags = new_project.tags.into_iter().collect();
                project.due = new_project.due;
                project.defer = new_project.defer;
                project.planned = new_project.planned;
                ensure_dates_in_order(project.due, project.defer)?;
                let review_days = new_project
                    .review_interval_days
                    .unwrap_or(db.settings.default_review_days);
                ensure_review_days(review_days)?;
                project.review_interval_days = review_days;
                project.complete_with_last_action = new_project.complete_with_last_action;
                project.next_review = new_project.next_review.unwrap_or_else(|| {
                    local_date(at) + chrono::Duration::days(project.review_interval_days as i64)
                });
                // `sequential: true` is the older way to ask for a sequential
                // project, and must keep working for callers that never set
                // `kind`.
                project.kind =
                    if new_project.sequential && new_project.kind == ProjectKind::Parallel {
                        ProjectKind::Sequential
                    } else {
                        new_project.kind
                    };
                project.sequential = project.kind == ProjectKind::Sequential;
                project.icon = new_project.icon;
                project.attachments = clean_attachments(new_project.attachments);
                project.fullscreen_reminder = new_project.fullscreen_reminder;
                project.archived = Some(new_project.archived);
                project.alerts = new_project.alerts;
                project.removed_notifications = new_project.removed_notifications;
                project.custom_notifications = new_project.custom_notifications;
                project.modified_at = at;
                let id = project.id.clone();
                db.projects.insert(id.clone(), project);
                db.insert_container(
                    new_project.folder,
                    ContainerId::Project(id.clone()),
                    new_project.position,
                );
                db.touch();
                outcome.created.push(id.to_string());
                outcome.message = Some(format!("Project “{name}” added"));
            }
            Command::UpdateProjectAdjusted { id, patch } => {
                Command::UpdateProject {
                    id: id.clone(),
                    patch,
                }
                .apply(db, at)?;
                let adjusted = db.clamp_tasks_in_project(&id);
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(if adjusted > 0 {
                    format!("Project updated; adjusted {} task date(s)", adjusted)
                } else {
                    "Project updated".to_string()
                });
            }
            Command::UpdateProject { id, patch } => {
                if let Some(name) = &patch.name {
                    let name = name.trim();
                    if name.is_empty() {
                        return Err(Error::invalid("project name cannot be empty"));
                    }
                    let folder = db.project(&id)?.folder.clone();
                    ensure_unique_project_name(db, folder.as_ref(), name, Some(&id))?;
                }
                let folder_change = patch.folder.clone();
                {
                    let project = db.project_mut(&id)?;
                    if let Some(name) = patch.name {
                        project.name = name.trim().to_string();
                    }
                    if let Some(notes) = patch.notes {
                        project.notes = notes;
                    }
                    if let Some(tags) = patch.tags {
                        project.tags = tags;
                    }
                    if let Some(flagged) = patch.flagged {
                        project.flagged = flagged;
                    }
                    if let Some(due) = patch.due {
                        project.due = due;
                    }
                    if let Some(defer) = patch.defer {
                        project.defer = defer;
                    }
                    if let Some(planned) = patch.planned {
                        project.planned = planned;
                    }
                    ensure_dates_in_order(project.due, project.defer)?;
                    if let Some(complete) = patch.complete_with_last_action {
                        project.complete_with_last_action = complete;
                    }
                    if let Some(archived) = patch.archived {
                        project.archived = Some(archived);
                    }
                    if let Some(interval) = patch.review_interval_days {
                        ensure_review_days(interval)?;
                        project.review_interval_days = interval;
                        // Changing the cadence moves the next review with it
                        // unless the caller also supplied an explicit date.
                        if patch.next_review.is_none() {
                            let base = project.last_reviewed.unwrap_or_else(|| local_date(at));
                            project.next_review = base
                                .checked_add_signed(chrono::Duration::days(
                                    project.review_interval_days as i64,
                                ))
                                .unwrap_or(base);
                        }
                    }
                    if let Some(review) = patch.next_review {
                        project.next_review = review;
                    }
                    if let Some(icon) = patch.icon {
                        project.icon = icon;
                    }
                    if let Some(attachments) = patch.attachments {
                        project.attachments = clean_attachments(attachments);
                    }
                    if let Some(alerts) = patch.alerts {
                        project.alerts = alerts;
                    }
                    if let Some(removed) = patch.removed_notifications {
                        project.removed_notifications = removed;
                    }
                    if let Some(custom) = patch.custom_notifications {
                        project.custom_notifications = custom;
                    }
                    if let Some(fullscreen) = patch.fullscreen_reminder {
                        project.fullscreen_reminder = fullscreen;
                    }
                    if let Some(kind) = patch.kind {
                        project.kind = kind;
                        project.sequential = kind == ProjectKind::Sequential;
                    }
                    if let Some(sequential) = patch.sequential {
                        project.sequential = sequential;
                        if patch.kind.is_none() {
                            project.kind = if sequential {
                                ProjectKind::Sequential
                            } else {
                                ProjectKind::Parallel
                            };
                        }
                    }
                    project.modified_at = at;
                }
                if let Some(folder) = folder_change {
                    if let Some(folder) = &folder {
                        db.folder(folder)?;
                    }
                    db.detach_container(&ContainerId::Project(id.clone()));
                    db.insert_container(
                        folder,
                        ContainerId::Project(id.clone()),
                        ContainerPosition::End,
                    );
                }
                db.touch();
                outcome.affected.push(id.to_string());
                let name = db
                    .projects
                    .get(&id)
                    .map(|project| project.name.clone())
                    .unwrap_or_default();
                outcome.message = Some(if name.is_empty() {
                    "Project updated".to_string()
                } else {
                    format!("Project “{name}” updated")
                });
            }
            Command::SetProjectStatus { id, status } => {
                let previous = db.project(&id)?.status;
                let currently_archived = db.project(&id)?.is_archived();
                if previous == status && !(status.is_open() && currently_archived) {
                    return Ok(outcome);
                }
                let auto_archive = db.settings.auto_archive_closed_projects;
                {
                    let project = db.project_mut(&id)?;
                    project.status = status;
                    project.modified_at = at;
                    match status {
                        ProjectStatus::Done => {
                            project.completed_at = Some(at);
                            project.dropped_at = None;
                            project.archived = Some(auto_archive);
                        }
                        ProjectStatus::Dropped => {
                            project.dropped_at = Some(at);
                            project.completed_at = None;
                            project.archived = Some(auto_archive);
                        }
                        ProjectStatus::Active | ProjectStatus::OnHold => {
                            project.completed_at = None;
                            project.dropped_at = None;
                            project.archived = Some(false);
                        }
                    }
                }
                if status == ProjectStatus::Done {
                    let tasks = db.tasks_in_project(&id, true);
                    let completing: Vec<TaskId> = tasks
                        .iter()
                        .filter(|task_id| {
                            db.tasks.get(*task_id).is_some_and(|task| !task.completed)
                        })
                        .cloned()
                        .collect();
                    let board_targets = board_targets_for_completion(db, &completing, at);
                    for task_id in tasks {
                        if let Some(task) = db.tasks.get_mut(&task_id) {
                            if !task.completed {
                                task.completed = true;
                                task.completed_at = Some(at);
                                task.modified_at = at;
                            }
                        }
                    }
                    move_cards_to_done(db, board_targets, at);
                }
                db.touch();
                outcome.affected.push(id.to_string());
                let name = db
                    .projects
                    .get(&id)
                    .map(|project| project.name.clone())
                    .unwrap_or_default();
                let archived_note = if status.is_closed() && auto_archive {
                    " and archived"
                } else {
                    ""
                };
                outcome.message = Some(if name.is_empty() {
                    format!(
                        "Project marked {}{archived_note}",
                        status.label().to_lowercase()
                    )
                } else {
                    format!(
                        "Project “{name}” marked {}{archived_note}",
                        status.label().to_lowercase()
                    )
                });
            }
            Command::CompleteReview { id, reviewed_on } => {
                let interval = db.project(&id)?.review_interval_days.max(1) as i64;
                let project = db.project_mut(&id)?;
                project.next_review = reviewed_on + chrono::Duration::days(interval);
                project.last_reviewed = Some(reviewed_on);
                project.modified_at = at;
                db.touch();
                outcome.affected.push(id.to_string());
                let name = db
                    .projects
                    .get(&id)
                    .map(|project| project.name.clone())
                    .unwrap_or_default();
                outcome.message = Some(if name.is_empty() {
                    "Project reviewed".to_string()
                } else {
                    format!("Project “{name}” reviewed")
                });
            }
            Command::MoveProject { id, placement } => {
                let project = db.project(&id)?;
                if let Some(parent) = &placement.parent {
                    if project.folder.as_ref() == Some(parent) {
                        // Already there; still honour ordering.
                    }
                    db.folder(parent)?;
                }
                db.detach_container(&ContainerId::Project(id.clone()));
                db.insert_container(
                    placement.parent,
                    ContainerId::Project(id.clone()),
                    placement.position,
                );
                db.touch();
                outcome.affected.push(id.to_string());
                let name = db
                    .projects
                    .get(&id)
                    .map(|project| project.name.clone())
                    .unwrap_or_default();
                outcome.message = Some(if name.is_empty() {
                    "Project moved".to_string()
                } else {
                    format!("Project “{name}” moved")
                });
            }
            Command::DeleteProject { id } => {
                if db
                    .locked
                    .contains(&crate::ids::ContainerId::Project(id.clone()))
                {
                    return Err(Error::invalid("Unlock this project before deleting it"));
                }
                let name = db.project(&id)?.name.clone();
                let trashed = trash_project(db, &id, at);
                db.touch();
                outcome.message = Some(if trashed == 0 {
                    format!("Project “{name}” deleted")
                } else {
                    format!(
                        "Project “{name}” deleted; {} moved to Trash",
                        task_count(trashed)
                    )
                });
            }
            Command::CreateFolder {
                name,
                parent,
                position,
                fullscreen_reminder,
            } => {
                let name = name.trim();
                if name.is_empty() {
                    return Err(Error::invalid("folder name cannot be empty"));
                }
                if let Some(parent) = &parent {
                    db.folder(parent)?;
                }
                ensure_unique_folder_name(db, parent.as_ref(), name, None)?;
                let mut folder = Folder::new(name);
                folder.parent = parent.clone();
                folder.fullscreen_reminder = fullscreen_reminder;
                let id = folder.id.clone();
                db.folders.insert(id.clone(), folder);
                db.insert_container(parent, ContainerId::Folder(id.clone()), position);
                db.touch();
                outcome.created.push(id.to_string());
                outcome.message = Some(format!("Folder “{name}” added"));
            }
            Command::RenameFolder { id, name } => {
                let name = name.trim();
                if name.is_empty() {
                    return Err(Error::invalid("folder name cannot be empty"));
                }
                let parent = db.folder(&id)?.parent.clone();
                ensure_unique_folder_name(db, parent.as_ref(), name, Some(&id))?;
                db.folder_mut(&id)?.name = name.to_string();
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(format!("Folder renamed to “{name}”"));
            }
            Command::MoveFolder { id, placement } => {
                if let Some(parent) = &placement.parent {
                    if parent == &id {
                        return Err(Error::invalid("a folder cannot contain itself"));
                    }
                    if db.folder_descendants(&id).contains(parent) {
                        return Err(Error::invalid("cannot move a folder into its descendant"));
                    }
                    db.folder(parent)?;
                }
                db.detach_container(&ContainerId::Folder(id.clone()));
                db.insert_container(
                    placement.parent,
                    ContainerId::Folder(id.clone()),
                    placement.position,
                );
                db.touch();
                outcome.affected.push(id.to_string());
                let name = db
                    .folders
                    .get(&id)
                    .map(|folder| folder.name.clone())
                    .unwrap_or_default();
                outcome.message = Some(if name.is_empty() {
                    "Folder moved".to_string()
                } else {
                    format!("Folder “{name}” moved")
                });
            }
            Command::DeleteFolder { id } => {
                db.folder(&id)?;
                if crate::lock::container_contains_locked(
                    db,
                    &crate::ids::ContainerId::Folder(id.clone()),
                ) {
                    return Err(Error::invalid(
                        "Unlock locked items inside this folder before deleting it",
                    ));
                }
                // A folder owns everything below it, so deleting one takes its
                // nested folders and their projects with it. Tasks inside those
                // projects move to Trash, the same as deleting a project on its
                // own. The store snapshots before the command runs, so Undo
                // restores the whole tree and its tasks in one step.
                let mut folders = db.folder_descendants(&id);
                folders.push(id.clone());
                let projects: Vec<ProjectId> = db
                    .projects
                    .values()
                    .filter(|project| {
                        project
                            .folder
                            .as_ref()
                            .is_some_and(|folder| folders.contains(folder))
                    })
                    .map(|project| project.id.clone())
                    .collect();
                let mut trashed = 0;
                for project in &projects {
                    trashed += trash_project(db, project, at);
                }
                remove_folder_tree(db, &id);
                db.touch();
                outcome.message = Some(if projects.is_empty() && trashed == 0 {
                    "Folder deleted".to_string()
                } else {
                    format!(
                        "Folder deleted; {} and {} moved to Trash",
                        project_count(projects.len()),
                        task_count(trashed)
                    )
                });
            }
            Command::SetProjectStatuses { ids, status } => {
                for id in ids.iter() {
                    Command::SetProjectStatus {
                        id: id.clone(),
                        status,
                    }
                    .apply(db, at)?;
                }
                outcome.affected.extend(ids.iter().map(|id| id.to_string()));
                outcome.message = Some(format!(
                    "{} marked {}",
                    item_count(ids.len(), "project", "projects"),
                    status.label().to_lowercase()
                ));
            }
            Command::CreateHeading { project, title } => {
                let title = title.trim();
                if title.is_empty() {
                    return Err(Error::invalid("heading title cannot be empty"));
                }
                let project = db.project_mut(&project)?;
                project.headings.push(ProjectHeading::new(title));
                project.modified_at = at;
                db.touch();
                outcome.message = Some("Heading added".to_string());
            }
            Command::RenameHeading {
                project,
                heading,
                title,
            } => {
                let title = title.trim();
                if title.is_empty() {
                    return Err(Error::invalid("heading title cannot be empty"));
                }
                let project = db.project_mut(&project)?;
                let Some(heading) = project.headings.iter_mut().find(|item| item.id == heading)
                else {
                    return Err(Error::invalid("heading not found"));
                };
                heading.title = title.to_string();
                project.modified_at = at;
                db.touch();
                outcome.message = Some("Heading renamed".to_string());
            }
            Command::DeleteHeading { project, heading } => {
                {
                    let project = db.project_mut(&project)?;
                    project.headings.retain(|item| item.id != heading);
                    project.modified_at = at;
                }
                for task in db.tasks.values_mut() {
                    if task.project.as_ref() == Some(&project)
                        && task.heading.as_ref() == Some(&heading)
                    {
                        task.heading = None;
                        task.modified_at = at;
                    }
                }
                db.touch();
                outcome.message = Some("Heading deleted".to_string());
            }
            Command::SetTaskHeading { id, heading } => {
                if let Some(heading) = &heading {
                    let project_id = db
                        .tasks
                        .get(&id)
                        .and_then(|task| task.project.clone())
                        .ok_or_else(|| Error::invalid("task is not in a project"))?;
                    let project = db.project(&project_id)?;
                    if !project.headings.iter().any(|item| &item.id == heading) {
                        return Err(Error::invalid("heading does not belong to this project"));
                    }
                }
                let task = db
                    .tasks
                    .get_mut(&id)
                    .ok_or_else(|| Error::invalid("task not found"))?;
                task.heading = heading;
                task.modified_at = at;
                db.touch();
                outcome.message = Some("Task heading updated".to_string());
            }
            Command::MoveHeading {
                project,
                heading,
                before,
            } => {
                let project = db.project_mut(&project)?;
                let Some(index) = project.headings.iter().position(|item| item.id == heading)
                else {
                    return Err(Error::invalid("heading not found"));
                };
                let item = project.headings.remove(index);
                let insert = match before {
                    Some(before) if before != heading => project
                        .headings
                        .iter()
                        .position(|item| item.id == before)
                        .ok_or_else(|| Error::invalid("target heading not found"))?,
                    Some(_) => index,
                    None => project.headings.len(),
                };
                project
                    .headings
                    .insert(insert.min(project.headings.len()), item);
                project.modified_at = at;
                db.touch();
                outcome.message = Some("Heading moved".to_string());
            }
            Command::ArchiveProjects { ids, archived } => {
                let mut changed = 0usize;
                for id in ids {
                    let Some(project) = db.projects.get_mut(&id) else {
                        continue;
                    };
                    if project.is_archived() == archived {
                        continue;
                    }
                    project.archived = Some(archived);
                    project.modified_at = at;
                    changed += 1;
                    outcome.affected.push(id.to_string());
                }
                if changed > 0 {
                    db.touch();
                }
                outcome.message = Some(format!(
                    "{} {}",
                    if archived { "Archived" } else { "Unarchived" },
                    item_count(changed, "project", "projects")
                ));
            }
            Command::DeleteContainers { projects, folders } => {
                for folder in &folders {
                    if crate::lock::container_contains_locked(
                        db,
                        &crate::ids::ContainerId::Folder(folder.clone()),
                    ) {
                        return Err(Error::invalid(
                            "Unlock locked items inside the selected items before deleting them",
                        ));
                    }
                }
                for project in &projects {
                    if crate::lock::container_contains_locked(
                        db,
                        &crate::ids::ContainerId::Project(project.clone()),
                    ) {
                        return Err(Error::invalid(
                            "Unlock the selected locked items before deleting them",
                        ));
                    }
                }
                let selected_folders: Vec<FolderId> = folders
                    .iter()
                    .filter(|id| db.folders.contains_key(*id))
                    .cloned()
                    .collect();
                let mut folder_ids = BTreeSet::new();
                for folder in &selected_folders {
                    folder_ids.insert(folder.clone());
                    folder_ids.extend(db.folder_descendants(folder));
                }
                let mut project_ids: BTreeSet<ProjectId> = projects
                    .iter()
                    .filter(|id| db.projects.contains_key(*id))
                    .cloned()
                    .collect();
                for project in db.projects.values() {
                    if project
                        .folder
                        .as_ref()
                        .is_some_and(|folder| folder_ids.contains(folder))
                    {
                        project_ids.insert(project.id.clone());
                    }
                }
                let mut trashed = 0;
                for project in &project_ids {
                    trashed += trash_project(db, project, at);
                }
                for folder in &selected_folders {
                    if db.folders.contains_key(folder) {
                        remove_folder_tree(db, folder);
                    }
                }
                db.touch();
                outcome
                    .affected
                    .extend(project_ids.iter().map(|id| id.to_string()));
                outcome
                    .affected
                    .extend(selected_folders.iter().map(|id| id.to_string()));
                outcome.message = Some(if trashed == 0 {
                    format!(
                        "{} deleted",
                        item_count(project_ids.len() + selected_folders.len(), "item", "items")
                    )
                } else {
                    format!(
                        "{} deleted; {} moved to Trash",
                        item_count(project_ids.len() + selected_folders.len(), "item", "items"),
                        task_count(trashed)
                    )
                });
            }
            Command::CreateTag {
                name,
                parent,
                status,
                location,
                position,
            } => {
                let name = name.trim();
                if name.is_empty() {
                    return Err(Error::invalid("tag name cannot be empty"));
                }
                if let Some(parent) = &parent {
                    db.tag(parent)?;
                }
                ensure_unique_tag_name(db, parent.as_ref(), name, None)?;
                let mut tag = Tag::new(name);
                tag.parent = parent.clone();
                tag.status = status;
                tag.location = location;
                let id = tag.id.clone();
                db.tags.insert(id.clone(), tag);
                match &parent {
                    Some(parent) => {
                        if let Some(parent_tag) = db.tags.get_mut(parent) {
                            let index = match position {
                                Position::Start => 0,
                                Position::End => usize::MAX,
                                Position::Index(index) => index,
                                _ => usize::MAX,
                            };
                            let index = index.min(parent_tag.child_order.len());
                            parent_tag.child_order.insert(index, id.clone());
                        }
                    }
                    None => {
                        let index = match position {
                            Position::Start => 0,
                            Position::End => usize::MAX,
                            Position::Index(index) => index,
                            _ => usize::MAX,
                        };
                        let index = index.min(db.tag_roots.len());
                        db.tag_roots.insert(index, id.clone());
                    }
                }
                db.touch();
                outcome.created.push(id.to_string());
                outcome.message = Some(format!("Tag “{name}” added"));
            }
            Command::UpdateTag { id, patch } => {
                let old_parent = db.tag(&id)?.parent.clone();
                if let Some(name) = &patch.name {
                    let name = name.trim();
                    if name.is_empty() {
                        return Err(Error::invalid("tag name cannot be empty"));
                    }
                    let parent = patch.parent.clone().unwrap_or(old_parent.clone());
                    ensure_unique_tag_name(db, parent.as_ref(), name, Some(&id))?;
                }
                if let Some(Some(parent)) = &patch.parent {
                    if parent == &id {
                        return Err(Error::invalid("a tag cannot contain itself"));
                    }
                    if db.tag_descendants(&id).contains(parent) {
                        return Err(Error::invalid("cannot move a tag into its descendant"));
                    }
                    db.tag(parent)?;
                }
                {
                    let tag = db.tag_mut(&id)?;
                    if let Some(name) = patch.name {
                        tag.name = name.trim().to_string();
                    }
                    if let Some(status) = patch.status {
                        tag.status = status;
                    }
                    if let Some(location) = patch.location {
                        tag.location = location;
                    }
                    tag.modified_at = at;
                }
                if let Some(new_parent) = patch.parent {
                    let other_children = match &new_parent {
                        Some(parent) => db
                            .tags
                            .get(parent)
                            .map(|tag| tag.child_order.clone())
                            .unwrap_or_default(),
                        None => db.tag_roots.clone(),
                    };
                    let mut list = other_children;
                    list.retain(|child| child != &id);
                    list.push(id.clone());
                    match new_parent.clone() {
                        Some(parent) => {
                            if let Some(parent_tag) = db.tags.get_mut(&parent) {
                                parent_tag.child_order = list;
                            }
                        }
                        None => db.tag_roots = list,
                    }
                    match &old_parent {
                        Some(parent) if Some(parent) != new_parent.as_ref() => {
                            if let Some(old) = db.tags.get_mut(parent) {
                                old.child_order.retain(|child| child != &id);
                            }
                        }
                        None if new_parent.is_some() => {
                            db.tag_roots.retain(|child| child != &id);
                        }
                        _ => {}
                    }
                    db.tag_mut(&id)?.parent = new_parent;
                }
                db.touch();
                outcome.affected.push(id.to_string());
                let name = db
                    .tags
                    .get(&id)
                    .map(|tag| tag.name.clone())
                    .unwrap_or_default();
                outcome.message = Some(if name.is_empty() {
                    "Tag updated".to_string()
                } else {
                    format!("Tag “{name}” updated")
                });
            }
            Command::DeleteTag { id } => {
                let tag = db.tag(&id)?.clone();
                let parent = tag.parent.clone();
                for child in tag.child_order.clone() {
                    let index = match &parent {
                        Some(parent) => db
                            .tags
                            .get(parent)
                            .map(|tag| tag.child_order.len())
                            .unwrap_or(0),
                        None => db.tag_roots.len(),
                    };
                    match &parent {
                        Some(parent_id) => {
                            if let Some(parent_tag) = db.tags.get_mut(parent_id) {
                                parent_tag.child_order.insert(index, child.clone());
                            }
                        }
                        None => db.tag_roots.insert(index, child.clone()),
                    }
                    db.tags.get_mut(&child).unwrap().parent = parent.clone();
                }
                if let Some(parent) = &parent {
                    if let Some(parent_tag) = db.tags.get_mut(parent) {
                        parent_tag.child_order.retain(|child| child != &id);
                    }
                } else {
                    db.tag_roots.retain(|child| child != &id);
                }
                for task in db.tasks.values_mut() {
                    task.tags.remove(&id);
                }
                for project in db.projects.values_mut() {
                    project.tags.remove(&id);
                }
                db.tags.remove(&id);
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(format!("Tag “{}” deleted", tag.name));
            }
            Command::SavePerspective { mut perspective } => {
                let name = perspective.name.trim();
                if name.is_empty() {
                    return Err(Error::invalid("perspective name cannot be empty"));
                }
                perspective.name = name.to_string();
                if perspective.id.as_str().is_empty() {
                    perspective.id = PerspectiveId::new();
                }
                if !db.perspectives.contains_key(&perspective.id) {
                    let next = db
                        .perspectives
                        .values()
                        .map(|item| item.position)
                        .max()
                        .unwrap_or(0)
                        + 1;
                    perspective.position = next;
                }
                let id = perspective.id.clone();
                let name = perspective.name.clone();
                db.perspectives.insert(id.clone(), perspective);
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(format!("Perspective “{name}” saved"));
            }
            Command::DeletePerspective { id } => {
                let name = db
                    .perspectives
                    .get(&id)
                    .map(|perspective| perspective.name.clone())
                    .unwrap_or_default();
                db.perspectives.remove(&id);
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(if name.is_empty() {
                    "Perspective deleted".to_string()
                } else {
                    format!("Perspective “{name}” deleted")
                });
            }
            Command::AnnotateTasks { ids, text } => {
                let text = text.trim();
                if text.is_empty() {
                    return Err(Error::invalid("annotation text cannot be empty"));
                }
                let mut changed = 0usize;
                for id in &ids {
                    let task = db
                        .tasks
                        .get_mut(id)
                        .ok_or_else(|| Error::not_found("task", id.to_string()))?;
                    if task.is_trashed() {
                        continue;
                    }
                    task.annotations.push(Annotation::new(text, at));
                    task.modified_at = at;
                    changed += 1;
                }
                if changed == 0 {
                    return Err(Error::invalid("no open task matched"));
                }
                outcome.affected.extend(ids.iter().map(ToString::to_string));
                outcome.message = Some(format!("Annotated {}", task_count(changed)));
                db.touch();
            }
            Command::DenotateTasks { ids, text, all } => {
                let needle = text.as_deref().map(|value| value.trim().to_string());
                if !all && needle.as_deref().is_none_or(str::is_empty) {
                    return Err(Error::invalid("name an annotation to remove or use --all"));
                }
                let lower = needle.as_deref().unwrap_or("").to_lowercase();
                let mut removals: Vec<(TaskId, Vec<AnnotationId>)> = Vec::new();
                for id in &ids {
                    let Some(task) = db.tasks.get(id) else {
                        continue;
                    };
                    if task.is_trashed() {
                        continue;
                    }
                    let targets: Vec<AnnotationId> = if all {
                        task.annotations
                            .iter()
                            .map(|item| item.id.clone())
                            .collect()
                    } else if let Some(exact) = task
                        .annotations
                        .iter()
                        .find(|item| item.text.trim() == needle.as_deref().unwrap_or(""))
                    {
                        vec![exact.id.clone()]
                    } else if let Some(partial) = task
                        .annotations
                        .iter()
                        .find(|item| item.text.to_lowercase().contains(&lower))
                    {
                        vec![partial.id.clone()]
                    } else {
                        Vec::new()
                    };
                    if !targets.is_empty() {
                        removals.push((id.clone(), targets));
                    }
                }
                let removed: usize = removals.iter().map(|(_, targets)| targets.len()).sum();
                if removed == 0 {
                    return Err(Error::invalid("no matching annotation"));
                }
                for (id, targets) in &removals {
                    if let Some(task) = db.tasks.get_mut(id) {
                        task.annotations.retain(|item| !targets.contains(&item.id));
                        task.modified_at = at;
                    }
                }
                outcome
                    .affected
                    .extend(removals.iter().map(|(id, _)| id.to_string()));
                outcome.message = Some(format!(
                    "Removed {}",
                    item_count(removed, "annotation", "annotations")
                ));
                db.touch();
            }
            Command::SetTaskStarted { ids, started } => {
                let mut changed = 0usize;
                let mut title: Option<String> = None;
                for id in &ids {
                    let Some(task) = db.tasks.get_mut(id) else {
                        continue;
                    };
                    if task.is_trashed() || task.completed {
                        continue;
                    }
                    if started {
                        if task.started_at.is_none() {
                            task.started_at = Some(at);
                            task.modified_at = at;
                            changed += 1;
                            if title.is_none() {
                                title = Some(task.title.clone());
                            }
                        }
                    } else if task.started_at.take().is_some() {
                        task.modified_at = at;
                        changed += 1;
                        if title.is_none() {
                            title = Some(task.title.clone());
                        }
                    }
                }
                if changed == 0 {
                    outcome.message = Some(if started {
                        "Nothing to start".to_string()
                    } else {
                        "Nothing to stop".to_string()
                    });
                } else {
                    outcome.affected.extend(ids.iter().map(ToString::to_string));
                    outcome.message = Some(if changed == 1 {
                        format!(
                            "{} task “{}”",
                            if started { "Started" } else { "Stopped" },
                            title.unwrap_or_default()
                        )
                    } else {
                        format!(
                            "{} {}",
                            if started { "Started" } else { "Stopped" },
                            task_count(changed)
                        )
                    });
                    db.touch();
                }
            }
            Command::ClaimTask { id, actor } => {
                actor.validate()?;
                let task = db.task_mut(&id)?;
                if task.is_trashed() {
                    return Err(Error::invalid("cannot claim a task in Trash"));
                }
                if task.completed {
                    return Err(Error::invalid("cannot claim a completed task"));
                }
                if let Some(existing) = &task.assignee
                    && !existing.same_actor(&actor)
                {
                    return Err(Error::invalid(format!(
                        "task is already assigned to {}",
                        existing.display_name()
                    )));
                }
                task.assignee = Some(actor.clone());
                task.updated_by = Some(actor);
                task.modified_at = at;
                outcome.affected.push(id.to_string());
                outcome.message = Some(format!("Claimed “{}”", task.title));
                db.touch();
            }
            Command::DuplicateTask { id } => {
                let original = db.task(&id)?.clone();
                if original.is_trashed() {
                    return Err(Error::invalid("cannot duplicate a task in Trash"));
                }
                let key = db.order_key_for(&id);
                let mut copy = original.clone();
                copy.id = TaskId::new();
                copy.title = original.title.clone();
                copy.created_at = at;
                copy.modified_at = at;
                copy.completed = false;
                copy.completed_at = None;
                copy.trashed_at = None;
                copy.started_at = None;
                copy.child_order.clear();
                copy.annotations = original
                    .annotations
                    .iter()
                    .map(|annotation| Annotation::new(annotation.text.clone(), annotation.at))
                    .collect();
                copy.repeat_series = original.repeat.as_ref().map(|_| copy.id.clone());
                copy.assignee = None;
                copy.created_by = None;
                copy.updated_by = None;
                copy.external_ref = None;
                let new_id = copy.id.clone();
                db.tasks.insert(new_id.clone(), copy);
                if let Some(key) = key {
                    db.insert_task_at(key, new_id.clone(), Position::After(id.clone()));
                }
                db.touch();
                outcome.created.push(new_id.to_string());
                outcome.affected.push(new_id.to_string());
                outcome.message = Some(format!("Duplicated task “{}”", original.title));
            }
            Command::AppendToTitle { ids, text, prepend } => {
                let text = text.trim();
                if text.is_empty() {
                    return Err(Error::invalid("text cannot be empty"));
                }
                let mut changed = 0usize;
                for id in &ids {
                    let Some(task) = db.tasks.get_mut(id) else {
                        continue;
                    };
                    if task.is_trashed() {
                        continue;
                    }
                    task.title = if prepend {
                        format!("{text} {}", task.title)
                    } else {
                        format!("{} {text}", task.title)
                    };
                    task.modified_at = at;
                    changed += 1;
                }
                if changed == 0 {
                    return Err(Error::invalid("no open task matched"));
                }
                outcome.affected.extend(ids.iter().map(ToString::to_string));
                outcome.message = Some(format!(
                    "{} {}",
                    if prepend {
                        "Prepended to"
                    } else {
                        "Appended to"
                    },
                    task_count(changed)
                ));
                db.touch();
            }
            Command::SaveReport { report } => {
                let name = report.name.trim().to_string();
                if name.is_empty() {
                    return Err(Error::invalid("report name cannot be empty"));
                }
                if db
                    .reports
                    .values()
                    .any(|other| other.id != report.id && other.name.eq_ignore_ascii_case(&name))
                {
                    return Err(Error::invalid(format!(
                        "a report named “{name}” already exists"
                    )));
                }
                let mut report = report;
                report.name = name;
                let id = report.id.clone();
                let label = report.name.clone();
                db.reports.insert(id.clone(), report);
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(format!("Saved report “{label}”"));
            }
            Command::DeleteReport { id } => {
                let Some(report) = db.reports.remove(&id) else {
                    return Err(Error::invalid("report not found"));
                };
                db.touch();
                outcome.affected.push(id.to_string());
                outcome.message = Some(format!("Deleted report “{}”", report.name));
            }
            Command::DefineUda { definition } => {
                let definition = normalize_uda_def(definition, at)?;
                let name = definition.name.clone();
                db.settings.udas.insert(name.clone(), definition);
                outcome.affected.push(name.clone());
                outcome.message = Some(format!("Defined UDA “{name}”"));
                db.touch();
            }
            Command::DeleteUda { name, purge } => {
                let name = normalize_uda_name(&name).map_err(Error::invalid)?;
                if db.settings.udas.remove(&name).is_none() {
                    return Err(Error::invalid(format!("unknown UDA “{name}”")));
                }
                let mut stripped = 0usize;
                if purge {
                    for task in db.tasks.values_mut() {
                        if task.udas.remove(&name).is_some() {
                            task.modified_at = at;
                            stripped += 1;
                        }
                    }
                }
                outcome.affected.push(name.clone());
                outcome.message = Some(if purge {
                    format!("Deleted UDA “{name}” and cleared it from {stripped} tasks")
                } else {
                    format!("Deleted UDA “{name}”")
                });
                db.touch();
            }
            Command::UpdateSettings(patch) => {
                let settings = &mut db.settings;
                if let Some(value) = patch.default_review_days {
                    ensure_review_days(value)?;
                    settings.default_review_days = value;
                }
                if let Some(value) = patch.show_completed_days {
                    settings.show_completed_days = value.min(3650);
                }
                if let Some(value) = patch.week_starts_on {
                    settings.week_starts_on = value % 7;
                }
                if let Some(value) = patch.default_due_time {
                    settings.default_due_time = value;
                }
                if let Some(value) = patch.default_defer_time {
                    settings.default_defer_time = value;
                }
                if let Some(value) = patch.current_location {
                    settings.current_location = value;
                }
                if let Some(value) = patch.current_location_name {
                    settings.current_location_name = value;
                }
                if let Some(value) = patch.home_tag {
                    settings.home_tag = value;
                }
                if let Some(value) = patch.urgency {
                    settings.urgency = value;
                }
                if let Some(value) = patch.nearby_radius_km {
                    settings.nearby_radius_km = value.max(0.1);
                }
                if let Some(value) = patch.nearby_map_provider {
                    settings.nearby_map_provider = value;
                }
                if let Some(value) = patch.trash_retention_days {
                    settings.trash_retention_days = value.min(3650);
                }
                if let Some(value) = patch.changed_days {
                    settings.changed_days = value.clamp(1, 3650);
                }
                if let Some(value) = patch.due_soon_days {
                    settings.due_soon_days = value.min(3650);
                }
                if let Some(value) = patch.forecast_due_counts {
                    settings.forecast_due_counts = value;
                }
                if let Some(tag) = patch.forecast_tag {
                    settings.forecast_tag = tag;
                }
                if let Some(value) = patch.forecast_flagged {
                    settings.forecast_flagged = value;
                }
                if let Some(value) = patch.default_defer_notification {
                    settings.default_defer_notification = value;
                }
                if let Some(value) = patch.default_planned_notification {
                    settings.default_planned_notification = value;
                }
                if let Some(value) = patch.default_latest_start_notification {
                    settings.default_latest_start_notification = value;
                }
                if let Some(value) = patch.default_due_notification {
                    settings.default_due_notification = value;
                }
                if let Some(value) = patch.default_custom_notification_time {
                    settings.default_custom_notification_time = value;
                }
                if let Some(value) = patch.column_header_align {
                    settings.column_header_align = value;
                }
                if let Some(value) = patch.column_value_align {
                    settings.column_value_align = value;
                }
                if let Some(value) = patch.auto_archive_closed_projects {
                    settings.auto_archive_closed_projects = value;
                }
                if let Some(sidebar) = patch.sidebar {
                    settings.sidebar = sidebar;
                }
                db.touch();
                outcome.message = Some("Settings updated".to_string());
            }
            Command::CreateBoard(board) => {
                let id = create_board(db, board, at)?;
                let name = db
                    .boards
                    .get(&id)
                    .map(|b| b.name.clone())
                    .unwrap_or_default();
                outcome.created.push(id.to_string());
                outcome.message = Some(format!("Board “{name}” added"));
            }
            Command::UpdateBoard { id, patch } => {
                update_board(db, &id, patch, at)?;
                outcome.affected.push(id.to_string());
                let name = db
                    .boards
                    .get(&id)
                    .map(|b| b.name.clone())
                    .unwrap_or_default();
                outcome.message = Some(format!("Board “{name}” updated"));
            }
            Command::DeleteBoard { id } => {
                let board = db
                    .boards
                    .remove(&id)
                    .ok_or_else(|| Error::not_found(BoardId::label(), id.to_string()))?;
                outcome.affected.push(id.to_string());
                db.touch();
                outcome.message = Some(format!("Board “{}” deleted", board.name));
            }
            Command::AddBoardColumn {
                board,
                column,
                position,
            } => {
                let id = add_board_column(db, &board, column, position, at)?;
                let column_name = db
                    .boards
                    .get(&board)
                    .and_then(|b| b.columns.iter().find(|c| c.id == id))
                    .map(|c| c.name.clone())
                    .unwrap_or_default();
                let board_name = db
                    .boards
                    .get(&board)
                    .map(|b| b.name.clone())
                    .unwrap_or_default();
                outcome.created.push(id.to_string());
                outcome.affected.push(board.to_string());
                outcome.message = Some(format!(
                    "Column “{column_name}” added to board “{board_name}”"
                ));
            }
            Command::UpdateBoardColumn {
                board,
                column,
                patch,
            } => {
                update_board_column(db, &board, &column, patch, at)?;
                outcome.affected.push(board.to_string());
                outcome.affected.push(column.to_string());
                let board_name = db
                    .boards
                    .get(&board)
                    .map(|b| b.name.clone())
                    .unwrap_or_default();
                outcome.message = Some(format!("Column updated on board “{board_name}”"));
            }
            Command::MoveBoardColumn {
                board,
                column,
                position,
            } => {
                move_board_column(db, &board, &column, position, at)?;
                outcome.affected.push(board.to_string());
                outcome.affected.push(column.to_string());
                let board_name = db
                    .boards
                    .get(&board)
                    .map(|b| b.name.clone())
                    .unwrap_or_default();
                outcome.message = Some(format!("Column reordered on board “{board_name}”"));
            }
            Command::RemoveBoardColumn {
                board,
                column,
                move_to,
            } => {
                let name = remove_board_column(db, &board, &column, move_to, at)?;
                outcome.affected.push(board.to_string());
                outcome.affected.push(column.to_string());
                let board_name = db
                    .boards
                    .get(&board)
                    .map(|b| b.name.clone())
                    .unwrap_or_default();
                outcome.message =
                    Some(format!("Column “{name}” removed from board “{board_name}”"));
            }
            Command::MoveCard {
                board,
                task,
                column,
                position,
                force,
            } => {
                let message = move_card(
                    db,
                    &board,
                    &task,
                    &column,
                    position,
                    force,
                    at,
                    &mut outcome,
                )?;
                outcome.affected.push(task.to_string());
                outcome.affected.push(board.to_string());
                outcome.message = Some(message);
            }
            Command::RemoveCardPlacement { board, task } => {
                let board_mut = db.board_mut(&board)?;
                let removed = board_mut.placements.remove(&task);
                if removed.is_none() {
                    return Err(Error::invalid(
                        "task has no explicit placement on this board",
                    ));
                }
                board_mut.modified_at = at;
                let board_name = board_mut.name.clone();
                db.touch();
                outcome.affected.push(task.to_string());
                outcome.affected.push(board.to_string());
                outcome.message = Some(format!("Removed card from board “{board_name}”"));
            }
            Command::SetCardColor { board, task, color } => {
                let color = match color.as_deref() {
                    Some(value) => crate::model::board::normalize_board_color(value)?,
                    None => None,
                };
                let (board_name, task_title) = {
                    let board_ref = db.board(&board)?;
                    let task_ref = db.task(&task)?;
                    if task_ref.is_trashed() {
                        return Err(Error::invalid("cannot colour a trashed task"));
                    }
                    if !board_ref.placements.contains_key(&task)
                        && !crate::query::perspective::matches(db, task_ref, &board_ref.filter, at)
                    {
                        return Err(Error::invalid("task is not on this board"));
                    }
                    (board_ref.name.clone(), task_ref.title.clone())
                };
                let had_placement = db.board(&board)?.placements.contains_key(&task);
                if !had_placement && color.is_some() {
                    materialize_first_column(db, &board, at)?;
                }
                if had_placement || color.is_some() {
                    {
                        let board_mut = db.board_mut(&board)?;
                        let placement = board_mut
                            .placements
                            .get_mut(&task)
                            .ok_or_else(|| Error::invalid("task is not on this board"))?;
                        placement.color = color.clone();
                        board_mut.modified_at = at;
                    }
                    db.touch();
                }
                outcome.affected.push(task.to_string());
                outcome.affected.push(board.to_string());
                outcome.message = Some(match color.as_deref() {
                    Some(value) => {
                        format!("Colour card “{task_title}” {value} on board “{board_name}”")
                    }
                    None if had_placement => {
                        format!("Cleared card colour on “{task_title}” on board “{board_name}”")
                    }
                    None => format!(
                        "Card “{task_title}” already uses the automatic colour on board “{board_name}”"
                    ),
                });
            }
            Command::CreateBoardTask {
                board,
                column,
                task,
                position,
                force,
            } => {
                if task.completed {
                    return Err(Error::invalid(
                        "a new board card cannot be created completed; move it to Done after adding it",
                    ));
                }
                let task_id = create_task(db, task, at)?;
                let message = move_card_inner(
                    db,
                    &board,
                    &task_id,
                    &column,
                    position,
                    force,
                    at,
                    &mut outcome,
                    true,
                )?;
                outcome.created.push(task_id.to_string());
                outcome.message = Some(format!("Added task to board: {message}"));
            }
            Command::AddTasksToBoard {
                board,
                column,
                ids,
                position,
                force,
            } => {
                if ids.is_empty() {
                    return Err(Error::invalid("no tasks to add"));
                }
                let board_name = db.board(&board)?.name.clone();
                let column_name = db.board(&board)?.column(&column)?.name.clone();
                for id in &ids {
                    move_card_inner(
                        db,
                        &board,
                        id,
                        &column,
                        position.clone(),
                        force,
                        at,
                        &mut outcome,
                        true,
                    )?;
                    outcome.affected.push(id.to_string());
                }
                outcome.affected.push(board.to_string());
                outcome.message = Some(if ids.len() == 1 {
                    let title = db
                        .task(&ids[0])
                        .map(|task| task.title.clone())
                        .unwrap_or_default();
                    format!("Added “{title}” to “{column_name}” on board “{board_name}”")
                } else {
                    format!(
                        "Added {} to “{column_name}” on board “{board_name}”",
                        task_count(ids.len())
                    )
                });
            }
            Command::RepairLibrary => {
                let fixes = db.repair();
                if fixes.is_empty() {
                    outcome.message = Some("Nothing to repair".to_string());
                } else {
                    db.validate()?;
                    db.touch();
                    outcome.message = Some(format!("Repaired library: {}", fixes.join(", ")));
                    outcome.affected = fixes;
                }
            }
            Command::Import { db: imported, mode } => {
                if imported.tasks.is_empty()
                    && imported.projects.is_empty()
                    && imported.folders.is_empty()
                    && imported.tags.is_empty()
                    && imported.perspectives.is_empty()
                {
                    return Err(Error::Import(
                        "not a Flowlist library: no importable items".to_string(),
                    ));
                }
                imported.validate().map_err(|error| {
                    Error::Import(format!("imported library is invalid: {error}"))
                })?;
                match mode {
                    ImportMode::Replace => {
                        *db = imported;
                        db.touch();
                        outcome.message = Some("Library imported".to_string());
                    }
                    ImportMode::Merge => {
                        let stats = merge_db(db, imported);
                        outcome.message = Some(format!(
                            "Library merged: {}, {} and {} added",
                            task_count(stats.tasks),
                            project_count(stats.projects),
                            tag_count(stats.tags)
                        ));
                    }
                }
            }
            Command::CompactArchive { .. }
            | Command::RestoreArchive { .. }
            | Command::DeleteArchive { .. } => {
                unreachable!("archive commands are applied by the store")
            }
        }
        Ok(outcome)
    }
}

/// Remove a folder and every folder nested inside it, children first so each
/// detach can still read its parent's child list.
fn remove_folder_tree(db: &mut Db, id: &FolderId) {
    let children = db
        .folders
        .get(id)
        .map(|folder| folder.child_order.clone())
        .unwrap_or_default();
    for child in children {
        if let ContainerId::Folder(child) = child {
            remove_folder_tree(db, &child);
        }
    }
    db.detach_container(&ContainerId::Folder(id.clone()));
    db.folders.remove(id);
}

/// The GUI exposes 1–999 for the repeat cadence and the optional end count.
/// Keep the same limits in the shared command layer so CLI and MCP callers
/// get a clear error instead of a silently clamped value.
fn ensure_repeat_ranges(rule: &RepeatRule) -> Result<()> {
    if !(1..=999).contains(&rule.every) {
        return Err(Error::invalid("Repeat every must be 1–999"));
    }
    if let RepeatEnd::AfterCount(count) = rule.end
        && !(1..=999).contains(&count)
    {
        return Err(Error::invalid("Repeat count must be 1–999"));
    }
    Ok(())
}

/// Review cadence is 1–365 days everywhere, including CLI and MCP.
fn ensure_review_days(days: u32) -> Result<()> {
    if !(1..=365).contains(&days) {
        return Err(Error::invalid("Review days must be between 1 and 365"));
    }
    Ok(())
}

/// Hourly and minute repeats advance the clock, so the date they schedule from
/// must carry a time. A date-only task is refused rather than promoted to a
/// guessed time, and the message names the anchor the rule actually uses.
fn ensure_repeat_has_clock(
    rule: Option<&RepeatRule>,
    due: Option<Stamp>,
    defer: Option<Stamp>,
) -> Result<()> {
    let Some(rule) = rule.filter(|rule| rule.uses_sub_day()) else {
        return Ok(());
    };
    let (anchor, label) = match rule.mode {
        RepeatMode::DueAgain if due.is_some() => (due, "due"),
        RepeatMode::DueAgain => (defer, "defer"),
        RepeatMode::DeferAnother if defer.is_some() => (defer, "defer"),
        RepeatMode::DeferAnother => (due, "due"),
    };
    if anchor.is_some_and(|stamp| !stamp.has_time) {
        return Err(Error::invalid(format!(
            "Add a time to the {label} date first"
        )));
    }
    Ok(())
}

/// Move the given tasks and every task below them to Trash. Both plain
/// A task cannot become available after it is already due. Comparing the
/// local calendar dates keeps same-day defer/due pairs valid even when one side
/// is all-day and the other carries a time.
fn ensure_dates_in_order(due: Option<Stamp>, defer: Option<Stamp>) -> Result<()> {
    if let (Some(due), Some(defer)) = (due, defer) {
        if defer.local_date() > due.local_date() {
            return Err(Error::invalid(
                "Defer date cannot be later than the due date",
            ));
        }
    }
    Ok(())
}

/// deletion and whole-series deletion use this so their snapshot is identical.
fn validate_board_name(db: &Db, name: &str, skip: Option<&BoardId>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::invalid("board name cannot be empty"));
    }
    if db.boards.values().any(|board| {
        skip.is_none_or(|skip| &board.id != skip) && board.name.eq_ignore_ascii_case(name)
    }) {
        return Err(Error::invalid(format!(
            "a board named “{name}” already exists"
        )));
    }
    Ok(name.to_string())
}

fn validate_board_columns(columns: &[BoardColumn]) -> Result<()> {
    if columns.is_empty() {
        return Err(Error::invalid("a board needs at least one column"));
    }
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut done = 0usize;
    for column in columns {
        let name = column.name.trim();
        if name.is_empty() {
            return Err(Error::invalid("column name cannot be empty"));
        }
        if !ids.insert(column.id.clone()) {
            return Err(Error::invalid("column ids must be unique within a board"));
        }
        if !names.insert(name.to_lowercase()) {
            return Err(Error::invalid(format!(
                "a column named “{name}” already exists on this board"
            )));
        }
        if column.wip_limit == Some(0) {
            return Err(Error::invalid("WIP limit must be at least 1"));
        }
        if column.kind == BoardColumnKind::Done {
            done += 1;
        }
    }
    if done > 1 {
        return Err(Error::invalid("a board can have only one Done column"));
    }
    Ok(())
}

fn create_board(db: &mut Db, new_board: NewBoard, at: DateTime<Utc>) -> Result<BoardId> {
    let name = validate_board_name(db, &new_board.name, None)?;
    let mut columns = new_board.columns;
    for column in &mut columns {
        column.name = column.name.trim().to_string();
        if let Some(color) = &column.color {
            let trimmed = color.trim();
            column.color = (!trimmed.is_empty()).then(|| trimmed.to_string());
        }
        column.description = column.description.trim().to_string();
    }
    validate_board_columns(&columns)?;
    if new_board.filter.depth() > 64 {
        return Err(Error::invalid("board filter is too deeply nested"));
    }
    let mut board = Board::new(name);
    board.description = new_board.description.trim().to_string();
    board.filter = new_board.filter;
    board.columns = columns;
    board.swimlane_by = new_board.swimlane_by;
    board.card_fields = new_board.card_fields;
    board.icon = new_board.icon;
    board.position = db
        .boards
        .values()
        .map(|existing| existing.position.saturating_add(1))
        .max()
        .unwrap_or(0);
    board.created_at = at;
    board.modified_at = at;
    let id = board.id.clone();
    db.boards.insert(id.clone(), board);
    db.touch();
    Ok(id)
}

fn update_board(db: &mut Db, id: &BoardId, patch: BoardPatch, at: DateTime<Utc>) -> Result<()> {
    if db.board(id).is_err() {
        return Err(Error::not_found(BoardId::label(), id.to_string()));
    }
    if let Some(name) = &patch.name {
        validate_board_name(db, name, Some(id))?;
    }
    if let Some(filter) = &patch.filter
        && filter.depth() > 64
    {
        return Err(Error::invalid("board filter is too deeply nested"));
    }
    let board = db.board_mut(id)?;
    if let Some(name) = patch.name {
        board.name = name.trim().to_string();
    }
    if let Some(description) = patch.description {
        board.description = description.trim().to_string();
    }
    if let Some(filter) = patch.filter {
        board.filter = filter;
    }
    if let Some(swimlane_by) = patch.swimlane_by {
        board.swimlane_by = swimlane_by;
    }
    if let Some(card_fields) = patch.card_fields {
        board.card_fields = card_fields;
    }
    if let Some(archived) = patch.archived {
        board.archived = archived;
    }
    if let Some(position) = patch.position {
        board.position = position;
    }
    if let Some(icon) = patch.icon {
        board.icon = icon;
    }
    board.modified_at = at;
    db.touch();
    Ok(())
}

fn column_position_index(columns: &[BoardColumn], position: &ColumnPosition) -> Result<usize> {
    match position {
        ColumnPosition::Start => Ok(0),
        ColumnPosition::End => Ok(columns.len()),
        ColumnPosition::Index(index) => Ok((*index).min(columns.len())),
        ColumnPosition::Before(target) => columns
            .iter()
            .position(|column| &column.id == target)
            .ok_or_else(|| Error::not_found(ColumnId::label(), target.to_string())),
        ColumnPosition::After(target) => columns
            .iter()
            .position(|column| &column.id == target)
            .map(|index| index + 1)
            .ok_or_else(|| Error::not_found(ColumnId::label(), target.to_string())),
    }
}

fn add_board_column(
    db: &mut Db,
    board_id: &BoardId,
    mut column: BoardColumn,
    position: ColumnPosition,
    at: DateTime<Utc>,
) -> Result<ColumnId> {
    column.name = column.name.trim().to_string();
    if column.name.is_empty() {
        return Err(Error::invalid("column name cannot be empty"));
    }
    if column.wip_limit == Some(0) {
        return Err(Error::invalid("WIP limit must be at least 1"));
    }
    column.color = column
        .color
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    column.description = column.description.trim().to_string();
    let board = db.board_mut(board_id)?;
    if board
        .columns
        .iter()
        .any(|existing| existing.id == column.id)
    {
        return Err(Error::invalid("column id already exists on this board"));
    }
    if board
        .columns
        .iter()
        .any(|existing| existing.name.eq_ignore_ascii_case(&column.name))
    {
        return Err(Error::invalid(format!(
            "a column named “{}” already exists on this board",
            column.name
        )));
    }
    if column.kind == BoardColumnKind::Done && board.done_column().is_some() {
        return Err(Error::invalid("this board already has a Done column"));
    }
    let index = column_position_index(&board.columns, &position)?;
    let id = column.id.clone();
    board.columns.insert(index, column);
    board.modified_at = at;
    db.touch();
    Ok(id)
}

fn update_board_column(
    db: &mut Db,
    board_id: &BoardId,
    column_id: &ColumnId,
    patch: BoardColumnPatch,
    at: DateTime<Utc>,
) -> Result<()> {
    if let Some(name) = &patch.name {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::invalid("column name cannot be empty"));
        }
        let board = db.board(board_id)?;
        if board
            .columns
            .iter()
            .any(|column| &column.id != column_id && column.name.eq_ignore_ascii_case(name))
        {
            return Err(Error::invalid(format!(
                "a column named “{name}” already exists on this board"
            )));
        }
    }
    if patch.wip_limit == Some(Some(0)) {
        return Err(Error::invalid("WIP limit must be at least 1"));
    }
    let board = db.board_mut(board_id)?;
    let column = board.column_mut(column_id)?;
    if let Some(name) = patch.name {
        column.name = name.trim().to_string();
    }
    if let Some(wip_limit) = patch.wip_limit {
        column.wip_limit = wip_limit;
    }
    if let Some(policy) = patch.wip_policy {
        column.wip_policy = policy;
    }
    if let Some(color) = patch.color {
        column.color = color
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
    }
    if let Some(description) = patch.description {
        column.description = description.trim().to_string();
    }
    board.modified_at = at;
    db.touch();
    Ok(())
}

fn move_board_column(
    db: &mut Db,
    board_id: &BoardId,
    column_id: &ColumnId,
    position: ColumnPosition,
    at: DateTime<Utc>,
) -> Result<()> {
    let board = db.board_mut(board_id)?;
    let index = board
        .columns
        .iter()
        .position(|column| &column.id == column_id)
        .ok_or_else(|| Error::not_found(ColumnId::label(), column_id.to_string()))?;
    if let ColumnPosition::Before(target) | ColumnPosition::After(target) = &position
        && target == column_id
    {
        return Err(Error::invalid(
            "a column cannot be placed relative to itself",
        ));
    }
    let column = board.columns.remove(index);
    let insert = column_position_index(&board.columns, &position)?;
    board.columns.insert(insert, column);
    board.modified_at = at;
    db.touch();
    Ok(())
}

fn remove_board_column(
    db: &mut Db,
    board_id: &BoardId,
    column_id: &ColumnId,
    move_to: Option<ColumnId>,
    at: DateTime<Utc>,
) -> Result<String> {
    let board = db.board_mut(board_id)?;
    if board.columns.len() <= 1 {
        return Err(Error::invalid("a board needs at least one column"));
    }
    let removed = board.column(column_id)?.clone();
    let affected: Vec<TaskId> = board
        .placements
        .iter()
        .filter(|(_, placement)| &placement.column == column_id)
        .map(|(task, _)| task.clone())
        .collect();
    if !affected.is_empty() {
        let target_id = move_to.as_ref().ok_or_else(|| {
            Error::invalid(format!(
                "column “{}” still has cards; pass --move-to to choose where they go",
                removed.name
            ))
        })?;
        if target_id == column_id {
            return Err(Error::invalid("move-to column must be a different column"));
        }
        let target = board.column(target_id)?.clone();
        if target.kind == BoardColumnKind::Done {
            return Err(Error::invalid(
                "cannot move cards into a Done column with column remove; move them individually",
            ));
        }
        for task in &affected {
            if let Some(placement) = board.placements.get_mut(task) {
                placement.column = target_id.clone();
                placement.entered_at = at;
                if placement
                    .previous
                    .as_ref()
                    .is_some_and(|previous| &previous.column == column_id)
                {
                    placement.previous = None;
                }
            }
        }
    }
    // A previous-placement memory pointing at the removed column is no
    // longer restorable.
    for placement in board.placements.values_mut() {
        if placement
            .previous
            .as_ref()
            .is_some_and(|previous| &previous.column == column_id)
        {
            placement.previous = None;
        }
    }
    board.columns.retain(|column| &column.id != column_id);
    board.modified_at = at;
    db.touch();
    Ok(removed.name)
}

fn materialize_first_column(db: &mut Db, board_id: &BoardId, at: DateTime<Utc>) -> Result<()> {
    let first_id = {
        let board = db.board(board_id)?;
        let Some(first) = board.columns.first() else {
            return Ok(());
        };
        first.id.clone()
    };
    let cards = {
        let board = db.board(board_id)?;
        let view = crate::query::board_view(db, board, at);
        view.columns
            .iter()
            .find(|column| column.column.id == first_id)
            .map(|column| column.cards.clone())
            .unwrap_or_default()
    };
    if cards.is_empty() || cards.iter().all(|card| card.placement.is_some()) {
        return Ok(());
    }
    let updates: Vec<(TaskId, CardPlacement)> = cards
        .iter()
        .enumerate()
        .map(|(index, card)| {
            let rank = (index as f64 + 1.0) * 1024.0;
            let placement = match card.placement.clone() {
                Some(mut existing) => {
                    existing.rank = rank;
                    existing
                }
                None => CardPlacement {
                    column: first_id.clone(),
                    rank,
                    entered_at: at,
                    previous: None,
                    color: None,
                    manual: false,
                },
            };
            (card.task.clone(), placement)
        })
        .collect();
    let board = db.board_mut(board_id)?;
    for (task, placement) in updates {
        board.placements.insert(task, placement);
    }
    board.modified_at = at;
    db.touch();
    Ok(())
}

fn place_card(
    db: &mut Db,
    board_id: &BoardId,
    task_id: &TaskId,
    column_id: &ColumnId,
    position: &CardPosition,
    at: DateTime<Utc>,
) -> Result<()> {
    let first_id = {
        let board = db.board(board_id)?;
        board
            .columns
            .first()
            .map(|column| column.id.clone())
            .ok_or_else(|| Error::invalid("board has no columns"))?
    };
    if column_id == &first_id {
        materialize_first_column(db, board_id, at)?;
    }
    let (ordered, target_kind, existing) = {
        let board = db.board(board_id)?;
        let target = board.column(column_id)?;
        let view = crate::query::board_view(db, board, at);
        let column_view = view
            .columns
            .iter()
            .find(|column| &column.column.id == column_id)
            .ok_or_else(|| Error::invalid("column is not on this board"))?;
        let ordered: Vec<TaskId> = column_view
            .cards
            .iter()
            .filter(|card| &card.task != task_id)
            .map(|card| card.task.clone())
            .collect();
        (ordered, target.kind, board.placements.get(task_id).cloned())
    };
    let insert_at = match position {
        CardPosition::Top => 0,
        CardPosition::Bottom => ordered.len(),
        CardPosition::Before(target) => ordered
            .iter()
            .position(|id| id == target)
            .ok_or_else(|| Error::invalid(format!("target card {target} is not in that column")))?,
        CardPosition::After(target) => ordered
            .iter()
            .position(|id| id == target)
            .map(|index| index + 1)
            .ok_or_else(|| Error::invalid(format!("target card {target} is not in that column")))?,
        CardPosition::Index(index) => (*index).min(ordered.len()),
    };
    let mut ranks: Vec<f64> = {
        let board = db.board(board_id)?;
        let mut values = Vec::with_capacity(ordered.len());
        for id in &ordered {
            let rank = board
                .placements
                .get(id)
                .map(|placement| placement.rank)
                .ok_or_else(|| Error::invalid("column is missing a card's placement"))?;
            values.push(rank);
        }
        values
    };
    let mut rank = if ranks.is_empty() {
        0.0
    } else if insert_at == 0 {
        ranks[0] - 1024.0
    } else if insert_at >= ranks.len() {
        ranks[ranks.len() - 1] + 1024.0
    } else {
        (ranks[insert_at - 1] + ranks[insert_at]) / 2.0
    };
    if !rank.is_finite()
        || (insert_at > 0
            && insert_at < ranks.len()
            && (ranks[insert_at] - ranks[insert_at - 1]).abs() < 1e-6)
    {
        let board = db.board_mut(board_id)?;
        for (index, id) in ordered.iter().enumerate() {
            if let Some(placement) = board.placements.get_mut(id) {
                placement.rank = (index as f64 + 1.0) * 1024.0;
            }
        }
        ranks = (1..=ordered.len())
            .map(|index| index as f64 * 1024.0)
            .collect();
        rank = if ranks.is_empty() {
            0.0
        } else if insert_at == 0 {
            ranks[0] - 1024.0
        } else if insert_at >= ranks.len() {
            ranks[ranks.len() - 1] + 1024.0
        } else {
            (ranks[insert_at - 1] + ranks[insert_at]) / 2.0
        };
    }
    let board = db.board_mut(board_id)?;
    let mut placement = match existing.clone() {
        Some(placement) => placement,
        None => CardPlacement {
            column: column_id.clone(),
            rank,
            entered_at: at,
            previous: None,
            color: None,
            manual: false,
        },
    };
    let same_column = existing
        .as_ref()
        .is_some_and(|previous| &previous.column == column_id);
    if !same_column {
        placement.column = column_id.clone();
        placement.entered_at = at;
        placement.previous = if target_kind == BoardColumnKind::Done {
            existing.as_ref().map(|previous| PreviousPlacement {
                column: previous.column.clone(),
                rank: previous.rank,
            })
        } else {
            None
        };
    } else if target_kind != BoardColumnKind::Done {
        placement.previous = None;
    }
    placement.rank = rank;
    board.placements.insert(task_id.clone(), placement);
    board.modified_at = at;
    db.touch();
    Ok(())
}

fn move_card(
    db: &mut Db,
    board_id: &BoardId,
    task_id: &TaskId,
    column_id: &ColumnId,
    position: CardPosition,
    force: bool,
    at: DateTime<Utc>,
    outcome: &mut Outcome,
) -> Result<String> {
    move_card_inner(
        db, board_id, task_id, column_id, position, force, at, outcome, false,
    )
}

fn move_card_inner(
    db: &mut Db,
    board_id: &BoardId,
    task_id: &TaskId,
    column_id: &ColumnId,
    position: CardPosition,
    force: bool,
    at: DateTime<Utc>,
    outcome: &mut Outcome,
    explicit_manual: bool,
) -> Result<String> {
    let (board_name, column_name, target_kind, task_title, task_completed, matches) = {
        let board = db.board(board_id)?;
        let task = db.task(task_id)?;
        if task.is_trashed() {
            return Err(Error::invalid("cannot place a trashed task on a board"));
        }
        let target = board.column(column_id)?;
        let existing = board.placements.get(task_id).cloned();
        let matches = crate::query::perspective::matches(db, task, &board.filter, at);
        if existing.is_none() && !matches && !explicit_manual {
            return Err(Error::invalid("task does not match this board's filter"));
        }
        if explicit_manual && task.completed && target.kind != BoardColumnKind::Done {
            return Err(Error::invalid(
                "a completed task can only be added to the Done column",
            ));
        }
        (
            board.name.clone(),
            target.name.clone(),
            target.kind,
            task.title.clone(),
            task.completed,
            matches,
        )
    };
    let view = {
        let board = db.board(board_id)?;
        crate::query::board_view(db, board, at)
    };
    let current_column = view
        .columns
        .iter()
        .find(|column| column.cards.iter().any(|card| &card.task == task_id))
        .map(|column| column.column.id.clone());
    if current_column.as_ref() != Some(column_id)
        && let Some(column_view) = view
            .columns
            .iter()
            .find(|column| &column.column.id == column_id)
        && let Some(limit) = column_view.column.wip_limit
        && column_view.count >= limit as usize
        && column_view.column.wip_policy == WipPolicy::Block
        && !force
    {
        return Err(Error::invalid(format!(
            "column “{}” is at its WIP limit of {limit} (use --force to exceed)",
            column_view.column.name
        )));
    }
    let source_is_done = current_column
        .as_ref()
        .and_then(|id| {
            db.board(board_id)
                .ok()
                .and_then(|board| board.column(id).ok())
                .map(|column| column.kind == BoardColumnKind::Done)
        })
        .unwrap_or(false);
    let target_is_done = target_kind == BoardColumnKind::Done;
    if target_is_done && !task_completed {
        let nested = Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: true,
        }
        .apply(db, at)?;
        outcome.created.extend(nested.created);
    } else if source_is_done && !target_is_done && task_completed {
        Command::CompleteTasks {
            ids: vec![task_id.clone()],
            completed: false,
        }
        .apply(db, at)?;
    }
    place_card(db, board_id, task_id, column_id, &position, at)?;
    if explicit_manual {
        let board_mut = db.board_mut(board_id)?;
        if let Some(placement) = board_mut.placements.get_mut(task_id) {
            placement.manual = true;
        }
        board_mut.modified_at = at;
        db.touch();
    }
    Ok(format!(
        "Moved “{task_title}” to “{column_name}” on board “{board_name}”"
    ))
}

fn board_targets_for_completion(
    db: &Db,
    task_ids: &[TaskId],
    at: DateTime<Utc>,
) -> BTreeMap<TaskId, Vec<BoardId>> {
    let mut targets = BTreeMap::new();
    for task_id in task_ids {
        let Some(task) = db.tasks.get(task_id) else {
            continue;
        };
        let boards: Vec<BoardId> = db
            .boards
            .values()
            .filter(|board| {
                board.done_column().is_some()
                    && (board
                        .placements
                        .get(&task_id)
                        .is_some_and(|placement| placement.manual)
                        || crate::query::perspective::matches(db, task, &board.filter, at))
            })
            .map(|board| board.id.clone())
            .collect();
        if !boards.is_empty() {
            targets.insert(task_id.clone(), boards);
        }
    }
    targets
}

fn move_cards_to_done(db: &mut Db, targets: BTreeMap<TaskId, Vec<BoardId>>, at: DateTime<Utc>) {
    for (task_id, board_ids) in targets {
        for board_id in board_ids {
            let Some(board) = db.boards.get_mut(&board_id) else {
                continue;
            };
            let Some(done_id) = board.done_column().map(|column| column.id.clone()) else {
                continue;
            };
            let existing = board.placements.get(&task_id).cloned();
            if existing
                .as_ref()
                .is_some_and(|placement| placement.column == done_id)
            {
                continue;
            }
            let previous = existing.as_ref().map(|placement| PreviousPlacement {
                column: placement.column.clone(),
                rank: placement.rank,
            });
            let top = board
                .placements
                .values()
                .filter(|placement| placement.column == done_id)
                .map(|placement| placement.rank)
                .fold(f64::INFINITY, f64::min);
            let rank = if top.is_finite() { top - 1024.0 } else { 0.0 };
            board.placements.insert(
                task_id.clone(),
                CardPlacement {
                    column: done_id,
                    rank,
                    entered_at: at,
                    previous,
                    color: existing
                        .as_ref()
                        .and_then(|placement| placement.color.clone()),
                    manual: existing.as_ref().is_some_and(|placement| placement.manual),
                },
            );
            board.modified_at = at;
        }
    }
}

fn restore_cards_from_done(db: &mut Db, task_ids: &[TaskId], at: DateTime<Utc>) {
    for task_id in task_ids {
        for board in db.boards.values_mut() {
            let Some(placement) = board.placements.get(task_id).cloned() else {
                continue;
            };
            if board
                .column(&placement.column)
                .map(|column| column.kind != BoardColumnKind::Done)
                .unwrap_or(true)
            {
                continue;
            }
            if let Some(previous) = placement.previous.clone()
                && let Ok(column) = board.column(&previous.column)
                && column.kind != BoardColumnKind::Done
            {
                board.placements.insert(
                    task_id.clone(),
                    CardPlacement {
                        column: previous.column,
                        rank: previous.rank,
                        entered_at: at,
                        previous: None,
                        color: placement.color.clone(),
                        manual: placement.manual,
                    },
                );
                board.modified_at = at;
                continue;
            }
            if placement.manual {
                let fallback = board
                    .columns
                    .iter()
                    .find(|column| column.kind != BoardColumnKind::Done)
                    .map(|column| (column.id.clone(), column.id.clone()));
                if let Some((column, _)) = fallback {
                    let rank = board
                        .placements
                        .values()
                        .filter(|entry| entry.column == column)
                        .map(|entry| entry.rank)
                        .fold(f64::NEG_INFINITY, f64::max)
                        + 1024.0;
                    board.placements.insert(
                        task_id.clone(),
                        CardPlacement {
                            column,
                            rank: if rank.is_finite() { rank } else { 0.0 },
                            entered_at: at,
                            previous: None,
                            color: placement.color.clone(),
                            manual: true,
                        },
                    );
                    board.modified_at = at;
                    continue;
                }
            }
            board.placements.remove(task_id);
            board.modified_at = at;
        }
    }
}

fn remove_task_placements(db: &mut Db, task_ids: &[TaskId]) {
    let ids: BTreeSet<TaskId> = task_ids.iter().cloned().collect();
    for board in db.boards.values_mut() {
        let before = board.placements.len();
        board.placements.retain(|task, _| !ids.contains(task));
        if board.placements.len() != before {
            board.modified_at = now();
        }
    }
}

fn trash_tasks(db: &mut Db, ids: &[TaskId], at: DateTime<Utc>) -> BTreeSet<TaskId> {
    let mut trashed: BTreeSet<TaskId> = BTreeSet::new();
    for id in ids {
        if db.tasks.contains_key(id) {
            for descendant in db.task_subtree(id) {
                trashed.insert(descendant);
            }
        }
    }
    for id in &trashed {
        if let Some(task) = db.tasks.get_mut(id) {
            task.trashed_at = Some(at);
            task.modified_at = at;
        }
    }
    trashed
}

/// Move a project's whole task tree to Trash and drop the project itself.
/// Returns how many tasks were trashed. Deleting one project and the folder
/// cascade share this so both keep the trashed roots reachable from the Inbox.
fn trash_project(db: &mut Db, id: &ProjectId, at: DateTime<Utc>) -> usize {
    let roots: Vec<TaskId> = db
        .tasks
        .values()
        .filter(|task| task.project.as_ref() == Some(id) && task.parent.is_none())
        .map(|task| task.id.clone())
        .collect();
    let mut trashed: BTreeSet<TaskId> = BTreeSet::new();
    for root in &roots {
        for descendant in db.task_subtree(root) {
            trashed.insert(descendant);
        }
    }
    for task_id in &trashed {
        if let Some(task) = db.tasks.get_mut(task_id) {
            task.trashed_at = Some(at);
            task.modified_at = at;
        }
    }
    // The project's ordering list disappears with it. Keep the trashed roots
    // addressable from the Inbox so validation and an Undo can both find them.
    for root in roots {
        if let Some(task) = db.tasks.get_mut(&root) {
            task.project = None;
        }
        if !db.inbox_order.contains(&root) {
            db.inbox_order.push(root);
        }
    }
    db.detach_container(&ContainerId::Project(id.clone()));
    db.projects.remove(id);
    trashed.len()
}

/// Attachment paths are user input: trim them and drop empty lines so a blank
/// row in the inspector never becomes an empty path in the library.
fn clean_attachments(paths: Vec<String>) -> Vec<String> {
    paths
        .into_iter()
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty())
        .collect()
}

/// Stored task dates that applying this patch would have to change.
pub fn date_conflicts_for_task_patch(db: &Db, id: &TaskId, patch: &TaskPatch) -> Vec<DateConflict> {
    let Some(task) = db.tasks.get(id) else {
        return Vec::new();
    };
    let due = patch.due.unwrap_or(task.due);
    let defer = patch.defer.unwrap_or(task.defer);
    let parent = patch.parent.clone().unwrap_or(task.parent.clone());
    let project = match &patch.project_path {
        Some(Some(path)) => db
            .find_project_by_path(path)
            .or_else(|| db.find_project_by_name(path)),
        Some(None) => None,
        None => patch.project.clone().unwrap_or(task.project.clone()),
    };
    let container = if let Some(parent) = &parent {
        db.tasks
            .get(parent)
            .map(|parent| (parent.title.clone(), true))
    } else if let Some(project) = &project {
        Some((db.project_path(project), false))
    } else {
        None
    };
    let (container_due, container_defer) = if let Some(parent) = parent {
        (db.effective_due(&parent), db.effective_defer(&parent))
    } else if let Some(project) = project {
        db.projects
            .get(&project)
            .map(|project| (project.due, project.defer))
            .unwrap_or((None, None))
    } else {
        (None, None)
    };
    let due_change = match (due, container_due) {
        (Some(from), Some(to)) if from.local_date() > to.local_date() => Some((from, to)),
        _ => None,
    };
    let defer_change = match (defer, container_defer) {
        (Some(from), Some(to)) if from.local_date() < to.local_date() => Some((from, to)),
        _ => None,
    };
    if due_change.is_none() && defer_change.is_none() {
        Vec::new()
    } else {
        vec![DateConflict {
            task: id.clone(),
            title: task.title.clone(),
            container,
            due: due_change,
            defer: defer_change,
        }]
    }
}

/// Tasks that a project-date patch would have to clamp.
pub fn date_conflicts_for_project_patch(
    db: &Db,
    id: &ProjectId,
    patch: &ProjectPatch,
) -> Vec<DateConflict> {
    let Some(project) = db.projects.get(id) else {
        return Vec::new();
    };
    let container = Some((db.project_path(id), false));
    let project_due = patch.due.unwrap_or(project.due);
    let project_defer = patch.defer.unwrap_or(project.defer);
    let mut out = Vec::new();
    for task in db.tasks.values() {
        if db.effective_project(&task.id).as_ref() != Some(id)
            || task.completed
            || task.is_trashed()
        {
            continue;
        }
        let mut container_due = project_due;
        let mut container_defer = project_defer;
        let mut parent = task.parent.clone();
        let mut guard = 0;
        while let Some(parent_id) = parent {
            guard += 1;
            if guard > 64 {
                break;
            }
            let Some(parent_task) = db.tasks.get(&parent_id) else {
                break;
            };
            if let Some(due) = parent_task.due {
                container_due = match container_due {
                    Some(current) if current.instant() <= due.instant() => Some(current),
                    _ => Some(due),
                };
            }
            if let Some(defer) = parent_task.defer {
                container_defer = match container_defer {
                    Some(current) if current.instant() >= defer.instant() => Some(current),
                    _ => Some(defer),
                };
            }
            parent = parent_task.parent.clone();
        }
        let due = match (task.due, container_due) {
            (Some(from), Some(to)) if from.local_date() > to.local_date() => Some((from, to)),
            _ => None,
        };
        let defer = match (task.defer, container_defer) {
            (Some(from), Some(to)) if from.local_date() < to.local_date() => Some((from, to)),
            _ => None,
        };
        if due.is_some() || defer.is_some() {
            out.push(DateConflict {
                task: task.id.clone(),
                title: task.title.clone(),
                container: container.clone(),
                due,
                defer,
            });
        }
    }
    out
}

/// Stored task dates that the requested move would have to change.
pub fn date_conflicts_for_move(
    db: &Db,
    ids: &[TaskId],
    placement: &TaskPlacement,
) -> Vec<DateConflict> {
    let (container_due, container_defer, container) = match placement {
        TaskPlacement::Inbox(_) => (None, None, None),
        TaskPlacement::Project { project, .. } => {
            let (due, defer) = db
                .projects
                .get(project)
                .map(|project| (project.due, project.defer))
                .unwrap_or((None, None));
            (due, defer, Some((db.project_path(project), false)))
        }
        TaskPlacement::Parent { parent, .. } => (
            db.effective_due(parent),
            db.effective_defer(parent),
            db.tasks
                .get(parent)
                .map(|parent| (parent.title.clone(), true)),
        ),
    };
    let mut out = Vec::new();
    for id in ids {
        let Some(task) = db.tasks.get(id) else {
            continue;
        };
        if task.completed || task.is_trashed() {
            continue;
        }
        let due = match (task.due, container_due) {
            (Some(from), Some(to)) if from.local_date() > to.local_date() => Some((from, to)),
            _ => None,
        };
        let defer = match (task.defer, container_defer) {
            (Some(from), Some(to)) if from.local_date() < to.local_date() => Some((from, to)),
            _ => None,
        };
        if due.is_some() || defer.is_some() {
            out.push(DateConflict {
                task: id.clone(),
                title: task.title.clone(),
                container: container.clone(),
                due,
                defer,
            });
        }
    }
    out
}

fn move_tasks(db: &mut Db, ids: &[TaskId], placement: TaskPlacement) -> Result<()> {
    let mut unique: Vec<TaskId> = Vec::new();
    for id in ids {
        db.task(id)?;
        if !unique.contains(id) {
            unique.push(id.clone());
        }
    }
    // Prevent parent/child pairs from being moved twice.
    for id in unique.clone() {
        let ancestors = db.task_ancestors(&id);
        if unique
            .iter()
            .any(|other| other != &id && ancestors.contains(other))
        {
            unique.retain(|candidate| candidate != &id);
        }
    }

    let (project, parent, position) = match placement {
        TaskPlacement::Inbox(position) => (None, None, position),
        TaskPlacement::Project { project, position } => {
            db.project(&project)?;
            (Some(project), None, position)
        }
        TaskPlacement::Parent { parent, position } => {
            db.task(&parent)?;
            for id in &unique {
                if db.task_subtree(id).contains(&parent) {
                    return Err(Error::invalid("cannot move a task inside itself"));
                }
            }
            let inherited = db.task(&parent)?.project.clone();
            (inherited, Some(parent), position)
        }
    };

    for id in &unique {
        db.detach_task(id);
    }

    for id in &unique {
        {
            let task = db.task_mut(id)?;
            task.project = project.clone();
            task.parent = parent.clone();
            task.modified_at = now();
        }
        propagate_project(db, id, project.as_ref());
        let key = if let Some(parent) = &parent {
            OrderKey::Parent(parent.clone())
        } else if let Some(project) = &project {
            OrderKey::Project(project.clone())
        } else {
            OrderKey::Inbox
        };
        db.insert_task_at(key, id.clone(), position.clone());
    }
    Ok(())
}

fn propagate_project(db: &mut Db, id: &TaskId, project: Option<&ProjectId>) {
    let descendant_ids = db.task_subtree(id);
    for descendant in descendant_ids {
        if let Some(task) = db.tasks.get_mut(&descendant) {
            task.project = project.cloned();
        }
    }
}

fn ensure_unique_project_name(
    db: &Db,
    folder: Option<&FolderId>,
    name: &str,
    except: Option<&ProjectId>,
) -> Result<()> {
    let duplicate = db.projects.values().any(|project| {
        Some(&project.id) != except
            && project.folder.as_ref() == folder
            && project.name.eq_ignore_ascii_case(name)
    });
    if duplicate {
        Err(Error::invalid(format!(
            "a project named “{name}” already exists here"
        )))
    } else {
        Ok(())
    }
}

fn ensure_unique_folder_name(
    db: &Db,
    parent: Option<&FolderId>,
    name: &str,
    except: Option<&FolderId>,
) -> Result<()> {
    let duplicate = db.folders.values().any(|folder| {
        Some(&folder.id) != except
            && folder.parent.as_ref() == parent
            && folder.name.eq_ignore_ascii_case(name)
    });
    if duplicate {
        Err(Error::invalid(format!(
            "a folder named “{name}” already exists here"
        )))
    } else {
        Ok(())
    }
}

fn ensure_unique_tag_name(
    db: &Db,
    parent: Option<&TagId>,
    name: &str,
    except: Option<&TagId>,
) -> Result<()> {
    let duplicate = db.tags.values().any(|tag| {
        Some(&tag.id) != except
            && tag.parent.as_ref() == parent
            && tag.name.eq_ignore_ascii_case(name)
    });
    if duplicate {
        Err(Error::invalid(format!(
            "a tag named “{name}” already exists here"
        )))
    } else {
        Ok(())
    }
}

fn tag_depth(tags: &BTreeMap<TagId, Tag>, id: &TagId) -> usize {
    let mut depth = 0;
    let mut current = tags.get(id).and_then(|tag| tag.parent.as_ref());
    while let Some(parent) = current {
        depth += 1;
        if depth > 64 {
            break;
        }
        current = tags.get(parent).and_then(|tag| tag.parent.as_ref());
    }
    depth
}

fn tag_path_slash(tags: &BTreeMap<TagId, Tag>, id: &TagId) -> String {
    let mut parts = Vec::new();
    let mut current = Some(id.clone());
    let mut guard = 0;
    while let Some(id) = current {
        guard += 1;
        if guard > 64 {
            break;
        }
        let Some(tag) = tags.get(&id) else {
            break;
        };
        parts.push(tag.name.clone());
        current = tag.parent.clone();
    }
    parts.reverse();
    parts.join("/")
}

#[derive(Default, Debug)]
struct MergeStats {
    tasks: usize,
    projects: usize,
    tags: usize,
    folders: usize,
}

fn merge_db(db: &mut Db, imported: Db) -> MergeStats {
    let mut stats = MergeStats::default();
    let mut ordered_tasks: BTreeSet<TaskId> = BTreeSet::new();
    for task in db.tasks.values() {
        ordered_tasks.insert(task.id.clone());
        for child in &task.child_order {
            ordered_tasks.insert(child.clone());
        }
    }
    for project in db.projects.values() {
        for task in &project.task_order {
            ordered_tasks.insert(task.clone());
        }
    }
    for task in &db.inbox_order {
        ordered_tasks.insert(task.clone());
    }

    // Reconcile tags by path: merging a library twice must not create a second
    // "Errands" just because the ids differ. New tags inherit the mapped id of
    // their parent so tag trees stay intact.
    let mut tag_map: BTreeMap<TagId, TagId> = BTreeMap::new();
    let mut imported_tags: Vec<&Tag> = imported.tags.values().collect();
    imported_tags.sort_by_key(|tag| tag_depth(&imported.tags, &tag.id));
    for tag in imported_tags {
        if db.tags.contains_key(&tag.id) {
            tag_map.insert(tag.id.clone(), tag.id.clone());
            continue;
        }
        let path = tag_path_slash(&imported.tags, &tag.id);
        if let Some(existing) = db.find_tag_path(&path) {
            tag_map.insert(tag.id.clone(), existing);
            continue;
        }
        let mut copy = tag.clone();
        copy.parent = tag
            .parent
            .as_ref()
            .and_then(|parent| tag_map.get(parent).cloned());
        let new_id = copy.id.clone();
        match copy.parent.clone() {
            Some(parent) => {
                if let Some(entity) = db.tags.get_mut(&parent) {
                    if !entity.child_order.contains(&new_id) {
                        entity.child_order.push(new_id.clone());
                    }
                }
            }
            None => {
                if !db.tag_roots.contains(&new_id) {
                    db.tag_roots.push(new_id.clone());
                }
            }
        }
        db.tags.insert(new_id.clone(), copy);
        tag_map.insert(tag.id.clone(), new_id);
        stats.tags += 1;
    }
    for (id, folder) in &imported.folders {
        if !db.folders.contains_key(id) {
            db.folders.insert(id.clone(), folder.clone());
            stats.folders += 1;
        }
    }
    for (id, project) in &imported.projects {
        if !db.projects.contains_key(id) {
            db.projects.insert(id.clone(), project.clone());
            stats.projects += 1;
        }
    }
    for (id, task) in &imported.tasks {
        if !db.tasks.contains_key(id) {
            let mut copy = task.clone();
            copy.tags = copy
                .tags
                .iter()
                .filter_map(|tag| tag_map.get(tag).cloned())
                .collect();
            db.tasks.insert(id.clone(), copy);
            stats.tasks += 1;
        }
    }

    // Merge ordering arrays by appending unknown ids.
    for container in imported.root {
        if !db.root.contains(&container) {
            db.root.push(container);
        }
    }
    for (id, folder) in &imported.folders {
        if let Some(target) = db.folders.get_mut(id) {
            for child in &folder.child_order {
                if !target.child_order.contains(child) {
                    target.child_order.push(child.clone());
                }
            }
        }
    }
    for (id, project) in &imported.projects {
        if let Some(target) = db.projects.get_mut(id) {
            for task in &project.task_order {
                if !target.task_order.contains(task) {
                    target.task_order.push(task.clone());
                }
            }
        }
    }
    for (id, tag) in &imported.tags {
        let Some(mapped) = tag_map.get(id) else {
            continue;
        };
        if let Some(target) = db.tags.get_mut(mapped) {
            for child in &tag.child_order {
                if let Some(child) = tag_map.get(child) {
                    if !target.child_order.contains(child) {
                        target.child_order.push(child.clone());
                    }
                }
            }
        }
    }
    for (id, task) in &imported.tasks {
        if let Some(target) = db.tasks.get_mut(id) {
            for child in &task.child_order {
                if !target.child_order.contains(child) {
                    target.child_order.push(child.clone());
                }
            }
        }
    }
    for task in imported.inbox_order {
        if db.tasks.contains_key(&task) && !db.inbox_order.contains(&task) {
            db.inbox_order.push(task);
        }
    }
    // Boards merge by id; a same-named board with a different id is not
    // duplicated. Imported placements are kept only when their task and column
    // still exist in the merged library.
    for (id, mut board) in imported.boards {
        if let Some(target) = db.boards.get_mut(&id) {
            for (task, placement) in board.placements {
                if db.tasks.contains_key(&task) && target.column(&placement.column).is_ok() {
                    target.placements.entry(task).or_insert(placement);
                }
            }
            continue;
        }
        if db
            .boards
            .values()
            .any(|existing| existing.name.eq_ignore_ascii_case(&board.name))
        {
            continue;
        }
        let column_ids: BTreeSet<ColumnId> = board
            .columns
            .iter()
            .map(|column| column.id.clone())
            .collect();
        board.placements.retain(|task, placement| {
            db.tasks.contains_key(task) && column_ids.contains(&placement.column)
        });
        db.boards.insert(id, board);
    }
    // Any imported task that is not in an order list lands in the Inbox.
    for id in db.tasks.keys() {
        if !ordered_tasks.contains(id)
            && !db.inbox_order.contains(id)
            && !db.projects.values().any(|p| p.task_order.contains(id))
            && !db.tasks.values().any(|t| t.child_order.contains(id))
        {
            db.inbox_order.push(id.clone());
        }
    }
    db.touch();
    stats
}

/// Replace a task's child tasks with one-off checklist steps. Returns the
/// number of steps created. Nested children are flattened, so task-only
/// details such as notes, dates, tags and priority are dropped.
fn convert_subtasks_to_one_off(db: &mut Db, id: &TaskId, at: DateTime<Utc>) -> Result<usize> {
    db.task(id)?;
    let descendants = db.task_subtree(id);
    let items: Vec<(String, bool)> = descendants
        .iter()
        .skip(1)
        .filter_map(|child_id| {
            db.tasks
                .get(child_id)
                .filter(|task| !task.is_trashed())
                .map(|task| (task.title.clone(), task.completed))
        })
        .collect();
    {
        let task = db.task_mut(id)?;
        for (title, completed) in &items {
            let mut item = ChecklistItem::new(title.clone());
            item.completed = *completed;
            task.checklist.push(item);
        }
        task.steps_one_off = true;
        task.sequential = false;
        task.modified_at = at;
    }
    let children: Vec<TaskId> = descendants.into_iter().skip(1).collect();
    if !children.is_empty() {
        purge_tasks(db, &children);
    }
    Ok(items.len())
}

/// Turn a task's one-off checklist steps back into child tasks. Returns the
/// ids of the created subtasks.
fn convert_one_off_to_subtasks(db: &mut Db, id: &TaskId, at: DateTime<Utc>) -> Result<Vec<TaskId>> {
    let parent = db.task(id)?.clone();
    let mut created = Vec::new();
    for item in parent.checklist.clone() {
        let mut child = Task::new(item.title);
        child.parent = Some(id.clone());
        child.project = parent.project.clone();
        child.completed = item.completed;
        child.completed_at = item.completed.then_some(at);
        child.modified_at = at;
        let child_id = child.id.clone();
        db.tasks.insert(child_id.clone(), child);
        db.insert_task_at(
            OrderKey::Parent(id.clone()),
            child_id.clone(),
            Position::End,
        );
        created.push(child_id);
    }
    let task = db.task_mut(id)?;
    task.checklist.clear();
    task.steps_one_off = false;
    task.modified_at = at;
    Ok(created)
}

/// Remove tasks and their subtrees from every map and order list.
fn purge_tasks(db: &mut Db, ids: &[TaskId]) -> Vec<TaskId> {
    let mut removed: BTreeSet<TaskId> = BTreeSet::new();
    for id in ids {
        if db.tasks.contains_key(id) {
            for descendant in db.task_subtree(id) {
                removed.insert(descendant);
            }
        }
    }
    for id in &removed {
        db.detach_task(id);
        db.tasks.remove(id);
    }
    let removed_ids: Vec<TaskId> = removed.into_iter().collect();
    remove_task_placements(db, &removed_ids);
    removed_ids
}

fn item_count(count: usize, singular: &str, plural: &str) -> String {
    format!("{count} {}", if count == 1 { singular } else { plural })
}

fn task_count(count: usize) -> String {
    match count {
        1 => "1 task".to_string(),
        n => format!("{n} tasks"),
    }
}

fn project_count(count: usize) -> String {
    match count {
        1 => "1 project".to_string(),
        n => format!("{n} projects"),
    }
}

fn tag_count(count: usize) -> String {
    match count {
        1 => "1 tag".to_string(),
        n => format!("{n} tags"),
    }
}

fn default_true() -> bool {
    true
}

fn default_column_position() -> ColumnPosition {
    ColumnPosition::End
}
