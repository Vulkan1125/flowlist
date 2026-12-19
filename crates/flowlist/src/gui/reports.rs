//! Read-only report views: built-in summary, history and burndown plus saved
//! report definitions. Reports are evaluated from the same core query helpers
//! as the CLI and MCP tools.

use std::collections::BTreeMap;

use gpui::{
    AnyElement, Context, Div, Hsla, IntoElement, ParentElement, Styled, div, prelude::*, px,
};

use flowlist_core::db::Db;
use flowlist_core::model::{FilterNode, ReportDef, ReportKind, ReportPeriod};
use flowlist_core::query::{self, Group};
use flowlist_core::time::now;

use super::icons::{self, Icon};
use super::session::{BuiltinReport, ReportRef, RowLayout, View};
use super::theme::Theme;
use super::widgets::{self, TipExt};
use super::{FlowlistApp, sid};

pub(super) struct ResolvedReport {
    pub(super) name: String,
    pub(super) description: String,
    pub(super) kind: ReportKind,
    pub(super) filter: FilterNode,
}

pub(super) fn ordered_reports(db: &Db) -> Vec<&ReportDef> {
    let mut reports: Vec<&ReportDef> = db.reports.values().collect();
    reports.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.name.cmp(&right.name))
    });
    reports
}

pub(super) fn report_kind_icon(kind: &ReportKind) -> Icon {
    match kind {
        ReportKind::Summary { .. } => Icon::PieChart,
        ReportKind::List { .. } => Icon::FileText,
        ReportKind::History { .. } | ReportKind::Burndown { .. } => Icon::ChartLine,
    }
}

pub(super) fn report_ref_icon(report: &ReportRef, db: &Db) -> Icon {
    match report {
        ReportRef::Builtin(builtin) => report_kind_icon(&builtin.kind()),
        ReportRef::Saved(id) => db
            .reports
            .get(id)
            .map(|report| report_kind_icon(&report.kind))
            .unwrap_or(Icon::ChartLine),
    }
}

pub(super) fn kind_description(kind: &ReportKind) -> String {
    match kind {
        ReportKind::Summary { by } => {
            format!(
                "Open, overdue and completed tasks grouped by {}.",
                by.slug()
            )
        }
        ReportKind::List {
            group_by,
            sort,
            show_completed,
            ..
        } => {
            let completed = if *show_completed {
                " · includes completed"
            } else {
                ""
            };
            format!(
                "Task list · grouped by {} · sorted by {}{completed}.",
                group_by.slug(),
                sort.slug()
            )
        }
        ReportKind::History { by, periods } => {
            format!("Task activity by {} · last {periods} periods.", by.slug())
        }
        ReportKind::Burndown { by, periods } => {
            format!(
                "Open tasks left at the end of each {} · last {periods} periods.",
                by.slug()
            )
        }
    }
}

fn period_label(period: ReportPeriod, start: chrono::NaiveDate, end: chrono::NaiveDate) -> String {
    match period {
        ReportPeriod::Day => start.to_string(),
        ReportPeriod::Week => format!("{} – {}", start.format("%d %b"), end.format("%d %b")),
        ReportPeriod::Month => start.format("%Y-%m").to_string(),
        ReportPeriod::Year => start.format("%Y").to_string(),
    }
}

fn text_head(theme: Theme, label: &str) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme.text_faint)
        .child(label.to_string())
}

fn num_head(theme: Theme, label: &str, width: f32) -> Div {
    div()
        .w(px(width))
        .flex_shrink_0()
        .flex()
        .justify_end()
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme.text_faint)
        .child(label.to_string())
}

fn text_cell(text: impl Into<String>, theme: Theme) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_sm()
        .text_color(theme.text)
        .child(text.into())
}

fn num_cell(value: impl Into<String>, width: f32, color: Hsla) -> Div {
    div()
        .w(px(width))
        .flex_shrink_0()
        .flex()
        .justify_end()
        .text_sm()
        .text_color(color)
        .child(value.into())
}

fn table_shell(theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.raised)
        .overflow_hidden()
}

fn table_row(theme: Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .min_h(px(34.))
        .px_3()
        .border_t_1()
        .border_color(theme.border_soft)
}

