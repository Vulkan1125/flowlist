//! The native macOS menu bar: the application menu, File, Edit, View,
//! Perspectives, Organize, Window and Help. Every item runs a real Flowlist
//! action; key equivalents are declared through GPUI key bindings so the menu
//! and the keyboard share one code path.

use gpui::{App, ClipboardItem, Context, Div, Menu, MenuItem, SystemMenuType, Window, prelude::*};

use flowlist_core::model::{BuiltinPerspective, ProjectStatus};

use super::actions::Quit;
use super::{EditField, FlowlistApp, FocusArea, View, modals, open_external};

pub(super) mod actions {
    gpui::actions!(
        flowlist,
        [
            AboutFlowlist,
            CheckForUpdates,
            OpenSettings,
            HideFlowlist,
            HideOthers,
            ShowAll,
            NewTask,
            NewProject,
            NewFolder,
            NewTag,
            NewBoard,
            NewPerspective,
            QuickOpen,
            ImportLibrary,
            ShowLibraryInFinder,
            CloseWindow,
            UndoAction,
            RedoAction,
            CutAction,
            CopyAction,
            PasteAction,
            DeleteTaskAction,
            SelectAllAction,
            DeselectAllAction,
            ExportTaskPaper,
            DuplicateTaskAction,
            EditTitleAction,
            EditNoteAction,
            FlagAction,
            StatusActive,
            StatusOnHold,
            StatusCompleted,
            StatusDropped,
            FindAction,
            ToggleSearchScope,
            GoBack,
            GoForward,
            ToggleSidebar,
            ToggleInspector,
            ToggleAppearance,
            NextThemeFamily,
            PreviousThemeFamily,
            ShowToolbarLabels,
            ExpandSubtasks,
            CollapseSubtasks,
            ToggleFullScreen,
            OpenInbox,
            OpenToday,
            OpenProjects,
            OpenForecast,
            OpenFlagged,
            OpenReview,
            OpenTags,
            OpenCompleted,
            OpenChanged,
            OpenNearby,
            OpenAttachments,
            OpenArchive,
            OpenFullscreen,
            OpenTrash,
            NewSubtask,
            NewSiblingAbove,
            NewSiblingBelow,
            IndentAction,
            OutdentAction,
            MoveUpAction,
            MoveDownAction,
            ConvertToProject,
            MinimizeWindow,
            ZoomWindow,
            ToggleQuickCapture,
            MainWindow,
            BringAllToFront,
            OpenHelp,
            OpenGitHub,
            OpenWiki,
            OpenReleases,
            OpenIssues,
            SponsorFlowlist,
        ]
    );
}

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const SPONSORS: &str = "https://github.com/sponsors/Vulkan1125";

pub(super) fn install(cx: &mut App) {
    bind_keys(cx);
    cx.set_menus(build_menus());
}

fn bind_keys(cx: &mut App) {
    use actions::*;
    cx.bind_keys(vec![
        gpui::KeyBinding::new("cmd-,", OpenSettings, None),
        gpui::KeyBinding::new("cmd-h", HideFlowlist, None),
        gpui::KeyBinding::new("cmd-alt-h", HideOthers, None),
        gpui::KeyBinding::new("cmd-n", NewTask, None),
        gpui::KeyBinding::new("cmd-shift-n", NewProject, None),
        gpui::KeyBinding::new("cmd-alt-n", NewFolder, None),
        gpui::KeyBinding::new("cmd-ctrl-n", NewTag, None),
        gpui::KeyBinding::new("cmd-shift-b", NewBoard, None),
        gpui::KeyBinding::new("cmd-shift-p", NewPerspective, None),
        gpui::KeyBinding::new("cmd-o", QuickOpen, None),
        gpui::KeyBinding::new("cmd-shift-o", ImportLibrary, None),
        gpui::KeyBinding::new("cmd-w", CloseWindow, None),
        gpui::KeyBinding::new("cmd-m", MinimizeWindow, None),
        gpui::KeyBinding::new("cmd-z", UndoAction, None),
        gpui::KeyBinding::new("cmd-shift-z", RedoAction, None),
        gpui::KeyBinding::new("cmd-x", CutAction, None),
        gpui::KeyBinding::new("cmd-c", CopyAction, None),
        gpui::KeyBinding::new("cmd-v", PasteAction, None),
        gpui::KeyBinding::new("cmd-a", SelectAllAction, None),
        gpui::KeyBinding::new("cmd-shift-a", DeselectAllAction, None),
        gpui::KeyBinding::new("cmd-backspace", DeleteTaskAction, None),
        gpui::KeyBinding::new("cmd-shift-e", ExportTaskPaper, None),
        gpui::KeyBinding::new("cmd-shift-m", ConvertToProject, None),
        gpui::KeyBinding::new("cmd-d", FlagAction, None),
        gpui::KeyBinding::new("cmd-f", FindAction, None),
        gpui::KeyBinding::new("cmd-shift-f", ToggleSearchScope, None),
        gpui::KeyBinding::new("cmd-[", GoBack, None),
        gpui::KeyBinding::new("cmd-]", GoForward, None),
        gpui::KeyBinding::new("cmd-t", ToggleAppearance, None),
        gpui::KeyBinding::new("cmd-shift-t", NextThemeFamily, None),
        gpui::KeyBinding::new("cmd-alt-t", PreviousThemeFamily, None),
        gpui::KeyBinding::new("cmd-alt-i", ToggleInspector, None),
        gpui::KeyBinding::new("cmd-alt-s", ToggleSidebar, None),
        gpui::KeyBinding::new("ctrl-cmd-f", ToggleFullScreen, None),
        gpui::KeyBinding::new("ctrl-alt-space", ToggleQuickCapture, None),
        gpui::KeyBinding::new("cmd-?", OpenHelp, None),
        gpui::KeyBinding::new("cmd-1", OpenInbox, None),
        gpui::KeyBinding::new("cmd-2", OpenProjects, None),
        gpui::KeyBinding::new("cmd-3", OpenForecast, None),
        gpui::KeyBinding::new("cmd-4", OpenFlagged, None),
        gpui::KeyBinding::new("cmd-5", OpenReview, None),
        gpui::KeyBinding::new("cmd-6", OpenTags, None),
        gpui::KeyBinding::new("cmd-7", OpenCompleted, None),
        gpui::KeyBinding::new("cmd-8", OpenNearby, None),
        gpui::KeyBinding::new("cmd-9", OpenTrash, None),
        gpui::KeyBinding::new("cmd-0", OpenChanged, None),
    ]);
}

