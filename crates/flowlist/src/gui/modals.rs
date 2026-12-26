//! Modal sheets: new project/folder/tag/perspective, import, settings,
//! locations and the keyboard help card.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Bounds, Context, CursorStyle, IntoElement, MouseButton,
    ObjectFit, Window, div, img, point, prelude::*, px, rgb, rgba, size,
};

use flowlist_core::command::Command;
use flowlist_core::db::DateConflict;
use flowlist_core::ids::{
    BoardId, ColumnId, ContainerId, FolderId, HeadingId, PerspectiveId, ProjectId, TagId, TaskId,
};
use flowlist_core::model::{
    AlertEvent, AvailabilityFilter, BoardCardField, BoardSwimlane, BuiltinPerspective,
    CardPosition, Condition, DateField, DateRangeFilter, DateUnit, DueWindow, FilterStatus,
    GroupBy, IconSpec, ItemKindFilter, Priority, ProjectIcon, ProjectKind, ProjectStatusFilter,
    SidebarOptions, SortBy, TagStatusFilter, TaskStatus, WipPolicy,
};
use flowlist_core::query;
use flowlist_core::time::now;

use super::DateField as PickerDateField;
use super::drag::{
    DragPerspectiveResize, DragRule, DragSettingsResize, DragSettingsScroll, rule_ghost,
    settings_resize_ghost, settings_scroll_ghost,
};
use super::i18n::Language;
use super::icons::Icon;
use super::perspective::{
    DeferChoice, DueChoice, GroupOperator, IconTab, LayoutField, PerspectiveForm, PerspectiveTab,
    RuleKind, RuleNode, RuleTemplate, ViewChoice, ViewField, rule_summary,
};
use super::platform_keys;
use super::screen_picker;
use super::session::{FocusSidebar, RowLayout};
use super::text::TextBuffer;
use super::theme::{self, Appearance, PLAIN_ACCENTS, Theme, ThemeKind};
use super::widgets::TipExt;
use super::{FlowlistApp, FocusArea, icons, widgets};
use crate::app_icon::{self, AppIcon, AppIconColor, IconPalette};

/// Composite and decode a Dock icon for the Settings picker, cached per
/// shape + palette so re-renders are cheap.
fn dock_icon_image(icon: AppIcon, palette: IconPalette) -> std::sync::Arc<gpui::Image> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    static IMAGES: OnceLock<Mutex<HashMap<(usize, usize), Arc<gpui::Image>>>> = OnceLock::new();
    let cache = IMAGES.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (icon.index(), palette.index());
    if let Ok(map) = cache.lock() {
        if let Some(image) = map.get(&key) {
            return image.clone();
        }
    }
    let bytes = app_icon::composite_bytes(icon, palette);
    let image = Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Png,
        (*bytes).clone(),
    ));
    if let Ok(mut map) = cache.lock() {
        map.insert(key, image.clone());
    }
    image
}

/// The smallest thumb Zed's regular scrollbar uses.
const SETTINGS_SCROLL_MIN_THUMB: f32 = 25.0;

#[cfg(target_os = "macos")]
const PASTE_OUTLINE_HINT: &str = "⌘⇧V files a pasted outline as a task tree.";
#[cfg(not(target_os = "macos"))]
const PASTE_OUTLINE_HINT: &str = "Ctrl+Shift+V files a pasted outline as a task tree.";

/// What a rename sheet is editing. Keeping the typed id means a rename can
/// never accidentally target the wrong entity kind.
#[derive(Clone, Debug)]
pub enum EntityRef {
    Project(flowlist_core::ids::ProjectId),
    Folder(flowlist_core::ids::FolderId),
    Tag(flowlist_core::ids::TagId),
    Perspective(flowlist_core::ids::PerspectiveId),
}

/// What an attachment link sheet is attached to. Keeping the typed id means a
/// link can never land on the wrong task or project.
#[derive(Clone, Debug)]
pub enum AttachmentTarget {
    Task(TaskId),
    Project(ProjectId),
}

/// One accordion group in the Sidebar settings matrix. Exactly one group is
/// open at a time, so the sheet never turns into a long list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarGroup {
    Perspectives,
    Priorities,
    Library,
    Saved,
    Tags,
}

impl SidebarGroup {
    pub(super) fn slug(self) -> &'static str {
        match self {
            SidebarGroup::Perspectives => "perspectives",
            SidebarGroup::Priorities => "priorities",
            SidebarGroup::Library => "library",
            SidebarGroup::Saved => "saved",
            SidebarGroup::Tags => "tags",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TagFormTab {
    General,
    Geotag,
}

#[derive(Clone, Debug)]
pub(super) enum PlaceTarget {
    Current,
    View,
    Tag(flowlist_core::ids::TagId),
}

/// Where a recovery key came from. Confirming completes the matching vault
/// change; cancelling drops it and leaves the library as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryKeyOrigin {
    FirstLock,
    VaultSetup,
    Regenerated,
}

pub enum Modal {
    Rename {
        entity: EntityRef,
        name: TextBuffer,
    },
    /// Change how often one project asks to be reviewed after it exists.
    /// The New Project sheet offers the same number at creation time.
    ReviewInterval {
        id: ProjectId,
        name: String,
        days: TextBuffer,
        next_review: TextBuffer,
    },
    NewProject {
        /// None creates a project; Some edits that project in place.
        editing: Option<ProjectId>,
        name: TextBuffer,
        notes: TextBuffer,
        /// Review cadence for this project, in days. Starts at the library
        /// default and can be changed per project.
        review_days: TextBuffer,
        defer: TextBuffer,
        planned: TextBuffer,
        due: TextBuffer,
        kind: ProjectKind,
        icon: IconSpec,
        /// The icon card stays folded away until the current icon is clicked.
        icon_open: bool,
        icon_tab: IconTab,
        icon_query: TextBuffer,
        fullscreen_reminder: bool,
    },
    /// A move that would change stored task dates. Nothing has moved yet.
    AdjustDates {
        command: Command,
        conflicts: Vec<DateConflict>,
    },
    /// A project heading: the same sheet creates a new one and renames an
    /// existing one.
    Heading {
        project: ProjectId,
        heading: Option<HeadingId>,
        title: TextBuffer,
    },
    /// A small sheet for choosing one project glyph.
    IconPicker {
        project: ProjectId,
        query: TextBuffer,
        tab: IconTab,
    },
    /// Typing a project path that does not exist yet asks before creating it,
    /// so a typo cannot silently fill the sidebar with projects.
    CreateProject {
        task: TaskId,
        path: String,
    },
    /// Deleting a project trashes everything inside it. The sheet names the
    /// project and asks first; Undo still restores it in one step.
    DeleteProject {
        id: ProjectId,
        name: String,
    },
    /// Deleting a folder moves its projects up to its parent (or the library
    /// root). The sheet names the folder and asks first; Undo restores it.
    DeleteFolder {
        id: FolderId,
        name: String,
    },
    /// Add one absolute custom notification to a task or project.
    CustomNotification {
        target: super::NotificationTarget,
        at: TextBuffer,
    },
    /// Add one relative notification anchored to Defer, Planned or Due.
    RelativeNotification {
        target: super::NotificationTarget,
        event: AlertEvent,
        offset: TextBuffer,
    },
    /// Delete several selected projects and folders in one undo step.
    DeleteContainers {
        projects: Vec<ProjectId>,
        folders: Vec<FolderId>,
    },
    /// Permanently remove compacted items from the archive database.
    DeleteArchived {
        projects: Vec<ProjectId>,
        tasks: Vec<TaskId>,
        summary: String,
    },
    /// Deleting a tag takes it off every task; the sheet names it first.
    DeleteTag {
        id: TagId,
        name: String,
    },
    /// Deleting a repeating task asks whether just this occurrence or the
    /// whole series goes to Trash. The sheet defaults to the safe choice.
    DeleteTask {
        ids: Vec<TaskId>,
        title: String,
        occurrences: usize,
        whole: bool,
    },
    /// Switching a task that has child tasks to one-off steps first warns
    /// that the children will be turned into checklist items.
    HideSubtasks {
        id: TaskId,
        title: String,
        count: usize,
    },
    /// Changing the priority of a repeating task asks whether the new value
    /// belongs to this occurrence alone or to every occurrence in the series.
    PriorityScope {
        id: TaskId,
        priority: Option<Priority>,
        occurrences: usize,
        all: bool,
    },
    /// Removing an attachment asks first. The file or link is only unlinked;
    /// nothing on disk is touched, and Undo puts the row back.
    RemoveAttachment {
        target: AttachmentTarget,
        path: String,
        name: String,
    },
    /// A dragged or opened email, shown before it becomes a task. The subject
    /// and body are editable and the quick fields file it without a second
    /// trip to the inspector.
    EmailImport {
        email: flowlist_core::email::Email,
        title: TextBuffer,
        notes: TextBuffer,
        project: TextBuffer,
        due: TextBuffer,
        priority: Option<Priority>,
        keep: Vec<bool>,
        project_menu: bool,
        project_backup: String,
        project_highlight: usize,
    },
    /// Remove the app and its command. The sheet chooses whether the library
    /// stays; confirming schedules a cleanup helper and quits.
    Uninstall {
        purge: bool,
    },
    /// Adding an http(s) link to a task or project. Links share the attachment
    /// list with file paths, so the row badge and the Attachments view already
    /// include them.
    AttachLink {
        target: AttachmentTarget,
        url: TextBuffer,
        name: TextBuffer,
        /// When set, this is the original attachment string being renamed.
        replace: Option<String>,
    },
    NewFolder {
        /// None creates a folder; Some edits that folder in place.
        editing: Option<FolderId>,
        name: TextBuffer,
        fullscreen_reminder: bool,
    },
    NewTag {
        tab: TagFormTab,
        name: TextBuffer,
        query: TextBuffer,
        results: Vec<super::place_search::PlaceResult>,
        highlight: usize,
        searched: String,
        loading: bool,
        generation: u64,
        chosen: Option<super::place_search::PlaceResult>,
    },
    Perspective {
        form: PerspectiveForm,
    },
    Import {
        text: TextBuffer,
        merge: bool,
    },
    Settings {
        review_days: TextBuffer,
        completed_days: TextBuffer,
        changed_days: TextBuffer,
        due_soon_days: TextBuffer,
        radius: TextBuffer,
        /// Nearby base map service. The API key itself is device-local and
        /// lives in the credential store, never in the modal or library.
        map_provider: flowlist_core::model::MapProvider,
        /// A new key typed in Settings, held only on this device until it is
        /// validated and saved to the credential store.
        api_key: TextBuffer,
        trash_days: TextBuffer,
        vim_mode: bool,
        /// Close the capture panel after a pasted outline, per device.
        close_capture_after_paste: bool,
        /// Due-date reminders, per device.
        notifications: bool,
        /// Minimize on close so reminders keep firing, per device.
        keep_running_for_reminders: bool,
        /// Show macOS Calendar events in Forecast, per device.
        calendar_events: bool,
        /// Calendar identifiers hidden from Forecast.
        calendar_hidden: BTreeSet<String>,
        /// Show only due dates in Forecast, per device.
        forecast_due_only: bool,
        /// Take over the screen when a task comes due, per device.
        fullscreen_reminders: bool,
        /// Pause system media while a full-screen reminder is on screen.
        pause_media_on_reminder: bool,
        reminder_background: super::background::AbstractStyle,
        reminder_match_theme: bool,
        reminder_wallpaper_light: Option<std::path::PathBuf>,
        reminder_wallpaper_dark: Option<std::path::PathBuf>,
        reminder_wallpaper_separate: bool,
        reminder_use_wallpaper: bool,
        reminder_wallpaper_opacity: f32,
        fullscreen_snooze_minutes: u32,
        wallpaper_light: Option<std::path::PathBuf>,
        wallpaper_dark: Option<std::path::PathBuf>,
        wallpaper_separate: bool,
        use_wallpaper: bool,
        wallpaper_opacity: f32,
        wallpaper_note: Option<String>,
        reminder_wallpaper_note: Option<String>,
        /// Keep finished subtasks visible under their parent while the view
        /// hides completed work, per device.
        keep_completed_subtasks: bool,
        /// Count only due items in Forecast badges.
        forecast_due_counts: bool,
        /// Move done/dropped projects to Archive automatically.
        auto_archive: bool,
        /// Tag whose undated actions enter Forecast.
        forecast_tag: TextBuffer,
        /// Show flagged undated actions in Forecast.
        forecast_flagged: bool,
        default_defer_notification: bool,
        default_planned_notification: bool,
        default_latest_start_notification: bool,
        default_due_notification: bool,
        /// Time used by date-only absolute custom notifications.
        custom_notification_time: TextBuffer,
        /// Keep the Focus banner below the title bar.
        focus_banner: bool,
        /// Dim or hide sidebar rows that fall outside the active Focus.
        focus_sidebar: FocusSidebar,
        /// Show button titles under the header icons.
        toolbar_labels: bool,
        /// Colour Markdown headings, lists and marks in notes.
        notes_colors: bool,
        /// Colour Markdown in the compact inspector preview.
        inspector_notes_colors: bool,
        /// Also file note attachments in Attachments.
        notes_to_attachments: bool,
        /// Row layout for a view that has never chosen one.
        default_layout: RowLayout,
        /// Use one layout for every view.
        shared_layout: bool,
        /// Drop saved views from the rail while their filter matches nothing.
        hide_empty_views: bool,
        /// How Columns-layout headers and values align.
        header_align: flowlist_core::model::ColumnAlign,
        value_align: flowlist_core::model::ColumnAlign,
        follow_system: bool,
        theme: ThemeKind,
        appearance: Appearance,
        sidebar: SidebarOptions,
        /// Show the macOS close/minimise/zoom buttons over the header.
        traffic_lights: bool,
        accent_light: Option<u32>,
        accent_dark: Option<u32>,
        /// A quiet line under the accent controls, used when the system
        /// eyedropper is unavailable or times out.
        accent_note: Option<String>,
        section: SettingsSection,
        sidebar_group: Option<SidebarGroup>,
        /// Local sync target: an HTTPS URL or a file-backed store directory.
        sync_target: TextBuffer,
        sync_token: TextBuffer,
        sync_ca_cert: TextBuffer,
        sync_fingerprint: TextBuffer,
    },
    Location {
        lat: TextBuffer,
        lon: TextBuffer,
    },
    /// Search for a place to rank Nearby from. No location permission.
    PlaceSearch {
        target: PlaceTarget,
        query: TextBuffer,
        results: Vec<super::place_search::PlaceResult>,
        highlight: usize,
        /// The query the current results belong to.
        searched: String,
        loading: bool,
        generation: u64,
    },
    TagLocation {
        tag: flowlist_core::ids::TagId,
        lat: TextBuffer,
        lon: TextBuffer,
    },
    /// Set up the vault, unlock it to lock another item, or confirm locking
    /// one more folder/project in an already unlocked session.
    LockSetup {
        target: ContainerId,
        passphrase: TextBuffer,
        confirm: TextBuffer,
        first_lock: bool,
        needs_unlock: bool,
    },
    /// Create the vault from Settings before any folder or project is
    /// locked. The session starts unlocked so the first Lock is immediate.
    VaultSetup {
        passphrase: TextBuffer,
        confirm: TextBuffer,
    },
    /// Unlock the vault with a passphrase or the one-time recovery key.
    /// `target` is the locked row that opened the sheet; after unlocking,
    /// Flowlist opens that folder or project instead of staying put.
    Unlock {
        input: TextBuffer,
        recovery: bool,
        target: Option<ContainerId>,
    },
    /// Show a freshly generated recovery key. It cannot be shown again.
    RecoveryKey {
        code: String,
        acknowledged: bool,
        copied: bool,
        origin: RecoveryKeyOrigin,
    },
    ChangePassphrase {
        new: TextBuffer,
        confirm: TextBuffer,
    },
    ResetLock,
    RemoveLock,
    Board {
        editing: Option<BoardId>,
        name: TextBuffer,
        description: TextBuffer,
        filter: TextBuffer,
        swimlane_by: Option<BoardSwimlane>,
        card_fields: Vec<BoardCardField>,
    },
    BoardColumn {
        board: BoardId,
        editing: Option<ColumnId>,
        name: TextBuffer,
        wip_limit: TextBuffer,
        wip_policy: WipPolicy,
        color: TextBuffer,
        description: TextBuffer,
        done: bool,
    },
    DeleteBoard {
        id: BoardId,
        name: String,
    },
    DeleteBoardColumn {
        board: BoardId,
        column: ColumnId,
        name: String,
        move_to: Option<ColumnId>,
    },
    BoardWipOverride {
        board: BoardId,
        task: TaskId,
        column: ColumnId,
        position: CardPosition,
        message: String,
    },
    BoardCard {
        board: BoardId,
        column: ColumnId,
        text: TextBuffer,
        force: bool,
    },
    /// Search the library and add an existing task to a board column.
    BoardAddTask {
        board: BoardId,
        column: ColumnId,
        query: TextBuffer,
        force: bool,
    },
    Help,
}

/// The left rail of Settings. Sections keep the sheet navigable as more
/// library-wide preferences arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsSection {
    Appearance,
    Sidebar,
    Workflow,
    Reminders,
    Calendar,
    Nearby,
    Trash,
    Privacy,
    Mobile,
    Sync,
    Support,
    About,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 12] = [
        SettingsSection::Appearance,
        SettingsSection::Sidebar,
        SettingsSection::Workflow,
        SettingsSection::Reminders,
        SettingsSection::Calendar,
        SettingsSection::Nearby,
        SettingsSection::Trash,
        SettingsSection::Privacy,
        SettingsSection::Mobile,
        SettingsSection::Sync,
        SettingsSection::Support,
        SettingsSection::About,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            SettingsSection::Appearance => "appearance",
            SettingsSection::Sidebar => "sidebar",
            SettingsSection::Workflow => "workflow",
            SettingsSection::Reminders => "reminders",
            SettingsSection::Calendar => "calendar",
            SettingsSection::Nearby => "nearby",
            SettingsSection::Trash => "trash",
            SettingsSection::Privacy => "privacy",
            SettingsSection::Mobile => "mobile",
            SettingsSection::Sync => "sync",
            SettingsSection::Support => "support",
            SettingsSection::About => "about",
        }
    }

    /// Sections whose backend is still macOS-only are hidden on Windows and
    /// Linux rather than showing switches that do nothing.
    pub fn available(self) -> bool {
        if cfg!(target_os = "macos") {
            return true;
        }
        let notifications = cfg!(target_os = "windows");
        !(matches!(self, SettingsSection::Calendar | SettingsSection::Mobile)
            || (matches!(self, SettingsSection::Reminders) && !notifications))
    }

    pub fn label(self) -> &'static str {
        match self {
            SettingsSection::Appearance => "Appearance",
            SettingsSection::Sidebar => "Sidebar",
            SettingsSection::Workflow => "Workflow",
            SettingsSection::Reminders => "Reminders",
            SettingsSection::Calendar => "Calendar",
            SettingsSection::Nearby => "Nearby",
            SettingsSection::Trash => "Trash",
            SettingsSection::Privacy => "Privacy",
            SettingsSection::Mobile => "Mobile",
            SettingsSection::Sync => "Sync",
            SettingsSection::Support => "Support",
            SettingsSection::About => "About",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            SettingsSection::Appearance => "Theme, accent, layout and toolbar.",
            SettingsSection::Sidebar => "Rail sections and counts.",
            SettingsSection::Workflow => "Keyboard, review and history.",
            SettingsSection::Reminders => "Notifications and full-screen reminders.",
            SettingsSection::Calendar => "Forecast Calendar events.",
            SettingsSection::Nearby => "Map provider and distance.",
            SettingsSection::Trash => "Retention and automatic cleanup.",
            SettingsSection::Privacy => "Locked items, auto-lock and recovery.",
            SettingsSection::Mobile => "Android pairing.",
            SettingsSection::Sync => "Multi-replica sync stores and HTTPS.",
            SettingsSection::Support => "Sponsor Flowlist on GitHub.",
            SettingsSection::About => "Version and library.",
        }
    }

    /// Which numeric fields live in this section. Tab and the text buffers are
    /// scoped to it, so typing in Appearance can never edit a hidden default.
    pub fn fields(self) -> &'static [usize] {
        match self {
            SettingsSection::Workflow => &[0, 1, 2, 5, 7],
            SettingsSection::Reminders => &[6],
            SettingsSection::Nearby => &[3],
            SettingsSection::Trash => &[4],
            SettingsSection::Sync => &[9, 10, 11, 12],
            SettingsSection::Appearance
            | SettingsSection::Sidebar
            | SettingsSection::Calendar
            | SettingsSection::Privacy
            | SettingsSection::Mobile
            | SettingsSection::Support
            | SettingsSection::About => &[],
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            SettingsSection::Appearance => Icon::Palette,
            SettingsSection::Sidebar => Icon::PanelRight,
            SettingsSection::Workflow => Icon::Review,
            SettingsSection::Reminders => Icon::Clock,
            SettingsSection::Calendar => Icon::Calendar,
            SettingsSection::Nearby => Icon::Crosshair,
            SettingsSection::Trash => Icon::Trash,
            SettingsSection::Privacy => Icon::Lock,
            SettingsSection::Mobile => Icon::Smartphone,
            SettingsSection::Sync => Icon::Repeat,
            SettingsSection::Support => Icon::Heart,
            SettingsSection::About => Icon::Info,
        }
    }
}

/// Turn the old section-level count flags into explicit per-item states the
/// first time the sidebar matrix is opened. Saving Settings then preserves the
/// rail the user already has instead of showing every count at once.
fn materialize_sidebar_counts(sidebar: &mut SidebarOptions, db: &flowlist_core::db::Db) {
    if sidebar.counts_configured {
        return;
    }
    let mut keys: Vec<String> = BuiltinPerspective::ALL
        .iter()
        .map(|perspective| format!("builtin:{}", perspective.slug()))
        .collect();
    keys.extend(
        Priority::ALL
            .iter()
            .map(|priority| format!("priority:{}", priority.slug())),
    );
    for row in db.flatten_containers() {
        keys.push(match row.container {
            ContainerId::Folder(id) => format!("folder:{id}"),
            ContainerId::Project(id) => format!("project:{id}"),
        });
    }
    keys.extend(
        db.perspectives
            .values()
            .map(|perspective| format!("custom:{}", perspective.id)),
    );
    keys.extend(db.tags.keys().map(|tag| format!("tag:{tag}")));
    sidebar.counts_hidden = keys
        .into_iter()
        .filter(|key| sidebar.is_count_hidden(key))
        .collect();
    sidebar.counts_configured = true;
}

impl Modal {
    pub fn rename(app: &FlowlistApp, entity: EntityRef) -> Self {
        let db = app.store.db();
        let name = match &entity {
            EntityRef::Project(id) => db.projects.get(id).map(|project| project.name.clone()),
            EntityRef::Folder(id) => db.folders.get(id).map(|folder| folder.name.clone()),
            EntityRef::Tag(id) => db.tags.get(id).map(|tag| tag.name.clone()),
            EntityRef::Perspective(id) => db
                .perspectives
                .get(id)
                .map(|perspective| perspective.name.clone()),
        }
        .unwrap_or_default();
        // The name is already selected, so typing replaces it and a single
        // Backspace clears it. Previously the caret sat at the end and the
        // only way to change a name was to erase it one key at a time.
        let mut name = TextBuffer::new(name);
        name.select_all();
        Modal::Rename { entity, name }
    }

    pub fn delete_archived(projects: Vec<ProjectId>, tasks: Vec<TaskId>, summary: String) -> Self {
        Modal::DeleteArchived {
            projects,
            tasks,
            summary,
        }
    }

    pub fn delete_project(app: &FlowlistApp, id: ProjectId) -> Self {
        let name = app
            .store
            .db()
            .projects
            .get(&id)
            .map(|project| project.name.clone())
            .unwrap_or_default();
        Modal::DeleteProject { id, name }
    }

    pub fn delete_folder(app: &FlowlistApp, id: FolderId) -> Self {
        let name = app
            .store
            .db()
            .folders
            .get(&id)
            .map(|folder| folder.name.clone())
            .unwrap_or_default();
        Modal::DeleteFolder { id, name }
    }

    pub fn new_heading(project: ProjectId) -> Self {
        Modal::Heading {
            project,
            heading: None,
            title: TextBuffer::empty(),
        }
    }

    pub fn edit_heading(app: &FlowlistApp, project: ProjectId, heading: HeadingId) -> Self {
        let title = app
            .store
            .db()
            .projects
            .get(&project)
            .and_then(|project| project.headings.iter().find(|item| item.id == heading))
            .map(|item| item.title.clone())
            .unwrap_or_default();
        let mut title = TextBuffer::new(title);
        title.select_all();
        Modal::Heading {
            project,
            heading: Some(heading),
            title,
        }
    }

    pub fn new_project(app: &FlowlistApp) -> Self {
        Modal::NewProject {
            editing: None,
            name: TextBuffer::empty(),
            notes: TextBuffer::empty(),
            review_days: TextBuffer::new(app.store.db().settings.default_review_days.to_string()),
            defer: TextBuffer::empty(),
            planned: TextBuffer::empty(),
            due: TextBuffer::empty(),
            kind: ProjectKind::Parallel,
            icon: IconSpec::default(),
            icon_open: false,
            icon_tab: IconTab::Icons,
            icon_query: TextBuffer::empty(),
            fullscreen_reminder: false,
        }
    }

    pub fn edit_project(app: &FlowlistApp, id: &ProjectId) -> Option<Self> {
        let project = app.store.db().projects.get(id)?;
        Some(Modal::NewProject {
            editing: Some(id.clone()),
            name: TextBuffer::new(project.name.clone()),
            notes: TextBuffer::new(project.notes.clone()),
            review_days: TextBuffer::new(project.review_interval_days.to_string()),
            defer: TextBuffer::new(
                project
                    .defer
                    .map(|stamp| stamp.to_input_string())
                    .unwrap_or_default(),
            ),
            planned: TextBuffer::new(
                project
                    .planned
                    .map(|stamp| stamp.to_input_string())
                    .unwrap_or_default(),
            ),
            due: TextBuffer::new(
                project
                    .due
                    .map(|stamp| stamp.to_input_string())
                    .unwrap_or_default(),
            ),
            kind: project.kind,
            icon: project.icon.clone(),
            icon_open: false,
            icon_tab: IconTab::Icons,
            icon_query: TextBuffer::empty(),
            fullscreen_reminder: project.fullscreen_reminder,
        })
    }

    pub fn adjust_dates(command: Command, conflicts: Vec<DateConflict>) -> Self {
        Modal::AdjustDates { command, conflicts }
    }

    pub fn icon_picker(project: ProjectId) -> Self {
        Modal::IconPicker {
            project,
            query: TextBuffer::empty(),
            tab: IconTab::Icons,
        }
    }

    pub fn delete_tag(app: &FlowlistApp, id: &TagId) -> Self {
        let name = app
            .store
            .db()
            .tags
            .get(id)
            .map(|tag| tag.name.clone())
            .unwrap_or_else(|| "tag".to_string());
        Modal::DeleteTag {
            id: id.clone(),
            name,
        }
    }

    pub fn custom_notification(target: super::NotificationTarget) -> Self {
        Modal::CustomNotification {
            target,
            at: TextBuffer::empty(),
        }
    }

    pub fn relative_notification(target: super::NotificationTarget, event: AlertEvent) -> Self {
        Modal::RelativeNotification {
            target,
            event,
            offset: TextBuffer::new("-15m"),
        }
    }

    pub fn delete_containers(projects: Vec<ProjectId>, folders: Vec<FolderId>) -> Self {
        Modal::DeleteContainers { projects, folders }
    }

    pub fn delete_task(app: &FlowlistApp, ids: Vec<TaskId>, title: String) -> Self {
        let occurrences = ids
            .iter()
            .map(|id| app.store.db().series_task_ids(id).len())
            .max()
            .unwrap_or(1)
            .max(1);
        Modal::DeleteTask {
            ids,
            title,
            occurrences,
            whole: false,
        }
    }

    /// A dragged or opened message, ready to edit before it is filed.
    pub fn email_import(email: flowlist_core::email::Email) -> Self {
        let title = TextBuffer::new(email.subject.clone());
        let notes = TextBuffer::new(email.body.clone());
        let keep = vec![true; email.attachments.len()];
        Modal::EmailImport {
            email,
            title,
            notes,
            project: TextBuffer::empty(),
            due: TextBuffer::empty(),
            priority: None,
            keep,
            project_menu: false,
            project_backup: String::new(),
            project_highlight: 0,
        }
    }

    pub fn priority_scope(app: &FlowlistApp, id: TaskId, priority: Option<Priority>) -> Self {
        let occurrences = app.store.db().series_task_ids(&id).len().max(1);
        Modal::PriorityScope {
            id,
            priority,
            occurrences,
            all: false,
        }
    }

    pub fn hide_subtasks(app: &FlowlistApp, id: TaskId) -> Self {
        let db = app.store.db();
        let title = db
            .tasks
            .get(&id)
            .map(|task| task.title.clone())
            .unwrap_or_default();
        let count = db
            .task_subtree(&id)
            .into_iter()
            .skip(1)
            .filter(|child| db.tasks.get(child).is_some_and(|task| !task.is_trashed()))
            .count();
        Modal::HideSubtasks { id, title, count }
    }

    pub fn attach_link(target: AttachmentTarget) -> Self {
        Modal::AttachLink {
            target,
            url: TextBuffer::empty(),
            name: TextBuffer::empty(),
            replace: None,
        }
    }

    pub fn rename_link(target: AttachmentTarget, value: &str) -> Self {
        let url = flowlist_core::model::attachment::attachment_url(value);
        let name = value.split_once('\t').map(|(_, name)| name).unwrap_or("");
        Modal::AttachLink {
            target,
            url: TextBuffer::new(url),
            name: TextBuffer::new(name),
            replace: Some(value.to_string()),
        }
    }

    pub fn new_folder(_app: &FlowlistApp) -> Self {
        Modal::NewFolder {
            editing: None,
            name: TextBuffer::empty(),
            fullscreen_reminder: false,
        }
    }

    pub fn edit_folder(app: &FlowlistApp, id: &FolderId) -> Option<Self> {
        let folder = app.store.db().folders.get(id)?;
        Some(Modal::NewFolder {
            editing: Some(id.clone()),
            name: TextBuffer::new(folder.name.clone()),
            fullscreen_reminder: folder.fullscreen_reminder,
        })
    }

    pub fn new_tag(_app: &FlowlistApp) -> Self {
        Modal::NewTag {
            tab: TagFormTab::General,
            name: TextBuffer::empty(),
            query: TextBuffer::empty(),
            results: Vec::new(),
            highlight: 0,
            searched: String::new(),
            loading: false,
            generation: 0,
            chosen: None,
        }
    }

    pub fn new_perspective(_app: &FlowlistApp) -> Self {
        Modal::Perspective {
            form: PerspectiveForm::new(),
        }
    }

    /// Open the editor on an existing perspective. The form keeps the id so
    /// saving updates the saved query instead of creating a second one.
    pub fn perspective(app: &FlowlistApp, id: &PerspectiveId) -> Option<Self> {
        let perspective = app.store.db().perspectives.get(id)?;
        Some(Modal::Perspective {
            form: PerspectiveForm::edit(perspective),
        })
    }

    pub fn lock_setup(app: &FlowlistApp, target: ContainerId) -> Self {
        let first_lock = !app.store.has_vault();
        let needs_unlock = app.store.has_vault() && !app.store.is_unlocked();
        Modal::LockSetup {
            target,
            passphrase: TextBuffer::empty(),
            confirm: TextBuffer::empty(),
            first_lock,
            needs_unlock,
        }
    }

    pub fn vault_setup() -> Self {
        Modal::VaultSetup {
            passphrase: TextBuffer::empty(),
            confirm: TextBuffer::empty(),
        }
    }

    pub fn unlock(target: Option<ContainerId>) -> Self {
        Modal::Unlock {
            input: TextBuffer::empty(),
            recovery: false,
            target,
        }
    }

    pub fn change_passphrase() -> Self {
        Modal::ChangePassphrase {
            new: TextBuffer::empty(),
            confirm: TextBuffer::empty(),
        }
    }

    pub fn settings(app: &FlowlistApp) -> Self {
        let db = app.store.db();
        let settings = &db.settings;
        let sync_config = flowlist_core::sync::load_client_config(app.store.paths());
        let mut sidebar = settings.sidebar.clone();
        materialize_sidebar_counts(&mut sidebar, db);
        Modal::Settings {
            review_days: TextBuffer::new(settings.default_review_days.to_string()),
            completed_days: TextBuffer::new(settings.show_completed_days.to_string()),
            changed_days: TextBuffer::new(settings.changed_days.to_string()),
            due_soon_days: TextBuffer::new(settings.due_soon_days.to_string()),
            radius: TextBuffer::new(settings.nearby_radius_km.to_string()),
            map_provider: settings.nearby_map_provider,
            api_key: TextBuffer::empty(),
            trash_days: TextBuffer::new(settings.trash_retention_days.to_string()),
            vim_mode: app.vim_mode,
            close_capture_after_paste: app.close_capture_after_paste,
            notifications: app.due_notifications,
            keep_running_for_reminders: app.keep_running_for_reminders,
            calendar_events: app.calendar_events_enabled,
            calendar_hidden: app.calendar_hidden.clone(),
            forecast_due_only: app.forecast_due_only,
            fullscreen_reminders: app.fullscreen_reminders,
            pause_media_on_reminder: app.pause_media_on_reminder,
            reminder_background: app.reminder_background,
            reminder_match_theme: app.reminder_match_theme,
            reminder_wallpaper_light: app.reminder_wallpaper_light.clone(),
            reminder_wallpaper_dark: app.reminder_wallpaper_dark.clone(),
            reminder_wallpaper_separate: app.reminder_wallpaper_separate,
            reminder_use_wallpaper: app.reminder_use_wallpaper,
            reminder_wallpaper_opacity: app.reminder_wallpaper_opacity,
            fullscreen_snooze_minutes: app.reminder_snooze_minutes,
            wallpaper_light: app.wallpaper_light.clone(),
            wallpaper_dark: app.wallpaper_dark.clone(),
            wallpaper_separate: app.wallpaper_separate,
            use_wallpaper: app.use_wallpaper,
            wallpaper_opacity: app.wallpaper_opacity,
            wallpaper_note: None,
            reminder_wallpaper_note: None,
            keep_completed_subtasks: app.keep_completed_subtasks,
            forecast_due_counts: app.store.db().settings.forecast_due_counts,
            auto_archive: app.store.db().settings.auto_archive_closed_projects,
            forecast_tag: TextBuffer::new(
                app.store
                    .db()
                    .settings
                    .forecast_tag
                    .as_ref()
                    .map(|tag| app.store.db().tag_path(tag))
                    .unwrap_or_default(),
            ),
            forecast_flagged: app.store.db().settings.forecast_flagged,
            default_defer_notification: app.store.db().settings.default_defer_notification,
            default_planned_notification: app.store.db().settings.default_planned_notification,
            default_latest_start_notification: app
                .store
                .db()
                .settings
                .default_latest_start_notification,
            default_due_notification: app.store.db().settings.default_due_notification,
            custom_notification_time: TextBuffer::new(
                app.store
                    .db()
                    .settings
                    .default_custom_notification_time
                    .map(|time| time.format("%H:%M").to_string())
                    .unwrap_or_default(),
            ),
            focus_banner: app.show_focus_banner,
            focus_sidebar: app.focus_sidebar,
            toolbar_labels: app.show_toolbar_labels,
            notes_colors: app.notes_colors,
            inspector_notes_colors: app.inspector_notes_colors,
            notes_to_attachments: app.notes_to_attachments,
            default_layout: app.default_layout,
            shared_layout: app.shared_layout_enabled,
            hide_empty_views: app.hide_empty_views,
            header_align: settings.column_header_align,
            value_align: settings.column_value_align,
            follow_system: app.follow_system,
            theme: app.theme.kind(),
            appearance: app.theme.appearance(),
            sidebar,
            traffic_lights: app.traffic_lights_visible,
            accent_light: app.plain_accent_light,
            accent_dark: app.plain_accent_dark,
            accent_note: None,
            section: SettingsSection::Appearance,
            sidebar_group: None,
            sync_target: TextBuffer::new(sync_config.target.clone()),
            sync_token: TextBuffer::new(sync_config.token.clone()),
            sync_ca_cert: TextBuffer::new(sync_config.ca_cert.clone()),
            sync_fingerprint: TextBuffer::new(sync_config.fingerprint.clone()),
        }
    }

    pub fn place_search(app: &FlowlistApp) -> Self {
        Modal::place_search_for(app, PlaceTarget::Current)
    }

    pub fn view_place_search(app: &FlowlistApp) -> Self {
        Modal::place_search_for(app, PlaceTarget::View)
    }

    pub fn tag_place_search(app: &FlowlistApp, tag: flowlist_core::ids::TagId) -> Self {
        Modal::place_search_for(app, PlaceTarget::Tag(tag))
    }

    fn place_search_for(_app: &FlowlistApp, target: PlaceTarget) -> Self {
        Modal::PlaceSearch {
            target,
            query: TextBuffer::empty(),
            results: Vec::new(),
            highlight: 0,
            searched: String::new(),
            loading: false,
            generation: 0,
        }
    }

    pub fn location(app: &FlowlistApp) -> Self {
        let location = app.store.db().settings.current_location;
        Modal::Location {
            lat: TextBuffer::new(location.map(|geo| geo.lat.to_string()).unwrap_or_default()),
            lon: TextBuffer::new(location.map(|geo| geo.lon.to_string()).unwrap_or_default()),
        }
    }

    pub fn tag_location(app: &FlowlistApp, tag: flowlist_core::ids::TagId) -> Self {
        let location = app.store.db().tags.get(&tag).and_then(|tag| tag.location);
        Modal::TagLocation {
            tag,
            lat: TextBuffer::new(location.map(|geo| geo.lat.to_string()).unwrap_or_default()),
            lon: TextBuffer::new(location.map(|geo| geo.lon.to_string()).unwrap_or_default()),
        }
    }

    pub fn remove_attachment(target: AttachmentTarget, path: String) -> Self {
        let name = flowlist_core::model::attachment::attachment_name(&path);
        Modal::RemoveAttachment { target, path, name }
    }

    pub fn uninstall() -> Self {
        Modal::Uninstall { purge: false }
    }

    pub fn review_interval(app: &FlowlistApp, id: ProjectId) -> Self {
        let project = app.store.db().projects.get(&id);
        let name = project
            .map(|project| project.name.clone())
            .unwrap_or_default();
        let days = project
            .map(|project| project.review_interval_days.max(1))
            .unwrap_or(7);
        Modal::ReviewInterval {
            id,
            name,
            days: TextBuffer::new(days.to_string()),
            next_review: TextBuffer::new(
                project
                    .map(|project| project.next_review.format("%Y-%m-%d").to_string())
                    .unwrap_or_default(),
            ),
        }
    }

    pub fn new_board() -> Self {
        Modal::Board {
            editing: None,
            name: TextBuffer::empty(),
            description: TextBuffer::empty(),
            filter: TextBuffer::empty(),
            swimlane_by: None,
            card_fields: flowlist_core::model::default_card_fields(),
        }
    }

    pub fn edit_board(app: &FlowlistApp, id: &BoardId) -> Option<Self> {
        let board = app.store.db().boards.get(id)?;
        let filter = if matches!(&board.filter, flowlist_core::model::FilterNode::All(nodes) if nodes.is_empty())
        {
            String::new()
        } else {
            flowlist_core::query::filter::format_filter(app.store.db(), &board.filter)
                .unwrap_or_else(|| serde_json::to_string(&board.filter).unwrap_or_default())
        };
        Some(Modal::Board {
            editing: Some(id.clone()),
            name: TextBuffer::new(board.name.clone()),
            description: TextBuffer::new(board.description.clone()),
            filter: TextBuffer::new(filter),
            swimlane_by: board.swimlane_by,
            card_fields: board.card_fields.clone(),
        })
    }

    pub fn new_board_column(board: BoardId) -> Self {
        Modal::BoardColumn {
            board,
            editing: None,
            name: TextBuffer::empty(),
            wip_limit: TextBuffer::empty(),
            wip_policy: WipPolicy::Block,
            color: TextBuffer::empty(),
            description: TextBuffer::empty(),
            done: false,
        }
    }

    pub fn edit_board_column(
        app: &FlowlistApp,
        board: &BoardId,
        column: &ColumnId,
    ) -> Option<Self> {
        let board = app.store.db().boards.get(board)?;
        let column = board.column(column).ok()?;
        Some(Modal::BoardColumn {
            board: board.id.clone(),
            editing: Some(column.id.clone()),
            name: TextBuffer::new(column.name.clone()),
            wip_limit: TextBuffer::new(
                column
                    .wip_limit
                    .map(|limit| limit.to_string())
                    .unwrap_or_default(),
            ),
            wip_policy: column.wip_policy,
            color: TextBuffer::new(column.color.clone().unwrap_or_default()),
            description: TextBuffer::new(column.description.clone()),
            done: column.kind == flowlist_core::model::BoardColumnKind::Done,
        })
    }

    pub fn delete_board(app: &FlowlistApp, id: BoardId) -> Self {
        let name = app
            .store
            .db()
            .boards
            .get(&id)
            .map(|board| board.name.clone())
            .unwrap_or_else(|| "Board".to_string());
        Modal::DeleteBoard { id, name }
    }

    pub fn delete_board_column(
        app: &FlowlistApp,
        board: &BoardId,
        column: &ColumnId,
    ) -> Option<Self> {
        let board_ref = app.store.db().boards.get(board)?;
        let column_ref = board_ref.column(column).ok()?;
        let move_to = board_ref
            .columns
            .iter()
            .find(|entry| {
                &entry.id != column && entry.kind != flowlist_core::model::BoardColumnKind::Done
            })
            .map(|entry| entry.id.clone());
        Some(Modal::DeleteBoardColumn {
            board: board.clone(),
            column: column.clone(),
            name: column_ref.name.clone(),
            move_to,
        })
    }

    pub fn board_card(board: BoardId, column: ColumnId) -> Self {
        Modal::BoardCard {
            board,
            column,
            text: TextBuffer::empty(),
            force: false,
        }
    }

    pub fn board_add_task(board: BoardId, column: ColumnId) -> Self {
        Modal::BoardAddTask {
            board,
            column,
            query: TextBuffer::empty(),
            force: false,
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            Modal::Rename { .. } => "Rename",
            Modal::ReviewInterval { .. } => "Review",
            Modal::NewProject { editing, .. } => {
                if editing.is_some() {
                    "Edit project"
                } else {
                    "New project"
                }
            }
            Modal::Heading {
                heading: Some(_), ..
            } => "Rename heading",
            Modal::Heading { .. } => "New heading",
            Modal::IconPicker { .. } => "Project icon",
            Modal::AdjustDates { .. } => "Adjust dates?",
            Modal::CreateProject { .. } => "Create project",
            Modal::DeleteProject { .. } => "Delete project",
            Modal::DeleteFolder { .. } => "Delete folder",
            Modal::CustomNotification { .. } => "Custom notification",
            Modal::RelativeNotification { .. } => "Relative notification",
            Modal::DeleteContainers { .. } => "Delete selected items",
            Modal::DeleteArchived { .. } => "Delete from compacted archive?",
            Modal::DeleteTag { .. } => "Delete tag",
            Modal::DeleteTask { .. } => "Delete repeating task",
            Modal::HideSubtasks { .. } => "Convert to one-off steps?",
            Modal::PriorityScope { .. } => "Repeating task priority",
            Modal::RemoveAttachment { .. } => "Remove attachment",
            Modal::Uninstall { .. } => "Uninstall Flowlist",
            Modal::AttachLink { replace, .. } if replace.is_some() => "Rename link",
            Modal::AttachLink { .. } => "Attach link",
            Modal::NewFolder { editing, .. } => {
                if editing.is_some() {
                    "Edit folder"
                } else {
                    "New folder"
                }
            }
            Modal::NewTag { .. } => "New tag",
            Modal::Perspective { .. } => "Perspective",
            Modal::Import { .. } => "Import library",
            Modal::Settings { .. } => "Settings",
            Modal::Location { .. } => "Enter coordinates",
            Modal::PlaceSearch { .. } => "Find a place",
            Modal::TagLocation { .. } => "Tag location",
            Modal::LockSetup { target, .. } => match target {
                ContainerId::Folder(_) => "Lock folder",
                ContainerId::Project(_) => "Lock project",
            },
            Modal::VaultSetup { .. } => "Set up vault",
            Modal::Unlock { .. } => "Unlock",
            Modal::RecoveryKey { .. } => "Recovery key",
            Modal::ChangePassphrase { .. } => "Change passphrase",
            Modal::ResetLock => "Reset lock?",
            Modal::RemoveLock => "Remove lock?",
            Modal::Help => "Keyboard & mouse",
            Modal::EmailImport { .. } => "Create task from email",
            Modal::Board { editing, .. } => {
                if editing.is_some() {
                    "Edit board"
                } else {
                    "New board"
                }
            }
            Modal::BoardColumn { editing, .. } => {
                if editing.is_some() {
                    "Edit column"
                } else {
                    "New column"
                }
            }
            Modal::DeleteBoard { .. } => "Delete board",
            Modal::DeleteBoardColumn { .. } => "Remove column",
            Modal::BoardWipOverride { .. } => "WIP limit reached",
            Modal::BoardCard { .. } => "Add card",
            Modal::BoardAddTask { .. } => "Add existing task",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            Modal::Rename { .. } => "Shared by all surfaces.",
            Modal::ReviewInterval { .. } => "Next review and cadence.",
            Modal::NewProject { editing, .. } => {
                if editing.is_some() {
                    "Name, notes, dates, review and icon."
                } else {
                    "Projects hold tasks; folders group projects."
                }
            }
            Modal::Heading { .. } => "Group related items inside this project.",
            Modal::IconPicker { .. } => "Choose an icon or emoji.",
            Modal::AdjustDates { command, .. } => match command {
                Command::UpdateTaskAdjusted { .. } => "Adjust the task date to fit the project?",
                Command::UpdateProjectAdjusted { .. } => {
                    "Adjust these task dates to fit the project?"
                }
                _ => "Adjust these task dates to fit the container?",
            },
            Modal::CreateProject { .. } => "Create this project and file the task there?",
            Modal::DeleteProject { .. } => "Tasks move to Trash. Undo restores them.",
            Modal::DeleteArchived { .. } => {
                "Permanently removes compacted items. Undo restores them until history turns over."
            }
            Modal::DeleteFolder { .. } => "Projects and tasks move to Trash. Undo restores them.",
            Modal::CustomNotification { .. } => "Absolute date and time.",
            Modal::RelativeNotification { .. } => "Relative to the item's dates.",
            Modal::DeleteContainers { .. } => "Their tasks go to Trash. Undo restores everything.",
            Modal::DeleteTag { .. } => {
                "Tasks keep their other tags; this tag is removed from them."
            }
            Modal::DeleteTask { .. } => {
                "Repeating task. Trash one occurrence or the series; Undo restores it."
            }
            Modal::HideSubtasks { .. } => {
                "Subtasks become checklist steps. Notes, dates, tags and priority are dropped."
            }
            Modal::PriorityScope { .. } => {
                "Repeating task. Apply to this occurrence or the whole series."
            }
            Modal::RemoveAttachment { .. } => "Removes the link; the file stays on disk.",
            Modal::Uninstall { .. } => "Removes the app and CLI. Library optional.",
            Modal::AttachLink { replace, .. } if replace.is_some() => {
                "Short name; empty shows the address."
            }
            Modal::AttachLink { .. } => "http(s) address; opens in your browser.",
            Modal::NewFolder { editing, .. } => {
                if editing.is_some() {
                    "Rename the folder."
                } else {
                    "Folder name and parent."
                }
            }
            Modal::NewTag { tab, .. } => match tab {
                TagFormTab::General => "A place, tool or person.",
                TagFormTab::Geotag => "Name it, then choose where it is for Nearby.",
            },
            Modal::Perspective { .. } => "Rules, grouping and sort order.",
            Modal::Import { .. } => "Flowlist JSON or TaskPaper. Merge keeps existing items.",
            // Settings is a hub of sections; the pane describes itself.
            Modal::Settings { .. } => "",
            Modal::Location { .. } => "Latitude and longitude.",
            Modal::PlaceSearch { target, .. } => match target {
                PlaceTarget::Current => {
                    "Search a city, address or place. No location permission is used."
                }
                PlaceTarget::View => "",
                PlaceTarget::Tag(_) => "Set this tag's spot for Nearby.",
            },
            Modal::TagLocation { .. } => "Latitude and longitude.",
            Modal::LockSetup {
                first_lock,
                needs_unlock,
                ..
            } => {
                if *first_lock {
                    "Create a passphrase for locked folders and projects."
                } else if *needs_unlock {
                    "Enter your passphrase to lock this item."
                } else {
                    "Locked items are removed from views, search and reminders."
                }
            }
            Modal::VaultSetup { .. } => {
                "Choose a passphrase for the vault. Locking folders or projects is then one tap."
            }
            Modal::Unlock { recovery, .. } => {
                if *recovery {
                    "Enter the one-time recovery key to unlock."
                } else {
                    "Enter your passphrase to see locked folders and projects."
                }
            }
            Modal::RecoveryKey { .. } => "Keep a copy somewhere safe. It won’t be shown again.",
            Modal::ChangePassphrase { .. } => "The vault key is rewrapped with the new passphrase.",
            Modal::ResetLock => {
                "Permanently delete every locked item. The rest of the library stays."
            }
            Modal::RemoveLock => "Decrypt locked items and turn off the vault.",
            Modal::Help => "",
            Modal::EmailImport { .. } => "",
            Modal::Board { .. } => "Name, filter, swimlanes and the fields shown on cards.",
            Modal::BoardColumn { .. } => "Name, WIP limit, policy, colour and description.",
            Modal::DeleteBoard { .. } => "Tasks stay in the library; placements are removed.",
            Modal::DeleteBoardColumn { .. } => "Cards move to the column you choose.",
            Modal::BoardWipOverride { .. } => "Block WIP policy. Move anyway deliberately?",
            Modal::BoardCard { .. } => "Quick entry accepts ::Project, +tag and due:Friday.",
            Modal::BoardAddTask { .. } => "From Inbox, projects or another board.",
        }
    }

    /// Project creation sheets carry their own Cancel button in the footer,
    /// so they do not need a second close control in the top corner.
    pub fn shows_close(&self) -> bool {
        !matches!(self, Modal::NewProject { .. } | Modal::CreateProject { .. })
    }

    pub fn confirm_label(&self) -> &'static str {
        match self {
            Modal::CreateProject { .. } | Modal::NewTag { .. } => "Create",
            Modal::DeleteProject { .. } | Modal::DeleteTag { .. } => "Delete",
            Modal::DeleteFolder { .. } | Modal::DeleteContainers { .. } => "Delete",
            Modal::DeleteArchived { .. } => "Delete",
            Modal::CustomNotification { .. } | Modal::RelativeNotification { .. } => "Add",
            Modal::DeleteTask { .. } => "Delete",
            Modal::HideSubtasks { .. } => "Convert",
            Modal::PriorityScope { .. } => "Apply",
            Modal::RemoveAttachment { .. } => "Remove",
            Modal::Uninstall { .. } => "Uninstall",
            Modal::Heading {
                heading: Some(_), ..
            } => "Rename",
            Modal::Heading { .. } => "Create",
            Modal::IconPicker { .. } => "Close",
            Modal::PlaceSearch { .. } => "Search",
            Modal::AdjustDates { command, .. } => match command {
                Command::MoveTasksAdjusted { .. } => "Adjust and move",
                Command::UpdateTaskAdjusted { .. } => "Adjust and assign",
                Command::UpdateProjectAdjusted { .. } => "Adjust and save",
                _ => "Adjust and save",
            },
            Modal::AttachLink { replace, .. } if replace.is_some() => "Rename",
            Modal::AttachLink { .. } => "Attach",
            Modal::EmailImport { .. } => "Add task",
            Modal::LockSetup { .. } => "Lock",
            Modal::VaultSetup { .. } => "Continue",
            Modal::Unlock { .. } => "Unlock",
            Modal::RecoveryKey { .. } => "Done",
            Modal::ChangePassphrase { .. } => "Change",
            Modal::ResetLock => "Delete locked items",
            Modal::RemoveLock => "Remove lock",
            Modal::Board { editing: None, .. } => "Create",
            Modal::BoardColumn { editing: None, .. } => "Add column",
            Modal::DeleteBoard { .. } => "Delete",
            Modal::DeleteBoardColumn { .. } => "Remove column",
            Modal::BoardWipOverride { .. } => "Move anyway",
            Modal::BoardCard { .. } => "Add card",
            Modal::BoardAddTask { .. } => "Add task",
            _ => "Save",
        }
    }

    pub fn field_count(&self) -> usize {
        match self {
            Modal::Rename { .. } => 1,
            Modal::Heading { .. } => 1,
            Modal::ReviewInterval { .. } => 2,
            Modal::NewProject { icon_open, .. } => {
                if *icon_open {
                    7
                } else {
                    6
                }
            }
            Modal::IconPicker { .. } => 1,
            Modal::AdjustDates { .. } => 0,
            Modal::CreateProject { .. } => 0,
            Modal::DeleteProject { .. } => 0,
            Modal::CustomNotification { .. } | Modal::RelativeNotification { .. } => 1,
            Modal::DeleteFolder { .. }
            | Modal::DeleteContainers { .. }
            | Modal::DeleteArchived { .. }
            | Modal::DeleteTag { .. } => 0,
            Modal::DeleteTask { .. } => 0,
            Modal::HideSubtasks { .. } => 0,
            Modal::PriorityScope { .. } => 0,
            Modal::RemoveAttachment { .. } => 0,
            Modal::Uninstall { .. } => 0,
            Modal::AttachLink { .. } => 2,
            Modal::NewFolder { .. } => 1,
            Modal::NewTag { tab, .. } => match tab {
                TagFormTab::General => 1,
                TagFormTab::Geotag => 2,
            },
            Modal::Perspective { .. } => 10,
            Modal::Import { .. } => 1,
            Modal::Settings { .. } => 9,
            Modal::Location { .. } | Modal::TagLocation { .. } => 2,
            Modal::PlaceSearch { .. } => 1,
            Modal::LockSetup {
                first_lock,
                needs_unlock,
                ..
            } => {
                if *first_lock {
                    2
                } else if *needs_unlock {
                    1
                } else {
                    0
                }
            }
            Modal::VaultSetup { .. } => 2,
            Modal::Unlock { .. } => 1,
            Modal::RecoveryKey { .. } | Modal::ResetLock | Modal::RemoveLock => 0,
            Modal::ChangePassphrase { .. } => 2,
            Modal::Help => 0,
            Modal::EmailImport { .. } => 4,
            Modal::Board { .. } => 3,
            Modal::BoardColumn { .. } => 4,
            Modal::DeleteBoard { .. } | Modal::DeleteBoardColumn { .. } => 0,
            Modal::BoardWipOverride { .. } => 0,
            Modal::BoardCard { .. } => 1,
            Modal::BoardAddTask { .. } => 1,
        }
    }

    pub fn field(&self, index: usize) -> Option<&TextBuffer> {
        match self {
            Modal::EmailImport {
                title,
                notes,
                project,
                due,
                ..
            } => match index {
                0 => Some(title),
                1 => Some(notes),
                2 => Some(project),
                3 => Some(due),
                _ => None,
            },
            Modal::Rename { name, .. } => (index == 0).then_some(name),
            Modal::Heading { title, .. } => (index == 0).then_some(title),
            Modal::ReviewInterval {
                days, next_review, ..
            } => match index {
                0 => Some(days),
                1 => Some(next_review),
                _ => None,
            },
            Modal::NewProject {
                name,
                notes,
                review_days,
                defer,
                planned,
                due,
                icon_query,
                ..
            } => match index {
                0 => Some(name),
                1 => Some(notes),
                2 => Some(review_days),
                3 => Some(defer),
                4 => Some(planned),
                5 => Some(due),
                6 => Some(icon_query),
                _ => None,
            },
            Modal::IconPicker { query, .. } => (index == 0).then_some(query),
            Modal::AdjustDates { .. } => None,
            Modal::CustomNotification { at, .. } => (index == 0).then_some(at),
            Modal::RelativeNotification { offset, .. } => (index == 0).then_some(offset),
            Modal::CreateProject { .. } => None,
            Modal::DeleteProject { .. } => None,
            Modal::DeleteFolder { .. }
            | Modal::DeleteContainers { .. }
            | Modal::DeleteArchived { .. }
            | Modal::DeleteTag { .. } => None,
            Modal::DeleteTask { .. } => None,
            Modal::HideSubtasks { .. } => None,
            Modal::PriorityScope { .. } => None,
            Modal::RemoveAttachment { .. } | Modal::Uninstall { .. } => None,
            Modal::AttachLink { url, name, .. } => match index {
                0 => Some(url),
                1 => Some(name),
                _ => None,
            },
            Modal::NewFolder { name, .. } => (index == 0).then_some(name),
            Modal::NewTag {
                tab, name, query, ..
            } => match (tab, index) {
                (_, 0) => Some(name),
                (TagFormTab::Geotag, 1) => Some(query),
                _ => None,
            },
            Modal::Perspective { form } => match index {
                0 => Some(&form.name),
                1 => Some(&form.description),
                2 if form.tab == PerspectiveTab::Simple => Some(&form.text),
                3 if form.tab == PerspectiveTab::Simple => Some(&form.estimate_min),
                4 if form.tab == PerspectiveTab::Simple => Some(&form.estimate_max),
                5 => Some(&form.icon_query),
                8 if form.tab == PerspectiveTab::Comprehensive => form.editing_buffer(0),
                9 if form.tab == PerspectiveTab::Comprehensive => form.editing_buffer(1),
                _ => None,
            },
            Modal::Import { text, .. } => (index == 0).then_some(text),
            Modal::Settings {
                review_days,
                completed_days,
                changed_days,
                due_soon_days,
                radius,
                map_provider,
                api_key,
                trash_days,
                forecast_tag,
                custom_notification_time,
                section,
                sync_target,
                sync_token,
                sync_ca_cert,
                sync_fingerprint,
                ..
            } => match index {
                0 if section.fields().contains(&0) => Some(review_days),
                1 if section.fields().contains(&1) => Some(completed_days),
                2 if section.fields().contains(&2) => Some(changed_days),
                3 if section.fields().contains(&3) => Some(radius),
                4 if section.fields().contains(&4) => Some(trash_days),
                5 if section.fields().contains(&5) => Some(forecast_tag),
                6 if section.fields().contains(&6) => Some(custom_notification_time),
                7 if section.fields().contains(&7) => Some(due_soon_days),
                8 if *section == SettingsSection::Nearby && map_provider.requires_key() => {
                    Some(api_key)
                }
                9 if section.fields().contains(&9) => Some(sync_target),
                10 if section.fields().contains(&10) => Some(sync_token),
                11 if section.fields().contains(&11) => Some(sync_ca_cert),
                12 if section.fields().contains(&12) => Some(sync_fingerprint),
                _ => None,
            },
            Modal::LockSetup {
                passphrase,
                confirm,
                ..
            }
            | Modal::VaultSetup {
                passphrase,
                confirm,
            } => match index {
                0 => Some(passphrase),
                1 => Some(confirm),
                _ => None,
            },
            Modal::Unlock { input, .. } => (index == 0).then_some(input),
            Modal::ChangePassphrase { new, confirm } => match index {
                0 => Some(new),
                1 => Some(confirm),
                _ => None,
            },
            Modal::RecoveryKey { .. } | Modal::ResetLock | Modal::RemoveLock | Modal::Help => None,
            Modal::Location { lat, lon } | Modal::TagLocation { lat, lon, .. } => match index {
                0 => Some(lat),
                1 => Some(lon),
                _ => None,
            },
            Modal::PlaceSearch { query, .. } => (index == 0).then_some(query),
            Modal::Help => None,
            Modal::Board {
                name,
                description,
                filter,
                ..
            } => match index {
                0 => Some(name),
                1 => Some(description),
                2 => Some(filter),
                _ => None,
            },
            Modal::BoardColumn {
                name,
                wip_limit,
                color,
                description,
                ..
            } => match index {
                0 => Some(name),
                1 => Some(wip_limit),
                2 => Some(color),
                3 => Some(description),
                _ => None,
            },
            Modal::DeleteBoard { .. }
            | Modal::DeleteBoardColumn { .. }
            | Modal::BoardWipOverride { .. } => None,
            Modal::BoardCard { text, .. } => (index == 0).then_some(text),
            Modal::BoardAddTask { query, .. } => (index == 0).then_some(query),
        }
    }

    pub fn field_mut(&mut self, index: usize) -> Option<&mut TextBuffer> {
        match self {
            Modal::EmailImport {
                title,
                notes,
                project,
                due,
                ..
            } => match index {
                0 => Some(title),
                1 => Some(notes),
                2 => Some(project),
                3 => Some(due),
                _ => None,
            },
            Modal::Rename { name, .. } => (index == 0).then_some(name),
            Modal::Heading { title, .. } => (index == 0).then_some(title),
            Modal::ReviewInterval {
                days, next_review, ..
            } => match index {
                0 => Some(days),
                1 => Some(next_review),
                _ => None,
            },
            Modal::NewProject {
                name,
                notes,
                review_days,
                defer,
                planned,
                due,
                icon_query,
                ..
            } => match index {
                0 => Some(name),
                1 => Some(notes),
                2 => Some(review_days),
                3 => Some(defer),
                4 => Some(planned),
                5 => Some(due),
                6 => Some(icon_query),
                _ => None,
            },
            Modal::IconPicker { query, .. } => (index == 0).then_some(query),
            Modal::AdjustDates { .. } => None,
            Modal::CustomNotification { at, .. } => (index == 0).then_some(at),
            Modal::RelativeNotification { offset, .. } => (index == 0).then_some(offset),
            Modal::CreateProject { .. } => None,
            Modal::DeleteProject { .. } => None,
            Modal::DeleteFolder { .. }
            | Modal::DeleteContainers { .. }
            | Modal::DeleteArchived { .. }
            | Modal::DeleteTag { .. } => None,
            Modal::DeleteTask { .. } => None,
            Modal::HideSubtasks { .. } => None,
            Modal::PriorityScope { .. } => None,
            Modal::RemoveAttachment { .. } | Modal::Uninstall { .. } => None,
            Modal::AttachLink { url, name, .. } => match index {
                0 => Some(url),
                1 => Some(name),
                _ => None,
            },
            Modal::NewFolder { name, .. } => (index == 0).then_some(name),
            Modal::NewTag {
                tab, name, query, ..
            } => match (tab, index) {
                (_, 0) => Some(name),
                (TagFormTab::Geotag, 1) => Some(query),
                _ => None,
            },
            Modal::Perspective { form } => match index {
                0 => Some(&mut form.name),
                1 => Some(&mut form.description),
                2 if form.tab == PerspectiveTab::Simple => Some(&mut form.text),
                3 if form.tab == PerspectiveTab::Simple => Some(&mut form.estimate_min),
                4 if form.tab == PerspectiveTab::Simple => Some(&mut form.estimate_max),
                5 => Some(&mut form.icon_query),
                8 if form.tab == PerspectiveTab::Comprehensive => form.editing_buffer_mut(0),
                9 if form.tab == PerspectiveTab::Comprehensive => form.editing_buffer_mut(1),
                _ => None,
            },
            Modal::Import { text, .. } => (index == 0).then_some(text),
            Modal::Settings {
                review_days,
                completed_days,
                changed_days,
                due_soon_days,
                radius,
                map_provider,
                api_key,
                trash_days,
                forecast_tag,
                custom_notification_time,
                section,
                ..
            } => match index {
                0 if section.fields().contains(&0) => Some(review_days),
                1 if section.fields().contains(&1) => Some(completed_days),
                2 if section.fields().contains(&2) => Some(changed_days),
                3 if section.fields().contains(&3) => Some(radius),
                4 if section.fields().contains(&4) => Some(trash_days),
                5 if section.fields().contains(&5) => Some(forecast_tag),
                6 if section.fields().contains(&6) => Some(custom_notification_time),
                7 if section.fields().contains(&7) => Some(due_soon_days),
                8 if *section == SettingsSection::Nearby && map_provider.requires_key() => {
                    Some(api_key)
                }
                _ => None,
            },
            Modal::LockSetup {
                passphrase,
                confirm,
                ..
            }
            | Modal::VaultSetup {
                passphrase,
                confirm,
            } => match index {
                0 => Some(passphrase),
                1 => Some(confirm),
                _ => None,
            },
            Modal::Unlock { input, .. } => (index == 0).then_some(input),
            Modal::ChangePassphrase { new, confirm } => match index {
                0 => Some(new),
                1 => Some(confirm),
                _ => None,
            },
            Modal::RecoveryKey { .. } | Modal::ResetLock | Modal::RemoveLock | Modal::Help => None,
            Modal::Location { lat, lon } | Modal::TagLocation { lat, lon, .. } => match index {
                0 => Some(lat),
                1 => Some(lon),
                _ => None,
            },
            Modal::PlaceSearch { query, .. } => (index == 0).then_some(query),
            Modal::Help => None,
            Modal::Board {
                name,
                description,
                filter,
                ..
            } => match index {
                0 => Some(name),
                1 => Some(description),
                2 => Some(filter),
                _ => None,
            },
            Modal::BoardColumn {
                name,
                wip_limit,
                color,
                description,
                ..
            } => match index {
                0 => Some(name),
                1 => Some(wip_limit),
                2 => Some(color),
                3 => Some(description),
                _ => None,
            },
            Modal::DeleteBoard { .. }
            | Modal::DeleteBoardColumn { .. }
            | Modal::BoardWipOverride { .. } => None,
            Modal::BoardCard { text, .. } => (index == 0).then_some(text),
            Modal::BoardAddTask { query, .. } => (index == 0).then_some(query),
        }
    }

    pub fn field_label(&self, index: usize) -> &'static str {
        match self {
            Modal::Rename { .. } => "Name",
            Modal::Heading { .. } => "Heading",
            Modal::ReviewInterval { .. } => match index {
                0 => "Every (days)",
                1 => "Next review (YYYY-MM-DD)",
                _ => "",
            },
            Modal::NewProject { .. } => match index {
                0 => "Name",
                1 => "Notes",
                2 => "Review every (days)",
                3 => "Defer date",
                4 => "Planned date",
                5 => "Due date",
                6 => "Search icons",
                _ => "",
            },
            Modal::IconPicker { .. } => "Search icons",
            Modal::AdjustDates { .. } => "",
            Modal::CustomNotification { .. } => "Date and time",
            Modal::RelativeNotification { .. } => "Timing (e.g. -15m)",
            Modal::CreateProject { .. } => "",
            Modal::DeleteProject { .. } => "",
            Modal::DeleteFolder { .. }
            | Modal::DeleteContainers { .. }
            | Modal::DeleteArchived { .. }
            | Modal::DeleteTag { .. } => "",
            Modal::DeleteTask { .. } => "",
            Modal::HideSubtasks { .. } => "",
            Modal::PriorityScope { .. } => "",
            Modal::RemoveAttachment { .. } | Modal::Uninstall { .. } => "",
            Modal::AttachLink { .. } => match index {
                0 => "Address",
                1 => "Name (optional)",
                _ => "",
            },
            Modal::NewFolder { .. } => "Name",
            Modal::NewTag { tab, .. } => match (tab, index) {
                (_, 0) => "Name",
                (TagFormTab::Geotag, 1) => "Place",
                _ => "",
            },
            Modal::Perspective { .. } => match index {
                0 => "Name",
                1 => "Description",
                2 => "Contains text",
                3 => "Minimum estimate (minutes)",
                4 => "Maximum estimate (minutes)",
                5 => "Search icons",
                8 => "Rule value",
                9 => "Rule second value",
                _ => "",
            },
            Modal::Import { .. } => "Library text",
            Modal::EmailImport { .. } => match index {
                0 => "Task title",
                1 => "Notes",
                2 => "Project",
                3 => "Due",
                _ => "",
            },
            Modal::Settings { .. } => match index {
                0 => "Default review days",
                1 => "Completed history (days)",
                2 => "Changed history (days)",
                3 => "Nearby radius (km)",
                4 => "Trash retention (days, 0 keeps forever)",
                5 => "Forecast tag (a tag path, or empty for none)",
                6 => "Custom notification time (HH:MM)",
                7 => "Due soon (days)",
                8 => "API key",
                9 => "Sync target (store folder or https:// URL)",
                10 => "Bearer token",
                11 => "CA certificate PEM",
                12 => "CA SHA-256 fingerprint (optional)",
                _ => "",
            },
            Modal::Location { .. } => match index {
                0 => "Latitude",
                1 => "Longitude",
                _ => "",
            },
            Modal::PlaceSearch { .. } => {
                if index == 0 {
                    "Search"
                } else {
                    ""
                }
            }
            Modal::TagLocation { .. } => match index {
                0 => "Latitude",
                1 => "Longitude",
                _ => "",
            },
            Modal::LockSetup {
                first_lock,
                needs_unlock,
                ..
            } => match index {
                0 if *first_lock || *needs_unlock => "Passphrase",
                1 if *first_lock => "Confirm passphrase",
                _ => "",
            },
            Modal::VaultSetup { .. } => match index {
                0 => "Passphrase",
                1 => "Confirm passphrase",
                _ => "",
            },
            Modal::Unlock { recovery, .. } => {
                if index == 0 {
                    if *recovery {
                        "Recovery key"
                    } else {
                        "Passphrase"
                    }
                } else {
                    ""
                }
            }
            Modal::RecoveryKey { .. } | Modal::ResetLock | Modal::RemoveLock => "",
            Modal::ChangePassphrase { .. } => match index {
                0 => "New passphrase",
                1 => "Confirm passphrase",
                _ => "",
            },
            Modal::Help => "",
            Modal::EmailImport { .. } => "",
            Modal::Board { .. } => match index {
                0 => "Name",
                1 => "Description",
                2 => "Filter",
                _ => "",
            },
            Modal::BoardColumn { .. } => match index {
                0 => "Name",
                1 => "WIP limit",
                2 => "Custom colour",
                3 => "Description",
                _ => "",
            },
            Modal::DeleteBoard { .. }
            | Modal::DeleteBoardColumn { .. }
            | Modal::BoardWipOverride { .. } => "",
            Modal::BoardCard { .. } => {
                if index == 0 {
                    "Task text"
                } else {
                    ""
                }
            }
            Modal::BoardAddTask { .. } => {
                if index == 0 {
                    "Search tasks"
                } else {
                    ""
                }
            }
        }
    }

    pub fn secret_field(&self, index: usize) -> bool {
        match self {
            Modal::LockSetup { .. } | Modal::VaultSetup { .. } => index <= 1,
            Modal::Unlock { .. } => index == 0,
            Modal::ChangePassphrase { .. } => index <= 1,
            _ => false,
        }
    }

    pub fn multiline(&self, index: usize) -> bool {
        match self {
            Modal::Import { .. } => index == 0,
            Modal::EmailImport { .. } => index == 1,
            _ => false,
        }
    }

    fn width(&self) -> f32 {
        match self {
            Modal::Import { .. } | Modal::Help => 620.0,
            Modal::EmailImport { .. } => 620.0,
            Modal::DeleteTask { .. } => 500.0,
            Modal::HideSubtasks { .. } => 560.0,
            Modal::PriorityScope { .. } => 520.0,
            Modal::Perspective { .. } => 680.0,
            Modal::IconPicker { .. } => 540.0,
            Modal::LockSetup { .. } | Modal::VaultSetup { .. } => 520.0,
            Modal::Unlock { .. } | Modal::ChangePassphrase { .. } => 500.0,
            Modal::RecoveryKey { .. } => 560.0,
            Modal::ResetLock | Modal::RemoveLock => 520.0,
            Modal::AdjustDates { .. } => 560.0,
            Modal::DeleteContainers { .. } => 520.0,
            Modal::CustomNotification { .. } | Modal::RelativeNotification { .. } => 520.0,
            Modal::Settings { .. } => 880.0,
            Modal::Uninstall { .. } => 560.0,
            Modal::PlaceSearch { .. } => 560.0,
            Modal::NewTag { .. } => 500.0,
            Modal::Board { .. } => 620.0,
            Modal::BoardColumn { .. } => 540.0,
            Modal::DeleteBoardColumn { .. } => 520.0,
            Modal::BoardWipOverride { .. } => 520.0,
            Modal::BoardCard { .. } => 520.0,
            Modal::BoardAddTask { .. } => 560.0,
            _ => 460.0,
        }
    }
}

fn view_checkbox(theme: super::theme::Theme, selected: bool) -> gpui::Div {
    div()
        .size(px(13.))
        .rounded_sm()
        .border_1()
        .border_color(if selected { theme.accent } else { theme.border })
        .bg(if selected { theme.accent } else { theme.clear })
        .flex()
        .items_center()
        .justify_center()
        .when(selected, |this| {
            this.child(icons::icon(Icon::Check, 9.0, theme.bg))
        })
}

/// Where a picker's selection goes.
#[derive(Clone)]
pub(super) enum IconTarget {
    NewProject,
    Perspective,
    Project(ProjectId),
}

/// Which background opacity a Settings slider edits.
#[derive(Clone, Copy)]
enum OpacityTarget {
    App,
    Reminder,
}

impl FlowlistApp {
    /// The projects that match what is typed in the sheet's Project field.
    pub(super) fn email_project_choices(&self) -> Vec<(String, String)> {
        let needle = match self.modal.as_ref() {
            Some(Modal::EmailImport { project, .. }) => project.text().trim().to_lowercase(),
            _ => return Vec::new(),
        };
        let db = self.store.db();
        let mut choices = Vec::new();
        if needle.is_empty() || "inbox".contains(&needle) {
            choices.push(("Inbox".to_string(), String::new()));
        }
        for row in db.flatten_containers() {
            if let ContainerId::Project(id) = row.container {
                let path = db.project_path(&id);
                if needle.is_empty() || path.to_lowercase().contains(&needle) {
                    choices.push((path.clone(), path));
                }
            }
        }
        choices
    }

    /// File the highlighted project from the sheet's search.
    pub(super) fn choose_email_project(&mut self, value: String, cx: &mut Context<Self>) {
        if let Some(Modal::EmailImport {
            project,
            project_menu,
            project_backup,
            project_highlight,
            ..
        }) = &mut self.modal
        {
            project.set(value.clone());
            *project_backup = value;
            *project_menu = false;
            *project_highlight = 0;
        }
        self.email_menu_anchor.set(None);
        cx.notify();
    }

    /// The floating project search for the email sheet: a backdrop, a search
    /// field and the filtered project paths.
    pub(super) fn render_email_project_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let anchor = self.email_menu_anchor.get()?;
        let project = match self.modal.as_ref()? {
            Modal::EmailImport {
                project_menu: true,
                project,
                ..
            } => project,
            _ => return None,
        };
        let viewport = self.window_size.unwrap_or((1254.0, 1000.0));
        let width = f32::from(anchor.size.width).max(220.0);
        let (x, y) = super::menu_position(anchor, viewport, width, 300.0);
        let choices = self.email_project_choices();
        if choices.is_empty() {
            return None;
        }
        let highlight = match self.modal.as_ref() {
            Some(Modal::EmailImport {
                project_highlight, ..
            }) => (*project_highlight).min(choices.len().saturating_sub(1)),
            _ => 0,
        };
        let highlight_fill: gpui::Hsla = match theme.appearance() {
            super::theme::Appearance::Dark => gpui::rgb(0x383A47).into(),
            super::theme::Appearance::Light => gpui::rgb(0xF2F2F2).into(),
        };
        let mut list = div()
            .id("email-project-results")
            .flex()
            .flex_col()
            .gap_0p5()
            .max_h(px(190.))
            .overflow_y_scroll();
        for (index, (label, value)) in choices.into_iter().enumerate() {
            list = list.child(
                div()
                    .id(super::sid(format!("email-project-choice:{label}")))
                    .when(index == highlight, |this| this.bg(highlight_fill))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .text_xs()
                    .text_color(theme.text)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose_email_project(value.clone(), cx);
                        this.focus = FocusArea::Modal;
                        this.modal_focus = 2;
                    })),
            );
        }
        let panel = div()
            .id("email-project-menu-panel")
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(width))
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.raised)
            .shadow_lg()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .child(list);
        Some(
            div()
                .id("email-project-layer")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("email-project-backdrop")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Modal::EmailImport {
                                project,
                                project_menu,
                                project_backup,
                                ..
                            }) = &mut this.modal
                            {
                                project.set(project_backup.clone());
                                *project_menu = false;
                            }
                            this.email_menu_anchor.set(None);
                            cx.notify();
                        })),
                )
                .child(panel)
                .into_any_element(),
        )
    }

    pub(super) fn render_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let Some(modal) = self.modal.as_ref() else {
            return div().into_any_element();
        };
        let title = modal.title().to_string();
        let subtitle = modal.subtitle().to_string();
        let width = modal.width();
        let field_count = modal.field_count();
        let confirm_label = modal.confirm_label();
        let confirm_blocked = matches!(
            modal,
            Modal::RecoveryKey {
                acknowledged: false,
                ..
            }
        );
        let is_help = matches!(modal, Modal::Help);
        let is_perspective = matches!(modal, Modal::Perspective { .. });
        let is_icon_picker = matches!(modal, Modal::IconPicker { .. });
        let is_import = matches!(modal, Modal::Import { .. });
        let is_email = matches!(modal, Modal::EmailImport { .. });
        let is_settings = matches!(modal, Modal::Settings { .. });
        let is_new_project = matches!(modal, Modal::NewProject { .. });
        let is_uninstall = matches!(modal, Modal::Uninstall { .. });
        let is_vault_modal = matches!(
            modal,
            Modal::LockSetup { .. }
                | Modal::VaultSetup { .. }
                | Modal::Unlock { .. }
                | Modal::RecoveryKey { .. }
                | Modal::ChangePassphrase { .. }
                | Modal::ResetLock
                | Modal::RemoveLock
        );
        let modal_icon = match modal {
            Modal::Board { .. } => Some((Icon::Board, theme.accent)),
            Modal::BoardColumn { .. } => Some((Icon::ListChecks, theme.accent)),
            Modal::BoardCard { .. } => Some((Icon::Plus, theme.accent)),
            Modal::BoardAddTask { .. } => Some((Icon::Search, theme.accent)),
            Modal::DeleteBoard { .. } | Modal::DeleteBoardColumn { .. } => {
                Some((Icon::Trash, theme.danger))
            }
            Modal::BoardWipOverride { .. } => Some((Icon::AlertCircle, theme.warning)),
            Modal::LockSetup { .. } | Modal::VaultSetup { .. } => Some((Icon::Lock, theme.accent)),
            Modal::Unlock { .. } => Some((Icon::LockOpen, theme.accent)),
            Modal::RecoveryKey { .. } => None,
            Modal::ChangePassphrase { .. } => Some((Icon::Key, theme.accent)),
            Modal::ResetLock => Some((Icon::Lock, theme.danger)),
            Modal::RemoveLock => Some((Icon::LockOpen, theme.accent)),
            _ => None,
        };
        // Project creation already has Cancel and Create at the bottom, so a
        // second close control in the corner is redundant.
        let shows_close = modal.shows_close();
        let is_tag_location = matches!(modal, Modal::TagLocation { .. });
        let is_place_search = matches!(modal, Modal::PlaceSearch { .. });
        let is_new_tag = matches!(modal, Modal::NewTag { .. });
        let is_board_modal = matches!(
            modal,
            Modal::Board { .. }
                | Modal::BoardColumn { .. }
                | Modal::DeleteBoard { .. }
                | Modal::DeleteBoardColumn { .. }
                | Modal::BoardWipOverride { .. }
                | Modal::BoardCard { .. }
                | Modal::BoardAddTask { .. }
        );
        let mut header = div().flex().items_start().justify_between().child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when_some(modal_icon, |this, (icon, color)| {
                            this.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(28.))
                                    .child(icons::icon(icon, 22.0, color)),
                            )
                        })
                        .child(
                            div()
                                .text_lg()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .when(is_place_search, |this| {
                            this.child(icons::icon(Icon::Search, 18.0, theme.text_faint))
                        }),
                )
                .when(!subtitle.is_empty(), |this| {
                    this.child(
                        div()
                            .max_w(px(480.))
                            .text_sm()
                            .text_color(theme.text_faint)
                            .child(subtitle),
                    )
                }),
        );
        if shows_close {
            header = header.child(
                div()
                    .id("modal-close")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(24.))
                    .rounded_full()
                    .when(is_email, |this| this.mr(px(4.)))
                    .cursor_pointer()
                    .text_color(theme.text_faint)
                    .hover(|style| style.bg(theme.hover).text_color(theme.text))
                    .flow_tip(self, cx, theme, "Close (Esc)")
                    .child(icons::icon(icons::Icon::Close, 14.0, theme.text_faint))
                    .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx))),
            );
        }

        // Ordinary modals scroll as one column. Settings is different: its
        // rail must stay put while only the chosen section scrolls, so the
        // sheet owns that scroll region (see render_settings_sheet). While a
        // perspective menu is open, the menu owns scrolling so a wheel over it
        // can never move the sheet behind it.
        let mut body = div()
            .id("modal-body")
            .flex()
            .flex_col()
            .gap_3()
            .flex_1()
            .min_h_0();
        if let Some(error) = &self.modal_error {
            body = body.child(
                div()
                    .p_3()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.warning)
                    .bg(theme.field)
                    .text_sm()
                    .text_color(theme.warning)
                    .whitespace_normal()
                    .child(error.clone()),
            );
        }
        if !is_settings {
            body = body
                .pr(px(14.))
                .overflow_y_scroll()
                .track_scroll(&self.modal_scroll);
        }

        if is_email {
            if let Modal::EmailImport {
                email,
                title,
                notes,
                project,
                due,
                priority,
                keep,
                project_menu,
                ..
            } = modal
            {
                let title_focused = self.focus == FocusArea::Modal && self.modal_focus == 0;
                let notes_focused = self.focus == FocusArea::Modal && self.modal_focus == 1;
                let project_focused = self.focus == FocusArea::Modal && self.modal_focus == 2;
                let due_focused = self.focus == FocusArea::Modal && self.modal_focus == 3;
                let (name, address) = sender_parts(&email.from);
                let initial = name
                    .chars()
                    .next()
                    .map(|ch| ch.to_uppercase().to_string())
                    .unwrap_or_else(|| "?".to_string());
                let mut card = div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.text.opacity(0.08))
                    .bg(theme.field);
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(30.))
                                .rounded_full()
                                .bg(theme.accent_soft)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.accent)
                                .child(initial),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(if name.is_empty() {
                                            "Unknown sender".to_string()
                                        } else {
                                            name.clone()
                                        }),
                                )
                                .when(!address.is_empty(), |this| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.text_faint)
                                            .truncate()
                                            .child(address.clone()),
                                    )
                                }),
                        ),
                );
                card = card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_faint)
                                .child("Task title"),
                        )
                        .child(
                            div()
                                .on_children_prepainted(self.theme_probe("email-title".to_string()))
                                .id("email-title")
                                .cursor_text()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.focus = FocusArea::Modal;
                                    this.modal_focus = 0;
                                    cx.notify();
                                }))
                                .child(widgets::text_field_with_cursor(
                                    theme,
                                    title,
                                    "Task title",
                                    title_focused,
                                    cx.listener(|this, hit: &widgets::TextHit, _, cx| {
                                        this.set_modal_cursor(
                                            0,
                                            hit.index,
                                            hit.extend,
                                            hit.click_count,
                                            cx,
                                        );
                                    }),
                                )),
                        ),
                );
                card = card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_faint)
                                .child("Notes"),
                        )
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("email-notes".to_string()),
                                )
                                .id("email-notes")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.focus = FocusArea::Modal;
                                    this.modal_focus = 1;
                                    cx.notify();
                                }))
                                .child({
                                    let offset =
                                        (-f32::from(self.email_notes_scroll.offset().y)).max(0.0);
                                    let maximum = f32::from(
                                        self.email_notes_scroll.max_offset().height,
                                    )
                                    .max(0.0);
                                    let more = maximum > 1.0 && offset < maximum - 1.0;
                                    div()
                                        .relative()
                                        .h(px(96.))
                                        .rounded_md()
                                        .border_1()
                                        .border_color(if notes_focused {
                                            theme.accent
                                        } else {
                                            theme.border
                                        })
                                        .bg(theme.field)
                                        .child(
                                            div()
                                                .id("email-notes-scroll")
                                                .size_full()
                                                .overflow_y_scroll()
                                                .track_scroll(&self.email_notes_scroll)
                                                .child(widgets::text_area_with_size_and_cursor_plain(
                                            theme,
                                            notes,
                                            "Notes",
                                            notes_focused,
                                            72.0,
                                            13.0,
                                            18.0,
                                            cx.listener(|this, hit: &widgets::TextHit, _, cx| {
                                                this.set_modal_cursor(
                                                    1,
                                                    hit.index,
                                                    hit.extend,
                                                    hit.click_count,
                                                    cx,
                                                );
                                            }),
                                        )),
                                        )
                                        .when(more, |this| {
                                            this.child(
                                                div()
                                                    .absolute()
                                                    .left(px(1.))
                                                    .right(px(1.))
                                                    .bottom(px(1.))
                                                    .h(px(18.))
                                                    .bg(gpui::linear_gradient(
                                                        180.0,
                                                        gpui::linear_color_stop(
                                                            theme.field.opacity(0.0),
                                                            0.0,
                                                        ),
                                                        gpui::linear_color_stop(theme.field, 1.0),
                                                    )),
                                            )
                                        })
                                }),
                        ),
                );
                card = card.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .min_w_0()
                                .child(field_label(theme, "Project"))
                                .child(
                                    div()
                                        .on_children_prepainted(
                                            self.theme_probe("email-project".to_string()),
                                        )
                                        .id("email-project")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.focus = FocusArea::Modal;
                                            this.modal_focus = 2;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .relative()
                                                .child(widgets::text_field_with_cursor(
                                                    theme,
                                                    project,
                                                    "Inbox",
                                                    project_focused,
                                                    cx.listener(
                                                        |this, hit: &widgets::TextHit, _, cx| {
                                                            this.set_modal_cursor(
                                                                2,
                                                                hit.index,
                                                                hit.extend,
                                                                hit.click_count,
                                                                cx,
                                                            );
                                                        },
                                                    ),
                                                ))
                                                .child(
                                                    div()
                                                        .on_children_prepainted(self.theme_probe(
                                                            "email-project-menu".to_string(),
                                                        ))
                                                        .id("email-project-menu")
                                                        .absolute()
                                                        .right(px(6.))
                                                        .top_0()
                                                        .bottom_0()
                                                        .px_1()
                                                        .flex()
                                                        .items_center()
                                                        .rounded_sm()
                                                        .cursor_pointer()
                                                        .hover(|style| style.bg(theme.hover))
                                                        .child(icons::icon(
                                                            Icon::ChevronDown,
                                                            11.0,
                                                            theme.text_faint,
                                                        ))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            cx.stop_propagation();
                                                            this.close_date_picker(cx);
                                                            let anchor = this
                                                                .theme_boxes
                                                                .borrow()
                                                                .get("email-project")
                                                                .map(|[x, y, w, h]| gpui::Bounds {
                                                                    origin: gpui::point(
                                                                        px(*x),
                                                                        px(*y),
                                                                    ),
                                                                    size: gpui::size(
                                                                        px(*w),
                                                                        px(*h),
                                                                    ),
                                                                });
                                                            let mut open = false;
                                                            if let Some(Modal::EmailImport {
                                                                project_menu,
                                                                project,
                                                                project_backup,
                                                                ..
                                                            }) = &mut this.modal
                                                            {
                                                                *project_menu = !*project_menu;
                                                                open = *project_menu;
                                                                if open {
                                                                    *project_backup =
                                                                        project.text().to_string();
                                                                    project.select_all();
                                                                    if let Some(
                                                                        Modal::EmailImport {
                                                                            project_highlight,
                                                                            ..
                                                                        },
                                                                    ) = &mut this.modal
                                                                    {
                                                                        *project_highlight = 0;
                                                                    }
                                                                } else {
                                                                    project.set(
                                                                        project_backup.clone(),
                                                                    );
                                                                }
                                                            }
                                                            this.email_menu_anchor.set(if open {
                                                                anchor
                                                            } else {
                                                                None
                                                            });
                                                            if open {
                                                                this.focus = FocusArea::Modal;
                                                                this.modal_focus = 2;
                                                            }
                                                            cx.notify();
                                                        })),
                                                ),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .min_w_0()
                                .child(field_label(theme, "Due"))
                                .child(
                                    div()
                                        .on_children_prepainted(
                                            self.theme_probe("email-due".to_string()),
                                        )
                                        .id("email-due")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.focus = FocusArea::Modal;
                                            this.modal_focus = 3;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .relative()
                                                .child(widgets::text_field_with_cursor(
                                                    theme,
                                                    due,
                                                    "tomorrow, friday 9am",
                                                    due_focused,
                                                    cx.listener(
                                                        |this, hit: &widgets::TextHit, _, cx| {
                                                            this.set_modal_cursor(
                                                                3,
                                                                hit.index,
                                                                hit.extend,
                                                                hit.click_count,
                                                                cx,
                                                            );
                                                        },
                                                    ),
                                                ))
                                                .child(
                                                    div()
                                                        .on_children_prepainted(self.theme_probe(
                                                            "email-due-menu".to_string(),
                                                        ))
                                                        .id("email-due-menu")
                                                        .absolute()
                                                        .right(px(6.))
                                                        .top_0()
                                                        .bottom_0()
                                                        .px_1()
                                                        .flex()
                                                        .items_center()
                                                        .rounded_sm()
                                                        .cursor_pointer()
                                                        .hover(|style| style.bg(theme.hover))
                                                        .child(icons::icon(
                                                            Icon::Calendar,
                                                            12.0,
                                                            theme.text_faint,
                                                        ))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            cx.stop_propagation();
                                                            if this.date_picker.is_some() {
                                                                this.close_date_picker(cx);
                                                                return;
                                                            }
                                                            let boxes = this.theme_boxes.borrow();
                                                            let field = boxes.get("email-due").map(
                                                                |[x, y, w, h]| gpui::Bounds {
                                                                    origin: gpui::point(
                                                                        px(*x),
                                                                        px(*y),
                                                                    ),
                                                                    size: gpui::size(
                                                                        px(*w),
                                                                        px(*h),
                                                                    ),
                                                                },
                                                            );
                                                            let caret = boxes
                                                                .get("email-due-menu")
                                                                .map(|[x, _, w, _]| x + w / 2.0);
                                                            drop(boxes);
                                                            if let (Some(field), Some(caret)) =
                                                                (field, caret)
                                                            {
                                                                this.open_modal_date_picker(
                                                                    field, caret, cx,
                                                                );
                                                            }
                                                        })),
                                                ),
                                        ),
                                ),
                        ),
                );
                let mut priorities = div()
                    .flex()
                    .items_center()
                    .gap_0p5()
                    .p(px(2.))
                    .rounded_md()
                    .bg(theme.raised);
                for (value, label) in [
                    (None, "None"),
                    (Some(Priority::Low), "Low"),
                    (Some(Priority::Medium), "Medium"),
                    (Some(Priority::High), "High"),
                ] {
                    let active = *priority == value;
                    priorities = priorities.child(
                        div()
                            .id(super::sid(format!("email-priority-{label}")))
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .text_xs()
                            .cursor_pointer()
                            .bg(if active { theme.selection } else { theme.clear })
                            .text_color(if active { theme.accent } else { theme.text_dim })
                            .hover(|style| style.bg(theme.hover))
                            .child(label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Modal::EmailImport { priority, .. }) = &mut this.modal {
                                    *priority = value;
                                }
                                cx.notify();
                            })),
                    );
                }
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(field_label(theme, "Priority"))
                        .child(priorities),
                );
                if !email.attachments.is_empty() {
                    let mut files = div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.text.opacity(0.08))
                        .bg(theme.raised);
                    for (index, attachment) in email.attachments.iter().enumerate() {
                        let kept = keep.get(index).copied().unwrap_or(true);
                        files = files.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .opacity(if kept { 1.0 } else { 0.45 })
                                .child(file_badge(theme, &attachment.name))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .text_color(theme.text_dim)
                                        .child(attachment.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_faint)
                                        .child(human_size(attachment.data.len())),
                                )
                                .child(
                                    div()
                                        .on_children_prepainted(
                                            self.theme_probe(format!("email-attachment-{index}")),
                                        )
                                        .id(super::sid(format!("email-attachment-{index}")))
                                        .p(px(3.))
                                        .rounded_sm()
                                        .cursor_pointer()
                                        .hover(|style| style.bg(theme.hover))
                                        .child(icons::icon(Icon::Close, 11.0, theme.text_faint))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(Modal::EmailImport { keep, .. }) =
                                                &mut this.modal
                                                && let Some(slot) = keep.get_mut(index)
                                            {
                                                *slot = !*slot;
                                            }
                                            cx.notify();
                                        })),
                                ),
                        );
                    }
                    card = card.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(field_label(
                                theme,
                                &format!("Attachments ({})", email.attachments.len()),
                            ))
                            .child(files),
                    );
                }
                body = body.child(card);
            }
        } else if is_help {
            body = body.child(help_body(theme));
        } else {
            // Theme and appearance are the first thing people open Settings
            // for; keep them above the numeric fields so they are visible
            // without scrolling on a normal window.
            if is_settings {
                body = body.child(self.render_settings_sheet(cx));
            }
            if is_uninstall {
                let purge = matches!(modal, Modal::Uninstall { purge: true, .. });
                body = body.child(self.render_uninstall_choices(purge, cx));
            }
            if let Modal::CreateProject { path, .. } = modal {
                body = body.child(
                    div()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.field)
                        .text_sm()
                        .text_color(theme.text)
                        .child(path.clone()),
                );
            }
            if let Modal::RemoveAttachment { name, .. } = modal {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.field)
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child("The file stays on disk. Undo restores the link."),
                        ),
                );
            }
            if let Modal::ReviewInterval { id, name, .. } = modal {
                let next = self
                    .store
                    .db()
                    .projects
                    .get(id)
                    .map(|project| project.next_review.format("%b %-d, %Y").to_string())
                    .unwrap_or_else(|| "—".to_string());
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.field)
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child(format!("Next review {next}")),
                        ),
                );
            }
            if let Modal::DeleteProject { id, name, .. } = modal {
                let (done, total) = self.store.db().project_progress(id);
                let detail = if total == 0 {
                    "It has no tasks.".to_string()
                } else if done == 0 {
                    "No completed tasks will be removed.".to_string()
                } else {
                    format!("{done} of {total} tasks are complete and will move to Trash too.")
                };
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.danger)
                        .bg(theme.field)
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(name.clone())
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(theme.text_faint)
                                .child(detail),
                        ),
                );
            }
            if let Modal::DeleteArchived { summary, .. } = modal {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.danger)
                        .bg(theme.field)
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(summary.clone())
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::NORMAL)
                                .text_color(theme.text_faint)
                                .child("Removes this entry from the compacted archive database. Undo brings it back."),
                        ),
                );
            }
            if let Modal::AdjustDates { conflicts, .. } = modal {
                let mut list = div().flex().flex_col().gap_2();
                for conflict in conflicts {
                    let mut lines = div().flex().flex_col().gap_0p5();
                    if let Some((from, to)) = conflict.due {
                        lines = lines.child(div().text_xs().text_color(theme.text_faint).child(
                            format!("Due: {} → {}", from.to_input_string(), to.to_input_string()),
                        ));
                    }
                    if let Some((from, to)) = conflict.defer {
                        lines = lines.child(div().text_xs().text_color(theme.text_faint).child(
                            format!(
                                "Defer: {} → {}",
                                from.to_input_string(),
                                to.to_input_string()
                            ),
                        ));
                    }
                    list = list.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2()
                            .rounded_md()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.field)
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.text)
                                    .child(conflict.title.clone()),
                            )
                            .child(lines),
                    );
                }
                body = body.child(list);
            }
            if let Modal::DeleteContainers { projects, folders } = modal {
                let db = self.store.db();
                let mut names = Vec::new();
                for id in projects.iter().take(8) {
                    if let Some(project) = db.projects.get(id) {
                        names.push(format!("Project · {}", db.project_path(&project.id)));
                    }
                }
                for id in folders.iter().take(8) {
                    if let Some(folder) = db.folders.get(id) {
                        names.push(format!("Folder · {}", db.folder_path(&folder.id)));
                    }
                }
                let more = projects.len() + folders.len();
                body =
                    body.child(
                        div()
                            .p_2()
                            .rounded_md()
                            .border_1()
                            .border_color(theme.danger)
                            .bg(theme.field)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .text_sm()
                            .text_color(theme.text)
                            .child(format!("{} selected", super::plural(more, "item", "items")))
                            .children(names.into_iter().map(|name| {
                                div().text_xs().text_color(theme.text_faint).child(name)
                            })),
                    );
            }
            if let Modal::DeleteTag { name, .. } = modal {
                body = body.child(
                    div()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.danger)
                        .bg(theme.field)
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(format!("#{name}")),
                );
            }
            if let Modal::DeleteFolder { id, name } = modal {
                // Name the folder and say how much goes with it, so the
                // cascade is never a surprise.
                let db = self.store.db();
                let projects = db.project_count(id);
                let mut folder_ids = db.folder_descendants(id);
                folder_ids.push(id.clone());
                let completed = db
                    .projects
                    .values()
                    .filter(|project| {
                        project
                            .folder
                            .as_ref()
                            .is_some_and(|folder| folder_ids.contains(folder))
                    })
                    .map(|project| db.project_progress(&project.id).0)
                    .sum::<usize>();
                let detail = match projects {
                    0 => "It has no projects inside.".to_string(),
                    1 => "Includes 1 project and its tasks.".to_string(),
                    count => {
                        format!("Includes {count} projects and their tasks.")
                    }
                };
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.danger)
                        .bg(theme.field)
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(name.clone()),
                        )
                        .child(div().text_xs().text_color(theme.text_faint).child(detail))
                        .child(div().text_xs().text_color(theme.text_faint).child(
                            if completed == 0 {
                                "No completed tasks will be removed.".to_string()
                            } else {
                                format!("{completed} completed tasks will move to Trash too.")
                            },
                        )),
                );
            }
            if let Modal::DeleteTask {
                title,
                occurrences,
                whole,
                ..
            } = modal
            {
                let title = title.clone();
                let whole = *whole;
                let occurrences = *occurrences;
                body = body.child(
                    div()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.danger)
                        .bg(theme.field)
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(title),
                );
                // Two chips behave like a segmented control. Tab and the arrow
                // keys flip them, so the choice never needs the mouse.
                let chip = |label: &'static str, active: bool, key: &'static str| {
                    div().id(key).child(
                        div()
                            .on_children_prepainted(self.view_probe(key.to_string()))
                            .child(widgets::toggle_chip(theme, label, active)),
                    )
                };
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            chip("This occurrence", !whole, "delete-occurrence").on_click(
                                cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::DeleteTask { whole, .. }) = &mut this.modal {
                                        *whole = false;
                                    }
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            chip("Whole series", whole, "delete-series").on_click(cx.listener(
                                |this, _, _, cx| {
                                    if let Some(Modal::DeleteTask { whole, .. }) = &mut this.modal {
                                        *whole = true;
                                    }
                                    cx.notify();
                                },
                            )),
                        ),
                );
                body = body.child(div().text_xs().text_color(theme.text_faint).child(
                    match occurrences {
                        1 => "This is the only occurrence in the series.".to_string(),
                        count => {
                            format!("The series has {count} occurrences, including this one.")
                        }
                    },
                ));
            }
            if let Modal::HideSubtasks { title, count, .. } = modal {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.warning)
                        .bg(theme.field)
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(title.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child(if *count == 1 {
                                    "1 subtask becomes a one-off step. Notes, dates, tags and priority are removed; the title and completion state stay.".to_string()
                                } else {
                                    format!(
                                        "{count} subtasks become one-off steps. Notes, dates, tags and priority are removed; titles and completion states stay."
                                    )
                                }),
                        ),
                );
            }
            if let Modal::PriorityScope {
                priority,
                occurrences,
                all,
                ..
            } = modal
            {
                let priority = *priority;
                let all = *all;
                let occurrences = *occurrences;
                body = body.child(
                    div()
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.field)
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(match priority {
                            Some(priority) => format!("{} priority", priority.label()),
                            None => "No priority".to_string(),
                        }),
                );
                let chip = |label: &'static str, active: bool, key: &'static str| {
                    div().id(key).child(
                        div()
                            .on_children_prepainted(self.view_probe(key.to_string()))
                            .child(widgets::toggle_chip(theme, label, active)),
                    )
                };
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            chip("This occurrence", !all, "priority-occurrence").on_click(
                                cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::PriorityScope { all, .. }) = &mut this.modal
                                    {
                                        *all = false;
                                    }
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            chip("Whole series", all, "priority-series").on_click(cx.listener(
                                |this, _, _, cx| {
                                    if let Some(Modal::PriorityScope { all, .. }) = &mut this.modal
                                    {
                                        *all = true;
                                    }
                                    cx.notify();
                                },
                            )),
                        ),
                );
                body = body.child(div().text_xs().text_color(theme.text_faint).child(
                    match occurrences {
                        1 => "This is the only occurrence in the series.".to_string(),
                        count => {
                            format!("The series has {count} occurrences, including this one.")
                        }
                    },
                ));
            }
            if let Modal::LockSetup {
                target,
                first_lock,
                needs_unlock,
                ..
            } = modal
            {
                let kind = match target {
                    ContainerId::Folder(_) => "folder",
                    ContainerId::Project(_) => "project",
                };
                let bullet = |text: &str| {
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .child(div().text_sm().text_color(theme.warning).child("•"))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .whitespace_normal()
                                .text_color(theme.text.opacity(0.86))
                                .child(text.to_string()),
                        )
                };
                let mut callout = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(theme.warning.opacity(0.32))
                    .bg(theme.warning.opacity(0.11))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                // Align the icon to the cap-height centre of
                                // the 14px heading, not the descender-inclusive
                                // line box.
                                div()
                                    .relative()
                                    .top(px(0.5))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icons::icon(Icon::AlertCircle, 16.0, theme.warning)),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme.text)
                                    .child("What happens when locked:"),
                            ),
                    );
                if *needs_unlock {
                    callout = callout
                        .child(bullet("Your passphrase unlocks this session only long enough to lock the item; the session locks again immediately."))
                        .child(bullet("Existing undo history and automatic unencrypted backups will be permanently erased."));
                } else if *first_lock {
                    callout = callout
                        .child(bullet(&format!(
                            "Encrypts everything inside this {kind}; hidden from search, counts and exports."
                        )))
                        .child(bullet("Existing undo history and automatic unencrypted backups will be permanently erased."));
                } else {
                    callout = callout
                        .child(bullet(&format!(
                            "Encrypts everything inside this {kind}; hidden from search, counts and exports."
                        )))
                        .child(bullet("Existing undo history and automatic unencrypted backups will be permanently erased."));
                }
                body = body.child(callout);
                if *first_lock {
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icons::icon(Icon::Key, 16.0, theme.text_dim))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .whitespace_normal()
                                    .text_color(theme.text_dim)
                                    .child("Use at least 8 characters. Flowlist cannot recover a forgotten passphrase without the recovery key you will get next."),
                            ),
                    );
                }
            }
            if let Modal::RecoveryKey {
                code,
                acknowledged,
                copied,
                ..
            } = modal
            {
                let code = code.clone();
                let acknowledged = *acknowledged;
                let copied = *copied;
                let copy_code = code.clone();
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p(px(16.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.field)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(icons::icon(Icon::Key, 14.0, theme.accent))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(theme.text)
                                                .child("One-time recovery key"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .on_children_prepainted(
                                                    self.view_probe("recovery-copy".to_string()),
                                                )
                                                .id("recovery-copy")
                                                .cursor_pointer()
                                                .child(widgets::button(
                                                    theme,
                                                    if copied { "Copied" } else { "Copy" },
                                                    false,
                                                ))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(
                                                        gpui::ClipboardItem::new_string(
                                                            copy_code.clone(),
                                                        ),
                                                    );
                                                    if let Some(Modal::RecoveryKey {
                                                        copied, ..
                                                    }) = &mut this.modal
                                                    {
                                                        *copied = true;
                                                    }
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .on_children_prepainted(
                                                    self.view_probe("recovery-save".to_string()),
                                                )
                                                .id("recovery-save")
                                                .cursor_pointer()
                                                .child(widgets::button(
                                                    theme,
                                                    "Save as Text File…",
                                                    false,
                                                ))
                                                .on_click({
                                                    let code = code.clone();
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.save_recovery_key_file(
                                                            code.clone(),
                                                            cx,
                                                        );
                                                    })
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .pt(px(2.))
                                .text_lg()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(code),
                        ),
                );
                body = body.child(
                    div()
                        .text_sm()
                        .whitespace_normal()
                        .text_color(theme.text_dim)
                        .child("Use it once to unlock your library if you forget your passphrase."),
                );
                body = body.child(
                    div()
                        .on_children_prepainted(self.view_probe("recovery-ack".to_string()))
                        .id("recovery-ack")
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .child(view_checkbox(theme, acknowledged))
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.text)
                                .child("I’ve saved this recovery key"),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Modal::RecoveryKey { acknowledged, .. }) = &mut this.modal {
                                *acknowledged = !*acknowledged;
                            }
                            cx.notify();
                        })),
                );
            }
            if let Modal::ResetLock = modal {
                body = body.child(
                    div()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.danger)
                        .bg(theme.field)
                        .text_sm()
                        .whitespace_normal()
                        .text_color(theme.text_dim)
                        .child("Locked folders and projects will be permanently deleted. This cannot be undone. The rest of your library stays."),
                );
            }
            if let Modal::RemoveLock = modal {
                body = body.child(
                    div()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.field)
                        .text_sm()
                        .whitespace_normal()
                        .text_color(theme.text_dim)
                        .child("Locked folders and projects become ordinary items again. Undo history starts fresh and old automatic backups are cleared."),
                );
            }
            if !is_settings {
                if is_new_project {
                    body = body.child(self.render_new_project_icon(cx));
                }
                if is_perspective {
                    body = body.child(self.render_modal_field(0, cx));
                    body = body.child(self.render_modal_field(1, cx));
                } else if is_new_project {
                    for index in 0..6 {
                        body = body.child(self.render_modal_field(index, cx));
                    }
                } else if is_icon_picker {
                    // The picker card renders its own search field.
                } else if is_place_search {
                    body = body.child(self.render_place_search(cx));
                } else if is_new_tag {
                    body = body.child(self.render_new_tag(cx));
                } else if is_board_modal {
                    // Board, column and card sheets build their own full-width
                    // form controls in render_board_modal_controls below.
                } else {
                    for index in 0..field_count {
                        body = body.child(self.render_modal_field(index, cx));
                    }
                }
            }
            if let Modal::Unlock { recovery, .. } = modal {
                let recovery = *recovery;
                let has_quick = crate::secrets::vault_key(&self.store.paths().root).is_some();
                if has_quick {
                    let quick_busy = self.quick_unlock_busy;
                    let biometric = crate::presence::biometric_label();
                    let button_label = if quick_busy {
                        if biometric.is_empty() {
                            "Waiting…".to_string()
                        } else {
                            format!("Waiting for {biometric}…")
                        }
                    } else {
                        format!("Unlock with {}", crate::secrets::STORE_LABEL)
                    };
                    let hint = if biometric.is_empty() {
                        "Quick unlock is remembered on this device.".to_string()
                    } else {
                        format!(
                            "{biometric} confirms first. Saved in {}.",
                            crate::secrets::STORE_LABEL
                        )
                    };
                    body = body.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .on_children_prepainted(
                                        self.view_probe("unlock-keychain".to_string()),
                                    )
                                    .id("unlock-keychain")
                                    .cursor_pointer()
                                    .w_full()
                                    .when(quick_busy, |this| this.opacity(0.6))
                                    .child(div().w_full().child(widgets::sheet_button(
                                        theme,
                                        button_label,
                                        false,
                                    )))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.start_quick_unlock(cx);
                                    })),
                            )
                            .child(div().text_xs().text_color(theme.text_faint).child(hint)),
                    );
                }
                let mut links = div().flex().items_center().justify_between().gap_2();
                links = links.child(
                    div()
                        .id(if recovery {
                            "unlock-passphrase-link"
                        } else {
                            "unlock-recovery-link"
                        })
                        .text_xs()
                        .text_color(theme.accent)
                        .cursor_pointer()
                        .child(if recovery {
                            "Use passphrase"
                        } else {
                            "Forgot passphrase? Use recovery key"
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(Modal::Unlock {
                                input, recovery, ..
                            }) = &mut this.modal
                            {
                                *recovery = !*recovery;
                                input.clear();
                            }
                            this.modal_error = None;
                            cx.notify();
                        })),
                );
                links = links.child(
                    div()
                        .id("unlock-reset-link")
                        .text_xs()
                        .text_color(theme.danger)
                        .cursor_pointer()
                        .child("Reset lock…")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.modal = Some(Modal::ResetLock);
                            this.modal_error = None;
                            this.modal_focus = 0;
                            cx.notify();
                        })),
                );
                body = body.child(links);
            }
            if let Modal::RelativeNotification { event, .. } = modal {
                let current = *event;
                let chip = |label: &'static str, active: bool, key: &'static str| {
                    div()
                        .on_children_prepainted(self.view_probe(key.to_string()))
                        .id(key)
                        .child(widgets::toggle_chip(theme, label, active))
                };
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            chip(
                                "Deferred",
                                current == AlertEvent::Defer,
                                "relative-event:defer",
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Modal::RelativeNotification { event, .. }) =
                                    &mut this.modal
                                {
                                    *event = AlertEvent::Defer;
                                }
                                cx.notify();
                            })),
                        )
                        .child(
                            chip(
                                "Planned",
                                current == AlertEvent::Planned,
                                "relative-event:planned",
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Modal::RelativeNotification { event, .. }) =
                                    &mut this.modal
                                {
                                    *event = AlertEvent::Planned;
                                }
                                cx.notify();
                            })),
                        )
                        .child(
                            chip("Due", current == AlertEvent::Due, "relative-event:due").on_click(
                                cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::RelativeNotification { event, .. }) =
                                        &mut this.modal
                                    {
                                        *event = AlertEvent::Due;
                                    }
                                    cx.notify();
                                }),
                            ),
                        ),
                );
            }
            if is_icon_picker {
                if let Modal::IconPicker { project, tab, .. } = modal {
                    let current = self
                        .store
                        .db()
                        .projects
                        .get(project)
                        .map(|project| project.icon.clone());
                    body = body.child(self.render_icon_picker_card(
                        IconTarget::Project(project.clone()),
                        0,
                        current.as_ref(),
                        *tab,
                        cx,
                    ));
                }
            }
            if is_new_project {
                body = body.child(self.render_new_project_controls(cx));
            }
            if matches!(modal, Modal::NewFolder { .. }) {
                body = body.child(self.render_new_folder_controls(cx));
            }
            if is_perspective {
                body = body.child(self.render_perspective_controls(cx));
            }
            if is_board_modal {
                body = body.child(self.render_board_modal_controls(cx));
            }
            if is_import {
                body = body.child(self.render_import_controls(cx));
            }
            if is_tag_location {
                body = body.child(self.render_tag_location_controls(cx));
            }
        }

        let mut body = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(body);
        if !is_settings {
            body = body.child(self.modal_scrollbar(theme, cx));
        }
        // The settings sheet carries the theme grid, the accent picker and the
        // window chrome row. Size it to the window so a tall display shows
        // everything at once while a short one falls back to scrolling.
        let viewport = window.viewport_size();
        let viewport_width = f32::from(viewport.width);
        let viewport_height = f32::from(viewport.height);
        let card_max_height = if is_settings {
            (viewport_height - 120.0).clamp(480.0, 1040.0)
        } else if is_perspective {
            780.0
        } else {
            640.0
        };
        let settings_max_width = (viewport_width - 40.0).max(640.0);
        let settings_max_height = (viewport_height - 80.0).max(420.0);
        let (settings_width, settings_height) = self
            .settings_size
            .map(|(width, height)| {
                (
                    width.clamp(640.0, settings_max_width),
                    height.clamp(420.0, settings_max_height),
                )
            })
            .unwrap_or((width, card_max_height.min(settings_max_height)));
        let perspective_max_width = (viewport_width - 40.0).max(640.0);
        let perspective_max_height = (viewport_height - 80.0).max(420.0);
        let (perspective_width, perspective_height) = self
            .perspective_size
            .map(|(width, height)| {
                (
                    width.clamp(640.0, perspective_max_width),
                    height.clamp(420.0, perspective_max_height),
                )
            })
            .unwrap_or((
                760.0_f32.max(width),
                card_max_height.min(perspective_max_height),
            ));
        let card_width = if is_settings {
            settings_width
        } else if is_perspective {
            perspective_width
        } else {
            width
        };
        let roomy = is_new_tag || is_place_search || is_vault_modal;
        let shadow_alpha = if matches!(theme.appearance, Appearance::Dark) {
            0.5
        } else {
            0.22
        };
        let mut card = div()
            .flex()
            .flex_col()
            .gap_3()
            .w(px(card_width))
            .p(px(if roomy { 20.0 } else { 16.0 }))
            .rounded(px(16.))
            .border_1()
            .border_color(theme.border)
            .bg(if is_settings { theme.bg } else { theme.raised })
            .when(is_email, |this| this.border_color(theme.text.opacity(0.14)))
            .shadow(vec![
                gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., shadow_alpha),
                    offset: point(px(0.), px(20.)),
                    blur_radius: px(52.),
                    spread_radius: px(-8.),
                },
                gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., shadow_alpha * 0.45),
                    offset: point(px(0.), px(2.)),
                    blur_radius: px(6.),
                    spread_radius: px(0.),
                },
            ])
            .overflow_hidden()
            .child(header)
            .child(body);
        // Settings keeps one size across sections. Otherwise the sheet grows
        // and shrinks as you switch panes, which is disorienting.
        card = if is_settings {
            card.relative()
                .h(px(settings_height))
                .on_drag_move::<DragSettingsResize>(cx.listener(
                    |this, event: &gpui::DragMoveEvent<DragSettingsResize>, window, cx| {
                        let viewport = window.viewport_size();
                        let center_x = f32::from(viewport.width) / 2.0;
                        let center_y = f32::from(viewport.height) / 2.0;
                        let max_width = (f32::from(viewport.width) - 40.0).max(640.0);
                        let max_height = (f32::from(viewport.height) - 80.0).max(420.0);
                        let width = 2.0 * (f32::from(event.event.position.x) - center_x);
                        let height = 2.0 * (f32::from(event.event.position.y) - center_y);
                        this.settings_size = Some((
                            width.clamp(640.0, max_width),
                            height.clamp(420.0, max_height),
                        ));
                        cx.notify();
                    },
                ))
                .on_drag_move::<DragSettingsScroll>(cx.listener(
                    |this, event: &gpui::DragMoveEvent<DragSettingsScroll>, _, cx| {
                        let Some(drag_offset) = this.scroll_drag_grab.get() else {
                            return;
                        };
                        let bounds = this.modal_scroll.bounds();
                        let viewport = f32::from(bounds.size.height);
                        let max_offset = f32::from(this.modal_scroll.max_offset().height);
                        if viewport <= 0.0 || max_offset <= 0.0 {
                            return;
                        }
                        let content = viewport + max_offset;
                        let thumb_height = (viewport * viewport / content)
                            .clamp(SETTINGS_SCROLL_MIN_THUMB, viewport);
                        let travel = (viewport - thumb_height).max(1.0);
                        let pointer = f32::from(event.event.position.y - bounds.origin.y);
                        let thumb_top = (pointer - drag_offset).clamp(0.0, travel);
                        let scroll = (thumb_top / travel) * max_offset;
                        this.modal_scroll.set_offset(point(px(0.), px(-scroll)));
                        cx.notify();
                    },
                ))
        } else if is_perspective {
            card.relative()
                .h(px(perspective_height))
                .on_drag_move::<DragPerspectiveResize>(cx.listener(
                    |this, event: &gpui::DragMoveEvent<DragPerspectiveResize>, window, cx| {
                        let viewport = window.viewport_size();
                        let center_x = f32::from(viewport.width) / 2.0;
                        let center_y = f32::from(viewport.height) / 2.0;
                        let max_width = (f32::from(viewport.width) - 40.0).max(640.0);
                        let max_height = (f32::from(viewport.height) - 80.0).max(420.0);
                        let width = 2.0 * (f32::from(event.event.position.x) - center_x);
                        let height = 2.0 * (f32::from(event.event.position.y) - center_y);
                        this.perspective_size = Some((
                            width.clamp(640.0, max_width),
                            height.clamp(420.0, max_height),
                        ));
                        cx.notify();
                    },
                ))
        } else {
            card.max_h(px(card_max_height))
        };

        if !is_help {
            let mut footer = div().flex().items_center().justify_end().gap_2().pt_1();
            if is_email {
                footer = footer
                    .mt(px(4.))
                    .pt_3()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child(platform_keys("⌘↵ to add")),
                    );
            }
            card = card.child(
                footer
                    .child(
                        div()
                            .on_children_prepainted(self.view_probe("modal-cancel".to_string()))
                            .child(
                                div()
                                    .on_children_prepainted(
                                        self.theme_probe("modal-cancel".to_string()),
                                    )
                                    .id("modal-cancel")
                                    .child(if is_vault_modal {
                                        widgets::sheet_button(theme, "Cancel", false)
                                            .into_any_element()
                                    } else {
                                        widgets::dialog_button(theme, "Cancel", false)
                                            .into_any_element()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx))),
                            ),
                    )
                    .child(
                        div()
                            .on_children_prepainted(self.view_probe("modal-save".to_string()))
                            .child(
                                div()
                                    .on_children_prepainted(
                                        self.theme_probe("modal-save".to_string()),
                                    )
                                    .when(confirm_blocked, |this| this.opacity(0.45))
                                    .id("modal-save")
                                    .child(if is_vault_modal {
                                        widgets::sheet_button(theme, confirm_label, true)
                                            .into_any_element()
                                    } else {
                                        widgets::dialog_button(theme, confirm_label, true)
                                            .into_any_element()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.commit_modal(cx))),
                            ),
                    ),
            );
        }

        if is_settings {
            card = card.child(self.settings_resize_grip(theme, cx));
        } else if is_perspective {
            card = card.child(self.perspective_resize_grip(theme, cx));
        }

        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            // The dimmed backdrop must swallow clicks meant for the window
            // underneath, not select a row or chip through the sheet.
            .occlude()
            .bg(rgba(0x00000055))
            .child(super::fade_in(
                "modal-fade",
                div()
                    .flex()
                    .flex_col()
                    .max_h(px(if is_settings {
                        settings_max_height + 60.0
                    } else if is_perspective {
                        perspective_max_height + 60.0
                    } else {
                        720.0
                    }))
                    .child(card),
            ))
            .into_any_element()
    }

    fn settings_resize_grip(&self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let dot = |bottom: f32, right: f32| {
            div()
                .absolute()
                .bottom(px(bottom))
                .right(px(right))
                .size(px(2.5))
                .rounded_full()
                .bg(theme.text_faint)
        };
        let boxes = self.settings_toggle_boxes.clone();
        div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    boxes.borrow_mut().insert(
                        "settings-resize".to_string(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .child(
                div()
                    .relative()
                    .size(px(10.))
                    .child(dot(0., 0.))
                    .child(dot(0., 5.))
                    .child(dot(5., 0.)),
            )
            .id("settings-resize")
            .absolute()
            .bottom(px(2.))
            .right(px(2.))
            .size(px(16.))
            .rounded_sm()
            .cursor(CursorStyle::ResizeUpLeftDownRight)
            .hover(|style| style.bg(theme.hover))
            .flow_tip(self, cx, theme, "Drag to resize Settings")
            .on_drag(DragSettingsResize, settings_resize_ghost)
            .into_any_element()
    }

    /// A Zed-style thin scrollbar: a six-point rounded thumb with four points
    /// of padding, a quiet track that only tints on hover, and exact tracking
    /// while dragging. It appears only when the body overflows.
    fn perspective_resize_grip(&self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let dot = |bottom: f32, right: f32| {
            div()
                .absolute()
                .bottom(px(bottom))
                .right(px(right))
                .size(px(2.5))
                .rounded_full()
                .bg(theme.text_faint)
        };
        div()
            .on_children_prepainted(self.view_probe("perspective-resize".to_string()))
            .child(
                div()
                    .relative()
                    .size(px(10.))
                    .child(dot(0., 0.))
                    .child(dot(0., 5.))
                    .child(dot(5., 0.)),
            )
            .id("perspective-resize")
            .absolute()
            .bottom(px(2.))
            .right(px(2.))
            .size(px(16.))
            .rounded_sm()
            .cursor(CursorStyle::ResizeUpLeftDownRight)
            .hover(|style| style.bg(theme.hover))
            .flow_tip(self, cx, theme, "Drag to resize the view editor")
            .on_drag(DragPerspectiveResize, |_, position, window, cx| {
                settings_resize_ghost(&DragSettingsResize, position, window, cx)
            })
            .into_any_element()
    }

    fn modal_scrollbar(&self, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        const THUMB_WIDTH: f32 = 6.0;
        const PADDING: f32 = 4.0;
        const TRACK_WIDTH: f32 = THUMB_WIDTH + 2.0 * PADDING;

        let handle = &self.modal_scroll;
        let bounds = handle.bounds();
        let viewport = f32::from(bounds.size.height);
        let max_offset = f32::from(handle.max_offset().height);
        if viewport <= 0.0 || max_offset <= 1.0 {
            return div().into_any_element();
        }
        let scrolled = (-f32::from(handle.offset().y)).clamp(0.0, max_offset);
        let content = viewport + max_offset;
        let thumb_height =
            (viewport * viewport / content).clamp(SETTINGS_SCROLL_MIN_THUMB, viewport);
        let travel = (viewport - thumb_height).max(1.0);
        let thumb_top = (scrolled / max_offset) * travel;
        let thumb_top_window = f32::from(bounds.origin.y) + thumb_top;

        let boxes = self.settings_toggle_boxes.clone();
        let grab = self.scroll_drag_grab.clone();
        let thumb = div()
            .id("modal-scroll-thumb")
            .absolute()
            .top(px(thumb_top))
            .right(px(PADDING))
            .w(px(THUMB_WIDTH))
            .h(px(thumb_height))
            .rounded_full()
            .bg(theme.border)
            .hover(|style| style.bg(theme.text_faint))
            .on_drag(DragSettingsScroll, move |payload, position, window, cx| {
                // `position` is the grab point inside the thumb, not the
                // window position. Keeping that offset stops the thumb top
                // jumping to the pointer when the drag starts.
                let drag_offset = f32::from(position.y).clamp(0.0, thumb_height);
                grab.set(Some(drag_offset));
                settings_scroll_ghost(payload, position, window, cx)
            });
        div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    boxes.borrow_mut().insert(
                        "settings-scrollbar".to_string(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .id("modal-scroll-track")
            .absolute()
            .top_0()
            .right_0()
            .h_full()
            .w(px(TRACK_WIDTH))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    let pointer = f32::from(event.position.y);
                    // A click on the thumb belongs to the drag handler; a
                    // click on the rest of the track jumps the thumb there.
                    if pointer >= thumb_top_window && pointer <= thumb_top_window + thumb_height {
                        return;
                    }
                    let bounds = this.modal_scroll.bounds();
                    let viewport = f32::from(bounds.size.height);
                    let max_offset = f32::from(this.modal_scroll.max_offset().height);
                    if viewport <= 0.0 || max_offset <= 0.0 {
                        return;
                    }
                    let content = viewport + max_offset;
                    let thumb_height =
                        (viewport * viewport / content).clamp(SETTINGS_SCROLL_MIN_THUMB, viewport);
                    let travel = (viewport - thumb_height).max(1.0);
                    let pointer = f32::from(event.position.y - bounds.origin.y);
                    let thumb_top = (pointer - thumb_height / 2.0).clamp(0.0, travel);
                    let scroll = (thumb_top / travel) * max_offset;
                    this.modal_scroll.set_offset(point(px(0.), px(-scroll)));
                    cx.notify();
                }),
            )
            .child(thumb)
            .into_any_element()
    }

    fn render_uninstall_choices(&self, purge: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let library = self.store.paths().root.display().to_string();
        let choice = |key: &'static str,
                      selected: bool,
                      title: &'static str,
                      detail: String,
                      danger: bool,
                      cx: &mut Context<Self>| {
            div()
                .id(key)
                .flex()
                .items_start()
                .gap_2()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(if selected {
                    if danger { theme.danger } else { theme.accent }
                } else {
                    theme.border
                })
                .bg(if selected { theme.field } else { theme.clear })
                .cursor_pointer()
                .hover(|style| style.bg(theme.hover))
                .child(icons::icon(
                    if selected {
                        Icon::Check
                    } else {
                        Icon::CircleDashed
                    },
                    14.0,
                    if danger { theme.danger } else { theme.accent },
                ))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(if danger { theme.danger } else { theme.text })
                                .child(title),
                        )
                        .child(div().text_xs().text_color(theme.text_faint).child(detail)),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(Modal::Uninstall { purge: current }) = &mut this.modal {
                        *current = matches!(key, "uninstall-purge");
                    }
                    cx.notify();
                }))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.field)
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(
                        "Quits Flowlist, removes the app and CLI, and deletes the files below. Cannot be undone.",
                    ),
            )
            .child(choice(
                "uninstall-keep",
                !purge,
                "Keep my library",
                format!("Tasks, history and backups stay at {library}."),
                false,
                cx,
            ))
            .child(choice(
                "uninstall-purge",
                purge,
                "Delete the app and all data",
                format!("Removes the library, history and backups at {library}."),
                true,
                cx,
            ))
            .into_any_element()
    }

    fn render_modal_field(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let placeholder = match self.modal.as_ref() {
            Some(Modal::Heading { .. }) if index == 0 => "e.g. Q1 Tasks or Design Specs",
            Some(Modal::Board { editing: None, .. }) if index == 0 => "e.g. Android App",
            Some(Modal::Board { .. }) if index == 2 => "e.g. project:Android +urgent",
            Some(Modal::BoardColumn { editing: None, .. }) if index == 0 => "e.g. Review",
            Some(Modal::BoardColumn { .. }) if index == 1 => "e.g. 3",
            Some(Modal::BoardCard { .. }) if index == 0 => {
                "What needs to be done?  ::Project  #tag  due:Friday"
            }
            Some(Modal::BoardAddTask { .. }) if index == 0 => "Search by title, project or tag",
            _ => "",
        };
        self.render_modal_field_with(index, placeholder, false, None, cx)
    }

    /// A field with an optional placeholder and the roomier dialog chrome.
    fn render_modal_field_with(
        &self,
        index: usize,
        placeholder: &str,
        dialog: bool,
        leading: Option<Icon>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let Some(modal) = self.modal.as_ref() else {
            return div().into_any_element();
        };
        let Some(buffer) = modal.field(index) else {
            return div().into_any_element();
        };
        let secret = modal.secret_field(index);
        let label = modal.field_label(index).to_string();
        let focused = self.modal_focus == index;
        let multiline = modal.multiline(index);
        let placeholder_owned = if secret {
            match modal {
                Modal::LockSetup {
                    first_lock,
                    needs_unlock,
                    ..
                } => match index {
                    0 if *first_lock || *needs_unlock => "Min. 8 characters",
                    1 if *first_lock => "Repeat passphrase",
                    _ => "",
                },
                Modal::VaultSetup { .. } => match index {
                    0 => "Min. 8 characters",
                    1 => "Repeat passphrase",
                    _ => "",
                },
                Modal::Unlock { recovery, .. } => {
                    if *recovery {
                        "Paste recovery key"
                    } else {
                        "Enter passphrase"
                    }
                }
                Modal::ChangePassphrase { .. } => {
                    if index == 0 {
                        "Min. 8 characters"
                    } else {
                        "Repeat new passphrase"
                    }
                }
                _ => "",
            }
            .to_string()
        } else {
            placeholder.to_string()
        };
        let leading = if secret {
            Some(match modal {
                Modal::Unlock { recovery: true, .. } => Icon::Key,
                _ => Icon::Lock,
            })
        } else {
            leading
        };
        let dialog = dialog || secret;
        let reveal = self.modal_secret_reveal == Some(index);
        let field_error = self
            .modal_field_error
            .as_ref()
            .filter(|(field, _)| *field == index)
            .map(|(_, message)| message.clone());
        let invalid = field_error.is_some();
        let field = if multiline {
            widgets::text_area_with_cursor(
                theme,
                buffer,
                "Paste JSON or TaskPaper here",
                focused,
                180.0,
                cx.listener(move |this, hit: &widgets::TextHit, _, cx| {
                    this.set_modal_cursor(index, hit.index, hit.extend, hit.click_count, cx);
                }),
            )
            .into_any_element()
        } else if secret {
            div()
                .relative()
                .w_full()
                .child(widgets::dialog_secret_field_with_cursor(
                    theme,
                    buffer,
                    &placeholder_owned,
                    focused,
                    reveal,
                    invalid,
                    leading,
                    34.0,
                    cx.listener(move |this, hit: &widgets::TextHit, _, cx| {
                        this.set_modal_cursor(index, hit.index, hit.extend, hit.click_count, cx);
                    }),
                ))
                .child(
                    div()
                        .id(super::sid(format!("secret-reveal:{index}")))
                        .absolute()
                        .right(px(6.))
                        .top(px(6.))
                        .size(px(26.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover))
                        .child(icons::icon(
                            if reveal { Icon::EyeOff } else { Icon::Eye },
                            15.0,
                            theme.text_faint,
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.modal_secret_reveal = if this.modal_secret_reveal == Some(index) {
                                None
                            } else {
                                Some(index)
                            };
                            cx.notify();
                        })),
                )
                .into_any_element()
        } else if dialog {
            widgets::dialog_text_field_with_cursor(
                theme,
                buffer,
                &placeholder_owned,
                focused,
                leading,
                cx.listener(move |this, hit: &widgets::TextHit, _, cx| {
                    this.set_modal_cursor(index, hit.index, hit.extend, hit.click_count, cx);
                }),
            )
            .into_any_element()
        } else {
            widgets::text_field_with_cursor(
                theme,
                buffer,
                &placeholder_owned,
                focused,
                cx.listener(move |this, hit: &widgets::TextHit, _, cx| {
                    this.set_modal_cursor(index, hit.index, hit.extend, hit.click_count, cx);
                }),
            )
            .into_any_element()
        };
        let anchor = self.modal_field_anchor.clone();
        div()
            .on_children_prepainted(self.view_probe(format!("modal-field:{index}")))
            .id(super::sid(format!("modal-field:{index}")))
            .flex()
            .flex_col()
            .gap(px(if secret {
                7.0
            } else if dialog {
                6.0
            } else {
                4.0
            }))
            .child(if secret {
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(label)
                    .into_any_element()
            } else {
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(label)
                    .into_any_element()
            })
            .child(
                div()
                    .on_children_prepainted(move |bounds, _, _| {
                        if let Some(bounds) = bounds.first() {
                            anchor.set(Some(*bounds));
                        }
                    })
                    .child(field),
            )
            .when_some(field_error, |this, message| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(icons::icon(Icon::AlertCircle, 14.0, theme.danger))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .line_height(px(18.))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.danger)
                                .whitespace_normal()
                                .child(message),
                        ),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.modal_focus = index;
                this.focus = super::FocusArea::Modal;
                cx.notify();
            }))
            .into_any_element()
    }

    /// A masked field for a device-local secret. Only the painted characters
    /// are dots; selection, paste and caret movement work like any field. An
    /// optional trailing control sits beside the field, like a save button.
    fn render_secret_modal_field(
        &self,
        index: usize,
        placeholder: &str,
        trailer: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let Some(modal) = self.modal.as_ref() else {
            return div().into_any_element();
        };
        let Some(buffer) = modal.field(index) else {
            return div().into_any_element();
        };
        let label = modal.field_label(index).to_string();
        let focused = self.modal_focus == index;
        let field = widgets::secret_field_with_cursor(
            theme,
            buffer,
            placeholder,
            focused,
            cx.listener(move |this, hit: &widgets::TextHit, _, cx| {
                this.set_modal_cursor(index, hit.index, hit.extend, hit.click_count, cx);
            }),
        );
        div()
            .on_children_prepainted(self.view_probe(format!("modal-field:{index}")))
            .id(super::sid(format!("modal-field:{index}")))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(div().text_xs().text_color(theme.text_faint).child(label))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(field))
                    .when_some(trailer, |this, trailer| this.child(trailer)),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.modal_focus = index;
                this.focus = super::FocusArea::Modal;
                cx.notify();
            }))
            .into_any_element()
    }

    /// A searchable card of named icons and emoji. The search field is a
    /// normal modal field so typing, selection and tab order keep working.
    fn render_icon_picker_card(
        &self,
        target: IconTarget,
        search_index: usize,
        current: Option<&IconSpec>,
        tab: IconTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let raw_query = self
            .modal
            .as_ref()
            .and_then(|modal| modal.field(search_index))
            .map(|buffer| buffer.text().trim().to_string())
            .unwrap_or_default();
        let query = raw_query.to_lowercase();

        let mut grid = div().flex().flex_wrap().items_center().gap_1();
        let mut count = 0;
        match tab {
            IconTab::Icons => {
                for candidate in ProjectIcon::ALL {
                    if !query.is_empty()
                        && !candidate.slug().contains(&query)
                        && !candidate.label().to_lowercase().contains(&query)
                    {
                        continue;
                    }
                    count += 1;
                    let active = current == Some(&IconSpec::builtin(candidate));
                    grid = grid.child(
                        self.icon_choice_cell(
                            format!("picker-icon:{}", candidate.slug()),
                            active,
                            widgets::icon_for_project(candidate, 14.0, theme.text_dim)
                                .into_any_element(),
                            candidate.label(),
                            target.clone(),
                            IconSpec::builtin(candidate),
                            cx,
                        ),
                    );
                }
            }
            IconTab::Emoji => {
                if flowlist_core::model::icon::is_single_emoji(&raw_query)
                    && !super::emoji::ALL
                        .iter()
                        .any(|candidate| candidate.glyph == raw_query)
                {
                    count += 1;
                    let active = current == Some(&IconSpec::Emoji(raw_query.clone()));
                    grid = grid.child(
                        self.icon_choice_cell(
                            format!("picker-emoji:{}", raw_query),
                            active,
                            div()
                                .text_size(px(17.))
                                .child(raw_query.clone())
                                .into_any_element(),
                            "Use this emoji",
                            target.clone(),
                            IconSpec::Emoji(raw_query.clone()),
                            cx,
                        ),
                    );
                }
                for item in super::emoji::ALL {
                    if query.is_empty() && count >= 48 {
                        break;
                    }
                    if !query.is_empty()
                        && item.glyph != raw_query
                        && !item.name.to_lowercase().contains(&query)
                        && !item.keywords.contains(&query)
                    {
                        continue;
                    }
                    count += 1;
                    let spec = IconSpec::Emoji(item.glyph.to_string());
                    let active = current == Some(&spec);
                    grid = grid.child(
                        self.icon_choice_cell(
                            format!("picker-emoji:{}", item.glyph),
                            active,
                            div()
                                .text_size(px(17.))
                                .child(item.glyph)
                                .into_any_element(),
                            item.name,
                            target.clone(),
                            spec,
                            cx,
                        ),
                    );
                }
            }
        }

        let icons_target = target.clone();
        let emoji_target = target.clone();
        let icons_tab = div()
            .on_children_prepainted(self.theme_probe("picker-tab-icons".to_string()))
            .id("picker-tab-icons")
            .child(widgets::toggle_chip(theme, "Icons", tab == IconTab::Icons))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_icon_tab(icons_target.clone(), IconTab::Icons, cx);
            }));
        let emoji_tab = div()
            .on_children_prepainted(self.theme_probe("picker-tab-emoji".to_string()))
            .id("picker-tab-emoji")
            .child(widgets::toggle_chip(theme, "Emoji", tab == IconTab::Emoji))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_icon_tab(emoji_target.clone(), IconTab::Emoji, cx);
            }));

        let mut results = div().flex().flex_col().gap_2();
        if count == 0 {
            results = results.child(div().text_sm().text_color(theme.text_faint).child(
                if query.is_empty() {
                    "Nothing here yet."
                } else {
                    "No matches in this tab."
                },
            ));
        } else {
            results = results.child(grid);
            if tab == IconTab::Emoji && query.is_empty() && super::emoji::ALL.len() > 48 {
                results = results.child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child("Type to search all emoji."),
                );
            }
        }

        let default_active = match &target {
            IconTarget::Perspective => current.is_none(),
            _ => current == Some(&IconSpec::default()),
        };
        let default_target = target.clone();
        div()
            .on_children_prepainted(self.theme_probe("icon-picker-card".to_string()))
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.field)
            .child(self.render_modal_field(search_index, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(icons_tab)
                    .child(emoji_tab),
            )
            .child(
                div()
                    .id("icon-picker-default")
                    .child(widgets::toggle_chip(theme, "Default", default_active))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose_default_icon(default_target.clone(), cx);
                    })),
            )
            .child(results)
            .into_any_element()
    }

    fn icon_choice_cell(
        &self,
        id: String,
        active: bool,
        glyph: AnyElement,
        label: &'static str,
        target: IconTarget,
        spec: IconSpec,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        div()
            .on_children_prepainted(self.theme_probe(id.clone()))
            .id(super::sid(id))
            .size(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.))
            .border_1()
            .border_color(if active {
                theme.accent
            } else {
                theme.border_soft
            })
            .bg(if active { theme.selection } else { theme.clear })
            .cursor_pointer()
            .flow_tip(self, cx, theme, label.to_string())
            .hover(|style| style.bg(theme.hover))
            .child(glyph)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.choose_icon(target.clone(), spec.clone(), cx);
            }))
            .into_any_element()
    }

    pub(super) fn choose_icon(
        &mut self,
        target: IconTarget,
        spec: IconSpec,
        cx: &mut Context<Self>,
    ) {
        match target {
            IconTarget::NewProject => {
                if let Some(Modal::NewProject {
                    icon,
                    icon_open,
                    icon_query,
                    ..
                }) = &mut self.modal
                {
                    *icon = spec;
                    *icon_open = false;
                    icon_query.set(String::new());
                }
            }
            IconTarget::Perspective => {
                if let Some(Modal::Perspective { form }) = &mut self.modal {
                    form.icon = Some(spec);
                    form.icon_open = false;
                    form.icon_query.set(String::new());
                }
            }
            IconTarget::Project(id) => {
                self.execute(flowlist_core::command::Command::UpdateProject {
                    id,
                    patch: flowlist_core::command::ProjectPatch {
                        icon: Some(spec),
                        ..Default::default()
                    },
                });
                self.close_modal(cx);
            }
        }
        cx.notify();
    }

    fn set_icon_tab(&mut self, target: IconTarget, tab: IconTab, cx: &mut Context<Self>) {
        match target {
            IconTarget::Perspective => {
                if let Some(Modal::Perspective { form }) = &mut self.modal {
                    form.icon_tab = tab;
                }
            }
            IconTarget::NewProject => {
                if let Some(Modal::NewProject { icon_tab, .. }) = &mut self.modal {
                    *icon_tab = tab;
                }
            }
            IconTarget::Project(_) => {
                if let Some(Modal::IconPicker { tab: current, .. }) = &mut self.modal {
                    *current = tab;
                }
            }
        }
        cx.notify();
    }

    fn choose_default_icon(&mut self, target: IconTarget, cx: &mut Context<Self>) {
        match target {
            IconTarget::Perspective => {
                if let Some(Modal::Perspective { form }) = &mut self.modal {
                    form.icon = None;
                    form.icon_open = false;
                    form.icon_query.set(String::new());
                }
                cx.notify();
            }
            _ => self.choose_icon(target, IconSpec::default(), cx),
        }
    }

    /// If the icon card is open, where a selection goes and which field holds
    /// its search text.
    pub(super) fn icon_picker_target(&self) -> Option<(IconTarget, usize)> {
        match &self.modal {
            Some(Modal::Perspective { form }) if form.icon_open => {
                Some((IconTarget::Perspective, 5))
            }
            Some(Modal::NewProject {
                icon_open: true, ..
            }) => Some((IconTarget::NewProject, 6)),
            Some(Modal::IconPicker { project, .. }) => {
                Some((IconTarget::Project(project.clone()), 0))
            }
            _ => None,
        }
    }

    /// The first search result, used by Return without a pointer.
    pub(super) fn first_icon_match(&self, search_index: usize) -> Option<IconSpec> {
        let raw_query = self
            .modal
            .as_ref()
            .and_then(|modal| modal.field(search_index))
            .map(|buffer| buffer.text().trim().to_string())
            .unwrap_or_default();
        if raw_query.is_empty() {
            return None;
        }
        let query = raw_query.to_lowercase();
        for candidate in ProjectIcon::ALL {
            if candidate.slug().contains(&query)
                || candidate.label().to_lowercase().contains(&query)
            {
                return Some(IconSpec::builtin(candidate));
            }
        }
        if flowlist_core::model::icon::is_single_emoji(&raw_query) {
            return Some(IconSpec::Emoji(raw_query));
        }
        for item in super::emoji::ALL {
            if item.name.to_lowercase().contains(&query) || item.keywords.contains(&query) {
                return Some(IconSpec::Emoji(item.glyph.to_string()));
            }
        }
        None
    }

    pub(super) fn close_icon_picker(&mut self, cx: &mut Context<Self>) {
        match &mut self.modal {
            Some(Modal::Perspective { form }) => form.icon_open = false,
            Some(Modal::NewProject { icon_open, .. }) => *icon_open = false,
            Some(Modal::IconPicker { .. }) => {
                self.close_modal(cx);
                return;
            }
            _ => {}
        }
        cx.notify();
    }

    /// The perspective editor is a small settings sheet rather than a row of
    /// cycling chips: every condition has its own labelled row and opens a menu
    /// of every value, so choosing one is a jump instead of a lap.
    /// Record where a control painted so a GUI probe can click it without
    /// guessing at pixels.
    pub(super) fn view_probe(
        &self,
        key: String,
    ) -> impl Fn(Vec<Bounds<gpui::Pixels>>, &mut Window, &mut gpui::App) + 'static {
        let boxes = self.view_boxes.clone();
        move |bounds, _, _| {
            let Some(bounds) = bounds.first() else {
                return;
            };
            boxes.borrow_mut().insert(
                key.clone(),
                [
                    f32::from(bounds.origin.x),
                    f32::from(bounds.origin.y),
                    f32::from(bounds.size.width),
                    f32::from(bounds.size.height),
                ],
            );
        }
    }

    /// One labelled menu button in the perspective editor. The value reads like
    /// a field and the chevron says it opens a list rather than cycling.
    fn perspective_select(
        &self,
        field: ViewField,
        value: String,
        active: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let key = field.key().to_string();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .min_w_0()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(field.label()),
            )
            .child(
                div().on_children_prepainted(self.view_probe(key)).child(
                    div()
                        .id(super::sid(format!("modal-{}", field.key())))
                        .h(px(28.))
                        .px_2()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .rounded_md()
                        .border_1()
                        .border_color(if active { theme.accent } else { theme.border })
                        .bg(if active { theme.selection } else { theme.field })
                        .text_sm()
                        .text_color(if active { theme.accent } else { theme.text })
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(value),
                        )
                        .child(icons::icon(
                            Icon::ChevronDown,
                            11.0,
                            if active {
                                theme.accent
                            } else {
                                theme.text_faint
                            },
                        ))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.toggle_view_menu(field, cx)),
                        ),
                ),
            )
    }

    fn presentation_select(
        &self,
        field: ViewField,
        label: &'static str,
        value: String,
        active: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let key = field.key().to_string();
        div()
            .flex()
            .items_center()
            .gap_3()
            .min_w_0()
            .child(
                div()
                    .w(px(150.))
                    .text_sm()
                    .text_color(theme.text)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .on_children_prepainted(self.view_probe(key))
                    .child(
                        div()
                            .id(super::sid(format!("modal-{}", field.key())))
                            .h(px(28.))
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .rounded_md()
                            .border_1()
                            .border_color(if active { theme.accent } else { theme.border })
                            .bg(if active { theme.selection } else { theme.field })
                            .text_sm()
                            .text_color(if active { theme.accent } else { theme.text })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(value),
                            )
                            .child(icons::icon(
                                Icon::ChevronDown,
                                11.0,
                                if active {
                                    theme.accent
                                } else {
                                    theme.text_faint
                                },
                            ))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.toggle_view_menu(field, cx)),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn view_choices(&self, field: ViewField) -> Vec<ViewChoice> {
        let db = self.store.db();
        match field {
            ViewField::Project => {
                let mut projects: Vec<_> = db.projects.values().collect();
                projects.sort_by_cached_key(|project| project.name.to_lowercase());
                let mut choices = vec![ViewChoice::Project(None)];
                choices.extend(
                    projects
                        .into_iter()
                        .map(|project| ViewChoice::Project(Some(project.id.clone()))),
                );
                choices
            }
            ViewField::Tag => {
                let mut tags: Vec<_> = db.tags.values().collect();
                tags.sort_by_cached_key(|tag| tag.name.to_lowercase());
                let mut choices = vec![ViewChoice::Tag(None)];
                choices.extend(
                    tags.into_iter()
                        .map(|tag| ViewChoice::Tag(Some(tag.id.clone()))),
                );
                choices
            }
            ViewField::Status => [
                TaskStatus::Any,
                TaskStatus::Available,
                TaskStatus::Blocked,
                TaskStatus::Deferred,
                TaskStatus::Completed,
            ]
            .into_iter()
            .map(ViewChoice::Status)
            .collect(),
            ViewField::Due => [
                super::perspective::DueChoice::Any,
                super::perspective::DueChoice::Overdue,
                super::perspective::DueChoice::Today,
                super::perspective::DueChoice::Tomorrow,
                super::perspective::DueChoice::Next7Days,
                super::perspective::DueChoice::Next30Days,
                super::perspective::DueChoice::Later,
                super::perspective::DueChoice::NoDate,
            ]
            .into_iter()
            .map(ViewChoice::Due)
            .collect(),
            ViewField::Planned => [
                super::perspective::DueChoice::Any,
                super::perspective::DueChoice::Overdue,
                super::perspective::DueChoice::Today,
                super::perspective::DueChoice::Tomorrow,
                super::perspective::DueChoice::Next7Days,
                super::perspective::DueChoice::Next30Days,
                super::perspective::DueChoice::Later,
                super::perspective::DueChoice::NoDate,
            ]
            .into_iter()
            .map(ViewChoice::Planned)
            .collect(),
            ViewField::Fullscreen => [None, Some(true), Some(false)]
                .into_iter()
                .map(ViewChoice::Fullscreen)
                .collect(),
            ViewField::Defer => [
                super::perspective::DeferChoice::Any,
                super::perspective::DeferChoice::Today,
                super::perspective::DeferChoice::Tomorrow,
                super::perspective::DeferChoice::Next7Days,
                super::perspective::DeferChoice::Next30Days,
                super::perspective::DeferChoice::NoDate,
            ]
            .into_iter()
            .map(ViewChoice::Defer)
            .collect(),
            ViewField::Group => [
                GroupBy::None,
                GroupBy::Project,
                GroupBy::Folder,
                GroupBy::Tag,
                GroupBy::DueDate,
                GroupBy::DeferDate,
                GroupBy::PlannedDate,
                GroupBy::CompletedDate,
                GroupBy::DroppedDate,
                GroupBy::AddedDate,
                GroupBy::ChangedDate,
                GroupBy::NextReview,
                GroupBy::TagsCombined,
                GroupBy::Flagged,
                GroupBy::Estimate,
            ]
            .into_iter()
            .map(ViewChoice::Group)
            .collect(),
            ViewField::Sort => [
                SortBy::Manual,
                SortBy::Due,
                SortBy::Defer,
                SortBy::Planned,
                SortBy::Name,
                SortBy::Priority,
                SortBy::Flagged,
                SortBy::Estimate,
                SortBy::Created,
                SortBy::CompletedAt,
                SortBy::DueFlagged,
                SortBy::Tag,
                SortBy::AddedDate,
                SortBy::ChangedDate,
                SortBy::DroppedDate,
                SortBy::NextReview,
                SortBy::LatestStart,
                SortBy::Urgency,
            ]
            .into_iter()
            .map(ViewChoice::Sort)
            .collect(),
            ViewField::ProjectGroup => [
                GroupBy::None,
                GroupBy::Project,
                GroupBy::Folder,
                GroupBy::DueDate,
                GroupBy::DeferDate,
                GroupBy::PlannedDate,
                GroupBy::NextReview,
                GroupBy::AddedDate,
                GroupBy::ChangedDate,
            ]
            .into_iter()
            .map(ViewChoice::ProjectGroup)
            .collect(),
            ViewField::ProjectSort => [
                SortBy::Manual,
                SortBy::Name,
                SortBy::Due,
                SortBy::Defer,
                SortBy::Planned,
                SortBy::NextReview,
                SortBy::Created,
                SortBy::AddedDate,
                SortBy::ChangedDate,
            ]
            .into_iter()
            .map(ViewChoice::ProjectSort)
            .collect(),
        }
    }

    fn view_choice_label(&self, choice: &ViewChoice) -> String {
        match choice {
            ViewChoice::Project(None) => "Any".to_string(),
            ViewChoice::Project(Some(id)) => self.store.db().project_path(id),
            ViewChoice::Tag(None) => "Any".to_string(),
            ViewChoice::Tag(Some(id)) => self
                .store
                .db()
                .tags
                .get(id)
                .map(|tag| tag.name.clone())
                .unwrap_or_else(|| "Unknown tag".to_string()),
            ViewChoice::Status(status) => match status {
                TaskStatus::Any => "Any",
                TaskStatus::Available => "Available",
                TaskStatus::Blocked => "Blocked",
                TaskStatus::Deferred => "Deferred",
                TaskStatus::Completed => "Completed",
            }
            .to_string(),
            ViewChoice::Due(choice) => choice.label().to_string(),
            ViewChoice::Planned(choice) => choice.label().to_string(),
            ViewChoice::Defer(choice) => choice.label().to_string(),
            ViewChoice::Fullscreen(None) => "Any".to_string(),
            ViewChoice::Fullscreen(Some(true)) => "Has full-screen reminder".to_string(),
            ViewChoice::Fullscreen(Some(false)) => "No full-screen reminder".to_string(),
            ViewChoice::Group(group) => super::group_label(Some(*group)).to_string(),
            ViewChoice::Sort(sort) => super::sort_label(Some(*sort)).to_string(),
            ViewChoice::ProjectGroup(group) => super::group_label(Some(*group)).to_string(),
            ViewChoice::ProjectSort(sort) => super::sort_label(Some(*sort)).to_string(),
        }
    }

    fn view_choice_selected(&self, form: &PerspectiveForm, choice: &ViewChoice) -> bool {
        match choice {
            ViewChoice::Project(None) => form.projects.is_empty(),
            ViewChoice::Project(Some(id)) => form.projects.contains(id),
            ViewChoice::Tag(None) => form.tags.is_empty(),
            ViewChoice::Tag(Some(id)) => form.tags.contains(id),
            ViewChoice::Status(status) => form.status == *status,
            ViewChoice::Due(choice) => {
                (*choice == DueChoice::Any && form.dues.is_empty()) || form.dues.contains(choice)
            }
            ViewChoice::Planned(choice) => {
                (*choice == DueChoice::Any && form.planned.is_empty())
                    || form.planned.contains(choice)
            }
            ViewChoice::Defer(choice) => {
                (*choice == DeferChoice::Any && form.defers.is_empty())
                    || form.defers.contains(choice)
            }
            ViewChoice::Fullscreen(value) => form.fullscreen == *value,
            ViewChoice::Group(group) => form.group == *group,
            ViewChoice::Sort(sort) => form.sort == *sort,
            ViewChoice::ProjectGroup(group) => form.project_group == *group,
            ViewChoice::ProjectSort(sort) => form.project_sort == *sort,
        }
    }

    fn toggle_view_menu(&mut self, field: ViewField, cx: &mut Context<Self>) {
        if self.view_menu == Some(field) {
            self.view_menu = None;
        } else {
            let cursor = {
                let Some(Modal::Perspective { form }) = &self.modal else {
                    return;
                };
                self.view_choices(field)
                    .iter()
                    .position(|choice| self.view_choice_selected(form, choice))
                    .unwrap_or(0)
            };
            self.view_menu = Some(field);
            self.view_menu_cursor = cursor;
            self.view_menu_scroll.set_offset(point(px(0.), px(0.)));
        }
        cx.notify();
    }

    pub(super) fn choose_view_choice(&mut self, choice: ViewChoice, cx: &mut Context<Self>) {
        let multi = matches!(
            choice,
            ViewChoice::Project(_)
                | ViewChoice::Tag(_)
                | ViewChoice::Due(_)
                | ViewChoice::Planned(_)
                | ViewChoice::Defer(_)
        );
        if let Some(Modal::Perspective { form }) = &mut self.modal {
            match choice {
                ViewChoice::Project(id) => form.toggle_project(id),
                ViewChoice::Tag(id) => form.toggle_tag(id),
                ViewChoice::Status(status) => form.status = status,
                ViewChoice::Due(choice) => form.toggle_due(choice),
                ViewChoice::Planned(choice) => form.toggle_planned(choice),
                ViewChoice::Defer(choice) => form.toggle_defer(choice),
                ViewChoice::Fullscreen(value) => form.fullscreen = value,
                ViewChoice::Group(group) => form.group = group,
                ViewChoice::Sort(sort) => form.sort = sort,
                ViewChoice::ProjectGroup(group) => form.project_group = group,
                ViewChoice::ProjectSort(sort) => form.project_sort = sort,
            }
        }
        if !multi {
            self.view_menu = None;
        }
        cx.notify();
    }

    fn render_view_menu(&self, field: ViewField, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some(Modal::Perspective { form }) = &self.modal else {
            return div().into_any_element();
        };
        let choices = self.view_choices(field);
        let mut menu = div()
            .id("view-menu")
            .min_w(px(220.))
            .max_w(px(320.))
            .max_h(px(300.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg)
            .shadow_lg()
            .overflow_y_scroll()
            .track_scroll(&self.view_menu_scroll);
        for (index, choice) in choices.iter().enumerate() {
            let selected = self.view_choice_selected(form, choice);
            let cursor = self.view_menu_cursor == index;
            let label = self.view_choice_label(choice);
            let slug = choice.slug();
            let option_key = format!("option:{}:{slug}", field.key());
            let captured = choice.clone();
            menu = menu.child(
                div()
                    .on_children_prepainted(self.view_probe(option_key))
                    .child(
                        div()
                            .id(super::sid(format!("view-option:{}:{slug}", field.key())))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .text_xs()
                            .text_color(if selected {
                                theme.accent
                            } else {
                                theme.text_dim
                            })
                            .bg(if selected {
                                theme.selection
                            } else if cursor {
                                theme.hover
                            } else {
                                theme.clear
                            })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(label),
                            )
                            .child(if field.is_multi() {
                                view_checkbox(theme, selected).into_any_element()
                            } else if selected {
                                icons::icon(Icon::Check, 11.0, theme.accent).into_any_element()
                            } else {
                                div().w(px(11.)).into_any_element()
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.choose_view_choice(captured.clone(), cx);
                            })),
                    ),
            );
        }
        menu.into_any_element()
    }

    /// The root-layer menu for the open perspective select. It paints after the
    /// sheet so a project or tag list can extend past the card without being
    /// clipped by the scrolling body.
    pub(super) fn render_view_menu_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let field = self.view_menu?;
        let (x, y) = {
            let boxes = self.view_boxes.borrow();
            let [x, y, width, height] = *boxes.get(field.key())?;
            let anchor = Bounds {
                origin: point(px(x), px(y)),
                size: size(px(width), px(height)),
            };
            let count = self.view_choices(field).len() as f32;
            let menu_height = (count * 25.0 + 10.0).min(300.0);
            super::menu_position(
                anchor,
                self.window_size.unwrap_or((1254.0, 1404.0)),
                240.0,
                menu_height,
            )
        };
        Some(
            div()
                .id("view-menu-layer")
                .absolute()
                .occlude()
                .left(px(x))
                .top(px(y))
                .child(self.render_view_menu(field, cx))
                .into_any_element(),
        )
    }

    fn settings_align_row(
        &self,
        title: &'static str,
        probe: &'static str,
        current: flowlist_core::model::ColumnAlign,
        header: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let open = self.settings_align_menu == Some(header);
        let name = match current {
            flowlist_core::model::ColumnAlign::Left => "Left",
            flowlist_core::model::ColumnAlign::Center => "Centre",
            flowlist_core::model::ColumnAlign::Right => "Right",
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(div().text_sm().child(title))
            .child(
                div()
                    .on_children_prepainted(self.theme_probe(probe.to_string()))
                    .child(
                        div()
                            .id(super::sid(probe))
                            .w(px(150.))
                            .h(px(26.))
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .rounded_md()
                            .border_1()
                            .border_color(if open { theme.accent } else { theme.border })
                            .bg(if open { theme.selection } else { theme.field })
                            .text_sm()
                            .text_color(if open { theme.accent } else { theme.text })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child(name)
                            .child(icons::icon(Icon::ChevronDown, 11.0, theme.text_faint))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings_align_menu =
                                    if this.settings_align_menu == Some(header) {
                                        None
                                    } else {
                                        Some(header)
                                    };
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    /// The Nearby map provider dropdown, painted as a root layer so it floats
    /// above the Settings cards.
    pub(super) fn render_settings_map_provider_menu_layer(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.settings_provider_menu_open {
            return None;
        }
        let current = match &self.modal {
            Some(Modal::Settings {
                section: SettingsSection::Nearby,
                map_provider,
                ..
            }) => *map_provider,
            _ => return None,
        };
        let anchor = {
            let boxes = self.theme_boxes.borrow();
            let [x, y, width, height] = *boxes.get("settings-map-provider")?;
            Bounds {
                origin: point(px(x), px(y)),
                size: size(px(width), px(height)),
            }
        };
        let (x, y) = super::menu_position(
            anchor,
            self.window_size.unwrap_or((1254.0, 1404.0)),
            180.0,
            106.0,
        );
        let theme = self.theme;
        let mut menu = div()
            .id("settings-map-provider-menu")
            .absolute()
            .occlude()
            .left(px(x))
            .top(px(y))
            .w(px(180.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.raised)
            .shadow_lg();
        for provider in flowlist_core::model::MapProvider::ALL {
            let active = current == provider;
            menu = menu.child(
                div()
                    .id(super::sid(format!(
                        "settings-map-provider-{}",
                        provider.slug()
                    )))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .text_sm()
                    .text_color(if active { theme.accent } else { theme.text_dim })
                    .bg(if active { theme.selection } else { theme.clear })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(provider.label())
                    .when(active, |this| {
                        this.child(icons::icon(Icon::Check, 11.0, theme.accent))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let changed = if let Some(Modal::Settings {
                            map_provider,
                            api_key,
                            ..
                        }) = &mut this.modal
                        {
                            let changed = *map_provider != provider;
                            if changed {
                                *map_provider = provider;
                                api_key.clear();
                            }
                            changed
                        } else {
                            false
                        };
                        if changed {
                            this.nearby_key_feedback = None;
                        }
                        this.settings_provider_menu_open = false;
                        cx.notify();
                    })),
            );
        }
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("settings-map-provider-scrim")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude()
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings_provider_menu_open = false;
                                cx.notify();
                            }),
                        ),
                )
                .child(menu)
                .into_any_element(),
        )
    }

    /// The Forecast tag picker: choose any existing tag path or clear the
    /// setting without typing. A root layer like the other Settings menus.
    pub(super) fn render_settings_forecast_tag_menu_layer(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.settings_forecast_tag_menu_open {
            return None;
        }
        if !matches!(
            &self.modal,
            Some(Modal::Settings {
                section: SettingsSection::Workflow,
                ..
            })
        ) {
            return None;
        }
        let anchor = {
            let boxes = self.theme_boxes.borrow();
            let [x, y, width, height] = *boxes.get("settings-forecast-tag-pick")?;
            Bounds {
                origin: point(px(x), px(y)),
                size: size(px(width), px(height)),
            }
        };
        let db = self.store.db();
        let mut tags: Vec<String> = db.tags.keys().map(|id| db.tag_path(id)).collect();
        tags.sort_by_key(|path| path.to_lowercase());
        tags.dedup();
        let current = match &self.modal {
            Some(Modal::Settings { forecast_tag, .. }) => forecast_tag.text().trim().to_string(),
            _ => String::new(),
        };
        let theme = self.theme;
        let rows = tags.len() + 1;
        let height = (rows as f32 * 30.0 + 16.0).min(320.0);
        let (x, y) = super::menu_position(
            anchor,
            self.window_size.unwrap_or((1254.0, 1404.0)),
            240.0,
            height,
        );
        let mut menu = div()
            .id("settings-forecast-tag-menu")
            .w(px(240.))
            .max_h(px(320.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg)
            .shadow_lg();
        let mut entry = |index: Option<usize>, label: String, value: String, active: bool| {
            let probe_key = match index {
                Some(index) => format!("settings-forecast-tag-option-{index}"),
                None => "settings-forecast-tag-option-none".to_string(),
            };
            let row_id = probe_key.clone();
            div()
                .on_children_prepainted(self.theme_probe(probe_key))
                .child(
                    div()
                        .id(super::sid(&format!("{row_id}-row")))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .text_sm()
                        .text_color(if active { theme.accent } else { theme.text })
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover))
                        .child(label)
                        .when(active, |this| {
                            this.child(icons::icon(Icon::Check, 11.0, theme.accent))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(Modal::Settings { forecast_tag, .. }) = &mut this.modal {
                                forecast_tag.set(value.clone());
                            }
                            this.settings_forecast_tag_menu_open = false;
                            cx.notify();
                        })),
                )
        };
        menu = menu.child(entry(
            None,
            "No forecast tag".to_string(),
            String::new(),
            current.is_empty(),
        ));
        for (index, path) in tags.iter().enumerate() {
            menu = menu.child(entry(
                Some(index),
                path.clone(),
                path.clone(),
                current == *path,
            ));
        }
        Some(
            div()
                .id("settings-forecast-tag-scrim")
                .absolute()
                .left_0()
                .top_0()
                .size_full()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings_forecast_tag_menu_open = false;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(menu),
                )
                .into_any_element(),
        )
    }

    /// The alignment dropdown is a root layer, like the layout menu, so it
    /// floats over the card instead of pushing the rest of Settings down.
    pub(super) fn render_settings_align_menu_layer(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let header = self.settings_align_menu?;
        let Some(Modal::Settings {
            section: SettingsSection::Appearance,
            header_align,
            value_align,
            ..
        }) = &self.modal
        else {
            return None;
        };
        let probe = if header {
            "settings-align-header"
        } else {
            "settings-align-value"
        };
        let anchor = {
            let boxes = self.theme_boxes.borrow();
            let [x, y, width, height] = *boxes.get(probe)?;
            Bounds {
                origin: point(px(x), px(y)),
                size: size(px(width), px(height)),
            }
        };
        let (x, y) = super::menu_position(
            anchor,
            self.window_size.unwrap_or((1254.0, 1404.0)),
            150.0,
            96.0,
        );
        let theme = self.theme;
        let current = if header { *header_align } else { *value_align };
        let mut menu = div()
            .id("settings-align-menu")
            .w(px(150.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg)
            .shadow_lg();
        for align in [
            flowlist_core::model::ColumnAlign::Left,
            flowlist_core::model::ColumnAlign::Center,
            flowlist_core::model::ColumnAlign::Right,
        ] {
            let active = current == align;
            let label = match align {
                flowlist_core::model::ColumnAlign::Left => "Left",
                flowlist_core::model::ColumnAlign::Center => "Centre",
                flowlist_core::model::ColumnAlign::Right => "Right",
            };
            menu = menu.child(
                div()
                    .on_children_prepainted(
                        self.theme_probe(format!("settings-align-{}", align.slug())),
                    )
                    .child(
                        div()
                            .id(super::sid(format!("settings-align-{}", align.slug())))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .text_sm()
                            .text_color(if active { theme.accent } else { theme.text })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child(label)
                            .when(active, |this| {
                                this.child(icons::icon(Icon::Check, 11.0, theme.accent))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Modal::Settings {
                                    header_align,
                                    value_align,
                                    ..
                                }) = &mut this.modal
                                {
                                    if header {
                                        *header_align = align;
                                    } else {
                                        *value_align = align;
                                    }
                                }
                                this.settings_align_menu = None;
                                cx.notify();
                            })),
                    ),
            );
        }
        Some(
            div()
                .id("settings-align-scrim")
                .absolute()
                .left_0()
                .top_0()
                .size_full()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings_align_menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(menu),
                )
                .into_any_element(),
        )
    }

    /// The cleanup-days picker. A root layer so the menu floats over the
    /// card, like the language and layout dropdowns.
    pub(super) fn render_settings_cleanup_days_menu_layer(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let projects = self.settings_cleanup_days_menu?;
        let Some(Modal::Settings {
            section: SettingsSection::Trash,
            ..
        }) = &self.modal
        else {
            return None;
        };
        let anchor = if projects {
            self.settings_cleanup_projects_anchor.get()?
        } else {
            self.settings_cleanup_tasks_anchor.get()?
        };
        let current = if projects {
            self.cleanup_projects_days
        } else {
            self.cleanup_tasks_days
        };
        let (x, y) = super::menu_position(
            anchor,
            self.window_size.unwrap_or((1254.0, 1404.0)),
            110.0,
            250.0,
        );
        let theme = self.theme;
        let mut menu = div()
            .id("settings-cleanup-days-menu")
            .absolute()
            .occlude()
            .left(px(x))
            .top(px(y))
            .w(px(110.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.raised)
            .shadow_lg();
        for days in [7u32, 14, 30, 60, 90, 180, 365] {
            let active = current == Some(days);
            menu = menu.child(
                div()
                    .id(super::sid(format!("cleanup-days-{days}")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .text_sm()
                    .text_color(if active { theme.accent } else { theme.text_dim })
                    .bg(if active { theme.selection } else { theme.clear })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(format!("{days} days"))
                    .when(active, |this| {
                        this.child(icons::icon(Icon::Check, 11.0, theme.accent))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if projects {
                            this.cleanup_projects_days = Some(days);
                        } else {
                            this.cleanup_tasks_days = Some(days);
                        }
                        this.save_session();
                        this.settings_cleanup_days_menu = None;
                        cx.notify();
                    })),
            );
        }
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("settings-cleanup-days-scrim")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude()
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings_cleanup_days_menu = None;
                                cx.notify();
                            }),
                        ),
                )
                .child(menu)
                .into_any_element(),
        )
    }

    /// The language dropdown is a root layer, like the layout dropdown, so
    /// it floats above the Settings cards instead of being painted under
    /// them. The scrim closes it on any outside click.
    pub(super) fn render_settings_language_menu_layer(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.settings_language_open {
            return None;
        }
        let Some(Modal::Settings {
            section: SettingsSection::Appearance,
            ..
        }) = &self.modal
        else {
            return None;
        };
        let anchor = self.settings_language_anchor.get()?;
        let (x, y) = super::menu_position(
            anchor,
            self.window_size.unwrap_or((1254.0, 1404.0)),
            220.0,
            92.0,
        );
        let theme = self.theme;
        let mut menu = div()
            .id("settings-language-menu")
            .absolute()
            .occlude()
            .left(px(x))
            .top(px(y))
            .w(px(220.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.raised)
            .shadow_lg();
        for language in Language::ALL {
            let active = self.language == language;
            menu = menu.child(
                div()
                    .id(super::sid(format!("settings-language-{}", language.slug())))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .text_sm()
                    .text_color(if active { theme.accent } else { theme.text_dim })
                    .bg(if active { theme.selection } else { theme.clear })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .when(active, |this| {
                        this.child(icons::icon(Icon::Check, 11.0, theme.accent))
                    })
                    .when(!active, |this| this.child(div().w(px(11.))))
                    .child(language.endonym())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.language = language;
                        this.save_session();
                        this.settings_language_open = false;
                        cx.notify();
                    })),
            );
        }
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("settings-language-scrim")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude()
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.settings_language_open = false;
                                cx.notify();
                            }),
                        ),
                )
                .child(menu)
                .into_any_element(),
        )
    }

    /// The default-layout dropdown is a root layer, so it floats over the
    /// card instead of expanding it and pushing the rest of Settings down.
    pub(super) fn render_settings_layout_menu_layer(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.settings_layout_menu_open {
            return None;
        }
        let Some(Modal::Settings {
            section: SettingsSection::Appearance,
            default_layout,
            ..
        }) = &self.modal
        else {
            return None;
        };
        let anchor = {
            let boxes = self.theme_boxes.borrow();
            let [x, y, width, height] = *boxes.get("settings-default-layout")?;
            Bounds {
                origin: point(px(x), px(y)),
                size: size(px(width), px(height)),
            }
        };
        let (x, y) = super::menu_position(
            anchor,
            self.window_size.unwrap_or((1254.0, 1404.0)),
            150.0,
            58.0,
        );
        let theme = self.theme;
        let current = *default_layout;
        let mut menu = div()
            .id("settings-layout-menu")
            .w(px(150.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg)
            .shadow_lg();
        for layout in [RowLayout::Fluid, RowLayout::Columns] {
            let active = current == layout;
            menu = menu.child(
                div()
                    .on_children_prepainted(
                        self.theme_probe(format!("settings-layout:{}", layout.slug())),
                    )
                    .child(
                        div()
                            .id(super::sid(format!("settings-layout-{}", layout.slug())))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .text_sm()
                            .text_color(if active { theme.accent } else { theme.text_dim })
                            .bg(if active { theme.selection } else { theme.clear })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child(match layout {
                                RowLayout::Fluid => "Fluid",
                                RowLayout::Columns => "Columns",
                            })
                            .when(active, |this| {
                                this.child(icons::icon(Icon::Check, 11.0, theme.accent))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Modal::Settings { default_layout, .. }) =
                                    &mut this.modal
                                {
                                    *default_layout = layout;
                                }
                                this.settings_layout_menu_open = false;
                                cx.notify();
                            })),
                    ),
            );
        }
        Some(
            div()
                .id("settings-layout-scrim")
                .absolute()
                .left_0()
                .top_0()
                .size_full()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings_layout_menu_open = false;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(menu),
                )
                .into_any_element(),
        )
    }

    /// The Focus sidebar visibility dropdown, painted as a root layer so it
    /// floats above the Settings cards.
    pub(super) fn render_settings_focus_sidebar_menu_layer(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.settings_focus_sidebar_menu_open {
            return None;
        }
        let Some(Modal::Settings {
            section: SettingsSection::Workflow,
            focus_sidebar,
            ..
        }) = &self.modal
        else {
            return None;
        };
        let anchor = {
            let boxes = self.theme_boxes.borrow();
            let [x, y, width, height] = *boxes.get("settings-focus-sidebar")?;
            Bounds {
                origin: point(px(x), px(y)),
                size: size(px(width), px(height)),
            }
        };
        let (x, y) = super::menu_position(
            anchor,
            self.window_size.unwrap_or((1254.0, 1404.0)),
            150.0,
            70.0,
        );
        let theme = self.theme;
        let current = *focus_sidebar;
        let mut menu = div()
            .id("settings-focus-sidebar-menu")
            .w(px(150.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg)
            .shadow_lg();
        for mode in [FocusSidebar::GreyOut, FocusSidebar::Hide] {
            let active = current == mode;
            menu = menu.child(
                div()
                    .on_children_prepainted(
                        self.theme_probe(format!("focus-sidebar:{}", mode.slug())),
                    )
                    .child(
                        div()
                            .id(super::sid(format!("focus-sidebar-{}", mode.slug())))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .text_sm()
                            .text_color(if active { theme.accent } else { theme.text_dim })
                            .bg(if active { theme.selection } else { theme.clear })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child(mode.label())
                            .when(active, |this| {
                                this.child(icons::icon(Icon::Check, 11.0, theme.accent))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Modal::Settings { focus_sidebar, .. }) = &mut this.modal
                                {
                                    *focus_sidebar = mode;
                                }
                                this.settings_focus_sidebar_menu_open = false;
                                cx.notify();
                            })),
                    ),
            );
        }
        Some(
            div()
                .id("settings-focus-sidebar-scrim")
                .absolute()
                .left_0()
                .top_0()
                .size_full()
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.settings_focus_sidebar_menu_open = false;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(menu),
                )
                .into_any_element(),
        )
    }

    fn render_perspective_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let Some(Modal::Perspective { form }) = &self.modal else {
            return div();
        };
        let form = form.clone();
        let db = self.store.db();
        let icon = form.icon.clone();
        let icon_open = form.icon_open;
        let display_icon = icon.clone().unwrap_or_else(|| {
            IconSpec::builtin(if form.pinned {
                ProjectIcon::Pin
            } else {
                ProjectIcon::Project
            })
        });
        let icon_label = match &icon {
            Some(spec @ IconSpec::Builtin(_)) => spec.label(),
            Some(IconSpec::Emoji(_)) => String::new(),
            None => if form.pinned { "Pin" } else { "Default" }.to_string(),
        };
        let has_icon_label = !icon_label.is_empty();
        let heading = |text: &'static str| {
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_faint)
                .child(text)
        };

        let icon_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("perspective-icon-row".to_string()))
                    .id("modal-perspective-icon")
                    .relative()
                    .w(px(32.))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(2.))
                    .border_1()
                    .border_color(if icon_open {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .bg(if icon_open {
                        theme.selection
                    } else {
                        theme.field
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(widgets::icon_spec(&display_icon, 16.0, theme.text_dim))
                    .child(
                        div()
                            .absolute()
                            .bottom(px(1.))
                            .right(px(1.))
                            .child(icons::icon(Icon::ChevronDown, 8.0, theme.text_faint)),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            form.icon_open = !form.icon_open;
                            if form.icon_open {
                                this.modal_focus = 5;
                            }
                        }
                        cx.notify();
                    })),
            )
            .when(has_icon_label, |this| {
                this.child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(icon_label),
                )
            });

        let mut tabs = div()
            .id("modal-perspective-tabs")
            .flex()
            .items_center()
            .gap_1()
            .p_1()
            .rounded_md()
            .bg(theme.field)
            .border_1()
            .border_color(theme.border_soft);
        for tab in [PerspectiveTab::Simple, PerspectiveTab::Comprehensive] {
            let active = form.tab == tab;
            let slug = match tab {
                PerspectiveTab::Simple => "simple",
                PerspectiveTab::Comprehensive => "comprehensive",
            };
            tabs = tabs.child(
                div()
                    .on_children_prepainted(self.view_probe(format!("perspective-tab:{slug}")))
                    .id(super::sid(format!("perspective-tab:{slug}")))
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .text_xs()
                    .text_color(if active { theme.accent } else { theme.text_dim })
                    .bg(if active { theme.raised } else { theme.clear })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(tab.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            form.set_tab(tab);
                            this.view_menu = None;
                            this.date_picker = None;
                            this.date_picker_time = None;
                            this.date_picker_step = super::DatePickerStep::Calendar;
                            this.modal_focus = 0;
                        }
                        cx.notify();
                    })),
            );
        }

        let content = match form.tab {
            PerspectiveTab::Simple => self
                .render_simple_perspective_controls(cx)
                .into_any_element(),
            PerspectiveTab::Comprehensive => self
                .render_comprehensive_perspective_controls(cx)
                .into_any_element(),
        };

        let layout_row = div()
            .flex()
            .items_start()
            .gap_2()
            .child(div().flex_1().min_w_0().child(self.perspective_select(
                ViewField::Group,
                form.group_label().to_string(),
                form.group != GroupBy::None,
                cx,
            )))
            .child(div().flex_1().min_w_0().child(self.perspective_select(
                ViewField::Sort,
                form.sort_label().to_string(),
                false,
                cx,
            )));

        let preview = query::run_projects(
            db,
            &form.filter(),
            form.sort,
            form.group,
            form.project_group,
            form.project_sort,
            form.show_completed,
            now(),
        );
        let matches = preview
            .iter()
            .map(|group| group.rows.len() + group.projects.len())
            .sum::<usize>();
        let extra = form.extra_condition_count();
        let summary = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.field)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(icons::icon(Icon::Perspective, 13.0, theme.text_faint))
                    .child(div().text_sm().text_color(theme.text).child(format!(
                        "{matches} {} match",
                        if matches == 1 { "item" } else { "items" }
                    )))
                    .when(extra > 0, |this| {
                        this.child(div().text_xs().text_color(theme.text_faint).child(format!(
                            "· {extra} advanced condition{} kept",
                            if extra == 1 { "" } else { "s" }
                        )))
                    }),
            )
            .when(form.has_filters(), |this| {
                this.child(
                    div()
                        .on_children_prepainted(self.view_probe("clear".to_string()))
                        .child(
                            div()
                                .id("modal-clear-filters")
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(theme.accent)
                                .cursor_pointer()
                                .hover(|style| style.text_color(theme.text))
                                .child("Clear filters")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Perspective { form }) = &mut this.modal {
                                        form.clear_filters();
                                    }
                                    cx.notify();
                                })),
                        ),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(icon_row)
                    .child(tabs),
            )
            .when(icon_open, |this| {
                this.child(self.render_icon_picker_card(
                    IconTarget::Perspective,
                    5,
                    form.icon.as_ref(),
                    form.icon_tab,
                    cx,
                ))
            })
            .child(widgets::divider(theme))
            .child(content)
            .child(widgets::divider(theme))
            .child(heading("PRESENTATION"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(150.))
                            .text_sm()
                            .text_color(theme.text)
                            .child("Group and sort:"),
                    )
                    .child(
                        div()
                            .h(px(28.))
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .rounded_md()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.field)
                            .text_sm()
                            .text_color(theme.text)
                            .child("Individual Actions"),
                    ),
            )
            .child(self.presentation_select(
                ViewField::Group,
                "Group actions by:",
                form.group_label().to_string(),
                form.group != GroupBy::None,
                cx,
            ))
            .child(self.presentation_select(
                ViewField::Sort,
                "Sort actions by:",
                form.sort_label().to_string(),
                false,
                cx,
            ))
            .child(self.presentation_select(
                ViewField::ProjectGroup,
                "Group projects by:",
                form.project_group_label().to_string(),
                form.project_group != GroupBy::None,
                cx,
            ))
            .child(self.presentation_select(
                ViewField::ProjectSort,
                "Sort projects by:",
                form.project_sort_label().to_string(),
                false,
                cx,
            ))
            .child(widgets::divider(theme))
            .child(summary)
            .when(
                form.tab == PerspectiveTab::Comprehensive
                    && matches == 0
                    && form.has_filters()
                    && form.filter().has_none_conflict(),
                |this| {
                    this.child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(theme.warning)
                            .child("No matches. Check for a rule and its None counterpart."),
                    )
                },
            )
    }

    fn render_simple_perspective_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let Some(Modal::Perspective { form }) = &self.modal else {
            return div();
        };
        let form = form.clone();
        let db = self.store.db();
        let icon = form.icon.clone();
        let icon_open = form.icon_open;
        let display_icon = icon.clone().unwrap_or_else(|| {
            IconSpec::builtin(if form.pinned {
                ProjectIcon::Pin
            } else {
                ProjectIcon::Project
            })
        });
        let icon_label = match &icon {
            Some(spec @ IconSpec::Builtin(_)) => spec.label(),
            Some(IconSpec::Emoji(_)) => String::new(),
            None => if form.pinned { "Pin" } else { "Default" }.to_string(),
        };
        let has_icon_label = !icon_label.is_empty();
        let project_label = match form.projects.len() {
            0 => "Any".to_string(),
            1 => db.project_path(form.projects.first().expect("length checked")),
            count => format!("{count} projects"),
        };
        let tag_label = match form.tags.len() {
            0 => "Any".to_string(),
            1 => form
                .tags
                .first()
                .and_then(|id| db.tags.get(id))
                .map(|tag| format!("#{}", tag.name))
                .unwrap_or_else(|| "Any".to_string()),
            count => format!("{count} tags"),
        };
        let due_label = match form.dues.len() {
            0 => "Any".to_string(),
            1 => form
                .dues
                .first()
                .expect("length checked")
                .label()
                .to_string(),
            count => format!("{count} date filters"),
        };
        let planned_label = match form.planned.len() {
            0 => "Any".to_string(),
            1 => form
                .planned
                .first()
                .expect("length checked")
                .label()
                .to_string(),
            count => format!("{count} planned filters"),
        };
        let defer_label = match form.defers.len() {
            0 => "Any".to_string(),
            1 => form
                .defers
                .first()
                .expect("length checked")
                .label()
                .to_string(),
            count => format!("{count} defer filters"),
        };
        let fullscreen_label = match form.fullscreen {
            None => "Any".to_string(),
            Some(true) => "Has full-screen reminder".to_string(),
            Some(false) => "No full-screen reminder".to_string(),
        };
        let extra = form.extra_condition_count();
        // A live count turns the sheet into a preview: every change shows how
        // many tasks the saved view would list.
        let preview = query::run(
            db,
            &form.filter(),
            form.sort,
            form.group,
            form.show_completed,
            now(),
        );
        let matches = preview.iter().map(|group| group.rows.len()).sum::<usize>();

        let toggle = |label: &'static str, active: bool, id: &'static str| {
            div()
                .on_children_prepainted(self.view_probe(id.to_string()))
                .id(id)
                .child(widgets::toggle_chip(theme, label, active))
        };
        let toggles = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("modal-inbox".to_string()))
                    .id("modal-inbox-wrap")
                    .child(toggle("Inbox only", form.inbox_only, "modal-inbox"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            form.toggle_inbox();
                        }
                        cx.notify();
                    })),
            )
            .child(
                toggle("Flagged only", form.flagged_only, "modal-flagged").on_click(cx.listener(
                    |this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            form.flagged_only = !form.flagged_only;
                        }
                        cx.notify();
                    },
                )),
            )
            .child(
                toggle("Completed", form.show_completed, "modal-completed")
                    .flow_tip(self, cx, theme, "Include completed tasks")
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            form.show_completed = !form.show_completed;
                        }
                        cx.notify();
                    })),
            );

        let priority_toggles = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("Priority"),
            )
            .children(Priority::ALL.iter().map(|priority| {
                let active = form.priorities.contains(priority);
                div()
                    .id(gpui::ElementId::Name(
                        format!("modal-priority-{}", priority.slug()).into(),
                    ))
                    .child(widgets::toggle_chip(theme, priority.label(), active))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            form.toggle_priority(*priority);
                        }
                        cx.notify();
                    }))
            }));

        let icon_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().text_xs().text_color(theme.text_faint).child("Icon"))
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("perspective-icon-row".to_string()))
                    .id("modal-perspective-icon")
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(if icon_open {
                        theme.accent
                    } else {
                        theme.border_soft
                    })
                    .bg(if icon_open {
                        theme.selection
                    } else {
                        theme.clear
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(widgets::icon_spec(&display_icon, 14.0, theme.text_dim))
                    .when(has_icon_label, |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child(icon_label),
                        )
                    })
                    .child(icons::icon(Icon::ChevronDown, 10.0, theme.text_faint))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            form.icon_open = !form.icon_open;
                            if form.icon_open {
                                this.modal_focus = 5;
                            }
                        }
                        cx.notify();
                    })),
            );
        let project_tag_row = div()
            .flex()
            .items_start()
            .gap_2()
            .child(div().flex_1().min_w_0().child(self.perspective_select(
                ViewField::Project,
                project_label,
                !form.projects.is_empty(),
                cx,
            )))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(self.perspective_select(
                        ViewField::Tag,
                        tag_label,
                        !form.tags.is_empty(),
                        cx,
                    ))
                    .when(!form.tags.is_empty(), |this| {
                        this.child(
                            div()
                                .id("modal-tag-children")
                                .flex()
                                .flow_tip(self, cx, theme, "Match tasks tagged with a child tag")
                                .child(widgets::toggle_chip(theme, "Child tags", form.tag_children))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Perspective { form }) = &mut this.modal {
                                        form.tag_children = !form.tag_children;
                                    }
                                    cx.notify();
                                })),
                        )
                    }),
            );

        let windows_row = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(self.perspective_select(
                        ViewField::Status,
                        form.status_label().to_string(),
                        form.status != TaskStatus::Any,
                        cx,
                    )))
                    .child(div().flex_1().min_w_0().child(self.perspective_select(
                        ViewField::Due,
                        due_label,
                        !form.dues.is_empty(),
                        cx,
                    ))),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(self.perspective_select(
                        ViewField::Planned,
                        planned_label,
                        !form.planned.is_empty(),
                        cx,
                    )))
                    .child(div().flex_1().min_w_0().child(self.perspective_select(
                        ViewField::Defer,
                        defer_label,
                        !form.defers.is_empty(),
                        cx,
                    ))),
            );

        let fullscreen_row =
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(div().flex_1().min_w_0().child(self.perspective_select(
                    ViewField::Fullscreen,
                    fullscreen_label,
                    form.fullscreen.is_some(),
                    cx,
                )));

        let layout_row = div()
            .flex()
            .items_start()
            .gap_2()
            .child(div().flex_1().min_w_0().child(self.perspective_select(
                ViewField::Group,
                form.group_label().to_string(),
                form.group != GroupBy::None,
                cx,
            )))
            .child(div().flex_1().min_w_0().child(self.perspective_select(
                ViewField::Sort,
                form.sort_label().to_string(),
                false,
                cx,
            )));

        let heading = |text: &'static str| {
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_faint)
                .child(text)
        };
        let summary = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.field)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(icons::icon(Icon::Perspective, 13.0, theme.text_faint))
                    .child(div().text_sm().text_color(theme.text).child(format!(
                        "{matches} {} match",
                        if matches == 1 { "task" } else { "tasks" }
                    )))
                    .when(extra > 0, |this| {
                        this.child(div().text_xs().text_color(theme.text_faint).child(format!(
                            "· {extra} CLI condition{} kept",
                            if extra == 1 { "" } else { "s" }
                        )))
                    }),
            )
            .when(form.has_filters(), |this| {
                this.child(
                    div()
                        .on_children_prepainted(self.view_probe("clear".to_string()))
                        .child(
                            div()
                                .id("modal-clear-filters")
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(theme.accent)
                                .cursor_pointer()
                                .hover(|style| style.text_color(theme.text))
                                .child("Clear filters")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Perspective { form }) = &mut this.modal {
                                        form.clear_filters();
                                    }
                                    cx.notify();
                                })),
                        ),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.render_modal_field(2, cx))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.render_modal_field(3, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.render_modal_field(4, cx)),
                    ),
            )
            .child(heading("FILTERS"))
            .child(toggles)
            .child(priority_toggles)
            .child(project_tag_row)
            .child(windows_row)
            .child(fullscreen_row)
    }

    fn render_comprehensive_perspective_controls(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let Some(Modal::Perspective { form }) = &self.modal else {
            return div();
        };
        let form = form.clone();
        let db = self.store.db();
        let icon = form.icon.clone();
        let icon_open = form.icon_open;
        let display_icon = icon.clone().unwrap_or_else(|| {
            IconSpec::builtin(if form.pinned {
                ProjectIcon::Pin
            } else {
                ProjectIcon::Project
            })
        });
        let icon_label = match &icon {
            Some(spec @ IconSpec::Builtin(_)) => spec.label(),
            Some(IconSpec::Emoji(_)) => String::new(),
            None => if form.pinned { "Pin" } else { "Default" }.to_string(),
        };
        let has_icon_label = !icon_label.is_empty();
        let preview = query::run(
            db,
            &form.filter(),
            form.sort,
            form.group,
            form.show_completed,
            now(),
        );
        let matches = preview
            .iter()
            .map(|group| group.rows.len() + group.projects.len())
            .sum::<usize>();

        let icon_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().text_xs().text_color(theme.text_faint).child("Icon"))
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("perspective-icon-row".to_string()))
                    .id("modal-perspective-icon")
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(if icon_open {
                        theme.accent
                    } else {
                        theme.border_soft
                    })
                    .bg(if icon_open {
                        theme.selection
                    } else {
                        theme.clear
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(widgets::icon_spec(&display_icon, 14.0, theme.text_dim))
                    .when(has_icon_label, |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child(icon_label),
                        )
                    })
                    .child(icons::icon(Icon::ChevronDown, 10.0, theme.text_faint))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            form.icon_open = !form.icon_open;
                            if form.icon_open {
                                this.modal_focus = 5;
                            }
                        }
                        cx.notify();
                    })),
            );

        let heading = |text: &'static str| {
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_faint)
                .child(text)
        };

        let summary = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.field)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(icons::icon(Icon::Perspective, 13.0, theme.text_faint))
                    .child(div().text_sm().text_color(theme.text).child(format!(
                        "{matches} {} match",
                        if matches == 1 { "task" } else { "tasks" }
                    )))
                    .when(form.editing.is_some(), |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child("· editing a rule"),
                        )
                    }),
            )
            .when(form.has_filters(), |this| {
                this.child(
                    div()
                        .on_children_prepainted(self.view_probe("clear".to_string()))
                        .child(
                            div()
                                .id("modal-clear-filters")
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(theme.accent)
                                .cursor_pointer()
                                .hover(|style| style.text_color(theme.text))
                                .child("Clear filters")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Perspective { form }) = &mut this.modal {
                                        form.clear_filters();
                                    }
                                    cx.notify();
                                })),
                        ),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading("CONTENTS"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .p_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border_soft)
                    .bg(theme.field)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .children(self.render_rule_rows(&form.root, 0, None, true, cx)),
                    )
                    .child(
                        div()
                            .id("rule-add-bottom")
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(px(30.))
                            .pl(px(12.))
                            .pr_2()
                            .rounded_sm()
                            .text_sm()
                            .text_color(theme.text_faint)
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover).text_color(theme.text))
                            .child(icons::icon(Icon::Plus, 10.0, theme.text_faint))
                            .child("Add a new rule")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Modal::Perspective { form }) = &mut this.modal {
                                    form.add_menu = Some(form.root.id);
                                    form.add_after = None;
                                    form.editing = None;
                                    form.row_menu = None;
                                    this.rule_menu_scroll.set_offset(point(px(0.), px(0.)));
                                }
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_layout_select(
        &self,
        field: LayoutField,
        value: String,
        active: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let open = matches!(
            &self.modal,
            Some(Modal::Perspective { form }) if form.layout_menu == Some(field)
        );
        let key = match field {
            LayoutField::Group => "group",
            LayoutField::Sort => "sort",
        };
        let label = match field {
            LayoutField::Group => "Group by",
            LayoutField::Sort => "Sort by",
        };
        let mut card = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_xs().text_color(theme.text_faint).child(label))
            .child(
                div()
                    .id(super::sid(format!("layout-{key}")))
                    .h(px(28.))
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .rounded_md()
                    .border_1()
                    .border_color(if active || open {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .bg(if active || open {
                        theme.selection
                    } else {
                        theme.field
                    })
                    .text_sm()
                    .text_color(if active { theme.accent } else { theme.text })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(value),
                    )
                    .child(icons::icon(
                        Icon::ChevronDown,
                        11.0,
                        if active {
                            theme.accent
                        } else {
                            theme.text_faint
                        },
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            form.layout_menu = if form.layout_menu == Some(field) {
                                None
                            } else {
                                Some(field)
                            };
                        }
                        cx.notify();
                    })),
            );
        if open {
            let choices: Vec<(String, String)> = match field {
                LayoutField::Group => [
                    (GroupBy::None, "None"),
                    (GroupBy::Project, "Project"),
                    (GroupBy::Folder, "Folder"),
                    (GroupBy::Tag, "Tag"),
                    (GroupBy::DueDate, "Due"),
                    (GroupBy::DeferDate, "Defer"),
                    (GroupBy::PlannedDate, "Planned"),
                    (GroupBy::CompletedDate, "Completed"),
                    (GroupBy::DroppedDate, "Dropped"),
                    (GroupBy::AddedDate, "Added"),
                    (GroupBy::ChangedDate, "Changed"),
                    (GroupBy::NextReview, "Next Review"),
                    (GroupBy::TagsCombined, "Tags (combined)"),
                    (GroupBy::Flagged, "Flagged"),
                    (GroupBy::Estimate, "Estimate"),
                ]
                .into_iter()
                .map(|(group, label)| (group.slug().to_string(), label.to_string()))
                .collect(),
                LayoutField::Sort => [
                    (SortBy::Manual, "Manual"),
                    (SortBy::Due, "Due"),
                    (SortBy::Defer, "Defer"),
                    (SortBy::Planned, "Planned"),
                    (SortBy::Name, "Name"),
                    (SortBy::Priority, "Priority"),
                    (SortBy::Flagged, "Flagged"),
                    (SortBy::Estimate, "Estimate"),
                    (SortBy::Created, "Created"),
                    (SortBy::CompletedAt, "Completed"),
                    (SortBy::DueFlagged, "Due & Flagged"),
                    (SortBy::Tag, "Tag"),
                    (SortBy::AddedDate, "Added"),
                    (SortBy::ChangedDate, "Changed"),
                    (SortBy::DroppedDate, "Dropped"),
                    (SortBy::NextReview, "Next Review"),
                    (SortBy::LatestStart, "Latest Start"),
                    (SortBy::Urgency, "Urgency"),
                ]
                .into_iter()
                .map(|(sort, label)| (sort.slug().to_string(), label.to_string()))
                .collect(),
            };
            let mut menu = div()
                .id("layout-menu")
                .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                .flex()
                .flex_col()
                .gap(px(1.))
                .p_1()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.raised)
                .max_h(px(220.))
                .overflow_y_scroll();
            for (slug, label) in choices {
                let theme = theme;
                let slug_for_id = slug.clone();
                let captured = slug;
                let captured_label = label.clone();
                menu = menu.child(
                    div()
                        .id(super::sid(format!("layout-option-{key}-{slug_for_id}")))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .text_xs()
                        .text_color(theme.text_dim)
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover))
                        .child(captured_label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(Modal::Perspective { form }) = &mut this.modal {
                                match field {
                                    LayoutField::Group => {
                                        if let Some(group) = GroupBy::from_slug(&captured) {
                                            form.group = group;
                                        }
                                    }
                                    LayoutField::Sort => {
                                        if let Some(sort) = SortBy::from_slug(&captured) {
                                            form.sort = sort;
                                        }
                                    }
                                }
                                form.layout_menu = None;
                            }
                            cx.notify();
                        })),
                );
            }
            card = card.child(menu);
        }
        card.into_any_element()
    }

    fn render_rule_rows(
        &self,
        node: &RuleNode,
        depth: usize,
        parent: Option<u64>,
        is_root: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = self.theme;
        let db = self.store.db();
        let id = node.id;
        let is_group = node.kind.is_group();
        let editing =
            matches!(&self.modal, Some(Modal::Perspective { form }) if form.editing == Some(id));
        let menu_open =
            matches!(&self.modal, Some(Modal::Perspective { form }) if form.row_menu == Some(id));
        let disabled = !node.enabled;
        let summary = rule_summary(db, node);
        let indent = (depth as f32) * 18.0;
        let group = format!("perspective-rule-{id}");
        let base = if is_group {
            format!("{summary}:")
        } else {
            summary.clone()
        };
        let label = if disabled {
            format!("{base}  · off")
        } else {
            base
        };

        let mut row = div()
            .on_children_prepainted(self.view_probe(format!("rule-select:{id}")))
            .id(super::sid(format!("rule-select:{id}")))
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .h(px(30.))
            .pl(px(indent + 8.0))
            .pr_2()
            .rounded_sm()
            .cursor_pointer()
            .text_sm()
            .text_color(if disabled {
                theme.text_faint
            } else if is_group {
                theme.text
            } else {
                theme.text_dim
            })
            .bg(if editing {
                theme.selection
            } else {
                theme.clear
            })
            .hover(|style| style.bg(theme.hover));
        // Code-editor style indent guides. Each ancestor level paints a faint
        // vertical line through the row, so deep rules read as nested.
        for level in 0..depth {
            row = row.child(
                div()
                    .absolute()
                    .left(px(12.0 + level as f32 * 18.0))
                    .top_0()
                    .bottom_0()
                    .w(px(1.))
                    .bg(theme.text_faint)
                    .opacity(0.45),
            );
        }
        row = row
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .when(is_group, |this| this.font_weight(gpui::FontWeight::MEDIUM))
                    .child(label),
            )
            .child(div().flex_grow())
            .child(
                div()
                    .opacity(0.32)
                    .group_hover(group.clone(), |style| style.opacity(1.0))
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .on_children_prepainted(self.view_probe(format!("rule-plus:{id}")))
                            .id(super::sid(format!("rule-plus:{id}")))
                            .w(px(20.))
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .text_color(theme.text_faint)
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover).text_color(theme.text))
                            .child(icons::icon(Icon::Plus, 10.0, theme.text_faint))
                            .flow_tip(self, cx, theme, "Add rule")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(Modal::Perspective { form }) = &mut this.modal {
                                    if is_group {
                                        form.add_menu = Some(id);
                                        form.add_after = None;
                                    } else {
                                        form.add_menu = parent;
                                        form.add_after = Some(id);
                                    }
                                    form.editing = None;
                                    this.rule_menu_scroll.set_offset(point(px(0.), px(0.)));
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .on_children_prepainted(self.view_probe(format!("rule-menu:{id}")))
                            .id(super::sid(format!("rule-menu:{id}")))
                            .w(px(20.))
                            .h(px(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .text_color(if menu_open {
                                theme.text
                            } else {
                                theme.text_faint
                            })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover).text_color(theme.text))
                            .child("⋯")
                            .flow_tip(self, cx, theme, "Rule menu")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(Modal::Perspective { form }) = &mut this.modal {
                                    form.row_menu = if form.row_menu == Some(id) {
                                        None
                                    } else {
                                        Some(id)
                                    };
                                    form.editing = None;
                                    form.add_menu = None;
                                    form.add_after = None;
                                }
                                cx.notify();
                            })),
                    ),
            );

        row = row.on_click(cx.listener(move |this, _, _, cx| {
            if let Some(Modal::Perspective { form }) = &mut this.modal {
                form.editing = if form.editing == Some(id) {
                    None
                } else {
                    Some(id)
                };
                form.row_menu = None;
                form.add_menu = None;
                form.add_after = None;
            }
            cx.notify();
        }));
        if !is_root {
            let payload = DragRule::rule(id, summary.clone());
            row = row
                .on_drag(payload, move |payload, position, window, cx| {
                    rule_ghost(payload, position, window, cx, theme)
                })
                .on_drop::<DragRule>(cx.listener(move |this, payload: &DragRule, _, cx| {
                    if let Some(Modal::Perspective { form }) = &mut this.modal {
                        let moved = if is_group {
                            form.move_into(payload.id, id)
                        } else {
                            form.move_before(payload.id, id)
                        };
                        if moved {
                            form.editing = None;
                        }
                    }
                    cx.notify();
                }));
        }

        let mut out = vec![row.into_any_element()];
        if editing {
            out.push(self.render_rule_editor(node, depth + 1, cx));
        }
        if menu_open {
            out.push(
                div()
                    .flex()
                    .justify_end()
                    .pr(px(8.))
                    .child(self.render_rule_menu(node, parent, depth + 1, cx))
                    .into_any_element(),
            );
        }
        if is_group {
            if node.children().is_empty() {
                out.push(
                    div()
                        .pl(px(((depth + 1) as f32) * 18.0 + 12.0))
                        .py_1()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child("No rules")
                        .into_any_element(),
                );
            }
            for child in node.children() {
                out.extend(self.render_rule_rows(child, depth + 1, Some(id), false, cx));
            }
            if matches!(&self.modal, Some(Modal::Perspective { form }) if form.add_menu == Some(id) && form.add_after.is_none())
            {
                out.push(self.render_add_rule_menu(id, depth + 1, cx));
            }
        }
        if matches!(&self.modal, Some(Modal::Perspective { form }) if form.add_menu == parent && form.add_after == Some(id))
        {
            out.push(self.render_add_rule_menu(parent.unwrap_or(id), depth, cx));
        }
        out
    }

    fn render_add_rule_row(&self, parent: u64, depth: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let open = matches!(&self.modal, Some(Modal::Perspective { form }) if form.add_menu == Some(parent));
        div()
            .on_children_prepainted(self.view_probe(format!("rule-add:{parent}")))
            .id(super::sid(format!("rule-add:{parent}")))
            .flex()
            .items_center()
            .gap_1()
            .min_h(px(24.))
            .pl(px((depth as f32) * 14.0 + 20.0))
            .rounded_md()
            .text_xs()
            .text_color(if open { theme.accent } else { theme.text_faint })
            .cursor_pointer()
            .hover(|style| style.text_color(theme.accent))
            .child(icons::icon(Icon::Plus, 10.0, theme.text_faint))
            .child("Add a new rule")
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(Modal::Perspective { form }) = &mut this.modal {
                    form.add_menu = if form.add_menu == Some(parent) {
                        None
                    } else {
                        Some(parent)
                    };
                    form.editing = None;
                    form.row_menu = None;
                }
                cx.notify();
            }))
            .into_any_element()
    }

    fn render_add_rule_menu(
        &self,
        parent: u64,
        depth: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let mut menu = div()
            .on_children_prepainted(self.view_probe("rule-add-menu".to_string()))
            .id("rule-add-menu")
            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .ml(px((depth as f32) * 24.0 + 40.0))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.raised)
            .max_h(px(320.))
            .overflow_y_scroll()
            .track_scroll(&self.rule_menu_scroll);
        let mut category = "";
        for template in RuleTemplate::ALL {
            if template.category() != category {
                category = template.category();
                menu = menu.child(
                    div()
                        .pl_2()
                        .pr_2()
                        .pt_2()
                        .pb_1()
                        .text_size(px(10.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_faint)
                        .child(category),
                );
            }
            let label = template.label().to_string();
            let slug = label
                .chars()
                .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
                .collect::<String>();
            menu = menu.child(
                div()
                    .on_children_prepainted(self.view_probe(format!("rule-option:{parent}:{slug}")))
                    .id(super::sid(format!("rule-option:{parent}:{slug}")))
                    .pl_7()
                    .pr_2()
                    .py_1()
                    .rounded_sm()
                    .text_xs()
                    .text_color(theme.text_dim)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover).text_color(theme.text))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            if let Some(after) = form.add_after {
                                form.add_rule_after(after, template);
                            } else {
                                form.add_rule(parent, template);
                            }
                        }
                        cx.notify();
                    })),
            );
        }
        menu.into_any_element()
    }

    fn render_rule_menu(
        &self,
        node: &RuleNode,
        parent: Option<u64>,
        depth: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let id = node.id;
        let enabled = node.enabled;
        let is_group = node.kind.is_group();
        let is_root = matches!(
            &self.modal,
            Some(Modal::Perspective { form }) if form.root.id == id
        );
        let mut menu = div()
            .w(px(176.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.raised)
            .shadow_md();
        let items: Vec<(String, Option<&'static str>)> = if is_group && is_root {
            vec![
                ("Edit Group".to_string(), Some("edit")),
                ("Add Rule Inside".to_string(), Some("add-inside")),
                (
                    if enabled { "Turn Off" } else { "Turn On" }.to_string(),
                    Some("toggle"),
                ),
            ]
        } else if is_group {
            vec![
                ("Edit Group".to_string(), Some("edit")),
                ("Add Rule Inside".to_string(), Some("add-inside")),
                (
                    if enabled { "Turn Off" } else { "Turn On" }.to_string(),
                    Some("toggle"),
                ),
                ("Duplicate".to_string(), Some("duplicate")),
                ("Move Up".to_string(), Some("up")),
                ("Move Down".to_string(), Some("down")),
                ("Delete".to_string(), Some("delete")),
            ]
        } else {
            vec![
                ("Edit Rule".to_string(), Some("edit")),
                ("Add Rule After".to_string(), Some("add-after")),
                (
                    if enabled { "Turn Off" } else { "Turn On" }.to_string(),
                    Some("toggle"),
                ),
                ("Duplicate".to_string(), Some("duplicate")),
                ("Move Up".to_string(), Some("up")),
                ("Move Down".to_string(), Some("down")),
                ("Delete".to_string(), Some("delete")),
            ]
        };
        for (label, action) in items {
            let slug = label.replace(' ', "-").to_lowercase();
            menu = menu.child(
                div()
                    .on_children_prepainted(self.view_probe(format!("rule-menu-item:{id}:{slug}")))
                    .id(super::sid(format!("rule-menu-item:{id}:{slug}")))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .text_xs()
                    .text_color(if action == Some("delete") {
                        theme.danger
                    } else {
                        theme.text_dim
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Modal::Perspective { form }) = &mut this.modal {
                            match action {
                                Some("edit") => {
                                    form.editing = Some(id);
                                }
                                Some("add-inside") => {
                                    form.add_menu = Some(id);
                                    form.add_after = None;
                                }
                                Some("add-after") => {
                                    form.add_menu = parent;
                                    form.add_after = Some(id);
                                }
                                Some("toggle") => {
                                    let now = form.is_rule_enabled(id);
                                    form.set_rule_enabled(id, !now);
                                }
                                Some("duplicate") => {
                                    form.duplicate_rule(id);
                                }
                                Some("up") => {
                                    form.move_rule(id, true);
                                }
                                Some("down") => {
                                    form.move_rule(id, false);
                                }
                                Some("delete") => form.delete_rule(id),
                                _ => {}
                            }
                            form.row_menu = None;
                        }
                        cx.notify();
                    })),
            );
        }
        menu.into_any_element()
    }

    fn render_rule_editor(
        &self,
        node: &RuleNode,
        depth: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let id = node.id;
        let mut card = div()
            .ml(px((depth as f32) * 18.0 + 12.0))
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.field);
        let title = rule_summary(self.store.db(), node);
        card = card.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_faint)
                        .child(title),
                )
                .child(
                    div()
                        .on_children_prepainted(self.view_probe(format!("rule-close:{id}")))
                        .id(super::sid(format!("rule-close:{id}")))
                        .px_1()
                        .rounded_sm()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover).text_color(theme.text))
                        .child("Done")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(Modal::Perspective { form }) = &mut this.modal {
                                form.editing = None;
                            }
                            cx.notify();
                        })),
                ),
        );
        if node.kind.is_group() {
            let current = match node.kind {
                RuleKind::All(_) => GroupOperator::All,
                RuleKind::Any(_) => GroupOperator::Any,
                RuleKind::None(_) => GroupOperator::None,
                _ => GroupOperator::All,
            };
            let mut chips = div().flex().items_center().gap_1();
            for operator in [GroupOperator::All, GroupOperator::Any, GroupOperator::None] {
                chips = chips.child(
                    div()
                        .id(super::sid(format!(
                            "rule-op-choice:{id}:{}",
                            operator.label()
                        )))
                        .child(widgets::toggle_chip(
                            theme,
                            operator.label(),
                            operator == current,
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(Modal::Perspective { form }) = &mut this.modal {
                                form.set_group_operator(id, operator);
                            }
                            cx.notify();
                        })),
                );
            }
            card = card
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_dim)
                        .child("Combine with"),
                )
                .child(chips);
        } else if matches!(node.kind, RuleKind::Comment) {
            card = card.child(self.rule_text_input(0, "Comment", cx));
        } else if let Some(condition) = node.condition_ref().cloned() {
            card = card.child(self.render_condition_editor(id, &condition, cx));
        }
        card.into_any_element()
    }

    fn rule_text_input(
        &self,
        index: usize,
        placeholder: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let Some(Modal::Perspective { form }) = &self.modal else {
            return div().into_any_element();
        };
        let Some(buffer) = form.editing_buffer(index) else {
            return div().into_any_element();
        };
        let focus_index = 8 + index;
        let focused = self.modal_focus == focus_index;
        let field = widgets::text_field_with_cursor(
            theme,
            buffer,
            placeholder,
            focused,
            cx.listener(move |this, hit: &widgets::TextHit, _, cx| {
                this.set_modal_cursor(focus_index, hit.index, hit.extend, hit.click_count, cx);
            }),
        );
        div()
            .id(super::sid(format!("rule-text:{index}")))
            .flex_1()
            .min_w_0()
            .child(field)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.modal_focus = focus_index;
                this.focus = super::FocusArea::Modal;
                cx.notify();
            }))
            .into_any_element()
    }

    fn rule_date_button(&self, id: u64, second: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let anchors = self.rule_date_anchors.clone();
        let boxes = self.view_boxes.clone();
        let anchor_key = format!("{id}:{second}");
        let probe_key = format!("rule-date:{id}:{second}");
        div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    anchors.borrow_mut().insert(anchor_key.clone(), *bounds);
                    boxes.borrow_mut().insert(
                        probe_key.clone(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .id(super::sid(format!("rule-date:{id}:{second}")))
            .w(px(24.))
            .h(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_sm()
            .border_1()
            .border_color(theme.border)
            .bg(theme.raised)
            .text_color(theme.text_faint)
            .cursor_pointer()
            .hover(|style| style.bg(theme.hover).text_color(theme.text))
            .child(icons::icon(Icon::Calendar, 12.0, theme.text_faint))
            .flow_tip(self, cx, theme, "Pick date")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_date_picker(PickerDateField::RuleDate { rule: id, second }, cx)
            }))
            .into_any_element()
    }

    fn rule_chip(
        &self,
        id: String,
        label: String,
        active: bool,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        div()
            .on_children_prepainted(self.view_probe(id.clone()))
            .id(super::sid(id))
            .child(widgets::toggle_chip(theme, label, active))
            .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
            .into_any_element()
    }

    fn with_rule(&mut self, id: u64, change: impl FnOnce(&mut RuleNode), cx: &mut Context<Self>) {
        if let Some(Modal::Perspective { form }) = &mut self.modal
            && let Some(node) = form.rule_mut(id)
        {
            change(node);
            node.sync_text();
        }
        cx.notify();
    }

    fn render_condition_editor(
        &self,
        id: u64,
        condition: &Condition,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let mut body = div().flex().flex_col().gap_2();

        let chip_row = |body: gpui::Div, children: Vec<AnyElement>| {
            body.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .children(children),
            )
        };

        match condition {
            Condition::StatusKind { value } => {
                let mut chips = Vec::new();
                for choice in FilterStatus::ALL {
                    chips.push(self.rule_chip(
                        format!("rule-state:{id}:{}", choice.label()),
                        choice.label().to_string(),
                        *value == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::StatusKind { value }) =
                                        &mut node.kind
                                    {
                                        *value = choice;
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
            }
            Condition::Availability { value } => {
                let mut chips = Vec::new();
                for choice in AvailabilityFilter::ALL {
                    chips.push(self.rule_chip(
                        format!("rule-availability:{id}:{}", choice.label()),
                        choice.label().to_string(),
                        *value == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::Availability { value }) =
                                        &mut node.kind
                                    {
                                        *value = choice;
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
            }
            Condition::EstimateLessThan { minutes }
            | Condition::EstimateGreaterThan { minutes } => {
                let greater = matches!(condition, Condition::EstimateGreaterThan { .. });
                let mut chips = Vec::new();
                for choice in [5u32, 15, 30, 60] {
                    chips.push(self.rule_chip(
                        format!(
                            "rule-estimate:{}:{id}:{choice}",
                            if greater { "gt" } else { "lt" }
                        ),
                        format!("{choice} minutes"),
                        *minutes == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| match &mut node.kind {
                                    RuleKind::Condition(Condition::EstimateLessThan {
                                        minutes,
                                    }) if !greater => *minutes = choice,
                                    RuleKind::Condition(Condition::EstimateGreaterThan {
                                        minutes,
                                    }) if greater => *minutes = choice,
                                    _ => {}
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child("Custom minutes"),
                        )
                        .child(self.rule_text_input(0, "e.g. 45", cx)),
                );
            }
            Condition::HasDate { field, value } => {
                let mut chips = Vec::new();
                for choice in DateField::ALL {
                    chips.push(self.rule_chip(
                        format!("rule-hasdate-field:{id}:{}", choice.label()),
                        choice.label().to_string(),
                        *field == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::HasDate {
                                        field, ..
                                    }) = &mut node.kind
                                    {
                                        *field = choice;
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
                body = chip_row(
                    body,
                    vec![
                        self.rule_chip(
                            format!("rule-hasdate:{id}:yes"),
                            "Has".to_string(),
                            *value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| {
                                        if let RuleKind::Condition(Condition::HasDate {
                                            value,
                                            ..
                                        }) = &mut node.kind
                                        {
                                            *value = true;
                                        }
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                        self.rule_chip(
                            format!("rule-hasdate:{id}:no"),
                            "Does not have".to_string(),
                            !*value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| {
                                        if let RuleKind::Condition(Condition::HasDate {
                                            value,
                                            ..
                                        }) = &mut node.kind
                                        {
                                            *value = false;
                                        }
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                    ],
                );
            }
            Condition::DateRange { field, range } => {
                let mut field_chips = Vec::new();
                for choice in DateField::ALL {
                    field_chips.push(self.rule_chip(
                        format!("rule-range-field:{id}:{}", choice.label()),
                        choice.label().to_string(),
                        *field == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::DateRange {
                                        field, ..
                                    }) = &mut node.kind
                                    {
                                        *field = choice;
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, field_chips);

                let modes: [(&str, DateRangeFilter); 7] = [
                    (
                        "On",
                        DateRangeFilter::On {
                            date: flowlist_core::time::local_date(now()),
                        },
                    ),
                    ("Yesterday", DateRangeFilter::Yesterday),
                    ("Today", DateRangeFilter::Today),
                    ("Tomorrow", DateRangeFilter::Tomorrow),
                    (
                        "In the past",
                        DateRangeFilter::InPast {
                            amount: 7,
                            unit: DateUnit::Days,
                        },
                    ),
                    (
                        "In the next",
                        DateRangeFilter::InNext {
                            amount: 7,
                            unit: DateUnit::Days,
                        },
                    ),
                    (
                        "Between",
                        DateRangeFilter::Between {
                            from: Some(flowlist_core::time::local_date(now())),
                            to: Some(
                                flowlist_core::time::local_date(now()) + chrono::Duration::days(7),
                            ),
                        },
                    ),
                ];
                let mut mode_chips = Vec::new();
                for (label, mode) in modes {
                    let active = std::mem::discriminant(range) == std::mem::discriminant(&mode);
                    mode_chips.push(self.rule_chip(
                        format!("rule-range-mode:{id}:{label}"),
                        label.to_string(),
                        active,
                        move |this, cx| {
                            let today = flowlist_core::time::local_date(now());
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::DateRange {
                                        range, ..
                                    }) = &mut node.kind
                                    {
                                        *range = mode.clone();
                                        match &mode {
                                            DateRangeFilter::On { date } => {
                                                node.text.set(date.to_string());
                                                node.text2.set(String::new());
                                            }
                                            DateRangeFilter::Between { from, to } => {
                                                node.text.set(
                                                    from.map(|date| date.to_string())
                                                        .unwrap_or_default(),
                                                );
                                                node.text2.set(
                                                    to.map(|date| date.to_string())
                                                        .unwrap_or_default(),
                                                );
                                            }
                                            DateRangeFilter::InPast { amount, .. }
                                            | DateRangeFilter::InNext { amount, .. } => {
                                                node.text.set(amount.to_string());
                                            }
                                            DateRangeFilter::Yesterday
                                            | DateRangeFilter::Today
                                            | DateRangeFilter::Tomorrow => {
                                                node.text.set(today.to_string());
                                            }
                                            _ => {}
                                        }
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, mode_chips);

                match range {
                    DateRangeFilter::On { .. } => {
                        body = body.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_xs().text_color(theme.text_faint).child("Date"))
                                .child(self.rule_text_input(0, "YYYY-MM-DD", cx))
                                .child(self.rule_date_button(id, false, cx)),
                        );
                    }
                    DateRangeFilter::Between { .. } => {
                        body = body.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_xs().text_color(theme.text_faint).child("From"))
                                .child(self.rule_text_input(0, "YYYY-MM-DD", cx))
                                .child(self.rule_date_button(id, false, cx))
                                .child(div().text_xs().text_color(theme.text_faint).child("To"))
                                .child(self.rule_text_input(1, "YYYY-MM-DD", cx))
                                .child(self.rule_date_button(id, true, cx)),
                        );
                    }
                    DateRangeFilter::InPast { unit, .. } | DateRangeFilter::InNext { unit, .. } => {
                        let current = *unit;
                        body = body.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_xs().text_color(theme.text_faint).child("Amount"))
                                .child(self.rule_text_input(0, "7", cx)),
                        );
                        let mut chips = Vec::new();
                        for choice in DateUnit::ALL {
                            chips.push(self.rule_chip(
                                format!("rule-range-unit:{id}:{}", choice.label()),
                                choice.label().to_string(),
                                current == choice,
                                move |this, cx| {
                                    this.with_rule(
                                        id,
                                        |node| {
                                            if let RuleKind::Condition(Condition::DateRange {
                                                range,
                                                ..
                                            }) = &mut node.kind
                                            {
                                                match range {
                                                    DateRangeFilter::InPast { unit, .. }
                                                    | DateRangeFilter::InNext { unit, .. } => {
                                                        *unit = choice
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        },
                                        cx,
                                    )
                                },
                                cx,
                            ));
                        }
                        body = chip_row(body, chips);
                    }
                    _ => {}
                }
            }
            Condition::TagStatus { value } => {
                let mut chips = Vec::new();
                for choice in TagStatusFilter::ALL {
                    chips.push(self.rule_chip(
                        format!("rule-tagstatus:{id}:{}", choice.label()),
                        choice.label().to_string(),
                        *value == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::TagStatus { value }) =
                                        &mut node.kind
                                    {
                                        *value = choice;
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
            }
            Condition::TagsAny {
                ids,
                include_children,
            }
            | Condition::TagsAll {
                ids,
                include_children,
            } => {
                let all = matches!(condition, Condition::TagsAll { .. });
                body = body.child(self.render_tag_picker(id, ids, *include_children, all, cx));
            }
            Condition::IsUntagged { value } => {
                body = chip_row(
                    body,
                    vec![
                        self.rule_chip(
                            format!("rule-untagged:{id}:yes"),
                            "Is untagged".to_string(),
                            *value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| {
                                        if let RuleKind::Condition(Condition::IsUntagged {
                                            value,
                                        }) = &mut node.kind
                                        {
                                            *value = true;
                                        }
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                        self.rule_chip(
                            format!("rule-untagged:{id}:no"),
                            "Is tagged".to_string(),
                            !*value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| {
                                        if let RuleKind::Condition(Condition::IsUntagged {
                                            value,
                                        }) = &mut node.kind
                                        {
                                            *value = false;
                                        }
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                    ],
                );
            }
            Condition::ItemKind { value } => {
                let mut chips = Vec::new();
                for choice in ItemKindFilter::ALL {
                    chips.push(self.rule_chip(
                        format!("rule-kind:{id}:{}", choice.label()),
                        choice.label().to_string(),
                        *value == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::ItemKind { value }) =
                                        &mut node.kind
                                    {
                                        *value = choice;
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
            }
            Condition::ProjectStatus { value } => {
                let mut chips = Vec::new();
                for choice in ProjectStatusFilter::ALL {
                    chips.push(self.rule_chip(
                        format!("rule-projectstatus:{id}:{}", choice.label()),
                        choice.label().to_string(),
                        *value == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::ProjectStatus { value }) =
                                        &mut node.kind
                                    {
                                        *value = choice;
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
            }
            Condition::Within {
                project,
                folder,
                include_children,
            } => {
                body = body.child(self.render_within_picker(
                    id,
                    project.as_ref(),
                    folder.as_ref(),
                    *include_children,
                    cx,
                ));
            }
            Condition::Search { .. } => {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child("Comma-separated; all must match."),
                        )
                        .child(self.rule_text_input(0, "deep, work", cx)),
                );
            }
            Condition::Text { .. } => {
                body = body.child(self.rule_text_input(0, "Text to find", cx));
            }
            Condition::Estimate { .. } => {
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child("Minimum"),
                        )
                        .child(self.rule_text_input(0, "minutes", cx))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child("Maximum"),
                        )
                        .child(self.rule_text_input(1, "minutes", cx)),
                );
            }
            Condition::Flagged { value } => {
                body = chip_row(
                    body,
                    vec![
                        self.rule_chip(
                            format!("rule-flagged:{id}:yes"),
                            "Is flagged".to_string(),
                            *value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| {
                                        if let RuleKind::Condition(Condition::Flagged { value }) =
                                            &mut node.kind
                                        {
                                            *value = true;
                                        }
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                        self.rule_chip(
                            format!("rule-flagged:{id}:no"),
                            "Is not flagged".to_string(),
                            !*value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| {
                                        if let RuleKind::Condition(Condition::Flagged { value }) =
                                            &mut node.kind
                                        {
                                            *value = false;
                                        }
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                    ],
                );
            }
            Condition::HasRepeat { value } | Condition::HasEstimate { value } => {
                let (yes, no) = if matches!(condition, Condition::HasRepeat { .. }) {
                    ("Is repeating", "Is not repeating")
                } else {
                    ("Has an estimate", "Has no estimate")
                };
                body = chip_row(
                    body,
                    vec![
                        self.rule_chip(
                            format!("rule-bool:{id}:yes"),
                            yes.to_string(),
                            *value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| match &mut node.kind {
                                        RuleKind::Condition(Condition::HasRepeat { value })
                                        | RuleKind::Condition(Condition::HasEstimate { value }) => {
                                            *value = true
                                        }
                                        _ => {}
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                        self.rule_chip(
                            format!("rule-bool:{id}:no"),
                            no.to_string(),
                            !*value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| match &mut node.kind {
                                        RuleKind::Condition(Condition::HasRepeat { value })
                                        | RuleKind::Condition(Condition::HasEstimate { value }) => {
                                            *value = false
                                        }
                                        _ => {}
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                    ],
                );
            }
            Condition::FullscreenReminder { value } => {
                body = chip_row(
                    body,
                    vec![
                        self.rule_chip(
                            format!("rule-fullscreen:{id}:yes"),
                            "Has full-screen".to_string(),
                            *value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| {
                                        if let RuleKind::Condition(
                                            Condition::FullscreenReminder { value },
                                        ) = &mut node.kind
                                        {
                                            *value = true;
                                        }
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                        self.rule_chip(
                            format!("rule-fullscreen:{id}:no"),
                            "No full-screen".to_string(),
                            !*value,
                            move |this, cx| {
                                this.with_rule(
                                    id,
                                    |node| {
                                        if let RuleKind::Condition(
                                            Condition::FullscreenReminder { value },
                                        ) = &mut node.kind
                                        {
                                            *value = false;
                                        }
                                    },
                                    cx,
                                )
                            },
                            cx,
                        ),
                    ],
                );
            }
            Condition::Priority { value } => {
                let mut chips = Vec::new();
                for choice in Priority::ALL {
                    chips.push(self.rule_chip(
                        format!("rule-priority:{id}:{}", choice.slug()),
                        choice.label().to_string(),
                        *value == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::Priority { value }) =
                                        &mut node.kind
                                    {
                                        *value = choice;
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
            }
            Condition::Status { value } => {
                let mut chips = Vec::new();
                for choice in [
                    TaskStatus::Any,
                    TaskStatus::Available,
                    TaskStatus::Blocked,
                    TaskStatus::Deferred,
                    TaskStatus::Completed,
                ] {
                    chips.push(self.rule_chip(
                        format!("rule-taskstatus:{id}:{}", task_status_slug(choice)),
                        task_status_label(choice).to_string(),
                        *value == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(Condition::Status { value }) =
                                        &mut node.kind
                                    {
                                        *value = choice;
                                    }
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
            }
            Condition::Due { window }
            | Condition::Deferred { window }
            | Condition::Planned { window } => {
                let mut chips = Vec::new();
                for choice in [
                    DueWindow::Overdue,
                    DueWindow::Today,
                    DueWindow::Tomorrow,
                    DueWindow::Next7Days,
                    DueWindow::Next30Days,
                    DueWindow::Later,
                    DueWindow::NoDate,
                ] {
                    chips.push(self.rule_chip(
                        format!("rule-window:{id}:{}", window_slug(choice)),
                        window_label(choice),
                        *window == choice,
                        move |this, cx| {
                            this.with_rule(
                                id,
                                |node| match &mut node.kind {
                                    RuleKind::Condition(Condition::Due { window })
                                    | RuleKind::Condition(Condition::Deferred { window })
                                    | RuleKind::Condition(Condition::Planned { window }) => {
                                        *window = choice
                                    }
                                    _ => {}
                                },
                                cx,
                            )
                        },
                        cx,
                    ));
                }
                body = chip_row(body, chips);
            }
            Condition::Project { id: project } => {
                let selected = vec![project.clone()];
                body = body.child(self.render_project_picker(id, &selected, false, cx));
            }
            Condition::Folder { id: folder, .. } => {
                let selected = vec![folder.clone()];
                body = body.child(self.render_folder_picker(id, &selected, false, cx));
            }
            Condition::Tag {
                id: tag,
                include_children,
            } => {
                let selected = vec![tag.clone()];
                body =
                    body.child(self.render_tag_picker(id, &selected, *include_children, false, cx));
            }
            Condition::InInbox | Condition::InSingleActionsList => {}
            Condition::VirtualTag { .. }
            | Condition::Started { .. }
            | Condition::TextMatch { .. }
            | Condition::Urgency { .. }
            | Condition::HasUda { .. }
            | Condition::UdaMatch { .. } => {}
        }

        body.into_any_element()
    }

    fn render_tag_picker(
        &self,
        id: u64,
        selected: &[TagId],
        include_children: bool,
        all: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let db = self.store.db();
        let mut tags: Vec<_> = db.tags.values().collect();
        tags.sort_by_cached_key(|tag| db.tag_path(&tag.id).to_lowercase());
        let mut card = div()
            .id("rule-tag-picker")
            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .flex()
            .flex_col()
            .gap_1()
            .max_h(px(170.))
            .overflow_y_scroll()
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.clear);
        for tag in tags {
            let tag_id = tag.id.clone();
            let active = selected.contains(&tag_id);
            let label = format!("#{}", db.tag_path(&tag_id));
            card = card.child(
                div()
                    .id(super::sid(format!("rule-tag:{id}:{tag_id}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .text_xs()
                    .text_color(if active { theme.accent } else { theme.text_dim })
                    .bg(if active { theme.selection } else { theme.clear })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(view_checkbox(theme, active))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let target = tag_id.clone();
                        this.with_rule(
                            id,
                            move |node| {
                                if let RuleKind::Condition(condition) = &mut node.kind {
                                    match condition {
                                        Condition::TagsAny { ids, .. }
                                        | Condition::TagsAll { ids, .. } => {
                                            if let Some(index) =
                                                ids.iter().position(|id| id == &target)
                                            {
                                                ids.remove(index);
                                            } else {
                                                ids.push(target);
                                            }
                                        }
                                        Condition::Tag { id, .. } => *id = target,
                                        _ => {}
                                    }
                                }
                            },
                            cx,
                        )
                    })),
            );
        }
        if matches!(
            self.modal.as_ref(),
            Some(Modal::Perspective { form })
                if form
                    .rule(id)
                    .and_then(RuleNode::condition_ref)
                    .is_some_and(|condition| matches!(condition, Condition::TagsAny { .. } | Condition::TagsAll { .. }))
        ) {
            let labels = if all {
                ("Child tags", "Match every selected tag")
            } else {
                ("Child tags", "Match a child of a selected tag")
            };
            card = card.child(
                div().flex().items_center().gap_1().child(
                    div()
                        .id(super::sid(format!("rule-tag-children:{id}")))
                        .child(widgets::toggle_chip(theme, labels.0, include_children))
                        .flow_tip(self, cx, theme, labels.1)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.with_rule(
                                id,
                                |node| {
                                    if let RuleKind::Condition(condition) = &mut node.kind {
                                        match condition {
                                            Condition::TagsAny {
                                                include_children, ..
                                            }
                                            | Condition::TagsAll {
                                                include_children, ..
                                            } => *include_children = !*include_children,
                                            _ => {}
                                        }
                                    }
                                },
                                cx,
                            )
                        })),
                ),
            );
        }
        card.into_any_element()
    }

    fn render_project_picker(
        &self,
        id: u64,
        selected: &[ProjectId],
        multiple: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let db = self.store.db();
        let mut projects: Vec<_> = db.projects.values().collect();
        projects.sort_by_cached_key(|project| db.project_path(&project.id).to_lowercase());
        let mut card = div()
            .id("rule-project-picker")
            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .flex()
            .flex_col()
            .gap_1()
            .max_h(px(170.))
            .overflow_y_scroll()
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border_soft);
        if selected.is_empty() {
            card = card.child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("No project selected"),
            );
        }
        for project in projects {
            let project_id = project.id.clone();
            let active = selected.contains(&project_id);
            card = card.child(
                div()
                    .id(super::sid(format!("rule-project:{id}:{project_id}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .text_xs()
                    .text_color(if active { theme.accent } else { theme.text_dim })
                    .bg(if active { theme.selection } else { theme.clear })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(view_checkbox(theme, active))
                    .child(db.project_path(&project_id))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let target = project_id.clone();
                        this.with_rule(
                            id,
                            move |node| {
                                if let RuleKind::Condition(condition) = &mut node.kind {
                                    match condition {
                                        Condition::Project { id } => *id = target,
                                        Condition::Within {
                                            project, folder, ..
                                        } => {
                                            if project.as_ref() == Some(&target) {
                                                *project = None;
                                            } else {
                                                *project = Some(target);
                                                *folder = None;
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            },
                            cx,
                        )
                    })),
            );
        }
        let _ = multiple;
        card.into_any_element()
    }

    fn render_folder_picker(
        &self,
        id: u64,
        selected: &[FolderId],
        multiple: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let db = self.store.db();
        let mut folders: Vec<_> = db.folders.values().collect();
        folders.sort_by_cached_key(|folder| db.folder_path(&folder.id).to_lowercase());
        let mut card = div()
            .id("rule-folder-picker")
            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.stop_propagation()))
            .flex()
            .flex_col()
            .gap_1()
            .max_h(px(150.))
            .overflow_y_scroll()
            .p_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border_soft);
        if selected.is_empty() {
            card = card.child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("No folder selected"),
            );
        }
        for folder in folders {
            let folder_id = folder.id.clone();
            let active = selected.contains(&folder_id);
            card = card.child(
                div()
                    .id(super::sid(format!("rule-folder:{id}:{folder_id}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .text_xs()
                    .text_color(if active { theme.accent } else { theme.text_dim })
                    .bg(if active { theme.selection } else { theme.clear })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(view_checkbox(theme, active))
                    .child(db.folder_path(&folder_id))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let target = folder_id.clone();
                        this.with_rule(
                            id,
                            move |node| {
                                if let RuleKind::Condition(condition) = &mut node.kind {
                                    match condition {
                                        Condition::Folder { id, .. } => *id = target,
                                        Condition::Within {
                                            project, folder, ..
                                        } => {
                                            if folder.as_ref() == Some(&target) {
                                                *folder = None;
                                            } else {
                                                *folder = Some(target);
                                                *project = None;
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            },
                            cx,
                        )
                    })),
            );
        }
        let _ = multiple;
        card.into_any_element()
    }

    fn render_within_picker(
        &self,
        id: u64,
        project: Option<&ProjectId>,
        folder: Option<&FolderId>,
        include_children: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let projects = project.cloned().into_iter().collect::<Vec<_>>();
        let folders = folder.cloned().into_iter().collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("Projects"),
            )
            .child(self.render_project_picker(id, &projects, false, cx))
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("Folders"),
            )
            .child(self.render_folder_picker(id, &folders, false, cx))
            .child(
                div()
                    .id(super::sid(format!("rule-within-children:{id}")))
                    .child(widgets::toggle_chip(
                        theme,
                        "Child folders",
                        include_children,
                    ))
                    .flow_tip(self, cx, theme, "Include projects in nested folders")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.with_rule(
                            id,
                            |node| {
                                if let RuleKind::Condition(Condition::Within {
                                    include_children,
                                    ..
                                }) = &mut node.kind
                                {
                                    *include_children = !*include_children;
                                }
                            },
                            cx,
                        )
                    })),
            )
            .into_any_element()
    }

    fn render_tag_location_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let Some(Modal::TagLocation { tag, .. }) = &self.modal else {
            return div();
        };
        let tag = tag.clone();
        div().flex().items_center().gap_2().child(
            div()
                .id("modal-clear-location")
                .child(widgets::button(theme, "Clear location", false))
                .flow_tip(self, cx, theme, "Remove coordinates from this tag")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.execute(flowlist_core::command::Command::UpdateTag {
                        id: tag.clone(),
                        patch: flowlist_core::command::TagPatch {
                            location: Some(None),
                            ..Default::default()
                        },
                    });
                    this.close_modal(cx);
                })),
        )
    }

    fn render_new_project_icon(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (icon, icon_open, icon_tab) = match &self.modal {
            Some(Modal::NewProject {
                icon,
                icon_open,
                icon_tab,
                ..
            }) => (icon.clone(), *icon_open, *icon_tab),
            _ => (IconSpec::default(), false, IconTab::Icons),
        };
        let icon_label = match &icon {
            IconSpec::Builtin(spec) => spec.label().to_string(),
            IconSpec::Emoji(_) => String::new(),
        };
        let icon_tip = match &icon {
            IconSpec::Builtin(spec) => format!("Icon · {}", spec.label()),
            IconSpec::Emoji(_) => "Change the icon".to_string(),
        };
        let icon_row = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_xs().text_color(theme.text_faint).child("Icon"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .on_children_prepainted(
                                self.theme_probe("new-project-icon-toggle".to_string()),
                            )
                            .id("new-project-icon-toggle")
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .border_1()
                            .border_color(if icon_open {
                                theme.accent
                            } else {
                                theme.border_soft
                            })
                            .bg(if icon_open {
                                theme.selection
                            } else {
                                theme.clear
                            })
                            .cursor_pointer()
                            .flow_tip(self, cx, theme, icon_tip.clone())
                            .hover(|style| style.bg(theme.hover))
                            .child(widgets::icon_spec(&icon, 14.0, theme.text_dim))
                            .child(icons::icon(
                                super::icons::Icon::ChevronDown,
                                10.0,
                                theme.text_faint,
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Modal::NewProject { icon_open, .. }) = &mut this.modal {
                                    *icon_open = !*icon_open;
                                    if *icon_open {
                                        this.modal_focus = 6;
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .when(!icon_label.is_empty(), |this| {
                        this.child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child(icon_label),
                        )
                    }),
            )
            .when(icon_open, |this| {
                this.child(self.render_icon_picker_card(
                    IconTarget::NewProject,
                    6,
                    Some(&icon),
                    icon_tab,
                    cx,
                ))
            });

        div().w_full().child(icon_row).into_any_element()
    }

    fn render_new_project_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (kind, fullscreen) = match &self.modal {
            Some(Modal::NewProject {
                kind,
                fullscreen_reminder,
                ..
            }) => (kind.clone(), *fullscreen_reminder),
            _ => (ProjectKind::Parallel, false),
        };
        let mut row = div().flex().flex_col().gap_1().child(
            div()
                .text_xs()
                .text_color(theme.text_faint)
                .child("Project type"),
        );
        let mut chips = div().flex().items_center().gap_1();
        for candidate in ProjectKind::ALL {
            let active = kind == candidate;
            chips = chips.child(
                div()
                    .id(super::sid(format!("project-kind:{}", candidate.slug())))
                    .cursor_pointer()
                    .child(widgets::toggle_chip(theme, candidate.label(), active))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Modal::NewProject { kind, .. }) = &mut this.modal {
                            *kind = candidate;
                        }
                        cx.notify();
                    })),
            );
        }
        row = row.child(chips).child(
            div()
                .text_xs()
                .text_color(theme.text_faint)
                .child(kind.hint()),
        );
        row.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(div().text_sm().child("Full-screen reminder"))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child("Full screen when this project is due."),
                        ),
                )
                .child(
                    div()
                        .id("new-project-fullscreen")
                        .child(widgets::switch(theme, fullscreen))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Modal::NewProject {
                                fullscreen_reminder,
                                ..
                            }) = &mut this.modal
                            {
                                *fullscreen_reminder = !*fullscreen_reminder;
                            }
                            cx.notify();
                        })),
                ),
        )
    }

    fn render_new_folder_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        if matches!(
            &self.modal,
            Some(Modal::NewFolder {
                editing: Some(_),
                ..
            })
        ) {
            return div();
        }
        let fullscreen = matches!(
            &self.modal,
            Some(Modal::NewFolder {
                fullscreen_reminder: true,
                ..
            })
        );
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(div().text_sm().child("Full-screen reminder"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Full screen when this folder is due."),
                    ),
            )
            .child(
                div()
                    .id("new-folder-fullscreen")
                    .child(widgets::switch(theme, fullscreen))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::NewFolder {
                            fullscreen_reminder,
                            ..
                        }) = &mut this.modal
                        {
                            *fullscreen_reminder = !*fullscreen_reminder;
                        }
                        cx.notify();
                    })),
            )
    }

    /// The Settings sheet: a fixed section rail on the left and one section at
    /// a time on the right. More library-wide preferences can land as new rail
    /// items without lengthening a single nameless scroll.
    fn render_settings_sheet(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some(Modal::Settings { section, .. }) = &self.modal else {
            return div().into_any_element();
        };
        let section = if section.available() {
            *section
        } else {
            SettingsSection::Appearance
        };
        let mut rail = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .w(px(168.))
            .flex_shrink_0()
            .pr_3()
            .border_r_1()
            .border_color(theme.border_soft);
        for item in SettingsSection::ALL
            .into_iter()
            .filter(|item| item.available())
        {
            rail = rail.child(self.settings_nav_row(item, section, cx));
        }
        let content = match section {
            SettingsSection::Appearance => self.render_settings_controls(cx),
            SettingsSection::Sidebar => self.render_sidebar_settings(cx).into_any_element(),
            SettingsSection::Workflow => self.render_workflow_settings(cx),
            SettingsSection::Reminders => self.render_reminder_settings(cx),
            SettingsSection::Calendar => self.render_calendar_settings(cx),
            SettingsSection::Nearby => self.render_nearby_settings(cx),
            SettingsSection::Trash => self.render_trash_settings(cx),
            SettingsSection::Privacy => self.render_privacy_settings(cx),
            SettingsSection::Mobile => self.render_mobile_settings(cx),
            SettingsSection::Sync => self.render_sync_settings(cx),
            SettingsSection::Support => self.render_support_settings(cx),
            SettingsSection::About => self.render_about_settings(cx),
        };
        // A section change fades its content in, matching the sheet's own
        // 120 ms entrance. The id carries the section so the animation
        // restarts on every switch rather than only on the first open.
        let content = div().child(content).with_animation(
            gpui::ElementId::Name(format!("settings-pane-{}", section.slug()).into()),
            Animation::new(Duration::from_millis(120)),
            |content, delta| content.opacity(delta),
        );
        // The rail sits outside the scroll region so choosing a section never
        // moves it. Only the pane scrolls, with its own scrollbar at the sheet
        // edge and breathing room before the content.
        let pane = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .pl_3()
            .child(self.settings_section_header(section))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("settings-scroll")
                            .flex()
                            .flex_col()
                            .gap_3()
                            .flex_1()
                            .min_h_0()
                            .pr(px(14.))
                            .overflow_y_scroll()
                            .track_scroll(&self.modal_scroll)
                            .child(content),
                    )
                    .child(self.modal_scrollbar(theme, cx)),
            );
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(rail)
            .child(pane)
            .into_any_element()
    }

    fn settings_nav_row(
        &self,
        item: SettingsSection,
        section: SettingsSection,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let active = section == item;
        let boxes = self.settings_toggle_boxes.clone();
        let key = format!("settings-section-{}", item.slug());
        let probe_key = key.clone();
        div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    boxes.borrow_mut().insert(
                        probe_key.clone(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .child(
                div()
                    .id(super::sid(key.clone()))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(30.))
                    .px_2()
                    .rounded_md()
                    .bg(if active { theme.selection } else { theme.clear })
                    .text_color(if active { theme.accent } else { theme.text_dim })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(icons::icon(
                        item.icon(),
                        14.0,
                        if active {
                            theme.accent
                        } else {
                            theme.text_faint
                        },
                    ))
                    .child(div().text_sm().child(item.label()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Modal::Settings { section, .. }) = &mut this.modal {
                            *section = item;
                        }
                        this.modal_focus = item.fields().first().copied().unwrap_or(0);
                        this.settings_provider_menu_open = false;
                        this.settings_align_menu = None;
                        this.settings_focus_sidebar_menu_open = false;
                        if item == SettingsSection::Nearby {
                            this.refresh_nearby_keys(cx);
                            this.nearby_key_feedback = None;
                        }
                        this.settings_toggle_boxes.borrow_mut().clear();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn settings_section_header(&self, section: SettingsSection) -> AnyElement {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(section.label()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(section.description()),
            )
            .into_any_element()
    }

    /// One bordered group inside a section. Grouping is the main defence
    /// against a settings sheet turning into a wall of controls.
    /// The destructive card at the end of Settings. It looks like every other
    /// card except the heading and border are red, so removal is visibly
    /// separate from ordinary preferences.
    pub(super) fn danger_card(
        &self,
        title: &'static str,
        hint: Option<&'static str>,
        body: impl IntoElement,
    ) -> AnyElement {
        let theme = self.theme;
        let mut card = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(theme.danger)
            .bg(theme.field)
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.danger)
                    .child(title),
            )
            .child(body);
        if let Some(hint) = hint {
            card = card.child(
                div()
                    .text_xs()
                    .whitespace_normal()
                    .text_color(theme.text_faint)
                    .child(hint),
            );
        }
        card.into_any_element()
    }

    fn set_opacity(&mut self, target: OpacityTarget, value: f32, cx: &mut Context<Self>) {
        let value = if value.is_finite() {
            value.clamp(0.05, 1.0)
        } else {
            0.35
        };
        if let Some(Modal::Settings {
            wallpaper_opacity,
            reminder_wallpaper_opacity,
            ..
        }) = &mut self.modal
        {
            match target {
                OpacityTarget::App => *wallpaper_opacity = value,
                OpacityTarget::Reminder => *reminder_wallpaper_opacity = value,
            }
        }
        cx.notify();
    }

    /// A 0–100% slider. The grab point stays under the pointer instead of
    /// snapping the thumb to the cursor.
    fn opacity_slider(
        &self,
        target: OpacityTarget,
        value: f32,
        key: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const WIDTH: f32 = 180.0;
        const THUMB: f32 = 10.0;
        let theme = self.theme;
        let value = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.35
        };
        let track_width = WIDTH - THUMB;
        let bounds: Rc<Cell<Option<Bounds<gpui::Pixels>>>> = Rc::new(Cell::new(None));
        let capture = bounds.clone();
        let down = bounds.clone();
        let moving = bounds.clone();
        let boxes = self.theme_boxes.clone();
        let track = div()
            .relative()
            .w(px(WIDTH))
            .h(px(18.))
            .on_children_prepainted(move |children, _, _| {
                if let Some(bounds) = children.first() {
                    capture.set(Some(*bounds));
                    boxes.borrow_mut().insert(
                        key.to_string(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .child(
                div()
                    .absolute()
                    .left(px(THUMB / 2.0))
                    .top(px(7.))
                    .w(px(track_width))
                    .h(px(4.))
                    .rounded_full()
                    .bg(theme.border),
            )
            .child(
                div()
                    .absolute()
                    .left(px(THUMB / 2.0))
                    .top(px(7.))
                    .w(px(track_width * value))
                    .h(px(4.))
                    .rounded_full()
                    .bg(theme.accent),
            )
            .child(
                div()
                    .absolute()
                    .left(px(THUMB / 2.0 + track_width * value - THUMB / 2.0))
                    .top(px(4.))
                    .size(px(THUMB))
                    .rounded_full()
                    .bg(theme.text),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    let Some(bounds) = down.get() else {
                        return;
                    };
                    let x = f32::from(event.position.x - bounds.origin.x);
                    let v = (x / f32::from(bounds.size.width)).clamp(0.0, 1.0);
                    this.set_opacity(target, v, cx);
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, event: &gpui::MouseMoveEvent, _, cx| {
                    if event.pressed_button != Some(gpui::MouseButton::Left) {
                        return;
                    }
                    let Some(bounds) = moving.get() else {
                        return;
                    };
                    let x = f32::from(event.position.x - bounds.origin.x);
                    let v = (x / f32::from(bounds.size.width)).clamp(0.0, 1.0);
                    this.set_opacity(target, v, cx);
                }),
            );
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(track)
            .child(
                div()
                    .w(px(34.))
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(format!("{}%", (value * 100.0).round() as i32)),
            )
            .into_any_element()
    }

    pub(super) fn settings_card(
        &self,
        title: &'static str,
        hint: Option<&'static str>,
        body: impl IntoElement,
    ) -> AnyElement {
        let theme = self.theme;
        let mut card = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.field)
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(title),
            )
            .child(body);
        if let Some(hint) = hint {
            card = card.child(div().text_xs().text_color(theme.text_faint).child(hint));
        }
        card.into_any_element()
    }

    fn choose_app_wallpaper(&mut self, appearance: Appearance, cx: &mut Context<Self>) {
        let slot = match appearance {
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        };
        let separate = matches!(
            &self.modal,
            Some(Modal::Settings {
                wallpaper_separate: true,
                ..
            })
        );
        let prompt = if separate {
            format!("Choose {slot} background")
        } else {
            "Choose background".to_string()
        };
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            this.update(cx, |this, cx| {
                match super::background::install_wallpaper(
                    &path,
                    &this.store.paths().root,
                    &format!("app-{slot}"),
                ) {
                    Ok(copied) => {
                        if let Some(Modal::Settings {
                            wallpaper_light,
                            wallpaper_dark,
                            wallpaper_separate,
                            use_wallpaper,
                            wallpaper_note,
                            ..
                        }) = &mut this.modal
                        {
                            match appearance {
                                Appearance::Light => *wallpaper_light = Some(copied),
                                Appearance::Dark => *wallpaper_dark = Some(copied),
                            }
                            *use_wallpaper = true;
                            *wallpaper_note = Some(if *wallpaper_separate {
                                format!(
                                    "{} background selected · Save to apply",
                                    appearance.label()
                                )
                            } else {
                                "Background selected · Save to apply".to_string()
                            });
                        }
                    }
                    Err(error) => {
                        if let Some(Modal::Settings { wallpaper_note, .. }) = &mut this.modal {
                            *wallpaper_note = Some(error.to_string());
                        }
                        this.toast = Some(error.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn choose_reminder_wallpaper(&mut self, appearance: Appearance, cx: &mut Context<Self>) {
        let slot = match appearance {
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        };
        let separate = matches!(
            &self.modal,
            Some(Modal::Settings {
                reminder_wallpaper_separate: true,
                ..
            })
        );
        let prompt = if separate {
            format!("Choose {slot} reminder background")
        } else {
            "Choose reminder background".to_string()
        };
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            this.update(cx, |this, cx| {
                match super::background::install_wallpaper(
                    &path,
                    &this.store.paths().root,
                    &format!("reminder-{slot}"),
                ) {
                    Ok(copied) => {
                        if let Some(Modal::Settings {
                            reminder_wallpaper_light,
                            reminder_wallpaper_dark,
                            reminder_wallpaper_separate,
                            reminder_use_wallpaper,
                            reminder_match_theme,
                            reminder_wallpaper_note,
                            ..
                        }) = &mut this.modal
                        {
                            match appearance {
                                Appearance::Light => *reminder_wallpaper_light = Some(copied),
                                Appearance::Dark => *reminder_wallpaper_dark = Some(copied),
                            }
                            *reminder_use_wallpaper = true;
                            *reminder_match_theme = false;
                            *reminder_wallpaper_note = Some(if *reminder_wallpaper_separate {
                                format!(
                                    "{} reminder background selected · Save to apply",
                                    appearance.label()
                                )
                            } else {
                                "Reminder background selected · Save to apply".to_string()
                            });
                        }
                    }
                    Err(error) => {
                        if let Some(Modal::Settings {
                            reminder_wallpaper_note,
                            ..
                        }) = &mut this.modal
                        {
                            *reminder_wallpaper_note = Some(error.to_string());
                        }
                        this.toast = Some(error.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Save the shown recovery key as a plain text file. Saving ticks the
    /// acknowledgement because a durable copy now exists.
    fn save_recovery_key_file(&mut self, code: String, cx: &mut Context<Self>) {
        use std::path::PathBuf;
        let directory = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_dir())
            .unwrap_or_else(|| self.store.paths().root.clone());
        let picked = cx.prompt_for_new_path(&directory, Some("Flowlist Recovery Key.txt"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let contents = format!(
                "Flowlist recovery key\n\n{code}\n\nUse this key once to unlock your library if you forget your passphrase.\n"
            );
            let result = std::fs::write(&path, contents).and_then(|()| {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
                }
                Ok(())
            });
            this.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        if let Some(Modal::RecoveryKey { acknowledged, .. }) = &mut this.modal {
                            *acknowledged = true;
                        }
                        this.toast = Some(format!(
                            "Recovery key saved to {}",
                            path.to_string_lossy()
                        ));
                    }
                    Err(error) => {
                        this.toast = Some(format!("Could not save the recovery key: {error}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn render_settings_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (selected, appearance) = match &self.modal {
            Some(Modal::Settings {
                theme, appearance, ..
            }) => (*theme, *appearance),
            _ => (theme.kind(), theme.appearance()),
        };
        let follow_system = matches!(
            &self.modal,
            Some(Modal::Settings {
                follow_system: true,
                ..
            })
        );
        let traffic_lights = matches!(
            &self.modal,
            Some(Modal::Settings {
                traffic_lights: true,
                ..
            })
        );
        let (
            app_wallpaper_light,
            app_wallpaper_dark,
            app_wallpaper_separate,
            use_app_wallpaper,
            app_wallpaper_opacity,
            app_wallpaper_note,
        ) = match &self.modal {
            Some(Modal::Settings {
                wallpaper_light,
                wallpaper_dark,
                wallpaper_separate,
                use_wallpaper,
                wallpaper_opacity,
                wallpaper_note,
                ..
            }) => (
                wallpaper_light.clone(),
                wallpaper_dark.clone(),
                *wallpaper_separate,
                *use_wallpaper,
                *wallpaper_opacity,
                wallpaper_note.clone(),
            ),
            _ => (None, None, false, false, 0.35, None),
        };
        let has_app_wallpaper = app_wallpaper_light.is_some()
            || (app_wallpaper_separate && app_wallpaper_dark.is_some());
        let wallpaper_pick_mode = if app_wallpaper_separate {
            appearance
        } else {
            Appearance::Light
        };

        let mut modes = div()
            .flex()
            .items_center()
            .gap_1()
            .p_0p5()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.field);
        for mode in Appearance::ALL {
            let active = appearance == mode;
            modes = modes.child(
                div()
                    .on_children_prepainted(self.theme_probe(format!("appearance:{}", mode.slug())))
                    .child(
                        div()
                            .id(mode.slug())
                            .h(px(24.))
                            .px_3()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .bg(if active { theme.raised } else { theme.clear })
                            .text_color(if active { theme.text } else { theme.text_dim })
                            .text_xs()
                            .when(active, |this| this.font_weight(gpui::FontWeight::SEMIBOLD))
                            .cursor_pointer()
                            .hover(|style| style.text_color(theme.text))
                            .child(mode.label())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Modal::Settings {
                                    appearance,
                                    follow_system,
                                    ..
                                }) = &mut this.modal
                                {
                                    // Picking a mode is a deliberate override,
                                    // so it stops following macOS rather than
                                    // saving a choice the window ignores.
                                    *appearance = mode;
                                    *follow_system = false;
                                }
                                let preview = match &this.modal {
                                    Some(Modal::Settings {
                                        theme, appearance, ..
                                    }) => Some((*theme, *appearance)),
                                    _ => None,
                                };
                                if let Some((kind, mode)) = preview {
                                    // Preview the choice right away; Cancel
                                    // restores the theme the sheet opened with.
                                    this.theme = this.preview_theme(kind, mode);
                                }
                                cx.notify();
                            })),
                    ),
            );
        }

        let mut grid = div().flex().flex_col().gap_2().w_full();
        for chunk in ThemeKind::ALL.chunks(4) {
            let mut row = div().flex().items_start().gap_2().w_full();
            for kind in chunk {
                row = row.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .on_children_prepainted(self.theme_probe(format!("theme:{}", kind.slug())))
                        .child(self.theme_swatch(*kind, selected == *kind, appearance, cx)),
                );
            }
            for _ in chunk.len()..4 {
                row = row.child(div().flex_1());
            }
            grid = grid.child(row);
        }

        let follow = div().flex().items_center().gap_2().child(
            div()
                .id("modal-follow-system")
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.text)
                        .child("Follow system appearance"),
                )
                .child(widgets::switch(theme, follow_system))
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(Modal::Settings { follow_system, .. }) = &mut this.modal {
                        *follow_system = !*follow_system;
                    }
                    cx.notify();
                })),
        );

        let theme_card = self.settings_card(
            "Theme",
            Some("Live preview; Cancel restores the previous theme."),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child("Light or dark"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(follow)
                                .child(modes),
                        ),
                )
                .child(grid)
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(platform_keys(&format!(
                            "{} · {} · ⌘T light/dark · ⇧⌘T next family",
                            selected.hint(),
                            appearance.label()
                        ))),
                ),
        );

        let effective_palette = app_icon::resolve_palette(
            self.app_icon_color,
            selected.slug(),
            appearance == Appearance::Dark,
        );
        let auto_palette =
            app_icon::palette_for_theme(selected.slug(), appearance == Appearance::Dark);
        let swatch_shape = self.app_icon;
        let color_caption = if self.app_icon_color == AppIconColor::Theme {
            format!("Following {} · {}", selected.label(), appearance.label())
        } else {
            format!("Manual · {}", self.app_icon_color.label())
        };
        let mut shape_row = div().flex().gap_2().items_start();
        for &icon in &AppIcon::ALL {
            let is_selected = self.app_icon == icon;
            shape_row = shape_row.child(
                div()
                    .id(gpui::ElementId::Name(
                        format!("dock-icon-{}", icon.slug()).into(),
                    ))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .w(px(68.))
                    .cursor_pointer()
                    .hover(|style| style.opacity(0.9))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.app_icon = icon;
                        this.save_session();
                        this.toast = Some(format!("{} Dock icon", icon.label()));
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size(px(40.))
                            .rounded_lg()
                            .overflow_hidden()
                            .border_2()
                            .border_color(if is_selected {
                                theme.accent
                            } else {
                                gpui::transparent_black()
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                gpui::img(dock_icon_image(icon, effective_palette)).size(px(46.)),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if is_selected {
                                theme.text
                            } else {
                                theme.text_faint
                            })
                            .child(icon.short_label()),
                    ),
            );
        }
        let mut color_row = div().flex().gap_2().items_start();
        for &color in &AppIconColor::ALL {
            let is_selected = self.app_icon_color == color;
            let palette = color.tone().unwrap_or(auto_palette);
            let (top, bottom) = palette.swatch();
            color_row = color_row.child(
                div()
                    .id(gpui::ElementId::Name(
                        format!("dock-icon-color-{}", color.slug()).into(),
                    ))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .w(px(68.))
                    .cursor_pointer()
                    .hover(|style| style.opacity(0.9))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.app_icon_color = color;
                        this.save_session();
                        this.toast = Some(format!("{} Dock icon colour", color.label()));
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size(px(32.))
                            .rounded_md()
                            .border_2()
                            .border_color(if is_selected {
                                theme.accent
                            } else {
                                theme.border_soft
                            })
                            .bg(gpui::linear_gradient(
                                180.,
                                gpui::linear_color_stop(gpui::rgb(top), 0.),
                                gpui::linear_color_stop(gpui::rgb(bottom), 1.),
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if is_selected {
                                theme.text
                            } else {
                                theme.text_faint
                            })
                            .child(color.label()),
                    ),
            );
        }
        let icon_card = self.settings_card(
            "Dock icon",
            Some("Dock and app-switcher icon. Follow theme matches the active palette and light/dark appearance."),
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .size(px(58.))
                                .rounded_md()
                                .child(
                                    gpui::img(dock_icon_image(swatch_shape, effective_palette))
                                        .size(px(58.)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(theme.text)
                                        .child(format!(
                                            "{} · {}",
                                            self.app_icon.label(),
                                            self.app_icon_color.label()
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_faint)
                                        .child(color_caption),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(theme.text_faint).child("SHAPE"))
                        .child(shape_row),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(theme.text_faint).child("COLOUR"))
                        .child(color_row),
                ),
        );

        // Language applies immediately (unlike the theme preview) because
        // every repaint reads it from the app; there is nothing to restore
        // on Cancel that the next frame would not repaint anyway.
        let language_anchor = self.settings_language_anchor.clone();
        let language_trigger = div()
            .id("settings-language-trigger")
            .h(px(28.))
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.field)
            .cursor_pointer()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_ellipsis()
                    .text_xs()
                    .text_color(theme.text)
                    .child(self.language.endonym()),
            )
            .child(icons::icon(Icon::ChevronDown, 11.0, theme.text_dim))
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_language_open = !this.settings_language_open;
                cx.notify();
            }));
        let language_card = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.field)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(self.strings().language),
                    )
                    .child(
                        div()
                            .relative()
                            .w(px(190.))
                            .on_children_prepainted(move |bounds, _, _| {
                                if let Some(bounds) = bounds.first() {
                                    language_anchor.set(Some(*bounds));
                                }
                            })
                            .child(language_trigger),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("Interface language. Applies immediately."),
            );

        let solid_card = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.field)
            .child(
                div()
                    .id("modal-solid-chrome")
                    .flex()
                    .items_center()
                    .w_full()
                    .cursor_pointer()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(self.strings().no_transparency),
                    )
                    .child(widgets::switch(theme, self.solid_chrome))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.solid_chrome = !this.solid_chrome;
                        this.blur_view_hidden = false;
                        this.solid_bg = None;
                        this.blur_mode = None;
                        let (kind, appearance) = (this.theme.kind(), this.theme.appearance());
                        this.theme = this.build_theme(kind, appearance);
                        this.save_session();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(self.strings().no_transparency_hint),
            );

        let accent = if selected == ThemeKind::Plain {
            self.render_plain_accent(cx)
        } else {
            self.settings_card(
                "Accent",
                Some("Plain only; this family has its own palette."),
                div(),
            )
        };

        let mut background_body =
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(div().text_sm().child("Use custom background"))
                                .child(
                                    div()
                                        .text_xs()
                                        .whitespace_normal()
                                        .text_color(theme.text_faint)
                                        .child("A photo behind the window chrome and list."),
                                ),
                        )
                        .child(
                            div()
                                .id("settings-use-wallpaper")
                                .child(widgets::switch(theme, use_app_wallpaper))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !has_app_wallpaper {
                                        this.choose_app_wallpaper(wallpaper_pick_mode, cx);
                                    } else if let Some(Modal::Settings { use_wallpaper, .. }) =
                                        &mut this.modal
                                    {
                                        *use_wallpaper = !*use_wallpaper;
                                        cx.notify();
                                    }
                                })),
                        ),
                )
                .when(use_app_wallpaper, |this| {
                    this.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(div().text_sm().child(
                                    "Use separate backgrounds for light and dark modes",
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .whitespace_normal()
                                        .text_color(theme.text_faint)
                                        .child(
                                            "Off: one background. On: light and dark separately.",
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("wallpaper-separate-toggle".to_string()),
                                )
                                .id("wallpaper-separate-toggle")
                                .child(widgets::switch(theme, app_wallpaper_separate))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        wallpaper_separate,
                                        wallpaper_light,
                                        wallpaper_dark,
                                        ..
                                    }) = &mut this.modal
                                    {
                                        *wallpaper_separate = !*wallpaper_separate;
                                        if *wallpaper_separate && wallpaper_dark.is_none() {
                                            *wallpaper_dark = wallpaper_light.clone();
                                        }
                                        if !*wallpaper_separate && wallpaper_light.is_none() {
                                            *wallpaper_light = wallpaper_dark.clone();
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                });
        let wallpaper_modes: &[Appearance] = if app_wallpaper_separate {
            &[Appearance::Light, Appearance::Dark]
        } else {
            &[Appearance::Light]
        };
        for &mode in wallpaper_modes {
            let path = match mode {
                Appearance::Light => app_wallpaper_light.clone(),
                Appearance::Dark => app_wallpaper_dark.clone(),
            };
            let choose_id = match mode {
                Appearance::Light => "settings-choose-wallpaper",
                Appearance::Dark => "settings-choose-wallpaper-dark",
            };
            let choose_probe = match mode {
                Appearance::Light => "settings-choose-wallpaper".to_string(),
                Appearance::Dark => "settings-choose-wallpaper-dark".to_string(),
            };
            let remove_id = match mode {
                Appearance::Light => "settings-remove-wallpaper",
                Appearance::Dark => "settings-remove-wallpaper-dark",
            };
            let title = if app_wallpaper_separate {
                format!("{} background", mode.label())
            } else {
                "Background".to_string()
            };
            let hint = if app_wallpaper_separate {
                format!("Shown while the app is {}.", mode.label().to_lowercase())
            } else {
                "Shown in both light and dark modes.".to_string()
            };
            let on_screen = app_wallpaper_separate && appearance == mode;
            let mut section = div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(div().text_sm().child(title))
                                .child(div().text_xs().text_color(theme.text_faint).child(hint)),
                        )
                        .when(on_screen, |this| {
                            this.child(div().text_xs().text_color(theme.accent).child("On screen"))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .on_children_prepainted(self.theme_probe(choose_probe))
                                .id(choose_id)
                                .child(widgets::button(
                                    theme,
                                    if path.is_some() {
                                        "Replace background"
                                    } else {
                                        "Choose background"
                                    },
                                    false,
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.choose_app_wallpaper(mode, cx);
                                })),
                        )
                        .when(path.is_some(), |this| {
                            this.child(
                                div()
                                    .id(remove_id)
                                    .child(widgets::button(theme, "Remove", false))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(Modal::Settings {
                                            wallpaper_light,
                                            wallpaper_dark,
                                            use_wallpaper,
                                            ..
                                        }) = &mut this.modal
                                        {
                                            match mode {
                                                Appearance::Light => *wallpaper_light = None,
                                                Appearance::Dark => *wallpaper_dark = None,
                                            }
                                            if wallpaper_light.is_none() && wallpaper_dark.is_none()
                                            {
                                                *use_wallpaper = false;
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                        }),
                );
            if let Some(path) = &path {
                let name = super::background::wallpaper_display_name(
                    &path,
                    &format!("app-{}", mode.slug()),
                );
                section = section.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .pl_2()
                        .child(
                            img(path.clone())
                                .object_fit(ObjectFit::Cover)
                                .w(px(72.))
                                .h(px(48.))
                                .rounded_md()
                                .opacity(app_wallpaper_opacity),
                        )
                        .child(
                            div()
                                .max_w(px(180.))
                                .text_xs()
                                .whitespace_normal()
                                .text_color(theme.text_faint)
                                .child(name),
                        ),
                );
            }
            if use_app_wallpaper {
                background_body = background_body.child(section);
            }
        }
        if use_app_wallpaper && has_app_wallpaper {
            background_body = background_body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Background opacity"),
                    )
                    .child(self.opacity_slider(
                        OpacityTarget::App,
                        app_wallpaper_opacity,
                        "app-wallpaper-opacity",
                        cx,
                    )),
            );
        }
        if use_app_wallpaper && let Some(note) = &app_wallpaper_note {
            let success = {
                let lower = note.to_lowercase();
                lower.contains("saved") || lower.contains("selected")
            };
            background_body = background_body.child(
                div()
                    .text_xs()
                    .whitespace_normal()
                    .text_color(if success { theme.success } else { theme.danger })
                    .child(note.clone()),
            );
        }
        let app_background_card = self.settings_card(
            "Background",
            Some("Custom background behind the main window."),
            background_body,
        );
        let boxes = self.settings_toggle_boxes.clone();
        // One slim row rather than a full card: the toggle belongs with the
        // window's appearance, but it does not need its own heading.
        let window_card = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.field)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_sm().child("Window controls"))
                            .child(div().text_xs().text_color(theme.text_faint).child(
                                if traffic_lights {
                                    "· shown in the header"
                                } else {
                                    "· hidden"
                                },
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Header window controls; W toggles."),
                    ),
            )
            .child(
                div()
                    .on_children_prepainted(move |bounds, _, _| {
                        if let Some(bounds) = bounds.first() {
                            boxes.borrow_mut().insert(
                                "settings-window-controls".to_string(),
                                [
                                    f32::from(bounds.origin.x),
                                    f32::from(bounds.origin.y),
                                    f32::from(bounds.size.width),
                                    f32::from(bounds.size.height),
                                ],
                            );
                        }
                    })
                    .id("settings-window-controls")
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(widgets::switch(theme, traffic_lights))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Settings { traffic_lights, .. }) = &mut this.modal {
                            *traffic_lights = !*traffic_lights;
                            // Preview the choice on the window; Cancel
                            // restores the value the sheet opened with.
                            this.traffic_lights_visible = *traffic_lights;
                        }
                        cx.notify();
                    })),
            );

        let default_layout = match &self.modal {
            Some(Modal::Settings { default_layout, .. }) => *default_layout,
            _ => RowLayout::Fluid,
        };
        let layout_menu_open = self.settings_layout_menu_open;
        let layout_name = |layout: RowLayout| match layout {
            RowLayout::Fluid => "Fluid",
            RowLayout::Columns => "Columns",
        };
        let layout_trigger = div()
            .on_children_prepainted(self.theme_probe("settings-default-layout".to_string()))
            .child(
                div()
                    .id("settings-default-layout")
                    .w(px(150.))
                    .h(px(26.))
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .rounded_md()
                    .border_1()
                    .border_color(if layout_menu_open {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .bg(if layout_menu_open {
                        theme.selection
                    } else {
                        theme.field
                    })
                    .text_sm()
                    .text_color(if layout_menu_open {
                        theme.accent
                    } else {
                        theme.text
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(layout_name(default_layout))
                    .child(icons::icon(
                        Icon::ChevronDown,
                        11.0,
                        if layout_menu_open {
                            theme.accent
                        } else {
                            theme.text_faint
                        },
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings_layout_menu_open = !this.settings_layout_menu_open;
                        cx.notify();
                    })),
            );
        let shared_layout = matches!(
            &self.modal,
            Some(Modal::Settings {
                shared_layout: true,
                ..
            })
        );
        let shared_row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .child("Use one layout for every view"),
            )
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("shared-layout-toggle".to_string()))
                    .id("shared-layout-toggle")
                    .child(widgets::switch(theme, shared_layout))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Settings { shared_layout, .. }) = &mut this.modal {
                            *shared_layout = !*shared_layout;
                        }
                        cx.notify();
                    })),
            );
        let mut layout_body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(shared_row)
            .child(
                div()
                    .text_xs()
                    .whitespace_normal()
                    .text_color(theme.text_faint)
                    .child(if shared_layout {
                        "Every view uses this view's layout. Edit mode, density, fields, columns, order, widths and pins from View → Layout."
                    } else {
                        "Views without their own layout start here. Turn the switch on to use one layout everywhere."
                    }),
            );
        if shared_layout {
            let density = match self.density {
                super::session::Density::Comfortable => "Comfortable",
                super::session::Density::Compact => "Compact",
            };
            layout_body = layout_body.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(format!(
                        "Current: {} · {density} · {} pinned",
                        layout_name(self.layout),
                        self.pinned_columns.len()
                    )),
            );
        } else {
            layout_body = layout_body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(div().flex_1().text_sm().child("Default row layout"))
                    .child(layout_trigger),
            );
        }
        let (header_align, value_align) = match &self.modal {
            Some(Modal::Settings {
                header_align,
                value_align,
                ..
            }) => (*header_align, *value_align),
            _ => (
                flowlist_core::model::ColumnAlign::Center,
                flowlist_core::model::ColumnAlign::Center,
            ),
        };
        layout_body = layout_body
            .child(widgets::divider(theme))
            .child(
                div()
                    .pt_1()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text_faint)
                    .child("Column alignment"),
            )
            .child(self.settings_align_row(
                "Column headers",
                "settings-align-header",
                header_align,
                true,
                cx,
            ))
            .child(self.settings_align_row(
                "Column items",
                "settings-align-value",
                value_align,
                false,
                cx,
            ));
        let layout_card = self.settings_card("Layout", None, layout_body);
        let toolbar_labels = matches!(
            &self.modal,
            Some(Modal::Settings {
                toolbar_labels: true,
                ..
            })
        );
        let toolbar_card = self.settings_card(
            "Toolbar",
            Some("Small titles under header icons."),
            div().flex().flex_col().gap_2().child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().flex_1().text_sm().child("Show button titles"))
                    .child(
                        div()
                            .on_children_prepainted(
                                self.theme_probe("toolbar-labels-toggle".to_string()),
                            )
                            .id("toolbar-labels-toggle")
                            .child(widgets::switch(theme, toolbar_labels))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Modal::Settings { toolbar_labels, .. }) =
                                    &mut this.modal
                                {
                                    *toolbar_labels = !*toolbar_labels;
                                }
                                cx.notify();
                            })),
                    ),
            ),
        );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(theme_card)
            .child(accent)
            .when(cfg!(target_os = "macos"), |this| {
                this.child(app_background_card)
            })
            .child(language_card)
            .child(solid_card)
            .when(cfg!(target_os = "macos"), |this| this.child(icon_card))
            .child(layout_card)
            .child(toolbar_card)
            .when(cfg!(target_os = "macos"), |this| this.child(window_card))
            .into_any_element()
    }

    /// Plain's accent row. Presets carry a tone for each mode; the picker edits
    /// the appearance that is currently on screen, so a custom colour can be
    /// tuned separately for light and dark.
    fn render_plain_accent(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some(Modal::Settings {
            appearance,
            accent_light,
            accent_dark,
            ..
        }) = &self.modal
        else {
            return div().into_any_element();
        };
        let appearance = *appearance;
        // An accent set for one appearance is inherited by the other until it
        // gets a tone of its own, so the swatch and hex must show the colour
        // the window is actually painting, not a reset to ink.
        let current = super::accent_for(appearance, *accent_light, *accent_dark);
        // With no custom tone the accent is Plain's ink, and the row has to
        // say so: the swatch, hex and marker all follow the painted colour.
        let ink = match appearance {
            Appearance::Light => 0x181818,
            Appearance::Dark => 0xF2F2F2,
        };
        let effective = current.unwrap_or(ink);
        let resolved = theme::readable_plain_accent(effective, appearance);
        let (hue, saturation, value) = theme::rgb_to_hsv(effective);
        // A neutral ink has no hue to show; park the strip on a vivid blue so
        // the first drag in the square yields a colour rather than grey.
        let hue = if saturation < 0.08 { 0.60 } else { hue };
        let hue_color = theme::hsv_to_rgb(hue, 1.0, 1.0);
        let preview = div()
            .size(px(24.))
            .rounded_full()
            .border_1()
            .border_color(theme.border)
            .bg(gpui::rgb(resolved));

        let mut presets = div().flex().flex_wrap().items_center().gap_2();
        for preset in PLAIN_ACCENTS {
            let active = effective == preset.color(appearance);
            let slug = preset.name.to_lowercase();
            presets = presets.child(
                div()
                    .on_children_prepainted(self.theme_probe(format!("accent:{slug}")))
                    .child(
                        div()
                            .id(super::sid(format!("accent-{slug}")))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(24.))
                            .rounded_full()
                            .border_2()
                            .border_color(if active { theme.text } else { theme.border })
                            .bg(gpui::rgb(preset.color(appearance)))
                            .cursor_pointer()
                            .hover(|style| style.border_color(theme.accent))
                            .flow_tip(self, cx, theme, preset.name)
                            .when(active, |this| {
                                let ink = if appearance == Appearance::Light {
                                    theme.text
                                } else {
                                    theme.bg
                                };
                                this.child(icons::icon(Icon::Check, 11.0, ink))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_plain_accents(Some(preset.light), Some(preset.dark), cx);
                            })),
                    ),
            );
        }

        // Saturation/value square. The marker is positioned from the derived
        // HSV, so presets, swatches and the picker always point at one colour.
        const SV_W: f32 = 176.0;
        const SV_H: f32 = 84.0;
        const HUE_H: f32 = 12.0;
        let sv_bounds: Rc<RefCell<Option<Bounds<gpui::Pixels>>>> = Rc::new(RefCell::new(None));
        let sv_boxes = self.theme_boxes.clone();
        let sv_probe = sv_bounds.clone();
        let sv_down = sv_bounds.clone();
        let sv_move = sv_bounds.clone();
        let sv_square = div()
            .relative()
            .w(px(SV_W))
            .h(px(SV_H))
            .rounded_md()
            .overflow_hidden()
            .cursor(CursorStyle::Crosshair)
            .bg(gpui::rgb(hue_color))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(gpui::linear_gradient(
                        90.,
                        gpui::linear_color_stop(gpui::white(), 0.),
                        gpui::linear_color_stop(gpui::transparent_black(), 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(gpui::linear_gradient(
                        0.,
                        gpui::linear_color_stop(gpui::transparent_black(), 0.),
                        gpui::linear_color_stop(gpui::black(), 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .left(px(saturation * SV_W - 5.0))
                    .top(px((1.0 - value) * SV_H - 5.0))
                    .size(px(10.))
                    .rounded_full()
                    .border_2()
                    .border_color(gpui::white())
                    .shadow_lg(),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    let Some(bounds) = *sv_down.borrow() else {
                        return;
                    };
                    let x =
                        ((event.position.x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0);
                    let y =
                        ((event.position.y - bounds.origin.y) / bounds.size.height).clamp(0.0, 1.0);
                    this.set_plain_accent(appearance, Some(theme::hsv_to_rgb(hue, x, 1.0 - y)), cx);
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, event: &gpui::MouseMoveEvent, _, cx| {
                    if event.pressed_button != Some(gpui::MouseButton::Left) {
                        return;
                    }
                    let Some(bounds) = *sv_move.borrow() else {
                        return;
                    };
                    let x =
                        ((event.position.x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0);
                    let y =
                        ((event.position.y - bounds.origin.y) / bounds.size.height).clamp(0.0, 1.0);
                    this.set_plain_accent(appearance, Some(theme::hsv_to_rgb(hue, x, 1.0 - y)), cx);
                }),
            );
        let sv = div()
            .w(px(SV_W))
            .h(px(SV_H))
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    *sv_probe.borrow_mut() = Some(*bounds);
                    sv_boxes.borrow_mut().insert(
                        "accent-sv".to_string(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .child(sv_square);

        // Hue strip: six fixed-width gradients make a continuous wheel without
        // a shader, and the marker is a thin white line over the chosen hue.
        let hue_bounds: Rc<RefCell<Option<Bounds<gpui::Pixels>>>> = Rc::new(RefCell::new(None));
        let hue_boxes = self.theme_boxes.clone();
        let hue_probe = hue_bounds.clone();
        let hue_down = hue_bounds.clone();
        let hue_move = hue_bounds.clone();
        let segment = (SV_W / 6.0).ceil();
        let mut hue_bar = div()
            .relative()
            .flex()
            .w(px(SV_W))
            .h(px(HUE_H))
            .rounded_full()
            .overflow_hidden()
            .cursor(CursorStyle::Crosshair);
        for step in 0..6 {
            let from = theme::hsv_to_rgb(step as f32 / 6.0, 1.0, 1.0);
            let to = theme::hsv_to_rgb((step + 1) as f32 / 6.0, 1.0, 1.0);
            hue_bar = hue_bar.child(div().w(px(segment)).h(px(HUE_H)).flex_shrink_0().bg(
                gpui::linear_gradient(
                    90.,
                    gpui::linear_color_stop(gpui::rgb(from), 0.),
                    gpui::linear_color_stop(gpui::rgb(to), 1.),
                ),
            ));
        }
        let hue_bar = hue_bar
            .child(
                div()
                    .absolute()
                    .left(px(hue * SV_W - 2.0))
                    .top_0()
                    .w(px(4.))
                    .h(px(HUE_H))
                    .rounded_full()
                    .border_1()
                    .border_color(gpui::white())
                    .bg(gpui::transparent_black()),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    let Some(bounds) = *hue_down.borrow() else {
                        return;
                    };
                    let x =
                        ((event.position.x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0);
                    this.set_plain_accent(
                        appearance,
                        Some(theme::hsv_to_rgb(x, saturation.max(0.55), value.max(0.55))),
                        cx,
                    );
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, event: &gpui::MouseMoveEvent, _, cx| {
                    if event.pressed_button != Some(gpui::MouseButton::Left) {
                        return;
                    }
                    let Some(bounds) = *hue_move.borrow() else {
                        return;
                    };
                    let x =
                        ((event.position.x - bounds.origin.x) / bounds.size.width).clamp(0.0, 1.0);
                    this.set_plain_accent(
                        appearance,
                        Some(theme::hsv_to_rgb(x, saturation.max(0.55), value.max(0.55))),
                        cx,
                    );
                }),
            );
        let hue_bar = div()
            .w(px(SV_W))
            .h(px(HUE_H))
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    *hue_probe.borrow_mut() = Some(*bounds);
                    hue_boxes.borrow_mut().insert(
                        "accent-hue".to_string(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .child(hue_bar);

        let picker = div().flex().flex_col().gap_2().child(sv).child(hue_bar);

        let note = match &self.modal {
            Some(Modal::Settings { accent_note, .. }) => accent_note.clone(),
            _ => None,
        };
        let meta = div()
            .flex()
            .items_center()
            .gap_2()
            .child(preview)
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text)
                    .child(theme::hex(resolved)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(format!("Accent · {}", appearance.label())),
            );
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("accent-pick".to_string()))
                    .child(
                        div()
                            .id(super::sid("accent-pick"))
                            .child(widgets::button_with_icon(
                                theme,
                                Icon::Eyedropper,
                                "Pick from screen",
                                false,
                            ))
                            .flow_tip(self, cx, theme, "Sample any pixel — background included")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick_accent_from_screen(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("accent-reset".to_string()))
                    .child(
                        div()
                            .id(super::sid("accent-reset"))
                            .child(widgets::button(theme, "Reset to ink", false))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_plain_accents(None, None, cx);
                            })),
                    ),
            );

        self.settings_card(
            "Accent",
            Some(
                "Presets set both appearances; 1–9 picks one.",
            ),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(presets)
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_4()
                        .child(picker)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(meta)
                                .child(
                                    div()
                                        .max_w(px(260.))
                                        .text_xs()
                                        .text_color(theme.text_faint)
                                        .child(
                                            "Square: saturation and brightness. Strip: hue. Eyedropper samples the screen.",
                                        ),
                                )
                                .child(actions)
                                .when(note.is_some(), |this| {
                                    this.child(
                                        div()
                                            .max_w(px(260.))
                                            .text_xs()
                                            .text_color(theme.danger)
                                            .child(note.unwrap_or_default()),
                                    )
                                }),
                        ),
                ),
        )
    }

    /// Open the system eyedropper. It resolves outside this process, so the
    /// modal polls a shared slot rather than blocking the frame. Cancelling
    /// the sampler leaves the accent untouched.
    fn pick_accent_from_screen(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::Settings {
            appearance,
            accent_note,
            ..
        }) = &mut self.modal
        else {
            return;
        };
        let appearance = *appearance;
        *accent_note = None;
        let slot: screen_picker::PickSlot = Rc::new(RefCell::new(None));
        if !screen_picker::sample(slot.clone()) {
            if let Some(Modal::Settings { accent_note, .. }) = &mut self.modal {
                *accent_note = Some("Screen sampling is not available here.".to_string());
            }
            cx.notify();
            return;
        }
        cx.spawn(async move |this, cx| {
            // A cancelled sampler may never call back on older systems, so the
            // wait is bounded rather than open-ended.
            for _ in 0..300 {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                match slot.borrow_mut().take() {
                    None => continue,
                    Some(None) => return,
                    Some(Some(color)) => {
                        this.update(cx, |this, cx| {
                            this.apply_picked_accent(appearance, color, cx);
                        })
                        .ok();
                        return;
                    }
                }
            }
            this.update(cx, |this, cx| {
                if let Some(Modal::Settings { accent_note, .. }) = &mut this.modal {
                    *accent_note = Some("The screen picker timed out.".to_string());
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Store the sampled pixel in the tone that is on screen, clamped the same
    /// way the picker is so the stored hex is what the window actually paints.
    fn apply_picked_accent(&mut self, appearance: Appearance, color: u32, cx: &mut Context<Self>) {
        let resolved = theme::readable_plain_accent(color, appearance);
        self.set_plain_accent(appearance, Some(resolved), cx);
    }

    fn set_plain_accent(
        &mut self,
        appearance: Appearance,
        color: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        let Some(Modal::Settings {
            theme,
            appearance: mode,
            accent_light,
            accent_dark,
            ..
        }) = &mut self.modal
        else {
            return;
        };
        match appearance {
            Appearance::Light => *accent_light = color,
            Appearance::Dark => *accent_dark = color,
        }
        let (kind, mode) = (*theme, *mode);
        self.theme = self.preview_theme(kind, mode);
        cx.notify();
    }

    pub(super) fn set_plain_accents(
        &mut self,
        light: Option<u32>,
        dark: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        let Some(Modal::Settings {
            theme,
            appearance,
            accent_light,
            accent_dark,
            ..
        }) = &mut self.modal
        else {
            return;
        };
        *accent_light = light;
        *accent_dark = dark;
        let (kind, mode) = (*theme, *appearance);
        self.theme = self.preview_theme(kind, mode);
        cx.notify();
    }

    fn render_reminder_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let snooze_minutes = match &self.modal {
            Some(Modal::Settings {
                fullscreen_snooze_minutes,
                ..
            }) => *fullscreen_snooze_minutes,
            _ => 15,
        };
        // Reminders are a per-device setting, unlike the library defaults in
        // the next card. The toggle is a draft until Save, matching Vim mode.
        let reminders = matches!(
            &self.modal,
            Some(Modal::Settings {
                notifications: true,
                ..
            })
        );
        let keep_running_for_reminders = matches!(
            &self.modal,
            Some(Modal::Settings {
                keep_running_for_reminders: true,
                ..
            })
        );
        let fullscreen_reminders = matches!(
            &self.modal,
            Some(Modal::Settings {
                fullscreen_reminders: true,
                ..
            })
        );
        let pause_media_on_reminder = matches!(
            &self.modal,
            Some(Modal::Settings {
                pause_media_on_reminder: true,
                ..
            })
        );
        let (
            reminder_style,
            reminder_match,
            reminder_wallpaper_light,
            reminder_wallpaper_dark,
            reminder_wallpaper_separate,
            reminder_use_wallpaper,
            reminder_opacity,
            reminder_wallpaper_note,
        ) = match &self.modal {
            Some(Modal::Settings {
                reminder_background,
                reminder_match_theme,
                reminder_wallpaper_light,
                reminder_wallpaper_dark,
                reminder_wallpaper_separate,
                reminder_use_wallpaper,
                reminder_wallpaper_opacity,
                reminder_wallpaper_note,
                ..
            }) => (
                *reminder_background,
                *reminder_match_theme,
                reminder_wallpaper_light.clone(),
                reminder_wallpaper_dark.clone(),
                *reminder_wallpaper_separate,
                *reminder_use_wallpaper,
                *reminder_wallpaper_opacity,
                reminder_wallpaper_note.clone(),
            ),
            _ => (
                super::background::AbstractStyle::Aurora,
                true,
                None,
                None,
                false,
                false,
                0.35,
                None,
            ),
        };
        let reminder_wallpaper = if reminder_wallpaper_separate {
            match theme.appearance() {
                Appearance::Light => reminder_wallpaper_light.clone(),
                Appearance::Dark => reminder_wallpaper_dark.clone(),
            }
        } else {
            reminder_wallpaper_light.clone()
        };
        let has_reminder_wallpaper = reminder_wallpaper_light.is_some()
            || (reminder_wallpaper_separate && reminder_wallpaper_dark.is_some());
        let draft_backdrop = if reminder_use_wallpaper {
            reminder_wallpaper
                .clone()
                .map(|path| super::reminder::ReminderBackdrop::Wallpaper(path, reminder_opacity))
                .unwrap_or_else(|| {
                    super::reminder::ReminderBackdrop::Abstract(if reminder_match {
                        super::background::AbstractStyle::for_theme(theme.kind())
                    } else {
                        reminder_style
                    })
                })
        } else {
            super::reminder::ReminderBackdrop::Abstract(if reminder_match {
                super::background::AbstractStyle::for_theme(theme.kind())
            } else {
                reminder_style
            })
        };
        let permission = self.notification_permission;
        let supported = super::notifications::supported();
        let blocked = super::notifications::signature_blocked();
        // The status describes the toggle first. A permission is only relevant
        // while reminders are switched on; showing "Allowed" next to an off
        // toggle read as if reminders were active.
        let status = if !supported {
            if cfg!(target_os = "windows") {
                "Notifications need the installed Flowlist app."
            } else {
                "Notifications need the packaged Flowlist.app."
            }
        } else if !reminders {
            "Off"
        } else if blocked {
            "Blocked for this ad-hoc build"
        } else if permission.allowed() {
            "On"
        } else if permission == super::notifications::Permission::Denied {
            if cfg!(target_os = "windows") {
                "Turned off in Windows Settings"
            } else {
                "Denied in System Settings"
            }
        } else if cfg!(target_os = "windows") {
            "Checking Windows notification settings…"
        } else {
            "Waiting for macOS permission…"
        };
        let notification_error = if reminders {
            super::notifications::last_error()
        } else {
            None
        };
        let mut actions = div().flex().flex_wrap().items_center().gap_2();
        if supported && reminders && permission.allowed() && !blocked {
            actions = actions.child(
                div()
                    .on_children_prepainted(self.theme_probe("notify-test".to_string()))
                    .id("notify-test")
                    .child(widgets::button(theme, "Send test", false))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if super::notifications::send_test() {
                            this.toast = Some("Test notification sent".to_string());
                        } else {
                            this.toast = Some("Allow notifications first".to_string());
                        }
                        cx.notify();
                    })),
            );
        }
        if fullscreen_reminders {
            actions = actions.child(
                div()
                    .on_children_prepainted(self.theme_probe("fullscreen-test".to_string()))
                    .id("fullscreen-test")
                    .child(widgets::button(theme, "Send full-screen test", false))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.send_fullscreen_test(
                            draft_backdrop.clone(),
                            snooze_minutes,
                            pause_media_on_reminder,
                            cx,
                        );
                    })),
            );
        }
        if supported
            && reminders
            && !blocked
            && permission == super::notifications::Permission::Denied
        {
            actions = actions.child(
                div()
                    .on_children_prepainted(self.theme_probe("notify-settings".to_string()))
                    .id("notify-settings")
                    .child(widgets::button(
                        theme,
                        if cfg!(target_os = "windows") {
                            "Open Windows Settings"
                        } else {
                            "Open System Settings"
                        },
                        false,
                    ))
                    .on_click(cx.listener(|_, _, _, cx| {
                        super::notifications::open_settings();
                        cx.notify();
                    })),
            );
        }
        let reminders_card = self.settings_card(
            "Notifications",
            Some(
                "Due-date notifications, plus opt-in full-screen reminders per item.",
            ),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(div().text_sm().child("Due reminders"))
                                .child(
                                    div()
                                        .text_xs()
                                        .whitespace_normal()
                                        .text_color(theme.text_faint)
                                        .child(status),
                                ),
                        )
                        .child(
                            div()
                                .on_children_prepainted(self.theme_probe("notify-toggle".to_string()))
                                .id("notify-toggle")
                                .child(widgets::switch(theme, reminders))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings { notifications, .. }) =
                                        &mut this.modal
                                    {
                                        *notifications = !*notifications;
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .whitespace_normal()
                        .text_color(theme.text_faint)
                        .child(
                            "Date-only at 09:00; timestamped at their time. Next 30 days.",
                        ),
                )
                .when(cfg!(target_os = "windows") && reminders, |this| {
                    this.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .child("Keep reminders running when I close"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .whitespace_normal()
                                            .text_color(theme.text_faint)
                                            .child("Closing minimizes Flowlist; Ctrl+Q quits."),
                                    ),
                            )
                            .child(
                                div()
                                    .on_children_prepainted(
                                        self.theme_probe("notify-background-toggle".to_string()),
                                    )
                                    .id("notify-background-toggle")
                                    .child(widgets::switch(theme, keep_running_for_reminders))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(Modal::Settings {
                                            keep_running_for_reminders,
                                            ..
                                        }) = &mut this.modal
                                        {
                                            *keep_running_for_reminders =
                                                !*keep_running_for_reminders;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                })
                .when(cfg!(target_os = "windows") && reminders, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(theme.text_faint)
                            .child(
                                "Windows reminders appear while Flowlist is running or minimized.",
                            ),
                    )
                })
                .when_some(notification_error, |this, error| {
                    this.child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(theme.warning)
                            .child(error),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(div().text_sm().child("Full-screen reminders"))
                                .child(
                                    div()
                                        .text_xs()
                                        .whitespace_normal()
                                        .text_color(theme.text_faint)
                                        .child(
                                            "Only items marked for full-screen reminders.",
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("notify-fullscreen-toggle".to_string()),
                                )
                                .id("notify-fullscreen-toggle")
                                .child(widgets::switch(theme, fullscreen_reminders))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        fullscreen_reminders,
                                        ..
                                    }) = &mut this.modal
                                    {
                                        *fullscreen_reminders = !*fullscreen_reminders;
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .when(
                    cfg!(any(target_os = "macos", target_os = "windows")),
                    |this| this.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(div().text_sm().child(
                                    "Pause media on full-screen reminders",
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .whitespace_normal()
                                        .text_color(theme.text_faint)
                                        .child(
                                            "Pause the player while the reminder is open.",
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe(
                                        "notify-fullscreen-media-toggle".to_string(),
                                    ),
                                )
                                .id("notify-fullscreen-media-toggle")
                                .child(widgets::switch(theme, pause_media_on_reminder))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        pause_media_on_reminder,
                                        ..
                                    }) = &mut this.modal
                                    {
                                        *pause_media_on_reminder =
                                            !*pause_media_on_reminder;
                                    }
                                    cx.notify();
                                })),
                        ),
                ))
                .when(cfg!(target_os = "macos") && pause_media_on_reminder, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(theme.warning)
                            .child(
                                "macOS requires Device control and data access for media control. Allow Flowlist in System Settings → Privacy & Security.",
                            ),
                    )
                })
                .when(cfg!(target_os = "windows") && pause_media_on_reminder, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(theme.text_faint)
                            .child(
                                "Pauses the current Windows media session. Players that do not expose one are left alone.",
                            ),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child("Snooze length"),
                        )
                        .child({
                            let mut row = div().flex().flex_wrap().items_center().gap_1();
                            for minutes in [15u32, 30, 60] {
                                let label = if minutes == 60 {
                                    "1 hour".to_string()
                                } else {
                                    format!("{minutes} min")
                                };
                                let active = snooze_minutes == minutes;
                                let key = format!("snooze-length:{minutes}");
                                row = row.child(
                                    div()
                                        .id(super::sid(key))
                                        .cursor_pointer()
                                        .child(widgets::toggle_chip(theme, label, active))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(Modal::Settings {
                                                fullscreen_snooze_minutes,
                                                ..
                                            }) = &mut this.modal
                                            {
                                                *fullscreen_snooze_minutes = minutes;
                                            }
                                            cx.notify();
                                        })),
                                );
                            }
                            row
                        }),
                )
                .child(actions)
                .when(blocked, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(theme.danger)
                            .child(
                                "macOS only grants notifications to a signed app. Build with an Apple Development or Developer ID certificate to enable reminders (see docs/packaging.md).",
                            ),
                    )
                }),
        );
        let mut background_body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(div().text_sm().child("Match theme"))
                            .child(
                                div()
                                    .text_xs()
                                    .whitespace_normal()
                                    .text_color(theme.text_faint)
                                    .child("Use the current theme's abstract style."),
                            ),
                    )
                    .child(
                        div()
                            .id("reminder-background-match")
                            .child(widgets::switch(theme, reminder_match))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Modal::Settings {
                                    reminder_match_theme,
                                    reminder_use_wallpaper,
                                    ..
                                }) = &mut this.modal
                                {
                                    *reminder_match_theme = !*reminder_match_theme;
                                    if *reminder_match_theme {
                                        *reminder_use_wallpaper = false;
                                    }
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("Abstract style"),
            );
        let mut styles = div().flex().flex_wrap().items_center().gap_1();
        for style in super::background::AbstractStyle::ALL {
            let active = !reminder_match && reminder_style == style;
            let follows = reminder_match
                && super::background::AbstractStyle::for_theme(theme.kind()) == style;
            let key = format!("reminder-background:{}", style.slug());
            styles = styles.child(
                div()
                    .on_children_prepainted(
                        self.theme_probe(format!("reminder-style-{}", style.slug())),
                    )
                    .id(super::sid(key))
                    .w(px(84.))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .cursor_pointer()
                    .child(
                        div()
                            .rounded_md()
                            .border_2()
                            .border_color(if active || follows {
                                theme.accent
                            } else {
                                theme.border_soft
                            })
                            .child(super::background::preview(style, theme)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if active || follows {
                                theme.accent
                            } else {
                                theme.text_dim
                            })
                            .child(style.label()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Modal::Settings {
                            reminder_background,
                            reminder_match_theme,
                            reminder_use_wallpaper,
                            ..
                        }) = &mut this.modal
                        {
                            *reminder_background = style;
                            *reminder_match_theme = false;
                            *reminder_use_wallpaper = false;
                        }
                        cx.notify();
                    })),
            );
        }
        background_body = background_body.child(styles);
        background_body = background_body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div().text_sm().child(
                                "Use separate reminder backgrounds for light and dark modes",
                            ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .whitespace_normal()
                                .text_color(theme.text_faint)
                                .child("Off: one background. On: light and dark separately."),
                        ),
                )
                .child(
                    div()
                        .on_children_prepainted(
                            self.theme_probe("reminder-wallpaper-separate-toggle".to_string()),
                        )
                        .id("reminder-wallpaper-separate-toggle")
                        .child(widgets::switch(theme, reminder_wallpaper_separate))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Modal::Settings {
                                reminder_wallpaper_separate,
                                reminder_wallpaper_light,
                                reminder_wallpaper_dark,
                                ..
                            }) = &mut this.modal
                            {
                                *reminder_wallpaper_separate = !*reminder_wallpaper_separate;
                                if *reminder_wallpaper_separate && reminder_wallpaper_dark.is_none()
                                {
                                    *reminder_wallpaper_dark = reminder_wallpaper_light.clone();
                                }
                                if !*reminder_wallpaper_separate
                                    && reminder_wallpaper_light.is_none()
                                {
                                    *reminder_wallpaper_light = reminder_wallpaper_dark.clone();
                                }
                            }
                            cx.notify();
                        })),
                ),
        );
        if has_reminder_wallpaper {
            background_body = background_body
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(div().text_sm().child("Use custom background"))
                                .child(
                                    div()
                                        .text_xs()
                                        .whitespace_normal()
                                        .text_color(theme.text_faint)
                                        .child("Uses the background below."),
                                ),
                        )
                        .child(
                            div()
                                .id("reminder-background-wallpaper")
                                .child(widgets::switch(theme, reminder_use_wallpaper))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        reminder_use_wallpaper,
                                        reminder_match_theme,
                                        ..
                                    }) = &mut this.modal
                                    {
                                        *reminder_use_wallpaper = !*reminder_use_wallpaper;
                                        if *reminder_use_wallpaper {
                                            *reminder_match_theme = false;
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .when(reminder_use_wallpaper, |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_faint)
                                    .child("Background opacity"),
                            )
                            .child(self.opacity_slider(
                                OpacityTarget::Reminder,
                                reminder_opacity,
                                "reminder-opacity",
                                cx,
                            )),
                    )
                });
        }
        let reminder_modes: &[Appearance] = if reminder_wallpaper_separate {
            &[Appearance::Light, Appearance::Dark]
        } else {
            &[Appearance::Light]
        };
        for &mode in reminder_modes {
            let path = match mode {
                Appearance::Light => reminder_wallpaper_light.clone(),
                Appearance::Dark => reminder_wallpaper_dark.clone(),
            };
            let choose_id = match mode {
                Appearance::Light => "reminder-background-choose",
                Appearance::Dark => "reminder-background-choose-dark",
            };
            let choose_probe = match mode {
                Appearance::Light => "settings-choose-reminder-wallpaper".to_string(),
                Appearance::Dark => "settings-choose-reminder-wallpaper-dark".to_string(),
            };
            let remove_id = match mode {
                Appearance::Light => "reminder-background-remove",
                Appearance::Dark => "reminder-background-remove-dark",
            };
            let title = if reminder_wallpaper_separate {
                format!("{} reminder background", mode.label())
            } else {
                "Reminder background".to_string()
            };
            let hint = if reminder_wallpaper_separate {
                format!("Shown while the app is {}.", mode.label().to_lowercase())
            } else {
                "Shown in both light and dark modes.".to_string()
            };
            let mut section = div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(div().text_sm().child(title))
                                .child(div().text_xs().text_color(theme.text_faint).child(hint)),
                        )
                        .when(
                            reminder_wallpaper_separate && theme.appearance() == mode,
                            |this| {
                                this.child(
                                    div().text_xs().text_color(theme.accent).child("On screen"),
                                )
                            },
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .on_children_prepainted(self.theme_probe(choose_probe))
                                .id(choose_id)
                                .child(widgets::button(
                                    theme,
                                    if path.is_some() {
                                        "Replace background"
                                    } else {
                                        "Choose background"
                                    },
                                    false,
                                ))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.choose_reminder_wallpaper(mode, cx);
                                })),
                        )
                        .when(path.is_some(), |this| {
                            this.child(
                                div()
                                    .id(remove_id)
                                    .child(widgets::button(theme, "Remove", false))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(Modal::Settings {
                                            reminder_wallpaper_light,
                                            reminder_wallpaper_dark,
                                            reminder_wallpaper_separate,
                                            reminder_use_wallpaper,
                                            ..
                                        }) = &mut this.modal
                                        {
                                            match mode {
                                                Appearance::Light => {
                                                    *reminder_wallpaper_light = None
                                                }
                                                Appearance::Dark => *reminder_wallpaper_dark = None,
                                            }
                                            let left = reminder_wallpaper_light.is_some()
                                                || (*reminder_wallpaper_separate
                                                    && reminder_wallpaper_dark.is_some());
                                            if !left {
                                                *reminder_use_wallpaper = false;
                                            }
                                        }
                                        cx.notify();
                                    })),
                            )
                        }),
                );
            if let Some(path) = &path {
                let name = super::background::wallpaper_display_name(&path, "reminder");
                section = section.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .pl_2()
                        .child(
                            img(path.clone())
                                .object_fit(ObjectFit::Cover)
                                .w(px(72.))
                                .h(px(48.))
                                .rounded_md()
                                .opacity(reminder_opacity),
                        )
                        .child(
                            div()
                                .max_w(px(180.))
                                .text_xs()
                                .whitespace_normal()
                                .text_color(theme.text_faint)
                                .child(name),
                        ),
                );
            }
            background_body = background_body.child(section);
        }
        if let Some(note) = &reminder_wallpaper_note {
            let success = {
                let lower = note.to_lowercase();
                lower.contains("saved") || lower.contains("selected")
            };
            background_body = background_body.child(
                div()
                    .text_xs()
                    .whitespace_normal()
                    .text_color(if success { theme.success } else { theme.danger })
                    .child(note.clone()),
            );
        }
        let default_defer = matches!(
            &self.modal,
            Some(Modal::Settings {
                default_defer_notification: true,
                ..
            })
        );
        let default_planned = matches!(
            &self.modal,
            Some(Modal::Settings {
                default_planned_notification: true,
                ..
            })
        );
        let default_latest = matches!(
            &self.modal,
            Some(Modal::Settings {
                default_latest_start_notification: true,
                ..
            })
        );
        let default_due = matches!(
            &self.modal,
            Some(Modal::Settings {
                default_due_notification: true,
                ..
            })
        );
        let mut defaults_body = div().flex().flex_col().gap_2();
        for (id, label, enabled) in [
            ("default-defer-notification", "Defer", default_defer),
            ("default-planned-notification", "Planned", default_planned),
            (
                "default-latest-start-notification",
                "Latest start",
                default_latest,
            ),
            ("default-due-notification", "Due", default_due),
        ] {
            defaults_body = defaults_body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().flex_1().text_sm().child(label))
                    .child(
                        div()
                            .on_children_prepainted(self.theme_probe(id.to_string()))
                            .id(id)
                            .child(widgets::switch(theme, enabled))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(Modal::Settings {
                                    default_defer_notification,
                                    default_planned_notification,
                                    default_latest_start_notification,
                                    default_due_notification,
                                    ..
                                }) = &mut this.modal
                                {
                                    match id {
                                        "default-defer-notification" => {
                                            *default_defer_notification =
                                                !*default_defer_notification
                                        }
                                        "default-planned-notification" => {
                                            *default_planned_notification =
                                                !*default_planned_notification
                                        }
                                        "default-latest-start-notification" => {
                                            *default_latest_start_notification =
                                                !*default_latest_start_notification
                                        }
                                        _ => *default_due_notification = !*default_due_notification,
                                    }
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        defaults_body = defaults_body.child(self.render_modal_field(6, cx));
        let default_notifications_card = self.settings_card(
            "Default notifications",
            Some("Every item by default. Latest start is due minus estimate."),
            defaults_body,
        );
        let reminder_background_card = self.settings_card(
            "Reminder background",
            Some("Abstract backdrop or your own image. The main window is unaffected."),
            background_body,
        );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(reminders_card)
            .child(default_notifications_card)
            .child(reminder_background_card)
            .into_any_element()
    }

    fn render_calendar_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let calendar_events = matches!(
            &self.modal,
            Some(Modal::Settings {
                calendar_events: true,
                ..
            })
        );
        let calendar_hidden = match &self.modal {
            Some(Modal::Settings {
                calendar_hidden, ..
            }) => calendar_hidden.clone(),
            _ => BTreeSet::new(),
        };
        let calendar_permission = super::calendar::permission();
        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .child("Show Calendar events in Forecast"),
                    )
                    .child(
                        div()
                            .on_children_prepainted(
                                self.theme_probe("settings-calendar-events".to_string()),
                            )
                            .id("settings-calendar-events")
                            .child(widgets::switch(theme, calendar_events))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(Modal::Settings {
                                    calendar_events, ..
                                }) = &mut this.modal
                                {
                                    *calendar_events = !*calendar_events;
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .whitespace_normal()
                    .text_color(if calendar_permission.allowed() {
                        theme.success
                    } else {
                        theme.text_faint
                    })
                    .child(format!("Calendar access: {}", calendar_permission.label())),
            );
        if !calendar_permission.allowed() {
            let can_ask = matches!(
                calendar_permission,
                super::calendar::Permission::Unknown | super::calendar::Permission::NotDetermined
            );
            let label = if can_ask {
                "Allow Calendar access"
            } else {
                "Open Calendar privacy settings"
            };
            body = body.child(
                div()
                    .id("calendar-permission-button")
                    .w(px(220.))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.field)
                    .text_xs()
                    .text_color(theme.accent)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(label)
                    .on_click(cx.listener(move |_this, _, _, cx| {
                        if can_ask {
                            super::calendar::request_permission();
                        } else {
                            super::calendar::open_settings();
                        }
                        cx.notify();
                    })),
            );
        }
        let main_card = self.settings_card(
            "Event defaults",
            Some("Read-only macOS events in Forecast."),
            body,
        );
        let mut calendars = div().flex().flex_col().gap_2();
        if calendar_permission.allowed() && !self.calendar_calendars.is_empty() {
            for calendar in &self.calendar_calendars {
                let id = calendar.id.clone();
                let hidden = calendar_hidden.contains(&id);
                let color: gpui::Hsla = calendar
                    .color
                    .map(|color| rgb(color).into())
                    .unwrap_or(theme.accent);
                calendars = calendars.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .flex_1()
                                .min_w_0()
                                .child(div().size(px(7.)).rounded_full().bg(color))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_sm()
                                        .child(calendar.title.clone()),
                                )
                                .when_some(calendar.source.clone(), |this, source| {
                                    this.child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(theme.text_faint)
                                            .child(source),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe(format!("calendar-keep:{id}")),
                                )
                                .id(super::sid(format!("calendar-keep:{id}")))
                                .child(widgets::switch(theme, !hidden))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        calendar_hidden, ..
                                    }) = &mut this.modal
                                    {
                                        if !calendar_hidden.remove(&id) {
                                            calendar_hidden.insert(id.clone());
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                );
            }
        } else if calendar_permission.allowed() {
            calendars = calendars.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("No calendars are available."),
            );
        }
        let calendars_card =
            self.settings_card("Calendars", Some("New calendars start on."), calendars);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(main_card)
            .child(calendars_card)
            .into_any_element()
    }

    fn render_workflow_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let vim = matches!(&self.modal, Some(Modal::Settings { vim_mode: true, .. }));
        let keyboard = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .id("modal-vim-mode")
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .cursor_pointer()
                    .child(div().flex_1().text_sm().child("Vim mode"))
                    .child(widgets::switch(theme, vim))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Settings { vim_mode, .. }) = &mut this.modal {
                            *vim_mode = !*vim_mode;
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .whitespace_normal()
                    .text_color(theme.text_faint)
                    .child(
                        platform_keys("hjkl motions, counts, operators and pane focus. ⌘ shortcuts stay available."),
                    ),
            );
        let close_capture = matches!(
            &self.modal,
            Some(Modal::Settings {
                close_capture_after_paste: true,
                ..
            })
        );
        let capture_card = self.settings_card(
            "Quick capture",
            Some(PASTE_OUTLINE_HINT),
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .child("Close after pasting an outline"),
                )
                .child({
                    let boxes = self.settings_toggle_boxes.clone();
                    div()
                        .on_children_prepainted(move |bounds, _, _| {
                            if let Some(bounds) = bounds.first() {
                                boxes.borrow_mut().insert(
                                    "settings-capture-close".to_string(),
                                    [
                                        f32::from(bounds.origin.x),
                                        f32::from(bounds.origin.y),
                                        f32::from(bounds.size.width),
                                        f32::from(bounds.size.height),
                                    ],
                                );
                            }
                        })
                        .id("modal-capture-close")
                        .child(widgets::switch(theme, close_capture))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Modal::Settings {
                                close_capture_after_paste,
                                ..
                            }) = &mut this.modal
                            {
                                *close_capture_after_paste = !*close_capture_after_paste;
                            }
                            cx.notify();
                        }))
                }),
        );
        let keep_subtasks = matches!(
            &self.modal,
            Some(Modal::Settings {
                keep_completed_subtasks: true,
                ..
            })
        );
        let subtasks_card = self.settings_card(
            "Subtasks",
            Some("Keep finished subtasks under their parent."),
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().flex_1().text_sm().child("Keep completed subtasks"))
                .child(
                    div()
                        .on_children_prepainted(
                            self.theme_probe("keep-subtasks-toggle".to_string()),
                        )
                        .id("keep-subtasks-toggle")
                        .child(widgets::switch(theme, keep_subtasks))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Modal::Settings {
                                keep_completed_subtasks,
                                ..
                            }) = &mut this.modal
                            {
                                *keep_completed_subtasks = !*keep_completed_subtasks;
                            }
                            cx.notify();
                        })),
                ),
        );
        let due_counts = matches!(
            &self.modal,
            Some(Modal::Settings {
                forecast_due_counts: true,
                ..
            })
        );
        let forecast_flagged = matches!(
            &self.modal,
            Some(Modal::Settings {
                forecast_flagged: true,
                ..
            })
        );
        let forecast_due_only = matches!(
            &self.modal,
            Some(Modal::Settings {
                forecast_due_only: true,
                ..
            })
        );
        let forecast_tag_button = div()
            .on_children_prepainted(self.theme_probe("settings-forecast-tag-pick".to_string()))
            .id("settings-forecast-tag-pick")
            .child(widgets::button(theme, "Choose tag", false))
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_forecast_tag_menu_open = !this.settings_forecast_tag_menu_open;
                cx.notify();
            }));
        let forecast_card = self.settings_card(
            "Forecast",
            Some("Forecast tag and flagged undated actions; badges can count due work only."),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_end()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(self.render_modal_field(5, cx)),
                        )
                        .child(forecast_tag_button),
                )
                .child(self.render_modal_field(7, cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().flex_1().text_sm().child("Show flagged undated tasks"))
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("forecast-flagged-toggle".to_string()),
                                )
                                .id("forecast-flagged-toggle")
                                .child(widgets::switch(theme, forecast_flagged))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        forecast_flagged, ..
                                    }) = &mut this.modal
                                    {
                                        *forecast_flagged = !*forecast_flagged;
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().flex_1().text_sm().child("Count only due items"))
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("forecast-due-counts-toggle".to_string()),
                                )
                                .id("forecast-due-counts-toggle")
                                .child(widgets::switch(theme, due_counts))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        forecast_due_counts,
                                        ..
                                    }) = &mut this.modal
                                    {
                                        *forecast_due_counts = !*forecast_due_counts;
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().flex_1().text_sm().child("Show only due dates"))
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("forecast-due-only-toggle".to_string()),
                                )
                                .id("forecast-due-only-toggle")
                                .child(widgets::switch(theme, forecast_due_only))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        forecast_due_only, ..
                                    }) = &mut this.modal
                                    {
                                        *forecast_due_only = !*forecast_due_only;
                                    }
                                    cx.notify();
                                })),
                        ),
                ),
        );
        let focus_banner = matches!(
            &self.modal,
            Some(Modal::Settings {
                focus_banner: true,
                ..
            })
        );
        let focus_sidebar = match &self.modal {
            Some(Modal::Settings { focus_sidebar, .. }) => *focus_sidebar,
            _ => FocusSidebar::default(),
        };
        let notes_colors = matches!(
            &self.modal,
            Some(Modal::Settings {
                notes_colors: true,
                ..
            })
        );
        let inspector_notes_colors = matches!(
            &self.modal,
            Some(Modal::Settings {
                inspector_notes_colors: true,
                ..
            })
        );
        let notes_to_attachments = matches!(
            &self.modal,
            Some(Modal::Settings {
                notes_to_attachments: true,
                ..
            })
        );
        let notes_card = self.settings_card(
            "Notes",
            Some("Color Markdown and choose where note files are kept."),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .child("Colored note headings and lists"),
                        )
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("notes-colors-toggle".to_string()),
                                )
                                .id("notes-colors-toggle")
                                .child(widgets::switch(theme, notes_colors))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings { notes_colors, .. }) =
                                        &mut this.modal
                                    {
                                        *notes_colors = !*notes_colors;
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .child("Color Markdown in inspector notes"),
                        )
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("inspector-notes-colors-toggle".to_string()),
                                )
                                .id("inspector-notes-colors-toggle")
                                .child(widgets::switch(theme, inspector_notes_colors))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        inspector_notes_colors,
                                        ..
                                    }) = &mut this.modal
                                    {
                                        *inspector_notes_colors = !*inspector_notes_colors;
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .child("Add files from notes to Attachments"),
                        )
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("notes-to-attachments-toggle".to_string()),
                                )
                                .id("notes-to-attachments-toggle")
                                .child(widgets::switch(theme, notes_to_attachments))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings {
                                        notes_to_attachments,
                                        ..
                                    }) = &mut this.modal
                                    {
                                        *notes_to_attachments = !*notes_to_attachments;
                                    }
                                    cx.notify();
                                })),
                        ),
                ),
        );
        let auto_archive = matches!(
            &self.modal,
            Some(Modal::Settings {
                auto_archive: true,
                ..
            })
        );
        let archive_card = self.settings_card(
            "Archive",
            Some("Move closed projects out of the active library."),
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .text_sm()
                        .child("Auto archive done and dropped projects"),
                )
                .child(
                    div()
                        .on_children_prepainted(self.theme_probe("auto-archive-toggle".to_string()))
                        .id("auto-archive-toggle")
                        .child(widgets::switch(theme, auto_archive))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(Modal::Settings { auto_archive, .. }) = &mut this.modal {
                                *auto_archive = !*auto_archive;
                            }
                            cx.notify();
                        })),
                ),
        );
        let focus_sidebar_open = self.settings_focus_sidebar_menu_open;
        let focus_sidebar_modes = div()
            .on_children_prepainted(self.theme_probe("settings-focus-sidebar".to_string()))
            .child(
                div()
                    .id("settings-focus-sidebar")
                    .w(px(150.))
                    .h(px(26.))
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .rounded_md()
                    .border_1()
                    .border_color(if focus_sidebar_open {
                        theme.accent
                    } else {
                        theme.border
                    })
                    .bg(if focus_sidebar_open {
                        theme.selection
                    } else {
                        theme.field
                    })
                    .text_sm()
                    .text_color(if focus_sidebar_open {
                        theme.accent
                    } else {
                        theme.text
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .child(focus_sidebar.label())
                    .child(icons::icon(Icon::ChevronDown, 11.0, theme.text_faint))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings_focus_sidebar_menu_open =
                            !this.settings_focus_sidebar_menu_open;
                        cx.notify();
                    })),
            );
        let focus_card = self.settings_card(
            "Focus",
            Some(
                "The eye stays available. A new focus shows briefly when the banner is off. \
                 Hide mode removes unrelated rows only while a focus is active.",
            ),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .child("Keep the Focus banner visible"),
                        )
                        .child(
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("focus-banner-toggle".to_string()),
                                )
                                .id("focus-banner-toggle")
                                .child(widgets::switch(theme, focus_banner))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::Settings { focus_banner, .. }) =
                                        &mut this.modal
                                    {
                                        *focus_banner = !*focus_banner;
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(widgets::divider(theme))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.))
                                .gap_0p5()
                                .child(div().text_sm().child("Irrelevant sidebar rows"))
                                .child(
                                    div()
                                        .text_xs()
                                        .whitespace_normal()
                                        .text_color(theme.text_faint)
                                        .child(
                                            "While focused, grey out perspectives, views, \
                                             folders, projects, tags and priorities outside \
                                             the focus, or hide them. Clicking a greyed row \
                                             explains why it is unavailable.",
                                        ),
                                ),
                        )
                        .child(focus_sidebar_modes),
                ),
        );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.settings_card("Keyboard", None, keyboard))
            .child(capture_card)
            .child(subtasks_card)
            .child(forecast_card)
            .child(archive_card)
            .child(focus_card)
            .child(notes_card)
            .child(
                self.settings_card(
                    "Review and history",
                    Some("Library defaults; projects can override."),
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(self.render_modal_field(0, cx))
                        .child(self.render_modal_field(1, cx))
                        .child(self.render_modal_field(2, cx)),
                ),
            )
            .into_any_element()
    }

    fn render_new_tag(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some(Modal::NewTag {
            tab,
            query,
            results,
            highlight,
            searched,
            loading,
            chosen,
            ..
        }) = &self.modal
        else {
            return div().into_any_element();
        };
        let mut body = div().flex().flex_col().gap(px(10.));
        let general_active = *tab == TagFormTab::General;
        let geotag_active = *tab == TagFormTab::Geotag;
        let general_tab = div()
            .id("tag-tab-general")
            .child(widgets::segment(theme, "General", None, general_active))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(Modal::NewTag { tab, .. }) = &mut this.modal {
                    *tab = TagFormTab::General;
                }
                this.modal_focus = 0;
                cx.notify();
            }));
        let geotag_tab = div()
            .id("tag-tab-geotag")
            .child(widgets::segment(
                theme,
                "Geotag",
                geotag_active.then_some(Icon::Nearby),
                geotag_active,
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(Modal::NewTag { tab, .. }) = &mut this.modal {
                    *tab = TagFormTab::Geotag;
                }
                this.modal_focus = 1;
                cx.notify();
            }));
        body = body.child(
            div().flex().items_center().child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p(px(3.))
                    .rounded_full()
                    .border_1()
                    .border_color(theme.border_soft)
                    .bg(theme.hover)
                    .child(general_tab)
                    .child(geotag_tab),
            ),
        );
        body = body.child(self.render_modal_field_with(
            0,
            "e.g., Favorite Coffee Shop",
            true,
            None,
            cx,
        ));
        if *tab == TagFormTab::Geotag {
            let focused = self.modal_focus == 1;
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(theme.text_faint).child("Place"))
                    .child(widgets::dialog_text_field_with_cursor(
                        theme,
                        query,
                        "City, address or place",
                        focused,
                        Some(Icon::Nearby),
                        cx.listener(|this, hit: &widgets::TextHit, _, cx| {
                            this.set_modal_cursor(1, hit.index, hit.extend, hit.click_count, cx)
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(icons::icon(Icon::Info, 12.0, theme.text_faint))
                            .child(div().text_xs().text_color(theme.text_faint).child(
                                if *loading {
                                    "Searching…".to_string()
                                } else {
                                    "Results appear as you type. No location permission is used."
                                        .to_string()
                                },
                            )),
                    ),
            );
            if let Some(place) = chosen {
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(theme.border_soft)
                        .bg(theme.bg)
                        .child(icons::icon(Icon::Nearby, 16.0, theme.accent))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(theme.text)
                                        .child(place.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_faint)
                                        .child(place.subtitle.clone()),
                                ),
                        )
                        .child(
                            div()
                                .id("tag-place-change")
                                .text_xs()
                                .text_color(theme.accent)
                                .cursor_pointer()
                                .child("Change")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(Modal::NewTag { chosen, .. }) = &mut this.modal {
                                        *chosen = None;
                                    }
                                    this.modal_focus = 1;
                                    cx.notify();
                                })),
                        ),
                );
            } else if !results.is_empty() && *searched == query.text() {
                let mut list = div().flex().flex_col().gap_1();
                for (index, result) in results.iter().enumerate() {
                    let active = index == *highlight;
                    let place = result.clone();
                    let name = result.name.clone();
                    let subtitle = result.subtitle.clone();
                    list = list.child(
                        div()
                            .id(super::sid(format!("tag-place-result:{index}")))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .when(active, |this| this.bg(theme.selection))
                            .cursor_pointer()
                            .child(div().text_sm().text_color(theme.text).child(name))
                            .when(!subtitle.is_empty(), |this| {
                                this.child(
                                    div().text_xs().text_color(theme.text_faint).child(subtitle),
                                )
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.pick_tag_place(place.clone(), cx)
                            })),
                    );
                }
                body = body.child(list);
            } else if !loading && !searched.is_empty() {
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child("No places found. Try a nearby city or a different spelling."),
                );
            }
        }
        body.into_any_element()
    }

    fn render_place_search(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some(Modal::PlaceSearch {
            query,
            results,
            highlight,
            searched,
            loading,
            ..
        }) = &self.modal
        else {
            return div().into_any_element();
        };
        let focused = self.modal_focus == 0;
        let mut body =
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(widgets::dialog_text_field_with_cursor(
                    theme,
                    query,
                    "City, address or place",
                    focused,
                    Some(Icon::Nearby),
                    cx.listener(|this, hit: &widgets::TextHit, _, cx| {
                        this.set_modal_cursor(0, hit.index, hit.extend, hit.click_count, cx)
                    }),
                ));
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(icons::icon(Icon::Info, 12.0, theme.text_faint))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(if *loading {
                            "Searching…".to_string()
                        } else {
                            "Press Enter to search. Flowlist never reads your device location."
                                .to_string()
                        }),
                ),
        );

        let db = self.store.db();
        let mut saved: Vec<(String, flowlist_core::model::tag::Geo)> = db
            .tags
            .values()
            .filter_map(|tag| tag.location.map(|geo| (db.tag_path(&tag.id), geo)))
            .collect();
        saved.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        if !saved.is_empty() {
            let mut chips = div().flex().flex_wrap().gap_1();
            for (name, geo) in saved {
                let label = name.clone();
                let tag = name.clone();
                chips = chips.child(
                    div()
                        .id(super::sid(format!("place-saved:{name}")))
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .border_1()
                        .border_color(theme.border_soft)
                        .bg(theme.bg)
                        .text_xs()
                        .text_color(theme.text)
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover))
                        .child(icons::icon(Icon::Nearby, 12.0, theme.accent))
                        .child(tag)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.choose_place(geo, label.clone(), cx)
                        })),
                );
            }
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Saved places"),
                    )
                    .child(chips),
            );
        }

        let fresh = *searched == query.text();
        if !results.is_empty() && fresh {
            let mut list = div().flex().flex_col().gap_1();
            for (index, result) in results.iter().enumerate() {
                let active = index == *highlight;
                let name = if result.subtitle.is_empty() {
                    result.name.clone()
                } else {
                    format!("{}, {}", result.name, result.subtitle)
                };
                let geo = result.geo;
                list = list.child(
                    div()
                        .id(super::sid(format!("place-result:{index}")))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .when(active, |this| this.bg(theme.selection))
                        .cursor_pointer()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.text)
                                .child(result.name.clone()),
                        )
                        .when(!result.subtitle.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_faint)
                                    .child(result.subtitle.clone()),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.choose_place(geo, name.clone(), cx)
                        })),
                );
            }
            body = body.child(list);
        } else if !loading && !searched.is_empty() {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("No places found. Try a nearby city, or enter coordinates."),
            );
        }

        let (advanced_tag, is_view) = match &self.modal {
            Some(Modal::PlaceSearch {
                target: PlaceTarget::Tag(tag),
                ..
            }) => (Some(tag.clone()), false),
            Some(Modal::PlaceSearch {
                target: PlaceTarget::View,
                ..
            }) => (None, true),
            _ => (None, false),
        };
        body = body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child("Only Nearby uses the place you choose."),
                )
                .when(!is_view, |this| {
                    this.child(
                        div()
                            .id("place-advanced")
                            .text_xs()
                            .text_color(theme.accent)
                            .cursor_pointer()
                            .child("Advanced coordinates")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let modal = match &advanced_tag {
                                    Some(tag) => Modal::tag_location(this, tag.clone()),
                                    None => Modal::location(this),
                                };
                                this.open_modal(modal, cx)
                            })),
                    )
                }),
        );
        body.into_any_element()
    }

    fn render_nearby_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (provider, api_key_text) = match &self.modal {
            Some(Modal::Settings {
                map_provider,
                api_key,
                ..
            }) => (*map_provider, api_key.text().to_string()),
            _ => (self.store.db().settings.nearby_map_provider, String::new()),
        };
        let open = self.settings_provider_menu_open;
        let provider_row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(div().flex_1().text_sm().child("Provider"))
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("settings-map-provider".to_string()))
                    .child(
                        div()
                            .id("settings-map-provider")
                            .w(px(180.))
                            .h(px(26.))
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .rounded_md()
                            .border_1()
                            .border_color(if open { theme.accent } else { theme.border })
                            .bg(if open { theme.selection } else { theme.field })
                            .text_sm()
                            .text_color(if open { theme.accent } else { theme.text })
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child(provider.label())
                            .child(icons::icon(Icon::ChevronDown, 11.0, theme.text_faint))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_provider_menu_open =
                                    !this.settings_provider_menu_open;
                                cx.notify();
                            })),
                    ),
            );
        let mut map_body = div().flex().flex_col().gap_2().w_full().child(provider_row);
        if provider.requires_key() {
            let stored = self.nearby_key_present.contains(&provider);
            let busy = self.nearby_key_busy(provider);
            let working = busy.is_some();
            let has_input = !api_key_text.trim().is_empty();
            let placeholder = if stored {
                "Paste a new key to replace"
            } else {
                "Paste API key"
            };
            let save_label = match busy {
                Some(super::NearbyKeyBusy::Checking) => "Checking…",
                Some(super::NearbyKeyBusy::Saving) => "Saving…",
                _ => "Save key",
            };
            let save_button: AnyElement = if working {
                div()
                    .on_children_prepainted(self.theme_probe("settings-map-save-key".to_string()))
                    .id("settings-map-save-key")
                    .opacity(0.6)
                    .child(widgets::button(theme, save_label, true))
                    .into_any_element()
            } else {
                div()
                    .on_children_prepainted(self.theme_probe("settings-map-save-key".to_string()))
                    .id("settings-map-save-key")
                    .cursor_pointer()
                    .when(!has_input, |this| this.opacity(0.65))
                    .child(widgets::button(theme, "Save key", true))
                    .on_click(cx.listener(|this, _, _, cx| this.start_save_nearby_key(false, cx)))
                    .into_any_element()
            };
            map_body = map_body
                .child(widgets::divider(theme))
                .child(self.render_secret_modal_field(8, placeholder, Some(save_button), cx));
            let feedback = match &self.nearby_key_feedback {
                Some((feedback_provider, ok, message)) if *feedback_provider == provider => {
                    Some((*ok, message.clone()))
                }
                _ => None,
            };
            let status: AnyElement = if let Some(busy) = busy {
                let label = match busy {
                    super::NearbyKeyBusy::Checking => "Checking key…",
                    super::NearbyKeyBusy::Saving => "Saving key…",
                    super::NearbyKeyBusy::Removing => "Removing key…",
                };
                div()
                    .text_xs()
                    .text_color(theme.text_dim)
                    .child(label)
                    .into_any_element()
            } else if let Some((ok, message)) = &feedback {
                if *ok {
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_xs()
                        .text_color(theme.text_dim)
                        .child(icons::icon(Icon::Check, 11.0, theme.accent))
                        .child(message.clone())
                        .into_any_element()
                } else {
                    div()
                        .text_xs()
                        .whitespace_normal()
                        .text_color(theme.danger)
                        .child(message.clone())
                        .into_any_element()
                }
            } else if stored {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .text_xs()
                    .text_color(theme.text_dim)
                    .child(icons::icon(Icon::Check, 11.0, theme.accent))
                    .child(format!("Saved in {}", crate::secrets::STORE_LABEL))
                    .into_any_element()
            } else {
                div().into_any_element()
            };
            let show_status = working || feedback.is_some() || stored;
            if show_status {
                let mut status_row = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(status));
                if stored && !working {
                    status_row = status_row.child(
                        div()
                            .on_children_prepainted(
                                self.theme_probe("settings-map-remove-key".to_string()),
                            )
                            .id("settings-map-remove-key")
                            .h(px(26.))
                            .px_3()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_md()
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.raised)
                            .text_sm()
                            .text_color(theme.danger)
                            .cursor_pointer()
                            .hover(|style| style.bg(theme.hover))
                            .child("Remove key")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.remove_nearby_key(provider, cx)
                            })),
                    );
                }
                map_body = map_body.child(status_row);
            }
            map_body = map_body
                .child(
                    div()
                        .text_xs()
                        .whitespace_normal()
                        .text_color(theme.text_faint)
                        .child(format!(
                            "Stored in {}, never in your library. Schematic fallback without a valid key.",
                            crate::secrets::STORE_LABEL
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(provider.attribution()),
                );
        } else {
            map_body = map_body.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("Built in. No key needed."),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.settings_card("Map", None, map_body))
            .child(self.settings_card(
                "Distance",
                Some("Radius around the library location. Set the location from Nearby → Change location."),
                self.render_modal_field(3, cx),
            ))
            .into_any_element()
    }

    /// One cleanup rule as an at-a-glance sentence: the action and the
    /// trailing switch sit on the label line, and the day picker is part of
    /// the sentence. When the rule is off the sentence stays readable and the
    /// picker is dimmed, like a dependent macOS settings control.
    fn cleanup_rule_row(
        &self,
        cx: &mut Context<Self>,
        kind: &'static str,
        action: &'static str,
        days: Option<u32>,
        projects: bool,
    ) -> AnyElement {
        let theme = self.theme;
        let on = days.is_some();
        let day_text = format!("{} days", days.unwrap_or(30));
        let anchor = if projects {
            self.settings_cleanup_projects_anchor.clone()
        } else {
            self.settings_cleanup_tasks_anchor.clone()
        };
        let picker = div()
            .id(super::sid(format!("cleanup-days-trigger-{kind}")))
            .h(px(24.))
            .px_2()
            .flex()
            .items_center()
            .gap_1()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(if on { theme.raised } else { theme.clear })
            .text_xs()
            .text_color(if on { theme.text } else { theme.text_faint })
            .child(day_text)
            .child(icons::icon(
                Icon::ChevronDown,
                10.0,
                if on { theme.text_dim } else { theme.text_faint },
            ));
        let picker = if on {
            picker
                .cursor_pointer()
                .hover(|style| style.bg(theme.hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_cleanup_days_menu = Some(projects);
                    cx.notify();
                }))
        } else {
            picker.opacity(0.55)
        };
        let picker = div()
            .relative()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    anchor.set(Some(*bounds));
                }
            })
            .child(picker);
        div()
            .flex()
            .items_center()
            .gap_2()
            .min_h(px(30.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .text_color(if on { theme.text } else { theme.text_dim })
                    .child(action)
                    .child(picker),
            )
            .child(
                div()
                    .id(super::sid(format!("archive-rule-{kind}")))
                    .cursor_pointer()
                    .child(widgets::switch(theme, on))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if projects {
                            this.cleanup_projects_days = if this.cleanup_projects_days.is_some() {
                                None
                            } else {
                                Some(30)
                            };
                        } else {
                            this.cleanup_tasks_days = if this.cleanup_tasks_days.is_some() {
                                None
                            } else {
                                Some(30)
                            };
                        }
                        this.save_session();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    fn render_archive_cleanup_rules(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let plan = flowlist_core::archive_rules::plan(
            self.store.db(),
            flowlist_core::time::now(),
            self.cleanup_projects_days,
            self.cleanup_tasks_days,
        );
        let projects_on = self.cleanup_projects_days.is_some();
        let tasks_on = self.cleanup_tasks_days.is_some();
        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(self.cleanup_rule_row(
                cx,
                "projects",
                "Move archived projects to archive after",
                self.cleanup_projects_days,
                true,
            ))
            .child(self.cleanup_rule_row(
                cx,
                "tasks",
                "Move completed tasks to archive after",
                self.cleanup_tasks_days,
                false,
            ));
        if projects_on || tasks_on {
            let status = if plan.is_empty() {
                "Up to date.".to_string()
            } else {
                let mut parts = Vec::new();
                if projects_on && !plan.projects.is_empty() {
                    parts.push(format!(
                        "{} archived {}",
                        plan.projects.len(),
                        if plan.projects.len() == 1 {
                            "project"
                        } else {
                            "projects"
                        }
                    ));
                }
                if tasks_on && !plan.tasks.is_empty() {
                    parts.push(format!(
                        "{} completed {}",
                        plan.tasks.len(),
                        if plan.tasks.len() == 1 {
                            "task"
                        } else {
                            "tasks"
                        }
                    ));
                }
                format!(
                    "{} would move to the compacted archive now.",
                    parts.join(" and ")
                )
            };
            let mut status_row = div().flex().items_center().gap_2().child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(status),
            );
            if !plan.is_empty() {
                status_row = status_row.child(
                    div()
                        .id("archive-rules-run")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_archive_cleanup_rules(true);
                            cx.notify();
                        }))
                        .child(widgets::button(theme, "Run now", false)),
                );
            }
            body = body.child(status_row);
        }
        self.settings_card(
            "Automatic cleanup",
            Some("Runs at launch and daily. Moves old items into the compacted archive; Undo restores them."),
            body,
        )
    }

    fn render_trash_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.settings_card(
                "Retention",
                Some("Zero keeps deleted tasks forever; expired items clear on save."),
                self.render_modal_field(4, cx),
            ))
            .child(self.render_archive_cleanup_rules(cx))
            .into_any_element()
    }

    fn render_privacy_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let has_vault = self.store.has_vault();
        let unlocked = self.store.is_unlocked();
        let show_names = self.locked_show_names;
        let notify_locked = self.locked_notify_tasks;
        let auto_minutes = self.lock_auto_minutes;
        let quick_unlock = self.vault_quick_unlock;
        let keychain_saved = crate::secrets::vault_key(&self.store.paths().root).is_some();
        let biometric = crate::presence::biometric_label();
        let quick_unlock_hint = if biometric.is_empty() {
            format!(
                "Saved in {} on this device only.",
                crate::secrets::STORE_LABEL
            )
        } else {
            format!(
                "{biometric} confirms first. Saved in {} on this device only.",
                crate::secrets::STORE_LABEL
            )
        };
        let mut locked_card = self.settings_card(
            "Locked items",
            Some("Locked folders and projects are encrypted at rest."),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .flex_1()
                                .child(div().text_sm().child("Show locked item names"))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_faint)
                                        .child("Otherwise locked rows read “Locked folder” or “Locked project”."),
                                ),
                        )
                        .child(
                            div()
                                .on_children_prepainted(self.theme_probe("privacy-show-names".to_string()))
                                .id("privacy-show-names")
                                .cursor_pointer()
                                .child(widgets::switch(theme, show_names))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.locked_show_names = !this.locked_show_names;
                                    let outcome = if this.locked_show_names {
                                        this.store.set_public_locked_names(true)
                                    } else {
                                        this.store.set_public_locked_names(false)
                                    };
                                    match outcome {
                                        Ok(true) => {}
                                        Ok(false) => {
                                            this.toast = Some(
                                                "Unlock once to save titles for locked rows."
                                                    .to_string(),
                                            );
                                        }
                                        Err(error) => {
                                            this.toast = Some(error.to_string());
                                            this.locked_show_names = !this.locked_show_names;
                                        }
                                    }
                                    this.save_session();
                                    cx.notify();
                                })),
                        ),
                )
                .child(widgets::divider(theme))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .flex_1()
                                .child(div().text_sm().child("Notify for locked tasks"))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_faint)
                                        .child("Off keeps due and full-screen reminders silent for locked tasks."),
                                ),
                        )
                        .child(
                            div()
                                .on_children_prepainted(self.theme_probe("privacy-notify-locked".to_string()))
                                .id("privacy-notify-locked")
                                .cursor_pointer()
                                .child(widgets::switch(theme, notify_locked))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.locked_notify_tasks = !this.locked_notify_tasks;
                                    this.notified_revision = None;
                                    this.save_session();
                                    cx.notify();
                                })),
                        ),
                )
                .child(widgets::divider(theme))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .flex_1()
                                .child(div().text_sm().child("Auto-lock"))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.text_faint)
                                        .child("Also locks when Flowlist quits."),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .children([5u32, 15, 30, 60, 0].into_iter().map(|minutes| {
                                    let active = auto_minutes == minutes;
                                    div()
                                        .id(super::sid(format!("privacy-auto-{minutes}")))
                                        .h(px(24.))
                                        .px_2()
                                        .flex()
                                        .items_center()
                                        .rounded_md()
                                        .border_1()
                                        .border_color(if active {
                                            theme.accent
                                        } else {
                                            theme.border
                                        })
                                        .bg(if active { theme.selection } else { theme.raised })
                                        .text_xs()
                                        .text_color(if active { theme.accent } else { theme.text_dim })
                                        .cursor_pointer()
                                        .hover(|style| style.bg(theme.hover))
                                        .child(if minutes == 0 {
                                            "Never".to_string()
                                        } else {
                                            format!("{minutes}m")
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.lock_auto_minutes = minutes;
                                            if this.store.is_unlocked() {
                                                this.vault_active_at =
                                                    Some(std::time::Instant::now());
                                            }
                                            this.save_session();
                                            cx.notify();
                                        }))
                                })),
                        ),
                ),
        );

        let mut vault_body = div().flex().flex_col().gap_2().w_full();
        if !has_vault {
            vault_body = vault_body.child(
                div()
                    .text_sm()
                    .text_color(theme.text_dim)
                    .child("No locked folders or projects."),
            );
            vault_body =
                vault_body.child(div().text_xs().text_color(theme.text_faint).child(
                    "Set up a passphrase here, or right-click a folder or project → Lock….",
                ));
            vault_body = vault_body.child(
                div()
                    .on_children_prepainted(self.theme_probe("privacy-setup-vault".to_string()))
                    .id("privacy-setup-vault")
                    .cursor_pointer()
                    .child(widgets::button(theme, "Set up vault…", true))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_modal(Modal::vault_setup(), cx);
                    })),
            );
        } else {
            let status_color = if unlocked {
                theme.accent
            } else {
                theme.text_dim
            };
            vault_body = vault_body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(icons::icon(
                                if unlocked { Icon::LockOpen } else { Icon::Lock },
                                14.0,
                                status_color,
                            ))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(if unlocked { theme.accent } else { theme.text })
                                    .child(if unlocked {
                                        "Unlocked for this session"
                                    } else {
                                        "Locked"
                                    }),
                            ),
                    )
                    .child({
                        if unlocked {
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("privacy-lock-now".to_string()),
                                )
                                .id("privacy-lock-now")
                                .cursor_pointer()
                                .child(widgets::button(theme, "Lock now", false))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    match this.lock_vault_now(cx) {
                                        Ok(()) => {
                                            this.toast = Some("Locked".to_string());
                                        }
                                        Err(error) => this.toast = Some(error),
                                    }
                                    cx.notify();
                                }))
                        } else {
                            div()
                                .on_children_prepainted(
                                    self.theme_probe("privacy-unlock".to_string()),
                                )
                                .id("privacy-unlock")
                                .cursor_pointer()
                                .child(widgets::button(theme, "Unlock…", true))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_modal(Modal::unlock(None), cx);
                                }))
                        }
                    }),
            );
            vault_body = vault_body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .flex_1()
                            .child(div().text_sm().child("Remember key for quick unlock"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_faint)
                                    .child(quick_unlock_hint),
                            ),
                    )
                    .child(
                        div()
                            .on_children_prepainted(
                                self.theme_probe("privacy-quick-unlock".to_string()),
                            )
                            .id("privacy-quick-unlock")
                            .cursor_pointer()
                            .child(widgets::switch(theme, quick_unlock))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.vault_quick_unlock = !this.vault_quick_unlock;
                                if this.vault_quick_unlock {
                                    if this.store.is_unlocked() {
                                        this.remember_vault_key();
                                    }
                                } else {
                                    this.forget_vault_key();
                                }
                                this.save_session();
                                cx.notify();
                            })),
                    ),
            );
            vault_body = vault_body
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(if unlocked {
                            "Unlocked in this window. Manage the passphrase and recovery key below."
                        } else {
                            "Unlock the vault to change its passphrase, recovery key or lock."
                        }),
                )
                .child(widgets::divider(theme))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_wrap()
                        .child({
                            let mut button = div()
                                .on_children_prepainted(
                                    self.theme_probe("privacy-change-passphrase".to_string()),
                                )
                                .id("privacy-change-passphrase")
                                .cursor_pointer()
                                .child(widgets::button(theme, "Change passphrase…", false))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.store.is_unlocked() {
                                        this.open_modal(Modal::change_passphrase(), cx);
                                    } else {
                                        this.toast = Some(
                                            "Unlock the vault to change the passphrase."
                                                .to_string(),
                                        );
                                        cx.notify();
                                    }
                                }));
                            if !unlocked {
                                button = button.opacity(0.55);
                            }
                            button
                        })
                        .child({
                            let mut button = div()
                                .on_children_prepainted(
                                    self.theme_probe("privacy-new-recovery".to_string()),
                                )
                                .id("privacy-new-recovery")
                                .cursor_pointer()
                                .child(widgets::button(theme, "New recovery key…", false))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.store.is_unlocked() {
                                        this.toast = Some(
                                            "Unlock the vault to replace the recovery key."
                                                .to_string(),
                                        );
                                        cx.notify();
                                        return;
                                    }
                                    match this.store.prepare_recovery_regeneration() {
                                        Ok(code) => {
                                            this.modal = Some(Modal::RecoveryKey {
                                                code,
                                                acknowledged: false,
                                                copied: false,
                                                origin: RecoveryKeyOrigin::Regenerated,
                                            });
                                            this.modal_secret_reveal = None;
                                            this.modal_field_error = None;
                                            this.modal_focus = 0;
                                            this.modal_error = None;
                                        }
                                        Err(error) => {
                                            this.toast = Some(error.to_string());
                                        }
                                    }
                                    cx.notify();
                                }));
                            if !unlocked {
                                button = button.opacity(0.55);
                            }
                            button
                        })
                        .child({
                            let mut button = div()
                                .on_children_prepainted(
                                    self.theme_probe("privacy-remove-lock".to_string()),
                                )
                                .id("privacy-remove-lock")
                                .cursor_pointer()
                                .child(widgets::button(theme, "Remove lock…", false))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.store.is_unlocked() {
                                        this.toast = Some(
                                            "Unlock the vault before removing the lock."
                                                .to_string(),
                                        );
                                        cx.notify();
                                        return;
                                    }
                                    this.modal = Some(Modal::RemoveLock);
                                    this.modal_focus = 0;
                                    this.modal_error = None;
                                    cx.notify();
                                }));
                            if !unlocked {
                                button = button.opacity(0.55);
                            }
                            button
                        }),
                );
        }
        let vault_card = self.settings_card("Vault", None, vault_body);
        let reset_card = if has_vault {
            self.danger_card(
                "Forgot passphrase",
                Some("Without the passphrase or recovery key, locked items can only be deleted."),
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("This permanently deletes every locked item and keeps the rest of the library."),
                    )
                    .child(
                        div()
                            .on_children_prepainted(self.theme_probe("privacy-reset-lock".to_string()))
                                .id("privacy-reset-lock")
                            .cursor_pointer()
                            .child(widgets::button(theme, "Reset lock…", false))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.modal = Some(Modal::ResetLock);
                                this.modal_focus = 0;
                                this.modal_error = None;
                                cx.notify();
                            })),
                    ),
            )
        } else {
            div().into_any_element()
        };
        let _ = keychain_saved;
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(locked_card)
            .child(vault_card)
            .when(has_vault, |this| this.child(reset_card))
            .into_any_element()
    }

    fn sync_config_from_modal(&self) -> flowlist_core::sync::SyncClientConfig {
        match &self.modal {
            Some(Modal::Settings {
                sync_target,
                sync_token,
                sync_ca_cert,
                sync_fingerprint,
                ..
            }) => flowlist_core::sync::SyncClientConfig {
                target: sync_target.text().trim().to_string(),
                token: sync_token.text().trim().to_string(),
                ca_cert: sync_ca_cert.text().trim().to_string(),
                fingerprint: sync_fingerprint.text().trim().to_string(),
            },
            _ => flowlist_core::sync::SyncClientConfig::default(),
        }
    }

    fn save_sync_config_from_modal(&self) -> Result<flowlist_core::sync::SyncClientConfig, String> {
        let config = self.sync_config_from_modal();
        flowlist_core::sync::save_client_config(self.store.paths(), &config)
            .map_err(|error| error.to_string())?;
        Ok(config)
    }

    fn render_sync_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let local = self.store.sync_status(None).ok();
        let enabled = local.as_ref().is_some_and(|status| status.enabled);
        let status_text = match &local {
            Some(status) if status.enabled => format!(
                "Replica {} · {} local {} · lamport {}{}",
                status
                    .replica
                    .as_ref()
                    .map(|replica| replica.short())
                    .unwrap_or("—"),
                status.local_ops,
                if status.local_ops == 1 {
                    "operation"
                } else {
                    "operations"
                },
                status.lamport,
                if status.pruned_through > 0 {
                    format!(" · pruned through {}", status.pruned_through)
                } else {
                    String::new()
                }
            ),
            Some(_) => "Not enabled on this library.".to_string(),
            None => "No local sync state yet.".to_string(),
        };
        let mut replica_body = div().flex().flex_col().gap_2().child(
            div()
                .text_xs()
                .text_color(if enabled {
                    theme.text_dim
                } else {
                    theme.text_faint
                })
                .child(status_text),
        );
        if let Some(status) = &local
            && !status.cursors.is_empty()
        {
            let mut cursors = div().flex().flex_col().gap_0p5();
            for (store_id, cursor) in &status.cursors {
                cursors = cursors.child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(format!("{store_id} — cursor {cursor}")),
                );
            }
            replica_body = replica_body.child(cursors);
        }
        let enable = div()
            .id("sync-enable")
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                match this.store.sync_init() {
                    Ok(outcome) if outcome.already_enabled => {
                        this.toast = Some(format!(
                            "Sync already enabled for replica {}",
                            outcome.replica.short()
                        ));
                    }
                    Ok(outcome) => {
                        this.toast = Some(format!(
                            "Sync enabled for replica {} · {} local {}",
                            outcome.replica.short(),
                            outcome.local_ops,
                            if outcome.local_ops == 1 {
                                "operation"
                            } else {
                                "operations"
                            }
                        ));
                    }
                    Err(error) => this.toast = Some(format!("Could not enable sync: {error}")),
                }
                cx.notify();
            }))
            .child(widgets::button(theme, "Enable sync", false));
        replica_body = replica_body.child(div().flex().items_center().gap_2().child(enable));
        let replica_card = self.settings_card(
            "Local replica",
            Some("Opt this library into multi-replica sync. Locked items stay device-local."),
            replica_body,
        );

        let target = self.settings_card(
            "Sync target",
            Some("Use a shared folder or an HTTPS server. Plain HTTP is refused; tokens are stored locally with owner-only permissions."),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.render_modal_field(9, cx))
                .child(self.render_modal_field(10, cx))
                .child(self.render_modal_field(11, cx))
                .child(self.render_modal_field(12, cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            div()
                                .id("sync-save-target")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    match this.save_sync_config_from_modal() {
                                        Ok(_) => this.toast = Some("Sync target saved".into()),
                                        Err(error) => {
                                            this.toast =
                                                Some(format!("Could not save sync target: {error}"))
                                        }
                                    }
                                    cx.notify();
                                }))
                                .child(widgets::button(theme, "Save target", false)),
                        )
                        .child(
                            div()
                                .id("sync-now")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let config = match this.save_sync_config_from_modal() {
                                        Ok(config) => config,
                                        Err(error) => {
                                            this.toast =
                                                Some(format!("Could not save sync target: {error}"));
                                            cx.notify();
                                            return;
                                        }
                                    };
                                    let fingerprint = (!config.fingerprint.is_empty())
                                        .then_some(config.fingerprint.as_str());
                                    let outcome = crate::sync_https::backend_for_target(
                                        &config.target,
                                        &config.token,
                                        &config.ca_cert,
                                        fingerprint,
                                    )
                                    .and_then(|backend| {
                                        this.store.sync_run_backend(&*backend).map_err(Into::into)
                                    });
                                    match outcome {
                                        Ok(outcome) => {
                                            this.sync_conflicts = outcome.pull.conflicts.clone();
                                            this.toast = Some(format!(
                                                "Synced: pulled {} (own {}, stale {}, conflicts {}), pushed {}",
                                                outcome.pull.applied,
                                                outcome.pull.skipped_own,
                                                outcome.pull.skipped_stale,
                                                outcome.pull.conflicts.len(),
                                                outcome.push.accepted
                                            ));
                                        }
                                        Err(error) => {
                                            this.toast = Some(format!("Sync failed: {error}"))
                                        }
                                    }
                                    cx.notify();
                                }))
                                .child(widgets::button(theme, "Sync now", true)),
                        )
                        .child(
                            div()
                                .id("sync-compact-local")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    match this.store.sync_compact() {
                                        Ok(outcome) if outcome.removed == 0 => {
                                            this.toast = Some("Nothing to compact locally".into())
                                        }
                                        Ok(outcome) => {
                                            this.toast = Some(format!(
                                                "Compacted {} local sync {} (pruned through {})",
                                                outcome.removed,
                                                if outcome.removed == 1 {
                                                    "operation"
                                                } else {
                                                    "operations"
                                                },
                                                outcome.pruned_through
                                            ));
                                        }
                                        Err(error) => {
                                            this.toast = Some(format!(
                                                "Could not compact local log: {error}"
                                            ))
                                        }
                                    }
                                    cx.notify();
                                }))
                                .child(widgets::button(theme, "Compact log", false)),
                        )
                        .child(
                            div()
                                .id("sync-compact-store")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let config = match this.save_sync_config_from_modal() {
                                        Ok(config) => config,
                                        Err(error) => {
                                            this.toast =
                                                Some(format!("Could not save sync target: {error}"));
                                            cx.notify();
                                            return;
                                        }
                                    };
                                    let fingerprint = (!config.fingerprint.is_empty())
                                        .then_some(config.fingerprint.as_str());
                                    let mut conflicts = Vec::new();
                                    let result = (|| -> anyhow::Result<_> {
                                        let backend = crate::sync_https::backend_for_target(
                                            &config.target,
                                            &config.token,
                                            &config.ca_cert,
                                            fingerprint,
                                        )?;
                                        conflicts.extend(
                                            this.store.sync_pull_backend(&*backend)?.conflicts,
                                        );
                                        this.store.sync_push_backend(&*backend)?;
                                        conflicts.extend(
                                            this.store.sync_pull_backend(&*backend)?.conflicts,
                                        );
                                        this.store
                                            .sync_compact_store_backend(&*backend)
                                            .map_err(Into::into)
                                    })();
                                    match result {
                                        Ok(outcome) => {
                                            this.sync_conflicts = conflicts;
                                            this.toast = Some(format!(
                                                "Compacted sync store: {} {} → snapshot at order {}",
                                                outcome.compacted_ops,
                                                if outcome.compacted_ops == 1 {
                                                    "operation"
                                                } else {
                                                    "operations"
                                                },
                                                outcome.snapshot_order
                                            ));
                                        }
                                        Err(error) => {
                                            this.toast = Some(format!(
                                                "Could not compact sync store: {error}"
                                            ))
                                        }
                                    }
                                    cx.notify();
                                }))
                                .child(widgets::button(theme, "Compact store", false)),
                        ),
                ),
        );
        let conflicts = (!self.sync_conflicts.is_empty()).then(|| {
            let mut body = div().flex().flex_col().gap_1();
            for conflict in &self.sync_conflicts {
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(theme.warning)
                        .child(conflict.clone()),
                );
            }
            self.settings_card(
                "Last sync conflicts",
                Some("These remote operations were skipped; they are reported here for review."),
                body,
            )
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(replica_card)
            .child(target)
            .when_some(conflicts, |this, card| this.child(card))
            .into_any_element()
    }

    fn render_mobile_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let root = self.store.paths().root.clone();
        let mobile = crate::serve::load_mobile(&root);
        let running = crate::serve::running(&root);
        let installed = crate::serve::agent::installed();
        let healthy = crate::serve::agent::healthy();
        let addresses = crate::serve::addresses();
        let port = mobile.port;
        let status = if running.is_some() {
            "Running"
        } else if installed && healthy {
            "Starting"
        } else if installed {
            "Needs repair"
        } else {
            "Off"
        };
        let status_color = if running.is_some() {
            theme.success
        } else if installed && healthy {
            theme.warning
        } else if installed {
            theme.danger
        } else {
            theme.text_faint
        };

        let toggle = {
            let paths = self.store.paths().clone();
            div()
                .id("mobile-server-toggle")
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    let installed = crate::serve::agent::installed();
                    let healthy = crate::serve::agent::healthy();
                    if installed && healthy {
                        match crate::serve::agent::remove() {
                            Ok(_) => this.toast = Some("Mobile access off".into()),
                            Err(error) => this.toast = Some(error.to_string()),
                        }
                    } else {
                        // Installing also repairs an agent whose app moved or
                        // was deleted, which is why a broken install takes this
                        // branch instead of turning the switch off.
                        let mobile = crate::serve::load_mobile(&paths.root);
                        match crate::serve::agent::install(&paths, mobile.port) {
                            Ok(_) => this.toast = Some("Mobile access on".into()),
                            Err(error) => this.toast = Some(error.to_string()),
                        }
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.text)
                                .child("Mobile server"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .child(format!("{status} · port {port}")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().size(px(7.)).rounded_full().bg(status_color))
                        .child(widgets::switch(theme, installed && healthy)),
                )
        };

        let server = self.settings_card(
            "Mobile access",
            Some("Direct to this Mac."),
            div().flex().flex_col().gap_3().child(toggle),
        );

        let pairing = if let Some(info) = &running {
            let remaining = (info.pairing_expires_at - chrono::Utc::now().timestamp()).max(0);
            let mut addresses_column = div().flex().flex_col().gap_1();
            if addresses.is_empty() {
                addresses_column = addresses_column.child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child("No address found."),
                );
            }
            for address in &addresses {
                addresses_column = addresses_column.child(
                    div()
                        .text_xs()
                        .text_color(theme.text)
                        .child(format!("http://{address}:{}", info.port)),
                );
            }
            let folders = (if remaining >= 60 {
                format!("{} minutes", remaining / 60)
            } else {
                format!("{} seconds", remaining)
            });
            let code_row = div()
                .flex()
                .items_baseline()
                .gap_2()
                .child(
                    div()
                        .text_size(px(24.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(info.pairing_code.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(format!("expires in {folders}")),
                );
            // The QR carries every address this Mac answers on, so the phone
            // can try the LAN first and Tailscale second without retyping.
            let payload = if addresses.is_empty() {
                None
            } else {
                let mut payload = format!("flowlist://pair?code={}", info.pairing_code);
                for address in &addresses {
                    payload.push_str(&format!("&address={address}:{}", info.port));
                }
                Some(payload)
            };
            let mut body = div().flex().flex_col().gap_3();
            if let Some(qr) = payload.as_deref().and_then(qr_code_block) {
                body = body.child(
                    div().flex().items_start().gap_4().child(qr).child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(code_row)
                            .child(addresses_column),
                    ),
                );
            } else {
                body = body.child(code_row).child(addresses_column);
            }
            self.settings_card(
                "Pair a phone",
                Some("Scan on Android, or enter the code."),
                body,
            )
        } else {
            self.settings_card(
                "Pair a phone",
                Some("Turn on Mobile access."),
                div().into_any_element(),
            )
        };

        let mut devices = div().flex().flex_col().gap_1();
        if mobile.devices.is_empty() {
            devices = devices.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("No phones paired yet."),
            );
        }
        for device in &mobile.devices {
            let id = device.id.clone();
            let paths = self.store.paths().clone();
            devices = devices.child(
                div()
                    .id(gpui::ElementId::Name(
                        format!("mobile-device-{}", device.id).into(),
                    ))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .py_1()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.text)
                                    .child(device.name.clone()),
                            )
                            .child(div().text_xs().text_color(theme.text_faint).child(format!(
                                "Paired {}",
                                device.created_at.get(..10).unwrap_or("")
                            ))),
                    )
                    .child(
                        div()
                            .id(gpui::ElementId::Name(
                                format!("mobile-revoke-{}", device.id).into(),
                            ))
                            .child(widgets::button(theme, "Revoke", false))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let mut file = crate::serve::load_mobile(&paths.root);
                                file.devices.retain(|device| device.id != id);
                                match crate::serve::save_mobile(&paths.root, &file) {
                                    Ok(()) => this.toast = Some("Phone removed".into()),
                                    Err(error) => this.toast = Some(error.to_string()),
                                }
                                cx.notify();
                            })),
                    ),
            );
        }
        let devices = self.settings_card(
            "Paired phones",
            Some("Revoking requires a new pairing."),
            devices,
        );

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(server)
            .child(pairing)
            .child(devices)
            .into_any_element()
    }

    fn render_sidebar_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if !matches!(self.modal, Some(Modal::Settings { .. })) {
            return div().into_any_element();
        }
        let db = self.store.db();
        let builtin_items: Vec<(String, String, Vec<String>, Vec<String>)> =
            BuiltinPerspective::ALL
                .iter()
                .map(|perspective| {
                    (
                        format!("builtin:{}", perspective.slug()),
                        perspective.label().to_string(),
                        Vec::new(),
                        Vec::new(),
                    )
                })
                .collect();
        let priority_items: Vec<(String, String, Vec<String>, Vec<String>)> = Priority::ALL
            .iter()
            .map(|priority| {
                (
                    format!("priority:{}", priority.slug()),
                    priority.label().to_string(),
                    Vec::new(),
                    Vec::new(),
                )
            })
            .collect();
        let library_items: Vec<(String, String, Vec<String>, Vec<String>)> = db
            .flatten_containers()
            .into_iter()
            .filter_map(|row| match row.container {
                ContainerId::Folder(id) => {
                    let related = db
                        .folder_containers(&id)
                        .into_iter()
                        .map(|child| match child {
                            ContainerId::Folder(id) => format!("folder:{id}"),
                            ContainerId::Project(id) => format!("project:{id}"),
                        })
                        .collect();
                    let ancestors = db
                        .folder_ancestors(&id)
                        .into_iter()
                        .map(|folder| format!("folder:{folder}"))
                        .collect();
                    Some((
                        format!("folder:{id}"),
                        db.folder_path(&id),
                        related,
                        ancestors,
                    ))
                }
                ContainerId::Project(id) => {
                    let project = db.projects.get(&id)?;
                    if !project.status.is_open() {
                        return None;
                    }
                    let mut ancestors = Vec::new();
                    if let Some(folder) = &project.folder {
                        ancestors.push(format!("folder:{folder}"));
                        ancestors.extend(
                            db.folder_ancestors(folder)
                                .into_iter()
                                .map(|folder| format!("folder:{folder}")),
                        );
                    }
                    Some((
                        format!("project:{id}"),
                        db.project_path(&id),
                        Vec::new(),
                        ancestors,
                    ))
                }
            })
            .collect();
        let mut saved_items: Vec<(String, String, Vec<String>, Vec<String>)> = db
            .perspectives
            .values()
            .map(|perspective| {
                (
                    format!("custom:{}", perspective.id),
                    perspective.name.clone(),
                    Vec::new(),
                    Vec::new(),
                )
            })
            .collect();
        saved_items.sort_by_cached_key(|item| item.1.to_lowercase());
        let mut tag_items: Vec<(String, String, Vec<String>, Vec<String>)> = db
            .tags
            .keys()
            .map(|id| {
                let related = db
                    .tag_descendants(id)
                    .into_iter()
                    .map(|tag| format!("tag:{tag}"))
                    .collect();
                let ancestors = db
                    .tag_ancestors(id)
                    .into_iter()
                    .map(|tag| format!("tag:{tag}"))
                    .collect();
                (format!("tag:{id}"), db.tag_path(id), related, ancestors)
            })
            .collect();
        tag_items.sort_by_cached_key(|item| item.1.to_lowercase());
        let theme = self.theme;
        let hide_empty_views = matches!(
            &self.modal,
            Some(Modal::Settings {
                hide_empty_views: true,
                ..
            })
        );
        let reports_enabled = matches!(
            &self.modal,
            Some(Modal::Settings { sidebar, .. }) if sidebar.show_reports
        );
        let enable_reports_row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .gap_0p5()
                    .child(div().text_sm().child("Enable reports"))
                    .child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(theme.text_faint)
                            .child(
                                "Show Summary, History, Burndown and saved reports in the sidebar.",
                            ),
                    ),
            )
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("enable-reports-toggle".to_string()))
                    .id("enable-reports-toggle")
                    .child(widgets::switch(theme, reports_enabled))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Settings { sidebar, .. }) = &mut this.modal {
                            sidebar.show_reports = !sidebar.show_reports;
                        }
                        cx.notify();
                    })),
            );
        let hide_empty_row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(div().text_sm().child("Hide empty custom views"))
                    .child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(theme.text_faint)
                            .child("Hide saved views while they match nothing."),
                    ),
            )
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("hide-empty-views-toggle".to_string()))
                    .id("hide-empty-views-toggle")
                    .child(widgets::switch(theme, hide_empty_views))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Settings {
                            hide_empty_views, ..
                        }) = &mut this.modal
                        {
                            *hide_empty_views = !*hide_empty_views;
                        }
                        cx.notify();
                    })),
            );
        self.settings_card(
            "Visibility and counts",
            Some(
                "Open one heading at a time. Tick Hide to take a row out of the rail, and \
                 Hide count to quiet its badge. Inbox, Today and Trash always stay. Reports \
                 stay off until Enable reports is switched on.",
            ),
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_2()
                .child(enable_reports_row)
                .child(hide_empty_row)
                .child(widgets::divider(theme))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_end()
                        .gap_2()
                        .pb_1()
                        .child(
                            div()
                                .flex_1()
                                .pl(px(20.))
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_faint)
                                .child("ITEM"),
                        )
                        .child(
                            div()
                                .w(px(54.))
                                .text_center()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_faint)
                                .child("HIDE"),
                        )
                        .child(
                            div()
                                .w(px(78.))
                                .text_center()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_faint)
                                .child("HIDE COUNT"),
                        ),
                )
                .child(self.sidebar_matrix_group(
                    SidebarGroup::Perspectives,
                    "PERSPECTIVES",
                    builtin_items,
                    cx,
                ))
                .child(self.sidebar_matrix_group(
                    SidebarGroup::Priorities,
                    "PRIORITIES",
                    priority_items,
                    cx,
                ))
                .when(!library_items.is_empty(), |this| {
                    this.child(self.sidebar_matrix_group(
                        SidebarGroup::Library,
                        "LIBRARY",
                        library_items,
                        cx,
                    ))
                })
                .when(!saved_items.is_empty(), |this| {
                    this.child(self.sidebar_matrix_group(
                        SidebarGroup::Saved,
                        "SAVED",
                        saved_items,
                        cx,
                    ))
                })
                .when(!tag_items.is_empty(), |this| {
                    this.child(self.sidebar_matrix_group(SidebarGroup::Tags, "TAGS", tag_items, cx))
                }),
        )
        .into_any_element()
    }

    fn sidebar_matrix_group(
        &self,
        group: SidebarGroup,
        title: &'static str,
        items: Vec<(String, String, Vec<String>, Vec<String>)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let Some(Modal::Settings {
            sidebar,
            sidebar_group,
            ..
        }) = &self.modal
        else {
            return div().into_any_element();
        };
        let open = *sidebar_group == Some(group);
        let boxes = self.settings_toggle_boxes.clone();
        let probe_key = format!("sidebar-group-{}", group.slug());
        let row = div()
            .id(gpui::ElementId::Name(
                format!("sidebar-heading-{}", group.slug()).into(),
            ))
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .pt_2()
            .pb_1()
            .cursor_pointer()
            .hover(|style| style.opacity(0.85))
            .child(icons::icon(
                if open {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                12.0,
                theme.text_faint,
            ))
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text_faint)
                    .child(title),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(Modal::Settings { sidebar_group, .. }) = &mut this.modal {
                    *sidebar_group = if *sidebar_group == Some(group) {
                        None
                    } else {
                        Some(group)
                    };
                }
                cx.notify();
            }));
        let mut container = div()
            .w_full()
            .flex()
            .flex_col()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    boxes.borrow_mut().insert(
                        probe_key.clone(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .child(row);
        if open {
            for (key, label, related, ancestors) in items {
                let parent_hidden = ancestors.iter().any(|ancestor| sidebar.is_hidden(ancestor));
                let visible = !sidebar.is_hidden(&key) && !parent_hidden;
                let enabled = SidebarOptions::can_hide(&key) && !parent_hidden;
                container = container.child(self.sidebar_matrix_row(
                    key,
                    label,
                    enabled,
                    visible,
                    parent_hidden,
                    related,
                    cx,
                ));
            }
        }
        container.into_any_element()
    }

    fn sidebar_matrix_row(
        &self,
        key: String,
        label: String,
        enabled: bool,
        visible: bool,
        dimmed: bool,
        related: Vec<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let Some(Modal::Settings { sidebar, .. }) = &self.modal else {
            return div().into_any_element();
        };
        let count_hidden = sidebar.is_count_hidden(&key);
        let hide_key = key.clone();
        let count_key = key.clone();
        let hide_box = format!("sidebar-item-{key}");
        let count_box = format!("sidebar-count-{key}");
        let hide_related = related;
        // Protected rows have no Hide box at all. A row dimmed by a hidden
        // parent keeps a disabled box, because it becomes usable as soon as
        // the parent comes back.
        let hide = if enabled {
            self.sidebar_matrix_box(hide_box, !visible, true)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(Modal::Settings { sidebar, .. }) = &mut this.modal {
                        if !sidebar.is_hidden(&hide_key) {
                            sidebar.hidden.insert(hide_key.clone());
                            for child in &hide_related {
                                sidebar.hidden.insert(child.clone());
                            }
                        } else {
                            sidebar.hidden.remove(&hide_key);
                            for child in &hide_related {
                                sidebar.hidden.remove(child);
                            }
                        }
                    }
                    cx.notify();
                }))
                .into_any_element()
        } else if !SidebarOptions::can_hide(&key) {
            div()
                .text_xs()
                .text_color(theme.text_faint)
                .child("—")
                .into_any_element()
        } else {
            self.sidebar_matrix_box(hide_box, !visible, false)
                .into_any_element()
        };
        let count_enabled = visible;
        let count = self
            .sidebar_matrix_box(count_box, count_hidden, count_enabled)
            .when(count_enabled, |this| {
                this.on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(Modal::Settings { sidebar, .. }) = &mut this.modal {
                        sidebar.counts_configured = true;
                        if !sidebar.counts_hidden.remove(&count_key) {
                            sidebar.counts_hidden.insert(count_key.clone());
                        }
                    }
                    cx.notify();
                }))
            })
            .into_any_element();
        let label_color = if dimmed || !visible {
            theme.text_faint
        } else {
            theme.text
        };
        div()
            .id(gpui::ElementId::Name(format!("sidebar-row-{key}").into()))
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .py_0p5()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(20.))
                    .line_clamp(1)
                    .text_ellipsis()
                    .text_sm()
                    .text_color(label_color)
                    .when(!visible, |this| this.line_through())
                    .child(label),
            )
            .child(div().w(px(54.)).flex().justify_center().child(hide))
            .child(div().w(px(78.)).flex().justify_center().child(count))
            .into_any_element()
    }

    fn sidebar_matrix_box(
        &self,
        key: String,
        checked: bool,
        enabled: bool,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = self.theme;
        let boxes = self.settings_toggle_boxes.clone();
        let key_for_id = key.clone();
        let color = if enabled {
            theme.accent
        } else {
            theme.text_faint
        };
        div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    boxes.borrow_mut().insert(
                        key.clone(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .p_0p5()
            .child(
                div()
                    .size(px(15.))
                    .rounded_sm()
                    .border_1()
                    .border_color(if checked {
                        color
                    } else if enabled {
                        theme.border
                    } else {
                        theme.border_soft
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(checked, |this| {
                        this.child(icons::icon(Icon::Check, 10.0, color))
                    }),
            )
            .id(gpui::ElementId::Name(key_for_id.into()))
    }

    /// Record where a theme control painted so a GUI probe can click it.
    pub(super) fn theme_probe(
        &self,
        key: String,
    ) -> impl Fn(Vec<gpui::Bounds<gpui::Pixels>>, &mut Window, &mut gpui::App) + 'static {
        let boxes = self.theme_boxes.clone();
        move |bounds, _, _| {
            let Some(bounds) = bounds.first() else {
                return;
            };
            boxes.borrow_mut().insert(
                key.clone(),
                [
                    f32::from(bounds.origin.x),
                    f32::from(bounds.origin.y),
                    f32::from(bounds.size.width),
                    f32::from(bounds.size.height),
                ],
            );
        }
    }

    fn theme_swatch(
        &self,
        kind: ThemeKind,
        selected: bool,
        appearance: Appearance,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let light = Theme::new(kind, Appearance::Light);
        let dark = Theme::new(kind, Appearance::Dark);
        div()
            .id(kind.slug())
            .flex_1()
            .min_w_0()
            .p_0p5()
            .rounded_lg()
            .border_1()
            .border_color(if selected { theme.accent } else { theme.border })
            .bg(if selected {
                theme.selection
            } else {
                theme.field
            })
            .cursor_pointer()
            .hover(|style| {
                style.bg(if selected {
                    theme.selection
                } else {
                    theme.hover
                })
            })
            .child(
                div()
                    .flex()
                    .h(px(28.))
                    .w_full()
                    .rounded_md()
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.border_soft)
                    .child(self.half_preview(light, appearance == Appearance::Light))
                    .child(self.half_preview(dark, appearance == Appearance::Dark)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .pt_0p5()
                    .child(
                        div()
                            .min_w_0()
                            .text_xs()
                            .font_weight(if selected {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(if selected { theme.text } else { theme.text_dim })
                            .child(kind.label()),
                    )
                    .when(selected, |this| {
                        this.child(icons::icon(icons::Icon::Check, 11.0, theme.accent))
                    }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(Modal::Settings {
                    theme, appearance, ..
                }) = &mut this.modal
                {
                    *theme = kind;
                    // Show the family on the whole window before Save.
                    this.theme = Theme::new(kind, *appearance);
                }
                cx.notify();
            }))
    }

    /// One half of a theme swatch: the selected appearance is drawn at full
    /// strength, the other side recedes so the pair reads as one family. Each
    /// half is a tiny window — rail, chrome and two lines — so the palette
    /// reads as a place rather than as two rectangles.
    fn half_preview(&self, preview: Theme, active: bool) -> impl IntoElement {
        div()
            .flex()
            .flex_1()
            .h_full()
            .min_w_0()
            .bg(preview.bg)
            .opacity(if active { 1.0 } else { 0.4 })
            .child(
                div()
                    .w(px(10.))
                    .h_full()
                    .bg(preview.glass_fill(90.))
                    .border_r_1()
                    .border_color(preview.border_soft),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().h(px(6.)).w_full().bg(preview.glass_fill(90.)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .justify_center()
                            .gap(px(3.))
                            .px(px(4.))
                            .child(
                                div()
                                    .h(px(2.5))
                                    .w(px(20.))
                                    .rounded_full()
                                    .bg(preview.text.opacity(0.55)),
                            )
                            .child(
                                div()
                                    .h(px(2.5))
                                    .w(px(13.))
                                    .rounded_full()
                                    .bg(preview.text_faint.opacity(0.6)),
                            )
                            .child(div().h(px(3.)).w(px(7.)).rounded_full().bg(preview.accent)),
                    ),
            )
    }

    fn render_import_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let merge = matches!(&self.modal, Some(Modal::Import { merge: true, .. }));
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("modal-merge")
                    .flex()
                    .items_center()
                    .gap_2()
                    .cursor_pointer()
                    .child(div().text_sm().child("Merge into the current library"))
                    .child(widgets::switch(theme, merge))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(Modal::Import { merge, .. }) = &mut this.modal {
                            *merge = !*merge;
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(if merge {
                        "Merge adds new items and keeps existing ids."
                    } else {
                        "Replace overwrites the library."
                    }),
            )
    }
}

fn help_body(theme: super::theme::Theme) -> impl IntoElement {
    let sections: Vec<(&str, Vec<(&str, &str)>)> = vec![
        (
            "Work with tasks",
            vec![
                ("Space", "complete or reopen"),
                ("!", "flag or unflag"),
                ("⏎", "edit the selected title"),
                ("⌘⌫", "delete selection or the sidebar entity"),
                ("Tab / ⇧Tab", "nest / unnest"),
                ("za / zo / zc", "toggle / open / close subtasks"),
                ("⌥↑ / ⌥↓", "move within siblings"),
                ("⌘D", "toggle flag on selection"),
            ],
        ),
        (
            "Subtasks",
            vec![
                ("⌘L", "add a subtask"),
                ("Click ○", "complete or reopen a subtask"),
                ("Click title", "open the subtask"),
                ("Drag ⠿", "reorder within the parent"),
                ("Separate", "move a subtask out from under its parent"),
            ],
        ),
        (
            "Navigate",
            vec![
                ("↑ / ↓", "move selection"),
                ("⇧↑ / ⇧↓", "extend selection"),
                ("⌘1…⌘8", "jump to perspective"),
                ("n", "quick capture"),
                ("/", "search"),
                ("⌘F", "search"),
                ("i", "toggle inspector"),
            ],
        ),
        (
            "Vim mode",
            vec![
                ("j / k", "move down / up (counts: 3j)"),
                ("h / l", "outdent / indent, or collapse / expand"),
                ("gg / G", "top / bottom (5G jumps to line 5)"),
                ("Ctrl-d / Ctrl-u", "half page down / up"),
                ("o / O", "new task below / above"),
                ("x", "complete or reopen"),
                ("!", "flag or unflag"),
                ("dd / yy / p", "delete / yank / paste"),
                ("u / Ctrl-r", "undo / redo"),
                ("r / e", "rename / edit title"),
                ("dd", "delete the sidebar entity"),
                ("⇧L", "set a tag or library location"),
                ("⇧J / ⇧K", "move task down / up among siblings"),
                ("Ctrl-w h l j", "focus sidebar / content / checklist"),
                ("?", "this help"),
                ("Esc", "clear counts, selection and search"),
            ],
        ),
        (
            "Library",
            vec![
                ("⌘Z / ⇧⌘Z", "undo / redo"),
                ("⌘N", "quick capture"),
                ("⇧⌘N", "new project"),
                ("⌘T", "toggle light / dark"),
                ("⇧⌘T / ⌥⌘T", "next / previous theme family"),
                ("⇧T", "toggle light / dark in vim mode"),
                ("⌘,", "settings"),
                ("⌘C", "copy selected tasks"),
                ("⇧⌘M", "convert the selected task to a project"),
                ("⌘R", "rename current project/folder/tag/perspective"),
                ("⌥⌘N", "new folder"),
                ("⌃⌘N", "new tag"),
                ("⇧⌘P", "new saved perspective"),
                ("⌘O", "quick open"),
                ("⇧⌘O", "import"),
                ("⇧⌘E", "copy TaskPaper export"),
                ("? / ⌘?", "this help"),
            ],
        ),
        (
            "Settings",
            vec![
                (
                    "⌘1…⌘9, ⌘0",
                    "Appearance, Sidebar, Workflow, Reminders, Nearby, Trash, Mobile, About, Calendar, Privacy",
                ),
                ("⇥", "next field in the open section"),
                ("1…9", "Plain accent preset while Appearance is open"),
            ],
        ),
        (
            "Boards",
            vec![
                ("N", "new card in the selected column"),
                ("H / L", "move the selected card between columns"),
                ("⇧J / ⇧K", "reorder the selected card"),
                ("Space", "complete or reopen the selected card"),
                ("Y / ⇧Y", "cycle or clear the selected card's colour"),
                ("B / C", "edit board / add a column"),
                ("⇧C", "edit the selected card's column"),
                ("[ / ]", "move that column left / right"),
                ("⇧⌫", "remove that column"),
                ("⇧⌘B", "new board"),
            ],
        ),
        (
            "Mouse",
            vec![
                ("Click", "select a task"),
                ("⌘Click", "add or remove from selection"),
                ("⇧Click", "select a range"),
                ("Double-click", "edit the title"),
                ("Drag", "nest under a task, or drop on a project/tag"),
                ("Click the flag", "toggle flag"),
                ("Click ○", "toggle complete"),
            ],
        ),
    ];
    let mut body = div()
        .id("help-scroll")
        .flex()
        .flex_col()
        .gap_3()
        .max_h(px(480.))
        .overflow_y_scroll();
    for (title, rows) in sections {
        let mut block = div().flex().flex_col().gap_1().child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_faint)
                .child(title),
        );
        for (key, label) in rows {
            block = block.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(if cfg!(windows) { 112. } else { 92. }))
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .border_1()
                            .border_color(theme.border)
                            .text_xs()
                            .text_color(theme.text_dim)
                            .child(platform_keys(key)),
                    )
                    .child(div().text_sm().text_color(theme.text_dim).child(label)),
            );
        }
        body = body.child(block);
    }
    body.child(
        div()
            .text_xs()
            .text_color(theme.text_faint)
            .child("Shared by the GUI, CLI and MCP."),
    )
}

fn field_label(theme: super::theme::Theme, label: &str) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme.text_faint)
        .child(label.to_string())
}

/// A small file-type badge so PDFs and images are scannable at a glance.
fn file_badge(theme: super::theme::Theme, name: &str) -> impl IntoElement {
    let extension = name.rsplit('.').next().unwrap_or("").to_ascii_uppercase();
    let label: String = if extension.is_empty() {
        "FILE".to_string()
    } else {
        extension.chars().take(4).collect()
    };
    let colour = match label.as_str() {
        "PDF" => theme.danger,
        "PNG" | "JPG" | "JPEG" | "GIF" | "WEBP" | "HEIC" | "SVG" => theme.accent,
        _ => theme.text_faint,
    };
    div()
        .w(px(32.))
        .h(px(18.))
        .flex_shrink_0()
        .rounded_sm()
        .bg(colour.opacity(0.16))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(9.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(colour)
        .child(label)
}

/// Split `Name <address>` into its parts for the sheet.
fn sender_parts(from: &str) -> (String, String) {
    if let Some(start) = from.rfind('<') {
        let name = from[..start].trim().trim_matches('"').to_string();
        let address = from[start + 1..].trim_end_matches('>').trim().to_string();
        if name.is_empty() {
            (address, String::new())
        } else {
            (name, address)
        }
    } else {
        (from.trim().to_string(), String::new())
    }
}

/// A long URL reads as noise in a preview; its host is enough there. The note
/// keeps the full link.
fn shorten_links(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(index) = rest.find("http") {
        out.push_str(&rest[..index]);
        let after = &rest[index..];
        let end = after
            .find(|ch: char| ch.is_whitespace() || matches!(ch, ')' | ']'))
            .unwrap_or(after.len());
        let url = &after[..end];
        let host = url
            .split("://")
            .nth(1)
            .unwrap_or(url)
            .split(['/', '?', '#'])
            .next()
            .unwrap_or(url);
        out.push_str(host);
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// Bytes as a short human label for the email preview.
fn human_size(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn task_status_label(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Any => "Any",
        TaskStatus::Available => "Available",
        TaskStatus::Blocked => "Blocked",
        TaskStatus::Deferred => "Deferred",
        TaskStatus::Completed => "Completed",
    }
}

fn task_status_slug(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Any => "any",
        TaskStatus::Available => "available",
        TaskStatus::Blocked => "blocked",
        TaskStatus::Deferred => "deferred",
        TaskStatus::Completed => "completed",
    }
}

fn window_slug(window: flowlist_core::model::DueWindow) -> &'static str {
    use flowlist_core::model::DueWindow;
    match window {
        DueWindow::Overdue => "overdue",
        DueWindow::Today => "today",
        DueWindow::Tomorrow => "tomorrow",
        DueWindow::Next7Days => "next7",
        DueWindow::Next30Days => "next30",
        DueWindow::Later => "later",
        DueWindow::NoDate => "none",
        DueWindow::On(_) => "on",
        DueWindow::Before(_) => "before",
        DueWindow::After(_) => "after",
    }
}

fn window_label(window: flowlist_core::model::DueWindow) -> String {
    use flowlist_core::model::DueWindow;
    match window {
        DueWindow::Overdue => "Overdue".to_string(),
        DueWindow::Today => "Today".to_string(),
        DueWindow::Tomorrow => "Tomorrow".to_string(),
        DueWindow::Next7Days => "Next 7 days".to_string(),
        DueWindow::Next30Days => "Next 30 days".to_string(),
        DueWindow::Later => "Later".to_string(),
        DueWindow::NoDate => "No date".to_string(),
        DueWindow::On(date) => format!("On {date}"),
        DueWindow::Before(date) => format!("Before {date}"),
        DueWindow::After(date) => format!("After {date}"),
    }
}

/// Draws a pairing QR as a grid of pixel-snapped modules. True black on white
/// keeps it readable in both themes and in a phone camera.
fn qr_code_block(payload: &str) -> Option<AnyElement> {
    let code = qrcodegen::QrCode::encode_text(payload, qrcodegen::QrCodeEcc::Medium).ok()?;
    let modules = code.size();
    let cell = 4.0;
    let mut grid = div()
        .flex()
        .flex_wrap()
        .w(px(modules as f32 * cell))
        .h(px(modules as f32 * cell));
    for y in 0..modules {
        for x in 0..modules {
            grid = grid.child(div().w(px(cell)).h(px(cell)).flex_shrink_0().bg(
                if code.get_module(x, y) {
                    gpui::black()
                } else {
                    gpui::white()
                },
            ));
        }
    }
    Some(
        div()
            .p(px(16.))
            .rounded_md()
            .bg(gpui::white())
            .child(grid)
            .into_any_element(),
    )
}
