//! Kanban boards: the board surface, card drag targets, keyboard moves and
//! the custom controls used by the board/column modals.

use std::collections::BTreeMap;

use gpui::{
    AnyElement, Context, DragMoveEvent, Hsla, IntoElement, MouseButton, SharedString, Window, div,
    prelude::*, px, rgb,
};

use flowlist_core::command::{BoardColumnPatch, BoardPatch, Command, NewBoard};
use flowlist_core::db::Db;
use flowlist_core::ids::{BoardId, ColumnId, TaskId};
use flowlist_core::model::{
    Board, BoardCardField, BoardColumn, BoardColumnKind, BoardSwimlane, CardPosition,
    ColumnPosition, FilterNode, Priority, WipPolicy,
};
use flowlist_core::query::{self, BoardCard, BoardColumnView};
use flowlist_core::time::{Stamp, format_duration, human_date, local_date, now};

use super::drag::{DragBoardCard, board_card_ghost};
use super::icons::{self, Icon};
use super::theme::{self, Theme};
use super::widgets::TipExt;
use super::{EditField, FlowlistApp, FocusArea, View, modals, widgets};

const BOARD_COLUMN_WIDTH: f32 = 288.0;
const BOARD_GAP: f32 = 12.0;

/// Where a dragged board card would land. The column cell highlights for any
/// target; a precise card insert also paints an accent line above or below it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BoardDropTarget {
    pub board: BoardId,
    pub column: ColumnId,
    pub position: CardPosition,
}

#[derive(Clone, Debug)]
struct BoardLane {
    key: String,
    label: String,
    cards: BTreeMap<ColumnId, Vec<BoardCard>>,
}

impl FlowlistApp {
    // ------------------------------------------------------------- rendering