fn item(name: &'static str) -> MenuItem {
    match name {
        "About Flowlist" => MenuItem::action(name, actions::AboutFlowlist),
        "Check for Updates…" => MenuItem::action(name, actions::CheckForUpdates),
        "Settings…" => MenuItem::action(name, actions::OpenSettings),
        "Hide Flowlist" => MenuItem::action(name, actions::HideFlowlist),
        "Hide Others" => MenuItem::action(name, actions::HideOthers),
        "Show All" => MenuItem::action(name, actions::ShowAll),
        "Quit Flowlist" => MenuItem::action(name, Quit),
        "New Task" => MenuItem::action(name, actions::NewTask),
        "New Project" => MenuItem::action(name, actions::NewProject),
        "New Folder" => MenuItem::action(name, actions::NewFolder),
        "New Tag" => MenuItem::action(name, actions::NewTag),
        "New Board" => MenuItem::action(name, actions::NewBoard),
        "New Saved Perspective…" => MenuItem::action(name, actions::NewPerspective),
        "Quick Open…" => MenuItem::action(name, actions::QuickOpen),
        "Import Library…" => MenuItem::action(name, actions::ImportLibrary),
        "Show Library in Finder" => MenuItem::action(name, actions::ShowLibraryInFinder),
        "Close Window" => MenuItem::action(name, actions::CloseWindow),
        "Undo" => MenuItem::action(name, actions::UndoAction),
        "Redo" => MenuItem::action(name, actions::RedoAction),
        "Cut" => MenuItem::action(name, actions::CutAction),
        "Copy" => MenuItem::action(name, actions::CopyAction),
        "Paste" => MenuItem::action(name, actions::PasteAction),
        "Delete" => MenuItem::action(name, actions::DeleteTaskAction),
        "Select All" => MenuItem::action(name, actions::SelectAllAction),
        "Deselect All" => MenuItem::action(name, actions::DeselectAllAction),
        "Copy as TaskPaper" => MenuItem::action(name, actions::ExportTaskPaper),
        "Duplicate" => MenuItem::action(name, actions::DuplicateTaskAction),
        "Edit Title" => MenuItem::action(name, actions::EditTitleAction),
        "Edit Note" => MenuItem::action(name, actions::EditNoteAction),
        "Set/Clear Flag" => MenuItem::action(name, actions::FlagAction),
        "Active" => MenuItem::action(name, actions::StatusActive),
        "On Hold" => MenuItem::action(name, actions::StatusOnHold),
        "Completed" => MenuItem::action(name, actions::StatusCompleted),
        "Dropped" => MenuItem::action(name, actions::StatusDropped),
        "Find…" => MenuItem::action(name, actions::FindAction),
        "Toggle Search Scope" => MenuItem::action(name, actions::ToggleSearchScope),
        "Go Back" => MenuItem::action(name, actions::GoBack),
        "Go Forward" => MenuItem::action(name, actions::GoForward),
        "Show/Hide Sidebar" => MenuItem::action(name, actions::ToggleSidebar),
        "Show/Hide Inspector" => MenuItem::action(name, actions::ToggleInspector),
        "Toggle Light/Dark Appearance" => MenuItem::action(name, actions::ToggleAppearance),
        "Next Theme Family" => MenuItem::action(name, actions::NextThemeFamily),
        "Previous Theme Family" => MenuItem::action(name, actions::PreviousThemeFamily),
        "Show Toolbar Labels" => MenuItem::action(name, actions::ShowToolbarLabels),
        "Expand Subtasks" => MenuItem::action(name, actions::ExpandSubtasks),
        "Collapse Subtasks" => MenuItem::action(name, actions::CollapseSubtasks),
        "Enter Full Screen" => MenuItem::action(name, actions::ToggleFullScreen),
        "Inbox" => MenuItem::action(name, actions::OpenInbox),
        "Today" => MenuItem::action(name, actions::OpenToday),
        "Projects" => MenuItem::action(name, actions::OpenProjects),
        "Forecast" => MenuItem::action(name, actions::OpenForecast),
        "Flagged" => MenuItem::action(name, actions::OpenFlagged),
        "Review" => MenuItem::action(name, actions::OpenReview),
        "Tags" => MenuItem::action(name, actions::OpenTags),
        "Changed" => MenuItem::action(name, actions::OpenChanged),
        "Nearby" => MenuItem::action(name, actions::OpenNearby),
        "Attachments" => MenuItem::action(name, actions::OpenAttachments),
        "Archive" => MenuItem::action(name, actions::OpenArchive),
        "Full-screen" => MenuItem::action(name, actions::OpenFullscreen),
        "Trash" => MenuItem::action(name, actions::OpenTrash),
        "New Subtask" => MenuItem::action(name, actions::NewSubtask),
        "New Sibling Above" => MenuItem::action(name, actions::NewSiblingAbove),
        "New Sibling Below" => MenuItem::action(name, actions::NewSiblingBelow),
        "Indent" => MenuItem::action(name, actions::IndentAction),
        "Outdent" => MenuItem::action(name, actions::OutdentAction),
        "Move Up" => MenuItem::action(name, actions::MoveUpAction),
        "Move Down" => MenuItem::action(name, actions::MoveDownAction),
        "Convert to Project" => MenuItem::action(name, actions::ConvertToProject),
        "Minimize" => MenuItem::action(name, actions::MinimizeWindow),
        "Zoom" => MenuItem::action(name, actions::ZoomWindow),
        "Quick Capture" => MenuItem::action(name, actions::ToggleQuickCapture),
        "Main Window" => MenuItem::action(name, actions::MainWindow),
        "Bring All to Front" => MenuItem::action(name, actions::BringAllToFront),
        "Keyboard & Mouse Help" => MenuItem::action(name, actions::OpenHelp),
        "GitHub Repository" => MenuItem::action(name, actions::OpenGitHub),
        "Wiki & Documentation" => MenuItem::action(name, actions::OpenWiki),
        "Release Notes" => MenuItem::action(name, actions::OpenReleases),
        "Report an Issue" => MenuItem::action(name, actions::OpenIssues),
        "Sponsor Flowlist" => MenuItem::action(name, actions::SponsorFlowlist),
        _ => MenuItem::action(name, actions::OpenHelp),
    }
}