impl FlowlistApp {
    fn summary_table(
        &self,
        theme: Theme,
        by: flowlist_core::model::SummaryBy,
        filter: &FilterNode,
    ) -> Div {
        let db = self.store.db();
        let rows = query::report::summary(db, now(), by, filter, None);
        let mut table = table_shell(theme);
        let mut head = div()
            .flex()
            .items_center()
            .gap_3()
            .h(px(32.))
            .px_3()
            .bg(theme.field);
        head = head
            .child(text_head(theme, "NAME"))
            .child(num_head(theme, "OPEN", 62.0))
            .child(num_head(theme, "OVERDUE", 76.0))
            .child(num_head(theme, "TODAY", 62.0))
            .child(num_head(theme, "DONE", 58.0))
            .child(num_head(theme, "AVG URG", 74.0));
        table = table.child(head);
        if rows.is_empty() {
            table = table.child(
                div()
                    .flex()
                    .justify_center()
                    .px_3()
                    .py_6()
                    .text_sm()
                    .text_color(theme.text_faint)
                    .child("No tasks match this report."),
            );
            return table;
        }
        for row in rows {
            let urgency = row
                .avg_urgency
                .map(|value| format!("{value:.2}"))
                .unwrap_or_else(|| "—".to_string());
            table = table.child(
                table_row(theme)
                    .child(text_cell(row.name, theme))
                    .child(num_cell(row.open.to_string(), 62.0, theme.text))
                    .child(num_cell(
                        row.overdue.to_string(),
                        76.0,
                        if row.overdue > 0 {
                            theme.danger
                        } else {
                            theme.text_dim
                        },
                    ))
                    .child(num_cell(
                        row.due_today.to_string(),
                        62.0,
                        if row.due_today > 0 {
                            theme.warning
                        } else {
                            theme.text_dim
                        },
                    ))
                    .child(num_cell(row.completed.to_string(), 58.0, theme.text_dim))
                    .child(num_cell(urgency, 74.0, theme.text_dim)),
            );
        }
        table
    }

    fn history_table(&self, theme: Theme, period: ReportPeriod, periods: usize) -> Div {
        let db = self.store.db();
        let points = query::report::history(db, self.store.ledger(), now(), period, periods);
        let mut table = table_shell(theme);
        let mut head = div()
            .flex()
            .items_center()
            .gap_3()
            .h(px(32.))
            .px_3()
            .bg(theme.field);
        head = head
            .child(text_head(theme, "PERIOD"))
            .child(num_head(theme, "CREATED", 68.0))
            .child(num_head(theme, "DONE", 58.0))
            .child(num_head(theme, "REOPENED", 84.0))
            .child(num_head(theme, "TRASHED", 72.0))
            .child(num_head(theme, "RESTORED", 80.0))
            .child(num_head(theme, "DELETED", 68.0))
            .child(num_head(theme, "OPEN", 54.0));
        table = table.child(head);
        for point in points {
            table = table.child(
                table_row(theme)
                    .child(text_cell(
                        period_label(period, point.start, point.end),
                        theme,
                    ))
                    .child(num_cell(point.created.to_string(), 68.0, theme.text))
                    .child(num_cell(point.completed.to_string(), 58.0, theme.success))
                    .child(num_cell(point.reopened.to_string(), 84.0, theme.text_dim))
                    .child(num_cell(point.trashed.to_string(), 72.0, theme.text_dim))
                    .child(num_cell(point.restored.to_string(), 80.0, theme.text_dim))
                    .child(num_cell(point.deleted.to_string(), 68.0, theme.text_dim))
                    .child(num_cell(point.open.to_string(), 54.0, theme.text)),
            );
        }
        table
    }

    fn burndown_table(&self, theme: Theme, period: ReportPeriod, periods: usize) -> Div {
        let db = self.store.db();
        let points = query::report::history(db, self.store.ledger(), now(), period, periods);
        let max_open = points
            .iter()
            .map(|point| point.open)
            .max()
            .unwrap_or(0)
            .max(1);
        let mut table = table_shell(theme);
        let mut head = div()
            .flex()
            .items_center()
            .gap_3()
            .h(px(32.))
            .px_3()
            .bg(theme.field);
        head = head
            .child(text_head(theme, "PERIOD"))
            .child(num_head(theme, "OPEN", 58.0))
            .child(
                div()
                    .w(px(280.))
                    .flex_shrink_0()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text_faint)
                    .child("REMAINING"),
            );
        table = table.child(head);
        let mut previous = None;
        for point in &points {
            let bar_width = 280.0 * point.open as f32 / max_open as f32;
            let bar = div()
                .w(px(280.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .child(div().w(px(bar_width)).h(px(8.)).rounded_full().bg(
                    if previous.is_some_and(|value| point.open > value) {
                        theme.warning
                    } else {
                        theme.accent
                    },
                ));
            previous = Some(point.open);
            table = table.child(
                table_row(theme)
                    .child(text_cell(
                        period_label(period, point.start, point.end),
                        theme,
                    ))
                    .child(num_cell(point.open.to_string(), 58.0, theme.text))
                    .child(bar),
            );
        }
        if points.is_empty() {
            table = table.child(
                div()
                    .flex()
                    .justify_center()
                    .px_3()
                    .py_6()
                    .text_sm()
                    .text_color(theme.text_faint)
                    .child("No history yet."),
            );
        }
        table
    }
}

impl FlowlistApp {
    pub(super) fn resolved_report(&self) -> Option<ResolvedReport> {
        match &self.view {
            View::Report(ReportRef::Builtin(builtin)) => Some(ResolvedReport {
                name: builtin.label().to_string(),
                description: builtin.description().to_string(),
                kind: builtin.kind(),
                filter: builtin.filter(),
            }),
            View::Report(ReportRef::Saved(id)) => self.store.db().reports.get(id).map(|report| {
                let description = if report.description.trim().is_empty() {
                    kind_description(&report.kind)
                } else {
                    report.description.clone()
                };
                ResolvedReport {
                    name: report.name.clone(),
                    description,
                    kind: report.kind.clone(),
                    filter: report.filter.clone(),
                }
            }),
            _ => None,
        }
    }

