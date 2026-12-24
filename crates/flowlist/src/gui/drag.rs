//! Drag payloads and the floating ghost shown while dragging a task.

use gpui::{
    App, Context, CursorStyle, IntoElement, Pixels, Point, Render, Window, div, prelude::*, px,
};

use flowlist_core::ids::{BoardId, ChecklistId, FolderId, HeadingId, ProjectId, TaskId};

use super::icons::{self, Icon};
use super::theme::Theme;

#[derive(Clone, Debug)]
pub struct DragTask {
    pub id: TaskId,
    pub label: String,
    pub tag: bool,
}

impl DragTask {
    pub fn task(id: TaskId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            tag: false,
        }
    }
}

/// A Kanban card being dragged between columns or reordered within one.
#[derive(Clone, Debug)]
pub struct DragBoardCard {
    pub board: BoardId,
    pub task: TaskId,
    pub title: String,
}

impl DragBoardCard {
    pub fn card(board: BoardId, task: TaskId, title: impl Into<String>) -> Self {
        Self {
            board,
            task,
            title: title.into(),
        }
    }
}

/// A one-off step being dragged inside its task's checklist.
#[derive(Clone, Debug)]
pub struct DragChecklist {
    pub task: TaskId,
    pub item: ChecklistId,
    pub label: String,
}

/// A project heading being dragged to reorder it within its project.
#[derive(Clone, Debug)]
pub struct DragHeading {
    pub project: ProjectId,
    pub id: HeadingId,
    pub label: String,
}

impl DragHeading {
    pub fn heading(project: ProjectId, id: HeadingId, label: impl Into<String>) -> Self {
        Self {
            project,
            id,
            label: label.into(),
        }
    }
}

/// A project row being dragged onto a folder. Projects cannot nest, so this
/// only ever targets folders (or the Library heading to move back out).
#[derive(Clone, Debug)]
pub struct DragProject {
    pub id: ProjectId,
    pub label: String,
}