fn perspective(name: &'static str) -> MenuItem {
    match name {
        "Inbox" => MenuItem::action(name, actions::OpenInbox),
        "Today" => MenuItem::action(name, actions::OpenToday),
        "Projects" => MenuItem::action(name, actions::OpenProjects),
        "Forecast" => MenuItem::action(name, actions::OpenForecast),
        "Flagged" => MenuItem::action(name, actions::OpenFlagged),
        "Review" => MenuItem::action(name, actions::OpenReview),
        "Tags" => MenuItem::action(name, actions::OpenTags),
        "Completed" => MenuItem::action(name, actions::OpenCompleted),
        "Changed" => MenuItem::action(name, actions::OpenChanged),
        "Nearby" => MenuItem::action(name, actions::OpenNearby),
        "Attachments" => MenuItem::action(name, actions::OpenAttachments),
        "Archive" => MenuItem::action(name, actions::OpenArchive),
        "Full-screen" => MenuItem::action(name, actions::OpenFullscreen),
        "Trash" => MenuItem::action(name, actions::OpenTrash),
        _ => MenuItem::action(name, actions::OpenHelp),
    }
}

fn submenu(name: &'static str, items: &[&'static str]) -> MenuItem {
    MenuItem::submenu(Menu {
        name: name.to_string().into(),
        items: items
            .iter()
            .map(|name| {
                if *name == "-" {
                    MenuItem::separator()
                } else {
                    item(name)
                }
            })
            .collect(),
    })
}

fn build_menus() -> Vec<Menu> {
    let sep = MenuItem::separator;
    vec![
        Menu {
            name: "Flowlist".into(),
            items: vec![
                item("About Flowlist"),
                item("Check for Updates…"),
                sep(),
                item("Settings…"),
                sep(),
                MenuItem::os_submenu("Services", SystemMenuType::Services),
                sep(),
                item("Hide Flowlist"),
                item("Hide Others"),
                item("Show All"),
                sep(),
                item("Quit Flowlist"),
            ],
        },
        Menu {
            name: "File".into(),
            items: vec![
                item("New Task"),
                item("New Project"),
                item("New Folder"),
                item("New Tag"),
                item("New Board"),
                sep(),
                item("Quick Open…"),
                sep(),
                item("Import Library…"),
                item("Show Library in Finder"),
                sep(),
                item("Close Window"),
            ],
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                item("Undo"),
                item("Redo"),
                sep(),
                item("Cut"),
                item("Copy"),
                item("Paste"),
                item("Delete"),
                sep(),
                item("Select All"),
                item("Deselect All"),
                sep(),
                item("Copy as TaskPaper"),
                sep(),
                item("Duplicate"),
                item("Edit Title"),
                item("Edit Note"),
                sep(),
                item("Set/Clear Flag"),
                submenu("Status", &["Active", "On Hold", "Completed", "Dropped"]),
                submenu("Find", &["Find…", "Toggle Search Scope"]),
            ],
        },
        Menu {
            name: "View".into(),
            items: vec![
                item("Go Back"),
                item("Go Forward"),
                sep(),
                item("Show/Hide Sidebar"),
                item("Show/Hide Inspector"),
                sep(),
                submenu(
                    "Appearance",
                    &[
                        "Toggle Light/Dark Appearance",
                        "Next Theme Family",
                        "Previous Theme Family",
                        "-",
                        "Show Toolbar Labels",
                    ],
                ),
                sep(),
                item("Expand Subtasks"),
                item("Collapse Subtasks"),
            ],
        },
        Menu {
            name: "Perspectives".into(),
            items: vec![
                item("Quick Open…"),
                item("New Saved Perspective…"),
                sep(),
                perspective("Inbox"),
                perspective("Today"),
                perspective("Projects"),
                perspective("Forecast"),
                perspective("Flagged"),
                perspective("Review"),
                perspective("Tags"),
                perspective("Completed"),
                perspective("Changed"),
                perspective("Nearby"),
                perspective("Attachments"),
                perspective("Archive"),
                perspective("Full-screen"),
                perspective("Trash"),
            ],
        },
        Menu {
            name: "Organize".into(),
            items: vec![
                item("New Subtask"),
                item("New Sibling Above"),
                item("New Sibling Below"),
                sep(),
                item("Indent"),
                item("Outdent"),
                sep(),
                item("Move Up"),
                item("Move Down"),
                sep(),
                item("Convert to Project"),
            ],
        },
        Menu {
            name: "Window".into(),
            items: vec![
                item("Minimize"),
                item("Zoom"),
                sep(),
                item("Quick Capture"),
                sep(),
                item("Main Window"),
                item("Bring All to Front"),
            ],
        },
        Menu {
            name: "Help".into(),
            items: vec![
                item("Keyboard & Mouse Help"),
                sep(),
                item("GitHub Repository"),
                item("Wiki & Documentation"),
                item("Release Notes"),
                item("Report an Issue"),
                item("Sponsor Flowlist"),
            ],
        },
    ]
}