    pub(super) fn render_board_view(
        &mut self,
        board_id: &BoardId,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let content_bg = if self.active_wallpaper().is_some() {
            theme.bg.opacity(0.80)
        } else {
            theme.bg
        };
        let at = now();
        let Some(board) = self.store.db().boards.get(board_id).cloned() else {
            return self
                .render_empty(
                    "Board not found",
                    "It may have been deleted. Pick another view.",
                )
                .into_any_element();
        };
        let view = query::board_view(self.store.db(), &board, at);
        if !self.board_drop_target.as_ref().is_some_and(|target| {
            target.board == board.id
                && view
                    .columns
                    .iter()
                    .any(|column| column.column.id == target.column)
        }) {
            self.board_drop_target = None;
        }

        let total_cards: usize = view.columns.iter().map(|column| column.count).sum();
        let header = self.render_board_header(&board, &view, total_cards, cx);
        let body = if board.columns.is_empty() {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .items_center()
                .justify_center()
                .gap_3()
                .child(icons::icon(Icon::Board, 34.0, theme.text_faint))
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_dim)
                        .child("This board has no columns"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.text_faint)
                        .child("Add a column to start placing cards."),
                )
                .child(
                    div()
                        .on_children_prepainted(self.theme_probe("board-empty-add-column".into()))
                        .id("board-empty-add-column")
                        .child(widgets::button_with_icon(
                            theme,
                            Icon::Plus,
                            "Add column",
                            true,
                        ))
                        .on_click(cx.listener({
                            let board = board.id.clone();
                            move |this, _, _, cx| {
                                this.open_modal(modals::Modal::new_board_column(board.clone()), cx)
                            }
                        })),
                )
                .into_any_element()
        } else {
            self.render_board_lanes(&board, &view, at, cx)
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(content_bg)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.focus == FocusArea::Field {
                        this.editing = None;
                        this.field_error = None;
                        this.draft_task = None;
                    }
                    this.focus = FocusArea::Content;
                    this.vim.reset();
                    cx.notify();
                }),
            )
            .child(header)
            .child(body)
            .into_any_element()
    }

    fn render_board_header(
        &self,
        board: &Board,
        view: &query::BoardView,
        total_cards: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let board_id = board.id.clone();
        let card_board = board.id.clone();
        let first_column = view.columns.first().map(|column| column.column.id.clone());
        let has_filter = !filter_is_empty(&board.filter);
        let stats = format!(
            "{} · {}",
            plural_items(view.columns.len(), "column", "columns"),
            plural_items(total_cards, "card", "cards")
        );
        let title_icon = match &board.icon {
            Some(icon) => widgets::icon_spec(icon, 22.0, theme.accent),
            None => icons::icon(Icon::Board, 22.0, theme.accent).into_any_element(),
        };
        let mut toolbar = div().flex().items_center().gap_2();
        if let Some(column) = first_column.clone() {
            toolbar = toolbar.child(
                div()
                    .on_children_prepainted(self.theme_probe("board-add-card".into()))
                    .id("board-add-card")
                    .child(widgets::button_with_icon(
                        theme,
                        Icon::Plus,
                        "Add card",
                        true,
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_modal(
                            modals::Modal::board_card(card_board.clone(), column.clone()),
                            cx,
                        );
                    })),
            );
        }
        toolbar = toolbar
            .child(
                div()
                    .on_children_prepainted(self.theme_probe("board-add-column".into()))
                    .id("board-add-column")
                    .child(widgets::button_with_icon(
                        theme,
                        Icon::Plus,
                        "Add column",
                        false,
                    ))
                    .on_click(cx.listener({
                        let board_id = board_id.clone();
                        move |this, _, _, cx| {
                            this.open_modal(modals::Modal::new_board_column(board_id.clone()), cx)
                        }
                    })),
            )
            .child(
                div()
                    .id("board-edit")
                    .flow_tip(self, cx, theme, "Edit board")
                    .child(widgets::icon_button(theme, Icon::Pencil, false))
                    .on_click(cx.listener({
                        let board_id = board_id.clone();
                        move |this, _, _, cx| {
                            if let Some(modal) = modals::Modal::edit_board(this, &board_id) {
                                this.open_modal(modal, cx);
                            }
                        }
                    })),
            );

        let mut meta = div().flex().items_center().flex_wrap().gap_2();
        if !board.description.trim().is_empty() {
            meta = meta.child(
                div()
                    .text_sm()
                    .text_color(theme.text_dim)
                    .child(board.description.clone()),
            );
        }
        meta = meta
            .child(
                div()
                    .id("board-filter-chip")
                    .flow_tip(
                        self,
                        cx,
                        theme,
                        if has_filter {
                            "Filtered board — click to edit the filter"
                        } else {
                            "Every task matches — click to add a filter"
                        },
                    )
                    .child(widgets::toggle_chip(
                        theme,
                        if has_filter { "Filtered" } else { "All tasks" },
                        has_filter,
                    ))
                    .on_click(cx.listener({
                        let board_id = board_id.clone();
                        move |this, _, _, cx| {
                            if let Some(modal) = modals::Modal::edit_board(this, &board_id) {
                                this.open_modal(modal, cx);
                            }
                        }
                    })),
            )
            .child(div().text_xs().text_color(theme.text_faint).child(stats));
        if let Some(swimlane) = board.swimlane_by {
            meta = meta.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(format!("Swimlanes: {}", swimlane_label(swimlane))),
            );
        }
        if board.archived {
            meta = meta.child(
                div()
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .bg(theme.warning.opacity(0.15))
                    .text_xs()
                    .text_color(theme.warning)
                    .child("Archived"),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .pt_4()
            .pb_3()
            .border_b_1()
            .border_color(theme.border_soft)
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
                            .min_w_0()
                            .child(
                                div()
                                    .size(px(32.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_md()
                                    .bg(theme.field)
                                    .child(title_icon),
                            )
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme.text)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .child(board.name.clone()),
                            ),
                    )
                    .child(toolbar),
            )
            .child(meta)
            .into_any_element()
    }

    fn render_board_lanes(
        &mut self,
        board: &Board,
        view: &query::BoardView,
        at: chrono::DateTime<chrono::Utc>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let lanes = build_board_lanes(self.store.db(), board, view, at);
        let total_width = view.columns.len() as f32 * (BOARD_COLUMN_WIDTH + BOARD_GAP)
            + BOARD_COLUMN_WIDTH
            + BOARD_GAP * 2.0;
        let mut headers = div()
            .flex()
            .flex_row()
            .gap(px(BOARD_GAP))
            .px_4()
            .pt_2()
            .pb_2()
            .w(px(total_width))
            .flex_shrink_0();
        for (index, column) in view.columns.iter().enumerate() {
            headers = headers.child(self.render_board_column_header(
                board,
                column,
                index,
                view.columns.len(),
                cx,
            ));
        }
        headers = headers.child(
            div()
                .id("board-add-column-tail")
                .w(px(BOARD_COLUMN_WIDTH))
                .h(px(44.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_lg()
                .border_1()
                .border_color(theme.border_soft)
                .text_sm()
                .text_color(theme.text_faint)
                .cursor_pointer()
                .hover(|style| style.bg(theme.hover).text_color(theme.text_dim))
                .child("+ Add column")
                .on_click(cx.listener({
                    let board_id = board.id.clone();
                    move |this, _, _, cx| {
                        this.open_modal(modals::Modal::new_board_column(board_id.clone()), cx)
                    }
                })),
        );

        let mut lanes_scroll = div()
            .id("board-lanes-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll();
        for (lane_index, lane) in lanes.iter().enumerate() {
            if board.swimlane_by.is_some() {
                lanes_scroll = lanes_scroll.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_4()
                        .pt_3()
                        .pb_1()
                        .w(px(total_width))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text_dim)
                                .child(lane.label.clone()),
                        )
                        .child(div().h(px(1.)).flex_1().bg(theme.border_soft)),
                );
            }
            let mut row = div()
                .flex()
                .flex_row()
                .gap(px(BOARD_GAP))
                .px_4()
                .pb_2()
                .w(px(total_width));
            for column in &view.columns {
                let cards = lane
                    .cards
                    .get(&column.column.id)
                    .cloned()
                    .unwrap_or_default();
                row = row.child(self.render_board_column_cell(
                    board,
                    &column.column,
                    &cards,
                    board.swimlane_by.is_some(),
                    lane_index == 0,
                    cx,
                ));
            }
            row = row.child(div().w(px(BOARD_COLUMN_WIDTH)).flex_shrink_0());
            lanes_scroll = lanes_scroll.child(row);
        }

        let mut canvas = div()
            .flex()
            .flex_col()
            .h_full()
            .min_w(px(total_width))
            .flex_shrink_0()
            .child(headers)
            .child(lanes_scroll);
        let scroller = div()
            .id("board-scroll")
            .flex()
            .flex_row()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_x_scroll()
            .child(canvas);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(scroller)
            .into_any_element()
    }

    fn render_board_column_header(
        &self,
        board: &Board,
        column: &BoardColumnView,
        index: usize,
        count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let board_id = board.id.clone();
        let column_id = column.column.id.clone();
        let column_name = column.column.name.clone();
        let accent = column_accent(theme, column.column.color.as_deref());
        let header_key = format!("header:{}", column.column.id);
        let boxes = self.board_column_boxes.clone();
        let (count_label, count_color, count_bg) = if let Some(limit) = column.column.wip_limit {
            if column.over_wip {
                (
                    format!("{}/{}", column.count, limit),
                    theme.danger,
                    theme.danger.opacity(0.15),
                )
            } else {
                (
                    format!("{}/{}", column.count, limit),
                    theme.text_dim,
                    theme.hover,
                )
            }
        } else {
            (column.count.to_string(), theme.text_faint, theme.hover)
        };
        let wip_policy = match column.column.wip_policy {
            WipPolicy::Block => "Block",
            WipPolicy::Warn => "Warn",
        };
        let count_tip = match column.column.wip_limit {
            Some(limit) => format!(
                "{} of {limit} · WIP policy: {wip_policy}{}",
                column.count,
                if column.over_wip {
                    " · over limit"
                } else {
                    ""
                }
            ),
            None => format!(
                "{} card{}",
                column.count,
                if column.count == 1 { "" } else { "s" }
            ),
        };
        let is_done = column.column.kind == BoardColumnKind::Done;

        let mut title = div()
            .id(gpui::SharedString::from(format!(
                "board-column-title:{column_id}"
            )))
            .flex()
            .items_center()
            .gap_1p5()
            .min_w_0()
            .flex_1()
            .cursor_pointer()
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(column_name.clone()),
            )
            .when(is_done, |this| {
                this.child(icons::icon(Icon::Completed, 14.0, theme.success))
            })
            .on_click(cx.listener({
                let board_id = board_id.clone();
                let column_id = column_id.clone();
                move |this, _, _, cx| {
                    if let Some(modal) =
                        modals::Modal::edit_board_column(this, &board_id, &column_id)
                    {
                        this.open_modal(modal, cx);
                    }
                }
            }));

        let edit =
            |this: &FlowlistApp, icon: Icon, key: &str, tip: String, cx: &mut Context<Self>| {
                let _ = this;
                let theme = this.theme;
                div()
                    .id(gpui::SharedString::from(format!(
                        "board-column-{key}:{column_id}"
                    )))
                    .size(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover))
                    .flow_tip(this, cx, theme, tip)
                    .child(icons::icon(icon, 12.0, theme.text_faint))
            };

        let mut actions = div().flex().items_center().gap_0p5();
        actions = actions
            .child(
                edit(self, Icon::Plus, "add-card", "Add card".to_string(), cx).on_click(
                    cx.listener({
                        let board_id = board_id.clone();
                        let column_id = column_id.clone();
                        move |this, _, _, cx| {
                            this.open_modal(
                                modals::Modal::board_card(board_id.clone(), column_id.clone()),
                                cx,
                            );
                        }
                    }),
                ),
            )
            .child(
                edit(self, Icon::Pencil, "edit", "Edit column".to_string(), cx).on_click(
                    cx.listener({
                        let board_id = board_id.clone();
                        let column_id = column_id.clone();
                        move |this, _, _, cx| {
                            if let Some(modal) =
                                modals::Modal::edit_board_column(this, &board_id, &column_id)
                            {
                                this.open_modal(modal, cx);
                            }
                        }
                    }),
                ),
            );
        if index > 0 {
            let previous = board.columns[index - 1].id.clone();
            actions = actions.child(
                edit(
                    self,
                    Icon::ArrowLeft,
                    "left",
                    "Move column left".to_string(),
                    cx,
                )
                .on_click(cx.listener({
                    let board_id = board_id.clone();
                    let column_id = column_id.clone();
                    move |this, _, _, cx| {
                        this.execute(Command::MoveBoardColumn {
                            board: board_id.clone(),
                            column: column_id.clone(),
                            position: ColumnPosition::Before(previous.clone()),
                        });
                        cx.notify();
                    }
                })),
            );
        }
        if index + 1 < count {
            let next = board.columns[index + 1].id.clone();
            actions = actions.child(
                edit(
                    self,
                    Icon::ArrowRight,
                    "right",
                    "Move column right".to_string(),
                    cx,
                )
                .on_click(cx.listener({
                    let board_id = board_id.clone();
                    let column_id = column_id.clone();
                    move |this, _, _, cx| {
                        this.execute(Command::MoveBoardColumn {
                            board: board_id.clone(),
                            column: column_id.clone(),
                            position: ColumnPosition::After(next.clone()),
                        });
                        cx.notify();
                    }
                })),
            );
        }
        actions = actions.child(
            edit(self, Icon::Trash, "delete", "Remove column".to_string(), cx).on_click(
                cx.listener({
                    let board_id = board_id.clone();
                    let column_id = column_id.clone();
                    move |this, _, _, cx| {
                        if let Some(modal) =
                            modals::Modal::delete_board_column(this, &board_id, &column_id)
                        {
                            this.open_modal(modal, cx);
                        }
                    }
                }),
            ),
        );

        let mut header = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .w(px(BOARD_COLUMN_WIDTH))
            .flex_shrink_0()
            .px_2()
            .py_2()
            .rounded_lg()
            .bg(theme.field.opacity(0.55))
            .border_1()
            .border_color(theme.border_soft);
        if let Some(color) = accent {
            header = header.child(div().h(px(3.)).w(px(28.)).rounded_full().bg(color));
        }
        header = header.child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(title)
                .child(
                    div()
                        .id(gpui::SharedString::from(format!(
                            "board-column-count:{column_id}"
                        )))
                        .px_1p5()
                        .py_0p5()
                        .rounded_sm()
                        .bg(count_bg)
                        .text_xs()
                        .text_color(count_color)
                        .flow_tip(self, cx, theme, count_tip)
                        .child(count_label),
                )
                .child(actions),
        );
        if !column.column.description.trim().is_empty() {
            header = header.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .line_clamp(2)
                    .child(column.column.description.clone()),
            );
        }
        div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    boxes.borrow_mut().insert(
                        header_key.clone(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .child(header)
            .into_any_element()
    }

    fn render_board_column_cell(
        &self,
        board: &Board,
        column: &BoardColumn,
        cards: &[BoardCard],
        swimming: bool,
        first_lane: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let board_id = board.id.clone();
        let card_board = board.id.clone();
        let column_id = column.id.clone();
        let column_name = column.name.clone();
        let dropped = self
            .board_drop_target
            .as_ref()
            .is_some_and(|target| target.board == board.id && target.column == column.id);
        let cell_key = format!("cell:{}", column.id);
        let boxes = self.board_column_boxes.clone();

        let mut cell = div()
            .id(gpui::SharedString::from(format!("board-cell:{column_id}")))
            .flex()
            .flex_col()
            .gap_2()
            .w(px(BOARD_COLUMN_WIDTH))
            .min_h(px(if swimming { 96. } else { 280. }))
            .flex_shrink_0()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(if dropped {
                theme.accent
            } else {
                theme.border_soft
            })
            .bg(if dropped {
                theme.accent_soft
            } else {
                theme.bg.opacity(0.55)
            })
            .on_drag_move::<DragBoardCard>(cx.listener({
                let board_id = board_id.clone();
                let column_id = column_id.clone();
                move |this, event: &DragMoveEvent<DragBoardCard>, _, cx| {
                    let dragged = event.drag(cx);
                    if dragged.board != board_id {
                        return;
                    }
                    if !event.bounds.contains(&event.event.position) {
                        return;
                    }
                    let target = BoardDropTarget {
                        board: board_id.clone(),
                        column: column_id.clone(),
                        position: CardPosition::Bottom,
                    };
                    if this.board_drop_target.as_ref() != Some(&target) {
                        this.board_drop_target = Some(target);
                        cx.notify();
                    }
                }
            }))
            .on_drop::<DragBoardCard>(cx.listener({
                let board_id = board_id.clone();
                let column_id = column_id.clone();
                move |this, payload: &DragBoardCard, _, cx| {
                    this.drop_board_card(payload, &board_id, &column_id, cx);
                }
            }));

        for card in cards {
            cell = cell.child(self.render_board_card(board, card, &column_id, cx));
        }
        if cards.is_empty() {
            cell = cell.child(
                div()
                    .py_3()
                    .text_center()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(if first_lane { "Drop cards here" } else { "" }),
            );
        }
        if first_lane {
            cell = cell.child(
                div()
                    .id(gpui::SharedString::from(format!(
                        "board-cell-add:{column_id}"
                    )))
                    .mt_1()
                    .h(px(26.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .rounded_md()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.hover).text_color(theme.text_dim))
                    .child(icons::icon(Icon::Plus, 11.0, theme.text_faint))
                    .child("Add card")
                    .flow_tip(self, cx, theme, format!("Add a card to {column_name}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_modal(
                            modals::Modal::board_card(card_board.clone(), column_id.clone()),
                            cx,
                        );
                    })),
            );
        }
        div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(bounds) = bounds.first() {
                    boxes.borrow_mut().insert(
                        cell_key.clone(),
                        [
                            f32::from(bounds.origin.x),
                            f32::from(bounds.origin.y),
                            f32::from(bounds.size.width),
                            f32::from(bounds.size.height),
                        ],
                    );
                }
            })
            .child(cell)
            .into_any_element()
    }

    fn render_board_card(
        &self,
        board: &Board,
        card: &BoardCard,
        column_id: &ColumnId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let db = self.store.db();
        let at = now();
        let Some(task) = db.tasks.get(&card.task) else {
            return div().into_any_element();
        };
        let task_id = card.task.clone();
        let title = task.title.clone();
        let completed = task.completed;
        let selected = self.selected.contains(&task_id);
        let flagged = task.flagged;
        let priority = task.priority;
        let due = db.effective_due(&task_id);
        let defer = db.effective_defer(&task_id);
        let planned = db.effective_planned(&task_id);
        let project = db
            .effective_project(&task_id)
            .and_then(|id| db.projects.get(&id))
            .map(|project| project.name.clone());
        let tags: Vec<String> = task
            .tags
            .iter()
            .filter_map(|id| db.tags.get(id).map(|tag| tag.name.clone()))
            .take(3)
            .collect();
        let checklist_total = task.checklist.len();
        let checklist_done = task.checklist.iter().filter(|item| item.completed).count();
        let description = task
            .notes
            .lines()
            .filter(|line| !line.trim().is_empty())
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
        let created = task.created_at.format("%b %-d").to_string();
        let changed = task.modified_at.format("%b %-d").to_string();
        let urgency = flowlist_core::urgency::score(db, task, at);

        let drop_target = self
            .board_drop_target
            .as_ref()
            .filter(|target| target.board == board.id && &target.column == column_id);
        let drop_before = matches!(
            drop_target.map(|target| &target.position),
            Some(CardPosition::Before(id)) if id == &task_id
        );
        let drop_after = matches!(
            drop_target.map(|target| &target.position),
            Some(CardPosition::After(id)) if id == &task_id
        );

        let fields = &board.card_fields;
        let mut meta = div().flex().flex_wrap().items_center().gap_1p5().text_xs();
        let mut has_meta = false;
        for field in fields {
            match field {
                BoardCardField::Project => {
                    if let Some(project) = &project {
                        has_meta = true;
                        meta = meta.child(meta_chip(
                            theme,
                            Icon::Project,
                            project.clone(),
                            theme.text_faint,
                        ));
                    }
                }
                BoardCardField::Tags => {
                    for tag in &tags {
                        has_meta = true;
                        meta = meta.child(meta_chip(
                            theme,
                            Icon::Tag,
                            format!("#{tag}"),
                            theme.text_faint,
                        ));
                    }
                }
                BoardCardField::Due => {
                    if let Some(stamp) = due {
                        has_meta = true;
                        meta = meta.child(meta_chip_colored(
                            theme,
                            Icon::DueDate,
                            human_date(&stamp, at),
                            board_due_color(stamp, &theme),
                        ));
                    }
                }
                BoardCardField::Defer => {
                    if let Some(stamp) = defer.filter(|stamp| stamp.instant() > at) {
                        has_meta = true;
                        meta = meta.child(meta_chip(
                            theme,
                            Icon::DeferDate,
                            human_date(&stamp, at),
                            theme.text_faint,
                        ));
                    }
                }
                BoardCardField::Planned => {
                    if let Some(stamp) = planned {
                        has_meta = true;
                        meta = meta.child(meta_chip(
                            theme,
                            Icon::PlannedDate,
                            human_date(&stamp, at),
                            theme.text_faint,
                        ));
                    }
                }
                BoardCardField::Priority => {
                    if let Some(priority) = priority {
                        has_meta = true;
                        let label = match priority {
                            Priority::High => "High",
                            Priority::Medium => "Medium",
                            Priority::Low => "Low",
                        };
                        meta = meta.child(meta_chip_colored(
                            theme,
                            Icon::Flagged,
                            label,
                            theme::priority_color(theme, priority),
                        ));
                    }
                }
                BoardCardField::Flag => {
                    if flagged {
                        has_meta = true;
                        meta = meta.child(meta_chip_colored(
                            theme,
                            Icon::Flagged,
                            "Flagged",
                            theme.danger,
                        ));
                    }
                }
                BoardCardField::Estimate => {
                    if let Some(minutes) = task.estimate_min {
                        has_meta = true;
                        meta = meta.child(meta_chip(
                            theme,
                            Icon::Clock,
                            format_duration(minutes),
                            theme.text_faint,
                        ));
                    }
                }
                BoardCardField::Checklist => {
                    if checklist_total > 0 {
                        has_meta = true;
                        meta = meta.child(meta_chip(
                            theme,
                            Icon::ListChecks,
                            format!("{checklist_done}/{checklist_total}"),
                            theme.text_faint,
                        ));
                    }
                }
                BoardCardField::Attachments => {
                    if !task.attachments.is_empty() {
                        has_meta = true;
                        meta = meta.child(meta_chip(
                            theme,
                            Icon::Paperclip,
                            task.attachments.len().to_string(),
                            theme.text_faint,
                        ));
                    }
                }
                BoardCardField::Description => {
                    if !description.is_empty() {
                        has_meta = true;
                        meta = meta.child(
                            div()
                                .w_full()
                                .text_xs()
                                .text_color(theme.text_faint)
                                .line_clamp(2)
                                .child(description.clone()),
                        );
                    }
                }
                BoardCardField::Created => {
                    has_meta = true;
                    meta = meta.child(meta_chip(
                        theme,
                        Icon::Calendar,
                        created.clone(),
                        theme.text_faint,
                    ));
                }
                BoardCardField::Changed => {
                    has_meta = true;
                    meta = meta.child(meta_chip(
                        theme,
                        Icon::Clock,
                        changed.clone(),
                        theme.text_faint,
                    ));
                }
                BoardCardField::Urgency => {
                    has_meta = true;
                    meta = meta.child(
                        div()
                            .text_color(theme.text_faint)
                            .child(format!("U {urgency:.1}")),
                    );
                }
            }
        }

        let checkbox_id = task_id.clone();
        let checkbox = div()
            .id(gpui::SharedString::from(format!("board-check:{task_id}")))
            .flow_tip(
                self,
                cx,
                theme,
                if completed {
                    "Reopen task".to_string()
                } else {
                    "Complete task".to_string()
                },
            )
            .child(widgets::checkbox(
                theme,
                completed,
                theme.accent,
                priority.map(|priority| theme::priority_color(theme, priority)),
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.board_toggle_complete(checkbox_id.clone(), cx);
            }));

        let remove_board = board.id.clone();
        let remove_button = card.placement.as_ref().map(|_| {
            let remove_id = task_id.clone();
            div()
                .id(gpui::SharedString::from(format!("board-remove:{task_id}")))
                .size(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_sm()
                .cursor_pointer()
                .opacity(0.55)
                .hover(|style| style.bg(theme.hover).opacity(1.0))
                .flow_tip(
                    self,
                    cx,
                    theme,
                    "Remove card from board (task stays in the library)",
                )
                .child(icons::icon(Icon::Close, 11.0, theme.text_faint))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.execute(Command::RemoveCardPlacement {
                        board: remove_board.clone(),
                        task: remove_id.clone(),
                    });
                    cx.notify();
                }))
        });

        let title_color = if completed {
            theme.text_faint
        } else {
            theme.text
        };
        let card_id = task_id.clone();
        let drag_payload = DragBoardCard::card(board.id.clone(), task_id.clone(), title.clone());
        let drag_board = board.id.clone();
        let drag_column = column_id.clone();
        let drag_task = task_id.clone();
        let move_board = board.id.clone();
        let move_column = column_id.clone();
        let drop_board = board.id.clone();
        let drop_column = column_id.clone();
        let card_group = format!("board-card:{task_id}");
        let _ = card_group;

        let mut card_el = div()
            .id(gpui::SharedString::from(format!("board-card:{task_id}")))
            .flex()
            .flex_col()
            .gap_1p5()
            .w_full()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(if selected {
                theme.accent
            } else {
                theme.border_soft
            })
            .bg(theme.raised)
            .shadow(vec![gpui::BoxShadow {
                color: gpui::hsla(
                    0.,
                    0.,
                    0.,
                    if theme.appearance() == theme::Appearance::Dark {
                        0.18
                    } else {
                        0.06
                    },
                ),
                offset: gpui::point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
            }])
            .cursor_pointer()
            .hover(|style| style.border_color(theme.border))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                cx.stop_propagation();
                let double = match event {
                    gpui::ClickEvent::Mouse(mouse) => mouse.down.click_count >= 2,
                    _ => false,
                };
                this.select_only(card_id.clone());
                this.focus = FocusArea::Content;
                this.vim.reset();
                if double {
                    this.show_inspector = true;
                    this.begin_edit(EditField::Title, cx);
                }
                this.save_session();
                cx.notify();
            }))
            .on_drag(drag_payload, move |payload, position, window, cx| {
                board_card_ghost(payload, position, window, cx, theme)
            })
            .on_drag_move::<DragBoardCard>(cx.listener(
                move |this, event: &DragMoveEvent<DragBoardCard>, _, cx| {
                    let dragged = event.drag(cx);
                    if dragged.board != drag_board || dragged.task == drag_task {
                        return;
                    }
                    if !event.bounds.contains(&event.event.position) {
                        return;
                    }
                    let mid = event.bounds.origin.y + event.bounds.size.height / 2.0;
                    let position = if event.event.position.y < mid {
                        CardPosition::Before(drag_task.clone())
                    } else {
                        CardPosition::After(drag_task.clone())
                    };
                    let target = BoardDropTarget {
                        board: move_board.clone(),
                        column: move_column.clone(),
                        position,
                    };
                    if this.board_drop_target.as_ref() != Some(&target) {
                        this.board_drop_target = Some(target);
                        cx.notify();
                    }
                },
            ))
            .on_drop::<DragBoardCard>(cx.listener(move |this, payload: &DragBoardCard, _, cx| {
                this.drop_board_card(payload, &drop_board, &drop_column, cx);
            }));

        if drop_before {
            card_el = card_el.border_color(theme.accent);
        }
        if drop_after {
            card_el = card_el.border_color(theme.accent);
        }

        card_el = card_el.child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(checkbox)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(title_color)
                        .line_clamp(3)
                        .when(completed, |this| this.line_through())
                        .child(title.clone()),
                )
                .when_some(remove_button, |this, button| this.child(button)),
        );
        if has_meta {
            card_el = card_el.child(meta);
        }

        let key = task_id.to_string();
        let boxes = self.board_card_boxes.clone();
        let mut wrapper = div();
        if drop_before {
            wrapper = wrapper.child(
                div()
                    .h(px(2.))
                    .w_full()
                    .rounded_full()
                    .bg(theme.accent)
                    .mb_0p5(),
            );
        }
        wrapper = wrapper.child(card_el);
        if drop_after {
            wrapper = wrapper.child(
                div()
                    .h(px(2.))
                    .w_full()
                    .rounded_full()
                    .bg(theme.accent)
                    .mt_0p5(),
            );
        }
        wrapper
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
            .into_any_element()
    }

    // --------------------------------------------------------------- actions

    pub(super) fn board_toggle_complete(&mut self, id: TaskId, cx: &mut Context<Self>) {
        let was_completed = self
            .store
            .db()
            .tasks
            .get(&id)
            .is_some_and(|task| task.completed);
        self.execute(Command::CompleteTasks {
            ids: vec![id],
            completed: !was_completed,
        });
        cx.notify();
    }

    fn board_wip_block(
        &self,
        board_id: &BoardId,
        task_id: &TaskId,
        column_id: &ColumnId,
    ) -> Option<(String, u32)> {
        let db = self.store.db();
        let board = db.boards.get(board_id)?;
        let view = query::board_view(db, board, now());
        let current = view
            .columns
            .iter()
            .find(|column| column.cards.iter().any(|card| &card.task == task_id))
            .map(|column| &column.column.id);
        if current == Some(column_id) {
            return None;
        }
        let target = view
            .columns
            .iter()
            .find(|column| &column.column.id == column_id)?;
        let limit = target.column.wip_limit?;
        if target.column.wip_policy == WipPolicy::Block && target.count >= limit as usize {
            Some((target.column.name.clone(), limit))
        } else {
            None
        }
    }

    pub(super) fn board_move_card(
        &mut self,
        board: BoardId,
        task: TaskId,
        column: ColumnId,
        position: CardPosition,
        force: bool,
        cx: &mut Context<Self>,
    ) {
        if !force && let Some((column_name, limit)) = self.board_wip_block(&board, &task, &column) {
            let message = format!(
                "Column “{column_name}” is at its WIP limit of {limit}. Move this card anyway?"
            );
            self.open_modal(
                modals::Modal::BoardWipOverride {
                    board,
                    task,
                    column,
                    position,
                    message,
                },
                cx,
            );
            return;
        }
        self.execute(Command::MoveCard {
            board,
            task,
            column,
            position,
            force,
        });
        cx.notify();
    }

    pub(super) fn drop_board_card(
        &mut self,
        payload: &DragBoardCard,
        board_id: &BoardId,
        column_id: &ColumnId,
        cx: &mut Context<Self>,
    ) {
        if &payload.board != board_id {
            return;
        }
        let position = self
            .board_drop_target
            .as_ref()
            .filter(|target| &target.board == board_id && &target.column == column_id)
            .map(|target| target.position.clone())
            .unwrap_or(CardPosition::Bottom);
        self.board_drop_target = None;
        let position = match position {
            CardPosition::Before(id) | CardPosition::After(id) if id == payload.task => {
                CardPosition::Bottom
            }
            other => other,
        };
        self.board_move_card(
            board_id.clone(),
            payload.task.clone(),
            column_id.clone(),
            position,
            false,
            cx,
        );
        cx.notify();
    }

    /// Visible cards in board order, used by keyboard navigation and probes.
    pub(super) fn board_task_ids(&self, board_id: &BoardId) -> Vec<TaskId> {
        let db = self.store.db();
        let Some(board) = db.boards.get(board_id) else {
            return Vec::new();
        };
        query::board_view(db, board, now())
            .columns
            .into_iter()
            .flat_map(|column| column.cards.into_iter().map(|card| card.task))
            .collect()
    }

    /// Handle Kanban content keys before the list and vim maps see them.
    /// Returns true when the key belonged to the board surface.
    pub(super) fn handle_board_key(
        &mut self,
        stroke: &gpui::Keystroke,
        cx: &mut Context<Self>,
    ) -> bool {
        if stroke.modifiers.platform
            || stroke.modifiers.control
            || stroke.modifiers.alt
            || self.focus != FocusArea::Content
        {
            return false;
        }
        let View::Board(board_id) = self.view.clone() else {
            return false;
        };
        let shift = stroke.modifiers.shift;
        match stroke.key.as_str() {
            "up" | "k" if !shift => {
                self.board_step_selection(-1, cx);
                true
            }
            "down" | "j" if !shift => {
                self.board_step_selection(1, cx);
                true
            }
            "up" | "k" if shift => {
                self.board_reorder_selected(-1, cx);
                true
            }
            "down" | "j" if shift => {
                self.board_reorder_selected(1, cx);
                true
            }
            "left" | "h" => {
                self.board_shift_column(-1, cx);
                true
            }
            "right" | "l" => {
                self.board_shift_column(1, cx);
                true
            }
            "home" => {
                let ids = self.board_task_ids(&board_id);
                if let Some(id) = ids.first().cloned() {
                    self.select_only(id);
                    self.save_session();
                    cx.notify();
                }
                true
            }
            "end" => {
                let ids = self.board_task_ids(&board_id);
                if let Some(id) = ids.last().cloned() {
                    self.select_only(id);
                    self.save_session();
                    cx.notify();
                }
                true
            }
            "space" | "x" => {
                if let Some(id) = self.selected_one() {
                    self.board_toggle_complete(id, cx);
                } else {
                    self.toast = Some("Select a card first".to_string());
                    cx.notify();
                }
                true
            }
            "enter" | "e" => {
                if self.selected_one().is_some() {
                    self.show_inspector = true;
                    self.begin_edit(EditField::Title, cx);
                }
                true
            }
            "n" => {
                if let Some(column) = self
                    .selected_board_column(&board_id)
                    .or_else(|| self.board_first_column(&board_id))
                {
                    self.open_modal(modals::Modal::board_card(board_id.clone(), column), cx);
                }
                true
            }
            "b" => {
                if let Some(modal) = modals::Modal::edit_board(self, &board_id) {
                    self.open_modal(modal, cx);
                }
                true
            }
            "c" if !shift => {
                self.open_modal(modals::Modal::new_board_column(board_id.clone()), cx);
                true
            }
            "c" if shift => {
                if let Some(column) = self
                    .selected_board_column(&board_id)
                    .or_else(|| self.board_first_column(&board_id))
                    && let Some(modal) = modals::Modal::edit_board_column(self, &board_id, &column)
                {
                    self.open_modal(modal, cx);
                }
                true
            }
            "[" => {
                self.board_move_current_column(&board_id, -1, cx);
                true
            }
            "]" => {
                self.board_move_current_column(&board_id, 1, cx);
                true
            }
            "delete" | "backspace" if shift => {
                if let Some(column) = self
                    .selected_board_column(&board_id)
                    .or_else(|| self.board_first_column(&board_id))
                    && let Some(modal) =
                        modals::Modal::delete_board_column(self, &board_id, &column)
                {
                    self.open_modal(modal, cx);
                }
                true
            }
            "escape" => {
                if !self.selected.is_empty() {
                    self.selected.clear();
                    self.anchor = None;
                    self.save_session();
                    cx.notify();
                }
                true
            }
            "delete" | "backspace" => {
                if self.selected.is_empty() {
                    self.toast = Some("Select a card first".to_string());
                    cx.notify();
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    pub(super) fn selected_board_column(&self, board_id: &BoardId) -> Option<ColumnId> {
        let id = self.selected_one()?;
        let db = self.store.db();
        let board = db.boards.get(board_id)?;
        query::board_view(db, board, now())
            .columns
            .into_iter()
            .find(|column| column.cards.iter().any(|card| card.task == id))
            .map(|column| column.column.id)
    }

    pub(super) fn board_first_column(&self, board_id: &BoardId) -> Option<ColumnId> {
        self.store
            .db()
            .boards
            .get(board_id)
            .and_then(|board| board.columns.first().map(|column| column.id.clone()))
    }

    fn board_move_current_column(
        &mut self,
        board_id: &BoardId,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self
            .selected_board_column(board_id)
            .or_else(|| self.board_first_column(board_id))
        else {
            return;
        };
        let Some(board) = self.store.db().boards.get(board_id) else {
            return;
        };
        let Some(index) = board.columns.iter().position(|column| column.id == current) else {
            return;
        };
        let target = index as isize + delta;
        if target < 0 || target >= board.columns.len() as isize {
            return;
        }
        let position = if delta < 0 {
            ColumnPosition::Before(board.columns[target as usize].id.clone())
        } else {
            ColumnPosition::After(board.columns[target as usize].id.clone())
        };
        self.execute(Command::MoveBoardColumn {
            board: board_id.clone(),
            column: current,
            position,
        });
        cx.notify();
    }

    fn board_step_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let View::Board(board_id) = self.view.clone() else {
            return;
        };
        let ids = self.board_task_ids(&board_id);
        if ids.is_empty() {
            self.selected.clear();
            self.anchor = None;
            cx.notify();
            return;
        }
        let current = self
            .selected_one()
            .and_then(|id| ids.iter().position(|candidate| candidate == &id));
        let next = match current {
            Some(index) => (index as isize + delta).clamp(0, ids.len() as isize - 1) as usize,
            None => {
                if delta < 0 {
                    ids.len() - 1
                } else {
                    0
                }
            }
        };
        self.select_only(ids[next].clone());
        self.save_session();
        cx.notify();
    }

    fn board_reorder_selected(&mut self, delta: isize, cx: &mut Context<Self>) {
        let View::Board(board_id) = self.view.clone() else {
            return;
        };
        let Some(task_id) = self.selected_one() else {
            self.toast = Some("Select a card first".to_string());
            cx.notify();
            return;
        };
        let db = self.store.db();
        let Some(board) = db.boards.get(&board_id) else {
            return;
        };
        let view = query::board_view(db, board, now());
        let Some(column) = view
            .columns
            .into_iter()
            .find(|column| column.cards.iter().any(|card| card.task == task_id))
        else {
            return;
        };
        let Some(index) = column.cards.iter().position(|card| card.task == task_id) else {
            return;
        };
        let target = index as isize + delta;
        if target < 0 || target >= column.cards.len() as isize {
            return;
        }
        let position = if delta < 0 {
            CardPosition::Before(column.cards[target as usize].task.clone())
        } else {
            CardPosition::After(column.cards[target as usize].task.clone())
        };
        self.board_move_card(board_id, task_id, column.column.id, position, false, cx);
    }

    fn board_shift_column(&mut self, delta: isize, cx: &mut Context<Self>) {
        let View::Board(board_id) = self.view.clone() else {
            return;
        };
        let Some(task_id) = self.selected_one() else {
            self.toast = Some("Select a card first".to_string());
            cx.notify();
            return;
        };
        let db = self.store.db();
        let Some(board) = db.boards.get(&board_id) else {
            return;
        };
        let view = query::board_view(db, board, now());
        let Some((column_index, card_index)) =
            view.columns
                .iter()
                .enumerate()
                .find_map(|(column_index, column)| {
                    column
                        .cards
                        .iter()
                        .position(|card| card.task == task_id)
                        .map(|card_index| (column_index, card_index))
                })
        else {
            return;
        };
        let target = column_index as isize + delta;
        if target < 0 || target >= view.columns.len() as isize {
            return;
        }
        let target_column = view.columns[target as usize].column.id.clone();
        self.board_move_card(
            board_id,
            task_id,
            target_column,
            CardPosition::Index(card_index),
            false,
            cx,
        );
    }

    // ----------------------------------------------------------- modal support

    /// Custom chips below the ordinary fields of board/column/card sheets.
    pub(super) fn render_board_modal_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let db = self.store.db();
        let Some(modal) = self.modal.as_ref() else {
            return div().into_any_element();
        };
        match modal {
            modals::Modal::Board {
                swimlane_by,
                card_fields,
                ..
            } => {
                let current_swimlane = *swimlane_by;
                let fields = card_fields.clone();
                let mut swimlanes = div().flex().flex_wrap().items_center().gap_1();
                for choice in [
                    None,
                    Some(BoardSwimlane::Project),
                    Some(BoardSwimlane::Folder),
                    Some(BoardSwimlane::Tag),
                    Some(BoardSwimlane::Priority),
                    Some(BoardSwimlane::Flag),
                ] {
                    let label = choice.map(swimlane_label).unwrap_or("None").to_string();
                    let slug = choice.map(|value| value.slug()).unwrap_or("none");
                    let active = current_swimlane == choice;
                    swimlanes = swimlanes.child(
                        div()
                            .on_children_prepainted(
                                self.view_probe(format!("board-modal-swimlane:{slug}")),
                            )
                            .id(gpui::SharedString::from(format!(
                                "board-modal-swimlane:{slug}"
                            )))
                            .child(widgets::toggle_chip(theme, label, active))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(modals::Modal::Board { swimlane_by, .. }) =
                                    this.modal.as_mut()
                                {
                                    *swimlane_by = choice;
                                }
                                cx.notify();
                            })),
                    );
                }
                let mut chips = div().flex().flex_wrap().items_center().gap_1();
                for field in BoardCardField::ALL {
                    let active = fields.contains(&field);
                    let slug = field.slug();
                    chips = chips.child(
                        div()
                            .on_children_prepainted(self.view_probe(format!("board-field:{slug}")))
                            .id(gpui::SharedString::from(format!("board-field:{slug}")))
                            .child(widgets::toggle_chip(theme, card_field_label(field), active))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(modals::Modal::Board { card_fields, .. }) =
                                    this.modal.as_mut()
                                {
                                    if let Some(index) =
                                        card_fields.iter().position(|item| *item == field)
                                    {
                                        card_fields.remove(index);
                                    } else {
                                        card_fields.push(field);
                                    }
                                }
                                cx.notify();
                            })),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(field_section(
                        theme,
                        "Swimlanes",
                        swimlanes.into_any_element(),
                    ))
                    .child(field_section(
                        theme,
                        "Card fields",
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.text_faint)
                                    .child("Shown on cards in this order."),
                            )
                            .child(chips)
                            .into_any_element(),
                    ))
                    .into_any_element()
            }
            modals::Modal::BoardColumn {
                editing,
                board,
                wip_policy,
                done,
                ..
            } => {
                let current_policy = *wip_policy;
                let editing = editing.clone();
                let done = *done;
                let board = board.clone();
                let mut policies = div().flex().items_center().gap_1();
                for policy in [WipPolicy::Block, WipPolicy::Warn] {
                    let (slug, label) = match policy {
                        WipPolicy::Block => ("block", "Block"),
                        WipPolicy::Warn => ("warn", "Warn"),
                    };
                    policies = policies.child(
                        div()
                            .on_children_prepainted(
                                self.view_probe(format!("board-column-policy:{slug}")),
                            )
                            .id(gpui::SharedString::from(format!(
                                "board-column-policy:{slug}"
                            )))
                            .child(widgets::toggle_chip(theme, label, current_policy == policy))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(modals::Modal::BoardColumn { wip_policy, .. }) =
                                    this.modal.as_mut()
                                {
                                    *wip_policy = policy;
                                }
                                cx.notify();
                            })),
                    );
                }
                let mut controls = div().flex().flex_col().gap_3().child(field_section(
                    theme,
                    "When the WIP limit is reached",
                    policies.into_any_element(),
                ));
                if editing.is_none() {
                    let done_active = done;
                    controls = controls.child(
                        div()
                            .on_children_prepainted(self.view_probe("board-column-done".into()))
                            .id("board-column-done")
                            .child(widgets::toggle_chip(
                                theme,
                                "Done column — moves complete tasks",
                                done_active,
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(modals::Modal::BoardColumn { done, .. }) =
                                    this.modal.as_mut()
                                {
                                    *done = !*done;
                                }
                                cx.notify();
                            })),
                    );
                } else if let Some(column_id) = editing
                    && let Some(column) = db
                        .boards
                        .get(&board)
                        .and_then(|board| board.column(&column_id).ok())
                {
                    if column.kind == BoardColumnKind::Done {
                        controls = controls.child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .bg(theme.success.opacity(0.12))
                                .text_xs()
                                .text_color(theme.success)
                                .child("Done column — cards complete on entry and reopen on exit."),
                        );
                    }
                }
                controls.into_any_element()
            }
            modals::Modal::DeleteBoardColumn {
                board,
                column,
                move_to,
                ..
            } => {
                let Some(board_ref) = db.boards.get(board) else {
                    return div().into_any_element();
                };
                let count = board_ref
                    .placements
                    .values()
                    .filter(|placement| &placement.column == column)
                    .count();
                let other_columns: Vec<BoardColumn> = board_ref
                    .columns
                    .iter()
                    .filter(|entry| &entry.id != column && entry.kind != BoardColumnKind::Done)
                    .cloned()
                    .collect();
                let mut controls = div().flex().flex_col().gap_2();
                if board_ref.columns.len() <= 1 {
                    controls = controls.child(
                        div()
                            .text_sm()
                            .text_color(theme.danger)
                            .child("A board needs at least one column."),
                    );
                } else if count == 0 {
                    controls = controls.child(
                        div()
                            .text_sm()
                            .text_color(theme.text_dim)
                            .child("This column is empty. Removing it can be undone."),
                    );
                } else if other_columns.is_empty() {
                    controls = controls.child(div().text_sm().text_color(theme.danger).child(
                        "Move these cards individually first — a Done column cannot receive them.",
                    ));
                } else {
                    controls = controls.child(
                        div()
                            .text_sm()
                            .text_color(theme.text_dim)
                            .child(format!("Move {} to:", plural_items(count, "card", "cards"))),
                    );
                    let mut choices = div().flex().flex_col().gap_1();
                    for target in other_columns {
                        let active = move_to.as_ref() == Some(&target.id);
                        let id = target.id.clone();
                        choices = choices.child(
                            div()
                                .on_children_prepainted(
                                    self.view_probe(format!("board-column-move-to:{}", target.id)),
                                )
                                .id(gpui::SharedString::from(format!(
                                    "board-column-move-to:{}",
                                    target.id
                                )))
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_2()
                                .py_1()
                                .rounded_md()
                                .border_1()
                                .border_color(if active {
                                    theme.accent
                                } else {
                                    theme.border_soft
                                })
                                .bg(if active { theme.selection } else { theme.clear })
                                .text_sm()
                                .text_color(if active { theme.accent } else { theme.text_dim })
                                .cursor_pointer()
                                .hover(|style| style.bg(theme.hover))
                                .child(if active {
                                    icons::icon(Icon::Check, 12.0, theme.accent)
                                } else {
                                    icons::icon(Icon::CircleDashed, 12.0, theme.text_faint)
                                })
                                .child(target.name.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(modals::Modal::DeleteBoardColumn {
                                        move_to, ..
                                    }) = this.modal.as_mut()
                                    {
                                        *move_to = Some(id.clone());
                                    }
                                    cx.notify();
                                })),
                        );
                    }
                    controls = controls.child(choices);
                }
                controls
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child("Undo restores the column and its cards."),
                    )
                    .into_any_element()
            }
            modals::Modal::DeleteBoard { name, .. } => div()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.field)
                .text_sm()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(name.clone())
                .into_any_element(),
            modals::Modal::BoardWipOverride { message, .. } => div()
                .p_3()
                .rounded_md()
                .border_1()
                .border_color(theme.warning)
                .bg(theme.field)
                .text_sm()
                .text_color(theme.text_dim)
                .whitespace_normal()
                .child(message.clone())
                .into_any_element(),
            modals::Modal::BoardCard {
                board,
                column,
                force,
                ..
            } => {
                let (column_name, limit) = db
                    .boards
                    .get(board)
                    .and_then(|board| board.column(column).ok())
                    .map(|column| (column.name.clone(), column.wip_limit))
                    .unwrap_or_else(|| ("column".to_string(), None));
                let force = *force;
                let count = db
                    .boards
                    .get(board)
                    .map(|board| {
                        query::board_view(db, board, now())
                            .columns
                            .into_iter()
                            .find(|entry| &entry.column.id == column)
                            .map(|entry| entry.count)
                            .unwrap_or(0)
                    })
                    .unwrap_or(0);
                let mut controls =
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_xs().text_color(theme.text_faint).child(format!(
                        "Lands in {column_name}{} · quick entry accepts ::Project +tag due:Friday",
                        if let Some(limit) = limit {
                            format!(" ({count}/{limit})")
                        } else {
                            String::new()
                        }
                    )));
                if let Some(limit) = limit {
                    controls = controls.child(
                        div()
                            .on_children_prepainted(self.view_probe("board-card-force".into()))
                            .id("board-card-force")
                            .child(widgets::toggle_chip(
                                theme,
                                format!("Override WIP limit of {limit}"),
                                force,
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(modals::Modal::BoardCard { force, .. }) =
                                    this.modal.as_mut()
                                {
                                    *force = !*force;
                                }
                                cx.notify();
                            })),
                    );
                }
                controls.into_any_element()
            }
            _ => div().into_any_element(),
        }
    }

    pub(super) fn render_board_inspector(
        &self,
        board_id: &BoardId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let db = self.store.db();
        let Some(board) = db.boards.get(board_id) else {
            return div().into_any_element();
        };
        let view = query::board_view(db, board, now());
        let total: usize = view.columns.iter().map(|column| column.count).sum();
        let mut columns = div().flex().flex_col().gap_1();
        for column in &view.columns {
            let is_done = column.column.kind == BoardColumnKind::Done;
            columns = columns.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(theme.field)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(theme.text_dim)
                            .child(column.column.name.clone()),
                    )
                    .when(is_done, |this| {
                        this.child(icons::icon(Icon::Completed, 13.0, theme.success))
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(if column.over_wip {
                                theme.danger
                            } else {
                                theme.text_faint
                            })
                            .child(match column.column.wip_limit {
                                Some(limit) => format!("{}/{}", column.count, limit),
                                None => column.count.to_string(),
                            }),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icons::icon(Icon::Board, 17.0, theme.accent))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(board.name.clone()),
                    ),
            )
            .when(!board.description.trim().is_empty(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(theme.text_dim)
                        .child(board.description.clone()),
                )
            })
            .child(div().text_xs().text_color(theme.text_faint).child(format!(
                "{} · {}",
                plural_items(board.columns.len(), "column", "columns"),
                plural_items(total, "card", "cards")
            )))
            .child(columns)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .on_children_prepainted(
                                self.view_probe("board-inspector-add-column".into()),
                            )
                            .id("board-inspector-add-column")
                            .child(widgets::button_with_icon(
                                theme,
                                Icon::Plus,
                                "Add column",
                                false,
                            ))
                            .on_click(cx.listener({
                                let board_id = board_id.clone();
                                move |this, _, _, cx| {
                                    this.open_modal(
                                        modals::Modal::new_board_column(board_id.clone()),
                                        cx,
                                    )
                                }
                            })),
                    )
                    .child(
                        div()
                            .on_children_prepainted(self.view_probe("board-inspector-edit".into()))
                            .id("board-inspector-edit")
                            .child(widgets::button(theme, "Edit board", false))
                            .on_click(cx.listener({
                                let board_id = board_id.clone();
                                move |this, _, _, cx| {
                                    if let Some(modal) = modals::Modal::edit_board(this, &board_id)
                                    {
                                        this.open_modal(modal, cx);
                                    }
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .pt_2()
                    .border_t_1()
                    .border_color(theme.border_soft)
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("↑↓ or J/K select · H/L move between columns")
                    .child("Shift+J/K reorder · Space complete · N new card")
                    .child("B edit board · C column · [ ] reorder column")
                    .child("Drag cards to reorder or move them to Done."),
            )
            .into_any_element()
    }
}

// ------------------------------------------------------------------- helpers

fn filter_is_empty(filter: &FilterNode) -> bool {
    match filter {
        FilterNode::All(nodes) => nodes.is_empty() || nodes.iter().all(filter_is_empty),
        FilterNode::Comment(_) => true,
        _ => false,
    }
}

fn plural_items(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn swimlane_label(swimlane: BoardSwimlane) -> &'static str {
    match swimlane {
        BoardSwimlane::Project => "Project",
        BoardSwimlane::Folder => "Folder",
        BoardSwimlane::Tag => "Tag",
        BoardSwimlane::Priority => "Priority",
        BoardSwimlane::Flag => "Flag",
    }
}

fn card_field_label(field: BoardCardField) -> &'static str {
    match field {
        BoardCardField::Project => "Project",
        BoardCardField::Tags => "Tags",
        BoardCardField::Due => "Due",
        BoardCardField::Defer => "Defer",
        BoardCardField::Planned => "Planned",
        BoardCardField::Priority => "Priority",
        BoardCardField::Flag => "Flag",
        BoardCardField::Estimate => "Estimate",
        BoardCardField::Checklist => "Checklist",
        BoardCardField::Attachments => "Attachments",
        BoardCardField::Description => "Description",
        BoardCardField::Created => "Created",
        BoardCardField::Changed => "Changed",
        BoardCardField::Urgency => "Urgency",
    }
}

fn field_section(theme: Theme, label: &'static str, body: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(theme.text_faint).child(label))
        .child(body)
        .into_any_element()
}

fn meta_chip(theme: Theme, icon: Icon, label: String, color: Hsla) -> AnyElement {
    meta_chip_colored(theme, icon, label, color).into_any_element()
}

fn meta_chip_colored(
    theme: Theme,
    icon: Icon,
    label: impl Into<String>,
    color: Hsla,
) -> impl IntoElement {
    let _ = theme;
    div()
        .flex()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(color)
        .child(icons::icon(icon, 11.0, color))
        .child(label.into())
}

fn board_due_color(stamp: Stamp, theme: &Theme) -> Hsla {
    let today = local_date(now());
    let date = stamp.local_date();
    if date < today {
        theme.danger
    } else if date == today {
        theme.warning
    } else {
        theme.text_faint
    }
}

fn column_accent(theme: Theme, color: Option<&str>) -> Option<Hsla> {
    let value = color?.trim().to_ascii_lowercase();
    if value.is_empty() || value == "none" {
        return None;
    }
    if let Some(hex) = theme::parse_hex(&value) {
        return Some(rgb(hex).into());
    }
    Some(match value.as_str() {
        "red" | "danger" => rgb(0xE5484D).into(),
        "orange" => rgb(0xF76B15).into(),
        "amber" | "yellow" => rgb(0xF5A524).into(),
        "green" | "success" => rgb(0x30A46C).into(),
        "teal" | "cyan" => rgb(0x12A594).into(),
        "blue" => rgb(0x0090FF).into(),
        "indigo" => rgb(0x3E63DD).into(),
        "violet" | "purple" => rgb(0x8E4EC6).into(),
        "pink" | "rose" => rgb(0xE93D82).into(),
        "gray" | "grey" | "slate" => rgb(0x8B8D98).into(),
        _ => theme.accent,
    })
}

fn build_board_lanes(
    db: &Db,
    board: &Board,
    view: &query::BoardView,
    at: chrono::DateTime<chrono::Utc>,
) -> Vec<BoardLane> {
    let Some(by) = board.swimlane_by else {
        let mut cards = BTreeMap::new();
        for column in &view.columns {
            cards.insert(column.column.id.clone(), column.cards.clone());
        }
        return vec![BoardLane {
            key: "all".to_string(),
            label: String::new(),
            cards,
        }];
    };
    let mut lanes: BTreeMap<String, BoardLane> = BTreeMap::new();
    let lane_order = |key: &str| -> (u8, String) {
        match by {
            BoardSwimlane::Priority => match key {
                "high" => (0, String::new()),
                "medium" => (1, String::new()),
                "low" => (2, String::new()),
                _ => (3, String::new()),
            },
            BoardSwimlane::Flag => match key {
                "flagged" => (0, String::new()),
                "unflagged" => (1, String::new()),
                _ => (2, String::new()),
            },
            _ => (0, key.to_lowercase()),
        }
    };
    for column in &view.columns {
        for card in &column.cards {
            let Some(task) = db.tasks.get(&card.task) else {
                continue;
            };
            let (key, label) = match by {
                BoardSwimlane::Project => {
                    let project = db.effective_project(&task.id);
                    match project.and_then(|id| db.projects.get(&id)) {
                        Some(project) => (project.name.clone(), project.name.clone()),
                        None => ("__none".to_string(), "No project".to_string()),
                    }
                }
                BoardSwimlane::Folder => {
                    let folder = db
                        .effective_project(&task.id)
                        .and_then(|id| db.projects.get(&id))
                        .and_then(|project| project.folder.clone());
                    match folder {
                        Some(id) => (id.to_string(), db.folder_path(&id)),
                        None => ("__none".to_string(), "No folder".to_string()),
                    }
                }
                BoardSwimlane::Tag => {
                    let tag = task
                        .tags
                        .iter()
                        .filter_map(|id| db.tags.get(id))
                        .min_by_key(|tag| tag.name.to_lowercase());
                    match tag {
                        Some(tag) => (tag.name.clone(), format!("#{}", tag.name)),
                        None => ("__none".to_string(), "No tag".to_string()),
                    }
                }
                BoardSwimlane::Priority => match task.priority {
                    Some(Priority::High) => ("high".to_string(), "High".to_string()),
                    Some(Priority::Medium) => ("medium".to_string(), "Medium".to_string()),
                    Some(Priority::Low) => ("low".to_string(), "Low".to_string()),
                    None => ("none".to_string(), "No priority".to_string()),
                },
                BoardSwimlane::Flag => {
                    if task.flagged {
                        ("flagged".to_string(), "Flagged".to_string())
                    } else {
                        ("unflagged".to_string(), "Unflagged".to_string())
                    }
                }
            };
            lanes
                .entry(key.clone())
                .or_insert_with(|| BoardLane {
                    key: key.clone(),
                    label,
                    cards: BTreeMap::new(),
                })
                .cards
                .entry(column.column.id.clone())
                .or_default()
                .push(card.clone());
        }
    }
    if lanes.is_empty() {
        return vec![BoardLane {
            key: "all".to_string(),
            label: "All cards".to_string(),
            cards: BTreeMap::new(),
        }];
    }
    let mut lanes: Vec<BoardLane> = lanes.into_values().collect();
    lanes.sort_by_key(|lane| lane_order(&lane.key));
    let _ = at;
    lanes
}