impl DragProject {
    pub fn project(id: ProjectId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// A folder row being dragged onto another folder, or onto the Library heading
/// to move it back to the root. Folders can nest, so any folder is a target
/// unless it sits inside the dragged one.
#[derive(Clone, Debug)]
pub struct DragFolder {
    pub id: FolderId,
    pub label: String,
}

impl DragFolder {
    pub fn folder(id: FolderId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// A perspective rule being reordered in the editor.
#[derive(Clone, Debug)]
pub struct DragRule {
    pub id: u64,
    pub label: String,
}

impl DragRule {
    pub fn rule(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Dragging the Forecast calendar's bottom grip. The payload carries no state:
/// the live height comes from where the pointer sits under the calendar's top
/// edge, so a resize always tracks the cursor exactly.
#[derive(Clone, Copy, Debug)]
pub struct DragForecastResize;

/// Dragging the Review calendar's side divider. The width comes from where
/// the pointer sits under the pane's right edge, so the panel tracks the
/// cursor exactly.
#[derive(Clone, Copy, Debug)]
pub struct DragReviewResize;

/// A project card or review-calendar chip being dragged onto a day to
/// reschedule its next review.
#[derive(Clone, Debug)]
pub struct DragReviewProject {
    pub id: ProjectId,
    pub label: String,
}

impl DragReviewProject {
    pub fn project(id: ProjectId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Dragging the divider between two Columns cells. The widths captured at
/// drag start keep every move absolute, so the column tracks the pointer
/// instead of accumulating rounding drift.
#[derive(Clone, Debug)]
pub struct DragColumnResize {
    /// The column whose divider was grabbed. Looked up by id so the handler
    /// survives any re-ordering of the visible set.
    pub id: String,
    /// Index of that column in the frozen visible set.
    pub index: usize,
    /// Widths of every visible column when the drag began. The set is frozen
    /// for the gesture, so these stay valid and keep the move absolute.
    pub widths: Vec<f32>,
    /// Distance from the start of the columns area to this column's left edge.
    pub prefix: f32,
    /// Total width of the visible columns when the drag began.
    pub total: f32,
    /// True for the leading divider, which resizes from the first column's
    /// left edge instead of its right edge.
    pub from_left: bool,
}

/// Dragging a Columns header to reorder it. A short label gives the floating
/// ghost something to show under the pointer.
#[derive(Clone, Debug)]
pub struct DragColumn {
    pub id: String,
    pub label: String,
}

pub struct DragGhost {
    label: String,
    position: Point<Pixels>,
    theme: Theme,
    icon: Icon,
}

impl DragGhost {
    pub fn new(label: String, icon: Icon, position: Point<Pixels>, theme: Theme) -> Self {
        Self {
            label,
            position,
            theme,
            icon,
        }
    }
}

impl Render for DragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let width = px(240.);
        let height = px(30.);
        div()
            .pl(self.position.x - px(24.))
            .pt(self.position.y - px(15.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .w(width)
                    .h(height)
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(self.theme.accent)
                    .bg(self.theme.raised)
                    .text_color(self.theme.text)
                    .text_sm()
                    .shadow_md()
                    .child(icons::icon(self.icon, 13.0, self.theme.text_dim))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(self.label.clone()),
                    ),
            )
    }
}

/// Dragging the Settings sheet's bottom-right corner. Like the calendar grip,
/// the live size comes from the pointer's position inside the sheet.
#[derive(Clone, Copy, Debug)]
pub struct DragSettingsResize;

/// Dragging the perspective editor's bottom-right corner.
#[derive(Clone, Copy, Debug)]
pub struct DragPerspectiveResize;

/// Dragging the Settings sheet's custom scrollbar thumb.
#[derive(Clone, Copy, Debug)]
pub struct DragSettingsScroll;

/// The inspector's own scrollbar thumb. Kept separate from Settings so the
/// two sheets cannot steal each other's drag.
#[derive(Clone, Debug)]
pub struct DragInspectorScroll;

/// Dragging the Notes reader's overlay scrollbar thumb.
#[derive(Clone, Copy, Debug)]
pub struct DragNotesScroll;

/// Dragging the task list's overlay scrollbar thumb.
#[derive(Clone, Copy, Debug)]
pub struct DragContentScroll;

pub fn notes_scroll_ghost(
    _payload: &DragNotesScroll,
    _position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<ResizeGhost> {
    cx.new(|_| ResizeGhost)
}

pub fn content_scroll_ghost(
    _payload: &DragContentScroll,
    _position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<ResizeGhost> {
    cx.new(|_| ResizeGhost)
}

pub fn inspector_scroll_ghost(
    _payload: &DragInspectorScroll,
    _position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<ResizeGhost> {
    cx.new(|_| ResizeGhost)
}

pub fn settings_scroll_ghost(
    _payload: &DragSettingsScroll,
    _position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<ResizeGhost> {
    cx.new(|_| ResizeGhost)
}

pub fn settings_resize_ghost(
    _payload: &DragSettingsResize,
    _position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<ResizeGhost> {
    cx.new(|_| ResizeGhost)
}

/// Constructor used by the calendar's resize grip. The block itself shows the
/// live height, so the drag paints nothing under the pointer.
pub fn resize_ghost(
    _payload: &DragForecastResize,
    _position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<ResizeGhost> {
    cx.new(|_| ResizeGhost)
}

/// Constructor used by the Review calendar's side divider. The pane itself
/// shows the live width, so the drag paints nothing under the pointer.
pub fn review_resize_ghost(
    _payload: &DragReviewResize,
    _position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<ResizeGhost> {
    cx.set_active_drag_cursor_style(CursorStyle::ResizeLeftRight, window);
    cx.new(|_| ResizeGhost)
}

/// Constructor used by a column divider. The line itself follows the pointer,
/// so the drag paints nothing.
pub fn column_resize_ghost(
    _payload: &DragColumnResize,
    _position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<ResizeGhost> {
    cx.set_active_drag_cursor_style(CursorStyle::ResizeLeftRight, window);
    cx.new(|_| ResizeGhost)
}

/// Constructor used by a Columns header.
pub fn column_ghost(
    payload: &DragColumn,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<ColumnGhost> {
    cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, window);
    cx.new(|_| ColumnGhost {
        label: payload.label.clone(),
        position,
        theme,
    })
}

/// The compact chip shown while a Columns header is dragged. Unlike the
/// full task ghost it hugs its label, so it reads as a column, not a task.
pub struct ColumnGhost {
    label: String,
    position: Point<Pixels>,
    theme: Theme,
}

impl Render for ColumnGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.position.x - px(18.))
            .pt(self.position.y - px(30.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(px(24.))
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(self.theme.accent)
                    .bg(self.theme.raised)
                    .text_color(self.theme.text)
                    .text_xs()
                    .shadow_md()
                    .child(icons::icon(Icon::ChartLine, 11.0, self.theme.accent))
                    .child(self.label.clone()),
            )
    }
}

pub struct ResizeGhost;

impl Render for ResizeGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size(px(0.))
    }
}

/// Constructor used by a one-off row's `.on_drag`.
pub fn checklist_ghost(
    payload: &DragChecklist,
    position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<DragGhost> {
    cx.new(|_| DragGhost::new(payload.label.clone(), Icon::Check, position, theme))
}

/// Constructor used by a Kanban card's `.on_drag`.
pub fn board_card_ghost(
    payload: &DragBoardCard,
    position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<DragGhost> {
    cx.new(|_| DragGhost::new(payload.title.clone(), Icon::Board, position, theme))
}

/// Constructor used by `.on_drag`.
pub fn ghost(
    payload: &DragTask,
    position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<DragGhost> {
    let label = payload.label.clone();
    let icon = if payload.tag {
        Icon::Tag
    } else {
        Icon::Project
    };
    cx.new(|_| DragGhost::new(label, icon, position, theme))
}

/// Constructor used by a heading row's `.on_drag`.
pub fn heading_ghost(
    payload: &DragHeading,
    position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<DragGhost> {
    cx.new(|_| DragGhost::new(payload.label.clone(), Icon::NewHeading, position, theme))
}

/// Constructor used by a project row's `.on_drag`.
pub fn project_ghost(
    payload: &DragProject,
    position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<DragGhost> {
    let label = payload.label.clone();
    cx.new(|_| DragGhost::new(label, Icon::Project, position, theme))
}

/// Constructor used when dragging a project review from the queue or a
/// calendar chip onto a day.
pub fn review_project_ghost(
    payload: &DragReviewProject,
    position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<DragGhost> {
    cx.new(|_| DragGhost::new(payload.label.clone(), Icon::Project, position, theme))
}

/// Constructor used by a perspective rule row's `.on_drag`.
pub fn rule_ghost(
    payload: &DragRule,
    position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<DragGhost> {
    cx.new(|_| DragGhost::new(payload.label.clone(), Icon::ListChecks, position, theme))
}

/// Constructor used by a folder row's `.on_drag`.
pub fn folder_ghost(
    payload: &DragFolder,
    position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<DragGhost> {
    let label = payload.label.clone();
    cx.new(|_| DragGhost::new(label, Icon::Folder, position, theme))
}
