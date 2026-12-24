//! Drag payloads and the floating ghost shown while dragging a task.

use gpui::{
    App, Context, CursorStyle, Hsla, IntoElement, Pixels, Point, Render, Window, div, prelude::*,
    px,
};

use flowlist_core::ids::{BoardId, ChecklistId, FolderId, HeadingId, ProjectId, TaskId};

use super::icons::{self, Icon};
use super::theme::Theme;
use super::widgets;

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

/// One metadata label on a carried card.
#[derive(Clone, Debug)]
pub struct GhostChip {
    pub icon: Icon,
    pub label: String,
    pub color: Hsla,
}

/// A Kanban card being dragged between columns or reordered within one.
/// The carried copy keeps the card's face so the lift never looks like a
/// different object.
#[derive(Clone, Debug)]
pub struct DragBoardCard {
    pub board: BoardId,
    pub task: TaskId,
    pub title: String,
    pub width: f32,
    pub accent: Option<Hsla>,
    pub tint: Option<Hsla>,
    pub completed: bool,
    pub chips: Vec<GhostChip>,
    pub description: Option<String>,
}

/// The card face painted under the pointer while a Kanban card is carried.
pub struct BoardCardGhost {
    payload: DragBoardCard,
    theme: Theme,
}

impl Render for BoardCardGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let payload = &self.payload;
        let mut card = div()
            .relative()
            .overflow_hidden()
            .flex()
            .flex_col()
            .gap_1p5()
            .w(px(payload.width))
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(
                payload
                    .tint
                    .or(payload.accent)
                    .map(|color| color.opacity(0.65))
                    .unwrap_or(theme.border),
            )
            .bg(theme.raised)
            .shadow(vec![
                gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.26),
                    offset: gpui::point(px(0.), px(12.)),
                    blur_radius: px(26.),
                    spread_radius: px(-6.),
                },
                gpui::BoxShadow {
                    color: gpui::hsla(0., 0., 0., 0.14),
                    offset: gpui::point(px(0.), px(2.)),
                    blur_radius: px(6.),
                    spread_radius: px(0.),
                },
            ]);
        if let Some(tint) = payload.tint {
            card = card.child(div().absolute().inset_0().bg(tint.opacity(0.10)));
        }
        if let Some(accent) = payload.accent {
            card = card.child(
                div()
                    .absolute()
                    .left(px(6.))
                    .top(px(9.))
                    .bottom(px(9.))
                    .w(px(3.))
                    .rounded_full()
                    .bg(accent),
            );
        }
        let mut content = div().relative().flex().flex_col().gap_1p5().w_full();
        if payload.accent.is_some() {
            content = content.pl(px(4.));
        }
        content = content.child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .child(widgets::checkbox(
                            theme,
                            payload.completed,
                            theme.accent,
                            None,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .line_height(px(20.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(if payload.completed {
                            theme.text_faint
                        } else {
                            theme.text
                        })
                        .line_clamp(3)
                        .when(payload.completed, |this| this.line_through())
                        .child(payload.title.clone()),
                ),
        );
        if !payload.chips.is_empty() {
            let mut meta = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1()
                .text_size(px(11.));
            for chip in &payload.chips {
                meta = meta.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .px(px(5.))
                        .py(px(1.5))
                        .rounded(px(5.))
                        .bg(chip.color.opacity(0.10))
                        .text_color(chip.color)
                        .child(icons::icon(chip.icon, 10.0, chip.color))
                        .child(chip.label.clone()),
                );
            }
            content = content.child(meta);
        }
        if let Some(description) = &payload.description {
            content = content.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .line_clamp(2)
                    .child(description.clone()),
            );
        }
        div()
            .cursor(CursorStyle::ClosedHand)
            .child(card.child(content))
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
    _position: Point<Pixels>,
    _window: &mut Window,
    cx: &mut App,
    theme: Theme,
) -> gpui::Entity<BoardCardGhost> {
    cx.new(|_| BoardCardGhost {
        payload: payload.clone(),
        theme,
    })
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