/// Attach the menu action handlers to the root view. Every menu item and the
/// matching key binding dispatches through these listeners.
pub(super) fn attach_actions(root: Div, cx: &mut Context<FlowlistApp>) -> Div {
    macro_rules! on {
        ($root:expr, $action:ty, |$this:ident, $window:ident, $cx:ident| $body:expr) => {
            $root.on_action(cx.listener(|$this, _: &$action, $window, $cx| $body))
        };
    }
    let root = on!(root, actions::AboutFlowlist, |this, _window, cx| this
        .menu_about(cx));
    let root = on!(root, actions::CheckForUpdates, |this, _window, cx| this
        .menu_check_updates(cx));
    let root = on!(root, actions::OpenSettings, |this, _window, cx| this
        .menu_settings(cx));
    let root = on!(root, actions::HideFlowlist, |this, _window, cx| cx.hide());
    let root = on!(root, actions::HideOthers, |this, _window, cx| cx
        .hide_other_apps());
    let root = on!(root, actions::ShowAll, |this, _window, cx| cx
        .unhide_other_apps());
    let root = on!(root, actions::NewTask, |this, window, cx| this
        .menu_new_task(window, cx));
    let root = on!(root, actions::NewProject, |this, _window, cx| this
        .menu_new_project(cx));
    let root = on!(root, actions::NewFolder, |this, _window, cx| this
        .menu_new_folder(cx));
    let root = on!(root, actions::NewTag, |this, _window, cx| this
        .menu_new_tag(cx));
    let root = on!(root, actions::NewBoard, |this, _window, cx| this
        .menu_new_board(cx));
    let root = on!(root, actions::NewPerspective, |this, _window, cx| this
        .menu_new_perspective(cx));
    let root = on!(root, actions::QuickOpen, |this, window, cx| this
        .menu_quick_open(window, cx));
    let root = on!(root, actions::ImportLibrary, |this, _window, cx| this
        .menu_import(cx));
    let root = on!(root, actions::ShowLibraryInFinder, |this, _window, cx| this
        .menu_show_library(cx));
    let root = on!(root, actions::CloseWindow, |this, window, cx| this
        .menu_close_window(window, cx));
    let root = on!(root, actions::UndoAction, |this, _window, cx| this
        .menu_undo(false, cx));
    let root = on!(root, actions::RedoAction, |this, _window, cx| this
        .menu_undo(true, cx));
    let root = on!(root, actions::CutAction, |this, _window, cx| this
        .menu_cut(cx));
    let root = on!(root, actions::CopyAction, |this, _window, cx| this
        .menu_copy(cx));
    let root = on!(root, actions::PasteAction, |this, _window, cx| this
        .menu_paste(cx));
    let root = on!(root, actions::DeleteTaskAction, |this, _window, cx| this
        .menu_delete(cx));
    let root = on!(root, actions::SelectAllAction, |this, _window, cx| this
        .menu_select_all(cx));
    let root = on!(root, actions::DeselectAllAction, |this, _window, cx| this
        .menu_deselect_all(cx));
    let root = on!(root, actions::ExportTaskPaper, |this, _window, cx| this
        .menu_export_taskpaper(cx));
    let root = on!(root, actions::DuplicateTaskAction, |this, _window, cx| this
        .menu_duplicate(cx));
    let root = on!(root, actions::EditTitleAction, |this, _window, cx| this
        .menu_edit(EditField::Title, cx));
    let root = on!(root, actions::EditNoteAction, |this, _window, cx| this
        .menu_edit(EditField::Notes, cx));
    let root = on!(root, actions::FlagAction, |this, _window, cx| this
        .menu_flag(cx));
    let root = on!(root, actions::StatusActive, |this, _window, cx| this
        .menu_status(ProjectStatus::Active, cx));
    let root = on!(root, actions::StatusOnHold, |this, _window, cx| this
        .menu_status(ProjectStatus::OnHold, cx));
    let root = on!(root, actions::StatusCompleted, |this, _window, cx| this
        .menu_status(ProjectStatus::Done, cx));
    let root = on!(root, actions::StatusDropped, |this, _window, cx| this
        .menu_status(ProjectStatus::Dropped, cx));
    let root = on!(root, actions::FindAction, |this, _window, cx| this
        .menu_find(cx));
    let root = on!(root, actions::ToggleSearchScope, |this, _window, cx| this
        .menu_toggle_search_scope(cx));
    let root = on!(root, actions::GoBack, |this, _window, cx| this
        .menu_history(-1, cx));
    let root = on!(root, actions::GoForward, |this, _window, cx| this
        .menu_history(1, cx));
    let root = on!(root, actions::ToggleSidebar, |this, _window, cx| this
        .menu_toggle_sidebar(cx));
    let root = on!(root, actions::ToggleInspector, |this, _window, cx| this
        .menu_toggle_inspector(cx));
    let root = on!(root, actions::ToggleAppearance, |this, _window, cx| this
        .menu_toggle_appearance(cx));
    let root = on!(root, actions::NextThemeFamily, |this, _window, cx| this
        .menu_step_theme_family(true, cx));
    let root = on!(root, actions::PreviousThemeFamily, |this, _window, cx| this
        .menu_step_theme_family(false, cx));
    let root = on!(root, actions::ShowToolbarLabels, |this, _window, cx| this
        .menu_toggle_toolbar_labels(cx));
    let root = on!(root, actions::ExpandSubtasks, |this, _window, cx| this
        .menu_subtasks(true, cx));
    let root = on!(root, actions::CollapseSubtasks, |this, _window, cx| this
        .menu_subtasks(false, cx));
    let root = on!(root, actions::ToggleFullScreen, |this, window, _cx| window
        .toggle_fullscreen());
    let root = on!(root, actions::OpenInbox, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Inbox, cx));
    let root = on!(root, actions::OpenToday, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Today, cx));
    let root = on!(root, actions::OpenProjects, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Projects, cx));
    let root = on!(root, actions::OpenForecast, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Forecast, cx));
    let root = on!(root, actions::OpenFlagged, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Flagged, cx));
    let root = on!(root, actions::OpenReview, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Review, cx));
    let root = on!(root, actions::OpenTags, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Tags, cx));
    let root = on!(root, actions::OpenCompleted, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Completed, cx));
    let root = on!(root, actions::OpenChanged, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Changed, cx));
    let root = on!(root, actions::OpenNearby, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Nearby, cx));
    let root = on!(root, actions::OpenAttachments, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Attachments, cx));
    let root = on!(root, actions::OpenArchive, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Archive, cx));
    let root = on!(root, actions::OpenFullscreen, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Fullscreen, cx));
    let root = on!(root, actions::OpenTrash, |this, _window, cx| this
        .menu_perspective(BuiltinPerspective::Trash, cx));
    let root = on!(root, actions::NewSubtask, |this, _window, cx| this
        .menu_new_subtask(cx));
    let root = on!(root, actions::NewSiblingAbove, |this, _window, cx| this
        .menu_new_sibling(true, cx));
    let root = on!(root, actions::NewSiblingBelow, |this, _window, cx| this
        .menu_new_sibling(false, cx));
    let root = on!(root, actions::IndentAction, |this, _window, cx| this
        .menu_indent(true, cx));
    let root = on!(root, actions::OutdentAction, |this, _window, cx| this
        .menu_indent(false, cx));
    let root = on!(root, actions::MoveUpAction, |this, _window, cx| this
        .menu_move(true, cx));
    let root = on!(root, actions::MoveDownAction, |this, _window, cx| this
        .menu_move(false, cx));
    let root = on!(root, actions::ConvertToProject, |this, _window, cx| this
        .menu_convert_to_project(cx));
    let root = on!(root, actions::MinimizeWindow, |this, window, _cx| window
        .minimize_window());
    let root = on!(root, actions::ZoomWindow, |this, window, _cx| window
        .zoom_window());
    let root = on!(root, actions::ToggleQuickCapture, |this, window, cx| this
        .toggle_quick_capture(window, cx));
    let root = on!(root, actions::MainWindow, |this, window, cx| this
        .menu_main_window(window, cx));
    let root = on!(root, actions::BringAllToFront, |this, window, cx| this
        .menu_main_window(window, cx));
    let root = on!(root, actions::OpenHelp, |this, _window, cx| this
        .menu_open_help(cx));
    let root = on!(root, actions::OpenGitHub, |this, _window, cx| this
        .menu_open_url(REPOSITORY, "Opening the GitHub repository", cx));
    let root = on!(root, actions::OpenWiki, |this, _window, cx| this
        .menu_open_url(&format!("{REPOSITORY}/wiki"), "Opening the wiki", cx));
    let root = on!(root, actions::OpenReleases, |this, _window, cx| this
        .menu_open_url(
            &format!("{REPOSITORY}/releases"),
            "Opening release notes",
            cx
        ));
    let root = on!(root, actions::OpenIssues, |this, _window, cx| this
        .menu_open_url(
            &format!("{REPOSITORY}/issues/new"),
            "Opening a new issue",
            cx
        ));
    let root = on!(root, actions::SponsorFlowlist, |this, _window, cx| this
        .menu_open_url(SPONSORS, "Opening GitHub Sponsors", cx));
    root
}