    fn report_chips(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut entries: Vec<(ReportRef, String, String)> = Vec::new();
        for builtin in BuiltinReport::ALL {
            entries.push((
                ReportRef::Builtin(builtin),
                builtin.label().to_string(),
                builtin.description().to_string(),
            ));
        }
        let saved: Vec<(ReportRef, String, String)> = ordered_reports(self.store.db())
            .into_iter()
            .map(|report| {
                let tip = if report.description.trim().is_empty() {
                    kind_description(&report.kind)
                } else {
                    report.description.clone()
                };
                (
                    ReportRef::Saved(report.id.clone()),
                    report.name.clone(),
                    tip,
                )
            })
            .collect();
        entries.extend(saved);
        let mut chips = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .px_4()
            .pt_1()
            .pb_3();
        for (target, label, tip) in entries {
            let active = self.view == View::Report(target.clone());
            let open_target = target.clone();
            let chip = div()
                .id(sid(format!("report-chip:{}", target.key())))
                .child(widgets::toggle_chip(theme, label, active))
                .flow_tip(self, cx, theme, tip)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_view(View::Report(open_target.clone()), cx);
                }));
            chips = chips.child(chip);
        }
        chips.into_any_element()
    }

    pub(super) fn render_report_view(
        &self,
        groups: &[Group],
        requirements: &BTreeMap<String, f32>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let Some(report) = self.resolved_report() else {
            return self
                .render_empty(
                    "Report not found",
                    "It may have been deleted. Choose another report from the sidebar.",
                )
                .into_any_element();
        };
        let icon = report_kind_icon(&report.kind);
        let header = div()
            .flex()
            .flex_col()
            .gap_1()
            .px_4()
            .pt_4()
            .pb_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icons::icon(icon, 18.0, theme.accent))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme.text)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(report.name.clone()),
                    )
                    .child(widgets::chip(theme, report.kind.slug(), theme.accent)),
            )
            .when(!report.description.trim().is_empty(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(theme.text_faint)
                        .child(report.description.clone()),
                )
            });

        let mut body = div()
            .flex()
            .flex_col()
            .w_full()
            .child(self.report_chips(cx));
        let is_list = matches!(report.kind, ReportKind::List { .. });
        match &report.kind {
            ReportKind::Summary { by } => {
                body = body.child(div().px_4().pb_4().child(self.summary_table(
                    theme,
                    *by,
                    &report.filter,
                )));
            }
            ReportKind::History { by, periods } => {
                body = body.child(
                    div()
                        .px_4()
                        .pb_4()
                        .child(self.history_table(theme, *by, *periods)),
                );
            }
            ReportKind::Burndown { by, periods } => {
                body = body.child(
                    div()
                        .px_4()
                        .pb_4()
                        .child(self.burndown_table(theme, *by, *periods)),
                );
            }
            ReportKind::List { .. } => {
                if groups.is_empty()
                    || groups
                        .iter()
                        .all(|group| group.rows.is_empty() && group.projects.is_empty())
                {
                    body = body.child(
                        self.render_empty(
                            "No tasks match this report",
                            "Adjust the saved filter with flowlist report edit, or choose another report.",
                        )
                        .into_any_element(),
                    );
                } else {
                    body = body.child(self.render_groups(groups, requirements, cx));
                }
            }
        }

        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(header);
        let show_column_header = is_list
            && self.layout == RowLayout::Columns
            && groups.iter().any(|group| !group.rows.is_empty());
        if show_column_header {
            column = column.child(self.render_column_header(requirements, cx));
        }
        let scrolled = div()
            .id("report-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(body);
        column
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(scrolled)
                    .child(self.content_scrollbar(theme, cx)),
            )
            .into_any_element()
    }
}