impl FlowlistApp {
    fn menu_free(&self) -> bool {
        self.modal.is_none() && self.quick_open.is_none()
    }

    /// Execute a Quick Open command through the same handlers as the native
    /// menu bar. The palette is already closed when this runs.
    pub(super) fn run_quick_command(
        &mut self,
        command: super::QuickCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            super::QuickCommand::NewTask => self.menu_new_task(window, cx),
            super::QuickCommand::NewProject => self.menu_new_project(cx),
            super::QuickCommand::NewFolder => self.menu_new_folder(cx),
            super::QuickCommand::NewTag => self.menu_new_tag(cx),
            super::QuickCommand::NewBoard => self.menu_new_board(cx),
            super::QuickCommand::NewPerspective => self.menu_new_perspective(cx),
            super::QuickCommand::OpenSettings(section) => self.open_settings_section(section, cx),
            super::QuickCommand::ToggleSidebar => self.menu_toggle_sidebar(cx),
            super::QuickCommand::ToggleInspector => self.menu_toggle_inspector(cx),
            super::QuickCommand::ToggleAppearance => self.menu_toggle_appearance(cx),
            super::QuickCommand::NextTheme => self.menu_step_theme_family(true, cx),
            super::QuickCommand::PreviousTheme => self.menu_step_theme_family(false, cx),
            super::QuickCommand::ToggleToolbarLabels => self.menu_toggle_toolbar_labels(cx),
            super::QuickCommand::ExpandSubtasks => self.menu_subtasks(true, cx),
            super::QuickCommand::CollapseSubtasks => self.menu_subtasks(false, cx),
            super::QuickCommand::ToggleFullScreen => window.toggle_fullscreen(),
            super::QuickCommand::ToggleQuickCapture => self.toggle_quick_capture(window, cx),
            super::QuickCommand::ImportLibrary => self.menu_import(cx),
            super::QuickCommand::ExportTaskPaper => self.menu_export_taskpaper(cx),
            super::QuickCommand::ShowLibraryInFinder => self.menu_show_library(cx),
            super::QuickCommand::GoBack => self.menu_history(-1, cx),
            super::QuickCommand::GoForward => self.menu_history(1, cx),
            super::QuickCommand::Find => self.menu_find(cx),
            super::QuickCommand::ToggleSearchScope => self.menu_toggle_search_scope(cx),
            super::QuickCommand::DuplicateTask => self.menu_duplicate(cx),
            super::QuickCommand::EditTitle => self.menu_edit(EditField::Title, cx),
            super::QuickCommand::EditNote => self.menu_edit(EditField::Notes, cx),
            super::QuickCommand::FlagTask => self.menu_flag(cx),
            super::QuickCommand::ConvertTask => self.menu_convert_to_project(cx),
            super::QuickCommand::DeleteTask => self.menu_delete(cx),
        }
    }

    fn open_settings_section(&mut self, section: modals::SettingsSection, cx: &mut Context<Self>) {
        self.quick_open = None;
        let mut modal = modals::Modal::settings(self);
        if let modals::Modal::Settings {
            section: current, ..
        } = &mut modal
        {
            *current = section;
        }
        self.open_modal(modal, cx);
    }

    fn menu_about(&mut self, cx: &mut Context<Self>) {
        self.open_settings_section(modals::SettingsSection::About, cx);
    }

    fn menu_check_updates(&mut self, cx: &mut Context<Self>) {
        self.open_settings_section(modals::SettingsSection::About, cx);
        self.check_for_updates(cx);
    }

    fn menu_settings(&mut self, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            return;
        }
        self.quick_open = None;
        self.open_modal(modals::Modal::settings(self), cx);
    }

    fn menu_new_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        if let Some(board_id) = self.view.board_id() {
            if let Some(column) = self
                .selected_board_column(&board_id)
                .or_else(|| self.board_first_column(&board_id))
            {
                self.open_modal(modals::Modal::board_card(board_id, column), cx);
            }
            return;
        }
        if self.view.shows_capture() {
            self.focus = FocusArea::Capture;
            self.capture.clear();
            cx.notify();
        } else {
            self.open_quick_capture(window, cx);
        }
    }

    fn menu_new_project(&mut self, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        if let View::Project(id) = &self.view {
            let id = id.clone();
            self.open_modal(modals::Modal::new_heading(id), cx);
        } else {
            self.open_modal(modals::Modal::new_project(self), cx);
        }
    }

    fn menu_new_folder(&mut self, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.open_modal(modals::Modal::new_folder(self), cx);
        }
    }

    fn menu_new_tag(&mut self, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.open_modal(modals::Modal::new_tag(self), cx);
        }
    }

    fn menu_new_board(&mut self, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.open_modal(modals::Modal::new_board(), cx);
        }
    }

    fn menu_new_perspective(&mut self, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.open_modal(modals::Modal::new_perspective(self), cx);
        }
    }

    fn menu_quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            return;
        }
        if self.quick_open.is_some() {
            self.close_quick_open(cx);
        } else {
            self.open_quick_open(window, cx);
        }
    }

    fn menu_import(&mut self, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.open_modal(
                modals::Modal::Import {
                    text: super::text::TextBuffer::empty(),
                    merge: true,
                },
                cx,
            );
        }
    }

    fn menu_show_library(&mut self, cx: &mut Context<Self>) {
        let root = self.store.paths().root.clone();
        if open_external(&root.to_string_lossy()).is_ok() {
            self.toast = Some("Showing the library in Finder".to_string());
        } else {
            self.toast = Some("Could not open the library folder".to_string());
        }
        cx.notify();
    }

    fn menu_close_window(&mut self, window: &mut Window, _cx: &mut Context<Self>) {
        self.save_session();
        window.remove_window();
    }

    fn menu_undo(&mut self, redo: bool, cx: &mut Context<Self>) {
        if self.modal.is_some() || self.quick_open.is_some() {
            return;
        }
        if self.notes_expanded && self.editing == Some(EditField::Notes) {
            if redo {
                self.note_redo(cx);
            } else {
                self.note_undo(cx);
            }
        } else if redo {
            self.redo(cx);
        } else {
            self.undo(cx);
        }
    }

    fn menu_copy(&mut self, cx: &mut Context<Self>) {
        if let Some(buffer) = self.active_buffer_mut() {
            let text = buffer.selected_text();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            cx.notify();
            return;
        }
        if let Some(buffer) = self.inline_cell_buffer_mut() {
            let text = buffer.selected_text();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            cx.notify();
            return;
        }
        if let Some(state) = &self.quick_open {
            let text = state.query.selected_text();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            cx.notify();
            return;
        }
        if self.modal.is_none() {
            self.copy_selection(cx);
        }
    }

    fn menu_cut(&mut self, cx: &mut Context<Self>) {
        if let Some(buffer) = self.active_buffer_mut() {
            let text = buffer.selected_text();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            buffer.delete_selection();
            cx.notify();
            return;
        }
        if let Some(buffer) = self.inline_cell_buffer_mut() {
            let text = buffer.selected_text();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            buffer.delete_selection();
            self.inline_cell_text_changed(cx);
            return;
        }
        if let Some(state) = &mut self.quick_open {
            let text = state.query.selected_text();
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            state.query.delete_selection();
            cx.notify();
            return;
        }
        if self.modal.is_none() && self.focus == FocusArea::Content && !self.selected.is_empty() {
            self.copy_selection(cx);
            self.delete_selected(cx);
        }
    }

    fn menu_paste(&mut self, cx: &mut Context<Self>) {
        // Notes fields turn pasted URLs and image paths into pending
        // attachments, and paste images directly. Menu Paste must take the
        // same route as the keyboard handler, not bypass it.
        if self.notes_expanded && !self.notes_read_mode && self.modal.is_none() {
            self.focus = FocusArea::Field;
            self.editing = Some(EditField::Notes);
        }
        if self.focus == FocusArea::Field && self.editing == Some(EditField::Notes) {
            if let Some(item) = cx.read_from_clipboard() {
                if let Some(text) = item.text()
                    && self.try_attach_pasted_note(&text, cx)
                {
                    cx.notify();
                    return;
                }
                let image = item.entries().iter().find_map(|entry| match entry {
                    gpui::ClipboardEntry::Image(image) => Some(image.clone()),
                    gpui::ClipboardEntry::String(_) => None,
                });
                if let Some(image) = image
                    && self.attach_clipboard_image(&image, cx)
                {
                    cx.notify();
                    return;
                }
            }
            if self.notes_expanded {
                self.note_snapshot();
            }
        }
        let clipboard = cx.read_from_clipboard().and_then(|item| item.text());
        if let Some(buffer) = self.active_buffer_mut() {
            if let Some(text) = clipboard {
                buffer.insert_str(&text);
            }
            cx.notify();
            return;
        }
        if let Some(buffer) = self.inline_cell_buffer_mut() {
            if let Some(text) = clipboard {
                buffer.insert_str(&text);
            }
            self.inline_cell_text_changed(cx);
            return;
        }
        if let Some(state) = &mut self.quick_open {
            if let Some(text) = clipboard {
                state.query.insert_str(&text);
                state.cursor = 0;
                self.reveal_quick_open_cursor();
            }
            cx.notify();
            return;
        }
        // A task list has no text cursor: plain ⌘V leaves the list alone, and
        // vim `p` remains the explicit route for pasting clipboard tasks.
    }

    fn menu_select_all(&mut self, cx: &mut Context<Self>) {
        if let Some(buffer) = self.active_buffer_mut() {
            buffer.select_all();
            cx.notify();
            return;
        }
        if let Some(buffer) = self.inline_cell_buffer_mut() {
            buffer.select_all();
            cx.notify();
            return;
        }
        if let Some(state) = &mut self.quick_open {
            state.query.select_all();
            cx.notify();
            return;
        }
        if self.modal.is_some() {
            return;
        }
        if self.focus == FocusArea::Sidebar {
            return;
        }
        if matches!(self.view, View::Builtin(BuiltinPerspective::Trash)) {
            self.select_all_trash(cx);
            return;
        }
        let ids = self.visible_ids();
        if ids.is_empty() {
            return;
        }
        self.anchor = ids.first().cloned();
        self.selected = ids;
        self.focus = FocusArea::Content;
        self.save_session();
        cx.notify();
    }

    fn menu_deselect_all(&mut self, cx: &mut Context<Self>) {
        if let Some(buffer) = self.active_buffer_mut() {
            let cursor = buffer.cursor();
            buffer.set_cursor(cursor, false);
            cx.notify();
            return;
        }
        if let Some(buffer) = self.inline_cell_buffer_mut() {
            let cursor = buffer.cursor();
            buffer.set_cursor(cursor, false);
            cx.notify();
            return;
        }
        if let Some(state) = &mut self.quick_open {
            let cursor = state.query.cursor();
            state.query.set_cursor(cursor, false);
            cx.notify();
            return;
        }
        if self.modal.is_some() {
            return;
        }
        self.selected.clear();
        self.anchor = None;
        self.save_session();
        cx.notify();
    }

    fn menu_delete(&mut self, cx: &mut Context<Self>) {
        if self.modal.is_some() || self.quick_open.is_some() {
            return;
        }
        if self.focus == FocusArea::Sidebar {
            self.delete_sidebar_target(cx);
        } else if matches!(self.focus, FocusArea::Content | FocusArea::ChecklistList) {
            self.delete_selected(cx);
        }
    }

    fn menu_export_taskpaper(&mut self, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        let text = flowlist_core::taskpaper::export(self.store.db());
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.toast = Some("TaskPaper export copied to clipboard".to_string());
        cx.notify();
    }

    fn menu_duplicate(&mut self, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        if self.selected.is_empty() {
            self.toast = Some("Select a task first".to_string());
            cx.notify();
            return;
        }
        let ids = self.selected.clone();
        let mut created = Vec::new();
        for id in ids {
            if let Some(outcome) = self.execute(super::Command::DuplicateTask { id }) {
                for raw in outcome.created {
                    if let Ok(id) = self.store.db().resolve_task(&raw) {
                        created.push(id);
                    }
                }
            }
        }
        if !created.is_empty() {
            self.selected = created.clone();
            self.anchor = created.first().cloned();
            self.save_session();
            self.toast = Some(format!(
                "Duplicated {}",
                super::plural(created.len(), "task", "tasks")
            ));
        }
        cx.notify();
    }

    fn menu_edit(&mut self, field: EditField, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        if self.selected_one().is_none() {
            self.toast = Some("Select a task first".to_string());
            cx.notify();
            return;
        }
        self.show_inspector = true;
        self.begin_edit(field, cx);
    }

    fn menu_flag(&mut self, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.flag_selected(cx);
            cx.notify();
        }
    }

    fn menu_status(&mut self, status: ProjectStatus, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        if let View::Project(id) = self.view.clone() {
            self.execute(super::Command::SetProjectStatus { id, status });
            cx.notify();
            return;
        }
        match status {
            ProjectStatus::Active => self.complete_selected(false, cx),
            ProjectStatus::Done => self.complete_selected(true, cx),
            ProjectStatus::OnHold | ProjectStatus::Dropped => {
                self.toast = Some("Open a project to change its status".to_string());
                cx.notify();
            }
        }
    }

    fn menu_find(&mut self, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        self.focus = FocusArea::Search;
        self.search.select_all();
        cx.notify();
    }

    fn menu_toggle_search_scope(&mut self, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        if self.view.searches_tasks() {
            self.search_library = !self.search_library;
            self.toast = Some(
                if self.search_library {
                    "Searching the whole library"
                } else {
                    "Searching this view"
                }
                .to_string(),
            );
        }
        self.focus = FocusArea::Search;
        self.search.select_all();
        cx.notify();
    }

    fn menu_history(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.step_view_history(delta, cx);
        }
    }

    fn menu_toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            return;
        }
        self.show_sidebar = !self.show_sidebar;
        if !self.show_sidebar && self.focus == FocusArea::Sidebar {
            self.focus = FocusArea::Content;
        }
        self.save_session();
        cx.notify();
    }

    fn menu_toggle_inspector(&mut self, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            return;
        }
        self.show_inspector = !self.show_inspector;
        if !self.show_inspector && self.focus == FocusArea::ChecklistList {
            self.focus = FocusArea::Content;
        }
        self.save_session();
        cx.notify();
    }

    fn menu_toggle_appearance(&mut self, cx: &mut Context<Self>) {
        if self.modal.is_some() || self.quick_open.is_some() {
            return;
        }
        self.toggle_appearance();
        cx.notify();
    }

    fn menu_step_theme_family(&mut self, forward: bool, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        let kind = if forward {
            self.theme.kind().next()
        } else {
            self.theme.kind().previous()
        };
        self.theme = self.build_theme(kind, self.theme.appearance());
        self.toast = Some(format!(
            "{} · {}",
            self.theme.kind().label(),
            self.theme.appearance().label()
        ));
        self.save_session();
        cx.notify();
    }

    fn menu_toggle_toolbar_labels(&mut self, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            return;
        }
        self.show_toolbar_labels = !self.show_toolbar_labels;
        self.save_session();
        cx.notify();
    }

    fn menu_subtasks(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.set_selected_subtasks(Some(open), cx);
            cx.notify();
        }
    }

    fn menu_perspective(&mut self, perspective: BuiltinPerspective, cx: &mut Context<Self>) {
        // ⌘1–⌘0 switch Settings sections while the Settings sheet is open;
        // otherwise they jump to the matching built-in perspective.
        if let Some(modals::Modal::Settings { section, .. }) = &mut self.modal {
            *section = match perspective {
                BuiltinPerspective::Inbox => modals::SettingsSection::Appearance,
                BuiltinPerspective::Projects => modals::SettingsSection::Sidebar,
                BuiltinPerspective::Forecast => modals::SettingsSection::Workflow,
                BuiltinPerspective::Flagged => modals::SettingsSection::Reminders,
                BuiltinPerspective::Review => modals::SettingsSection::Nearby,
                BuiltinPerspective::Tags => modals::SettingsSection::Trash,
                BuiltinPerspective::Completed => modals::SettingsSection::Mobile,
                BuiltinPerspective::Nearby => modals::SettingsSection::About,
                BuiltinPerspective::Trash => modals::SettingsSection::Calendar,
                BuiltinPerspective::Changed => modals::SettingsSection::Privacy,
                _ => return,
            };
            let section = *section;
            self.modal_focus = section.fields().first().copied().unwrap_or(0);
            self.settings_toggle_boxes.borrow_mut().clear();
            cx.notify();
            return;
        }
        if self.menu_free() {
            self.open_view(View::Builtin(perspective), cx);
        }
    }

    fn menu_convert_to_project(&mut self, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.convert_selected_to_project(cx);
        }
    }

    fn menu_new_subtask(&mut self, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.add_subtask_to_selected(cx);
        }
    }

    fn menu_new_sibling(&mut self, above: bool, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.create_adjacent_task(above, cx);
        }
    }

    fn menu_indent(&mut self, indent: bool, cx: &mut Context<Self>) {
        if !self.menu_free() {
            return;
        }
        if indent {
            self.indent_selected(cx);
        } else {
            self.outdent_selected(cx);
        }
        cx.notify();
    }

    fn menu_move(&mut self, up: bool, cx: &mut Context<Self>) {
        if self.menu_free() {
            self.move_selected(up, cx);
            cx.notify();
        }
    }

    fn menu_main_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.activate(true);
        window.activate_window();
    }

    fn menu_open_help(&mut self, cx: &mut Context<Self>) {
        if self.modal.is_none() {
            self.quick_open = None;
            self.open_modal(modals::Modal::Help, cx);
        }
    }

    fn menu_open_url(&mut self, url: &str, message: &str, cx: &mut Context<Self>) {
        if open_external(url).is_ok() {
            self.toast = Some(message.to_string());
        } else {
            self.toast = Some(format!("Could not open {url}"));
        }
        cx.notify();
    }
}
