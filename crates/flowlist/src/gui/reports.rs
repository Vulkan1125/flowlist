//! Read-only report views: built-in summary, history and burndown plus saved
//! report definitions. Reports are evaluated from the same core query helpers
//! as the CLI and MCP tools, then drawn as chart-led dashboard pages.

use std::collections::{BTreeMap, BTreeSet};

use gpui::{
    AnyElement, Context, DefiniteLength, Div, Hsla, IntoElement, ParentElement, Styled, div,
    prelude::*, px,
};

use flowlist_core::db::Db;
use flowlist_core::model::{FilterNode, Priority, ReportDef, ReportKind, ReportPeriod, SummaryBy};
use flowlist_core::query::report::{HistoryPoint, SummaryRow};
use flowlist_core::query::{self, Group};
use flowlist_core::time::{local_date, now};

use super::charts::{self, ChartSeries};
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

fn accent_shift(theme: Theme, delta: f32) -> Hsla {
    let accent = theme.accent;
    Hsla {
        h: (accent.h + delta).rem_euclid(1.0),
        ..accent
    }
}

fn fraction(part: usize, max: usize) -> DefiniteLength {
    if max == 0 {
        DefiniteLength::Fraction(0.0)
    } else {
        DefiniteLength::Fraction((part as f32 / max as f32).clamp(0.0, 1.0))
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

fn short_period_label(period: ReportPeriod, point: &HistoryPoint) -> String {
    match period {
        ReportPeriod::Day => point.start.format("%d").to_string(),
        ReportPeriod::Week => point.start.format("%d %b").to_string(),
        ReportPeriod::Month => point.start.format("%b").to_string(),
        ReportPeriod::Year => point.start.format("%Y").to_string(),
    }
}

fn chart_labels(period: ReportPeriod, points: &[HistoryPoint]) -> Vec<String> {
    let n = points.len();
    if n == 0 {
        return Vec::new();
    }
    let raw: Vec<String> = points
        .iter()
        .map(|point| short_period_label(period, point))
        .collect();
    let step = if n <= 14 {
        1
    } else {
        (n as f32 / 14.0).ceil() as usize
    };
    raw.into_iter()
        .enumerate()
        .map(|(index, label)| {
            if index % step == 0 || index + 1 == n {
                label
            } else {
                String::new()
            }
        })
        .collect()
}

fn period_window(period: ReportPeriod, periods: usize) -> String {
    let unit = period.slug();
    if periods == 1 {
        format!("last 1 {unit}")
    } else {
        format!("last {periods} {unit}s")
    }
}

fn signed(delta: i64) -> String {
    if delta > 0 {
        format!("+{delta}")
    } else {
        delta.to_string()
    }
}

fn stat_row(theme: Theme, cards: Vec<AnyElement>) -> AnyElement {
    let mut row = div().flex().flex_wrap().gap_3().w_full();
    for card in cards {
        row = row.child(card);
    }
    let _ = theme;
    row.into_any_element()
}

fn section_heading(theme: Theme, label: &str, detail: Option<String>) -> AnyElement {
    div()
        .flex()
        .items_end()
        .justify_between()
        .gap_3()
        .w_full()
        .pt_1()
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_faint)
                .child(label.to_string()),
        )
        .when(detail.is_some(), |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(detail.unwrap_or_default()),
            )
        })
        .into_any_element()
}

fn status_segments(
    theme: Theme,
    overdue: usize,
    due_today: usize,
    other_open: usize,
    completed: usize,
) -> Vec<(String, usize, Hsla)> {
    vec![
        ("Overdue".to_string(), overdue, theme.danger),
        ("Due today".to_string(), due_today, theme.warning),
        ("Open".to_string(), other_open, theme.accent),
        ("Completed".to_string(), completed, theme.success),
    ]
}

fn status_legend(theme: Theme, segments: &[(String, usize, Hsla)]) -> AnyElement {
    let total: usize = segments.iter().map(|(_, value, _)| *value).sum();
    let mut list = div().flex().flex_col().gap_2().w_full();
    for (label, value, color) in segments {
        let percent = if total > 0 {
            format!("{:.0}%", *value as f32 / total as f32 * 100.0)
        } else {
            "—".to_string()
        };
        list = list.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .w_full()
                .child(div().size(px(9.)).rounded_full().bg(*color).flex_shrink_0())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .text_color(theme.text_dim)
                        .child(label.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(value.to_string()),
                )
                .child(
                    div()
                        .w(px(40.))
                        .flex()
                        .justify_end()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(percent),
                ),
        );
    }
    list.into_any_element()
}

fn status_card(
    theme: Theme,
    title: &str,
    subtitle: &str,
    center_value: String,
    center_label: &'static str,
    segments: &[(String, usize, Hsla)],
    insight: String,
    insight_color: Hsla,
) -> AnyElement {
    let total: usize = segments.iter().map(|(_, value, _)| *value).sum();
    let donut = charts::donut_chart(theme, segments, center_value, center_label, 210.0);
    let right = div()
        .flex()
        .flex_col()
        .gap_4()
        .flex_1()
        .min_w(px(200.))
        .child(status_legend(theme, segments))
        .when(total > 0 && !insight.is_empty(), |this| {
            this.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded_lg()
                    .bg(insight_color.opacity(0.09))
                    .border_1()
                    .border_color(insight_color.opacity(0.20))
                    .px_3()
                    .py_2()
                    .text_xs()
                    .text_color(theme.text_dim)
                    .child(
                        div()
                            .size(px(7.))
                            .rounded_full()
                            .bg(insight_color)
                            .flex_shrink_0(),
                    )
                    .child(insight),
            )
        });
    let body = if total == 0 {
        div()
            .flex()
            .items_center()
            .justify_center()
            .px_4()
            .pb_8()
            .pt_4()
            .w_full()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.text_faint)
                    .child("No tasks match this report yet."),
            )
            .into_any_element()
    } else {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_6()
            .px_4()
            .pt_2()
            .pb_4()
            .w_full()
            .child(donut)
            .child(right)
            .into_any_element()
    };
    charts::card(theme)
        .child(charts::chart_header(theme, title, subtitle, &[]))
        .child(body)
        .into_any_element()
}

// ------------------------------------------------------------------ tables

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
        .border_color(theme.border_soft)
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

fn summary_table(theme: Theme, rows: &[SummaryRow]) -> Div {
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
                .child(text_cell(row.name.clone(), theme))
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

fn history_table(theme: Theme, period: ReportPeriod, points: &[HistoryPoint]) -> Div {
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

fn burndown_table(theme: Theme, period: ReportPeriod, points: &[HistoryPoint]) -> Div {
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
        .child(num_head(theme, "CREATED", 68.0))
        .child(num_head(theme, "DONE", 58.0))
        .child(num_head(theme, "REOPENED", 84.0))
        .child(num_head(theme, "TRASHED", 72.0))
        .child(num_head(theme, "RESTORED", 80.0))
        .child(num_head(theme, "DELETED", 68.0));
    table = table.child(head);
    for point in points {
        table = table.child(
            table_row(theme)
                .child(text_cell(
                    period_label(period, point.start, point.end),
                    theme,
                ))
                .child(num_cell(point.open.to_string(), 58.0, theme.text))
                .child(num_cell(point.created.to_string(), 68.0, theme.text_dim))
                .child(num_cell(point.completed.to_string(), 58.0, theme.success))
                .child(num_cell(point.reopened.to_string(), 84.0, theme.text_dim))
                .child(num_cell(point.trashed.to_string(), 72.0, theme.text_dim))
                .child(num_cell(point.restored.to_string(), 80.0, theme.text_dim))
                .child(num_cell(point.deleted.to_string(), 68.0, theme.text_dim)),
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

// ----------------------------------------------------------- report pages

impl FlowlistApp {
    fn summary_content(
        &self,
        theme: Theme,
        by: SummaryBy,
        filter: &FilterNode,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let db = self.store.db();
        let rows = query::report::summary(db, now(), by, filter, None);
        let open: usize = rows.iter().map(|row| row.open).sum();
        let overdue: usize = rows.iter().map(|row| row.overdue).sum();
        let due_today: usize = rows.iter().map(|row| row.due_today).sum();
        let completed: usize = rows.iter().map(|row| row.completed).sum();
        let other_open = open.saturating_sub(overdue + due_today);
        let total = open + completed;
        let days = db.settings.show_completed_days.max(1);

        let stats = stat_row(
            theme,
            vec![
                charts::stat_card(
                    theme,
                    Icon::ListChecks,
                    theme.accent,
                    "OPEN",
                    open.to_string(),
                    format!(
                        "across {} group{}",
                        rows.len(),
                        if rows.len() == 1 { "" } else { "s" }
                    ),
                ),
                charts::stat_card(
                    theme,
                    Icon::Clock,
                    theme.danger,
                    "OVERDUE",
                    overdue.to_string(),
                    if overdue > 0 {
                        "need attention".to_string()
                    } else {
                        "nothing late".to_string()
                    },
                ),
                charts::stat_card(
                    theme,
                    Icon::Calendar,
                    theme.warning,
                    "DUE TODAY",
                    due_today.to_string(),
                    if due_today > 0 {
                        "on today's list".to_string()
                    } else {
                        "clear today".to_string()
                    },
                ),
                charts::stat_card(
                    theme,
                    Icon::Check,
                    theme.success,
                    "COMPLETED",
                    completed.to_string(),
                    format!("in the last {days} day{}", if days == 1 { "" } else { "s" }),
                ),
            ],
        );

        let segments = status_segments(theme, overdue, due_today, other_open, completed);
        let (insight, insight_color) = if total == 0 {
            (String::new(), theme.text_faint)
        } else if overdue > 0 {
            (
                format!(
                    "{overdue} of {open} open task{} {} overdue.",
                    if open == 1 { "" } else { "s" },
                    if overdue == 1 { "is" } else { "are" }
                ),
                theme.danger,
            )
        } else if due_today > 0 {
            (
                format!("Nothing overdue · {due_today} due today."),
                theme.warning,
            )
        } else {
            (format!("{open} open · nothing overdue."), theme.success)
        };
        let status = status_card(
            theme,
            "Status at a glance",
            "Open work and recently completed tasks",
            open.to_string(),
            "OPEN",
            &segments,
            insight,
            insight_color,
        );

        let workload = self.summary_workload_card(theme, &rows, by, cx);

        let mut content = div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .px_4()
            .pb_6()
            .child(stats)
            .child(status)
            .child(workload)
            .child(section_heading(theme, "DATA TABLE", None))
            .child(summary_table(theme, &rows));
        content = content.flex();
        content.into_any_element()
    }

    fn summary_workload_card(
        &self,
        theme: Theme,
        rows: &[SummaryRow],
        by: SummaryBy,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut ordered: Vec<&SummaryRow> = rows.iter().collect();
        ordered.sort_by(|left, right| {
            (right.open + right.completed)
                .cmp(&(left.open + left.completed))
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        let total_groups = ordered.len();
        ordered.truncate(8);
        let max_total = ordered
            .iter()
            .map(|row| row.open + row.completed)
            .max()
            .unwrap_or(0);
        let subtitle = if total_groups > ordered.len() {
            format!(
                "Top {} of {total_groups} groups by workload · full counts below",
                ordered.len()
            )
        } else {
            format!("Open, due and completed tasks per {}", by.slug())
        };
        let legend = vec![
            ("Open".to_string(), theme.accent),
            ("Due today".to_string(), theme.warning),
            ("Overdue".to_string(), theme.danger),
            ("Completed".to_string(), theme.success),
        ];
        let mut body = div().flex().flex_col().gap_2().px_4().pb_4();
        if ordered.is_empty() {
            body = body.child(
                div()
                    .flex()
                    .justify_center()
                    .py_6()
                    .text_sm()
                    .text_color(theme.text_faint)
                    .child("No tasks match this report."),
            );
        } else {
            let mut header = div()
                .flex()
                .items_center()
                .gap_3()
                .px_1()
                .pb_1()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_faint);
            header = header
                .child(div().w(px(156.)).child(by.label().to_uppercase()))
                .child(div().flex_1())
                .child(div().w(px(44.)).flex().justify_end().child("OPEN"))
                .child(div().w(px(44.)).flex().justify_end().child("DONE"));
            body = body.child(header);
            for (index, row) in ordered.iter().enumerate() {
                let other = row.open.saturating_sub(row.overdue + row.due_today);
                let mut bar = div()
                    .flex()
                    .h(px(12.))
                    .flex_1()
                    .min_w(px(120.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(theme.field);
                if row.completed > 0 {
                    bar = bar.child(
                        div()
                            .h_full()
                            .w(fraction(row.completed, max_total))
                            .bg(theme.success),
                    );
                }
                if other > 0 {
                    bar = bar.child(
                        div()
                            .h_full()
                            .w(fraction(other, max_total))
                            .bg(theme.accent),
                    );
                }
                if row.due_today > 0 {
                    bar = bar.child(
                        div()
                            .h_full()
                            .w(fraction(row.due_today, max_total))
                            .bg(theme.warning),
                    );
                }
                if row.overdue > 0 {
                    bar = bar.child(
                        div()
                            .h_full()
                            .w(fraction(row.overdue, max_total))
                            .bg(theme.danger),
                    );
                }
                let tip = format!(
                    "{} · {} open ({} overdue, {} due today) · {} completed",
                    row.name, row.open, row.overdue, row.due_today, row.completed
                );
                body = body.child(
                    div()
                        .id(sid(format!("summary-workload:{index}")))
                        .flex()
                        .items_center()
                        .gap_3()
                        .min_h(px(30.))
                        .px_1()
                        .rounded_md()
                        .hover(|style| style.bg(theme.hover))
                        .flow_tip(self, cx, theme, tip)
                        .child(
                            div()
                                .w(px(156.))
                                .flex_shrink_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_sm()
                                .text_color(theme.text)
                                .child(row.name.clone()),
                        )
                        .child(bar)
                        .child(
                            div()
                                .w(px(44.))
                                .flex_shrink_0()
                                .flex()
                                .justify_end()
                                .text_sm()
                                .text_color(theme.text_dim)
                                .child(row.open.to_string()),
                        )
                        .child(
                            div()
                                .w(px(44.))
                                .flex_shrink_0()
                                .flex()
                                .justify_end()
                                .text_sm()
                                .text_color(theme.text_faint)
                                .child(row.completed.to_string()),
                        ),
                );
            }
        }
        charts::card(theme)
            .child(charts::chart_header(theme, "Workload", &subtitle, &legend))
            .child(body)
            .into_any_element()
    }

    fn history_content(&self, theme: Theme, by: ReportPeriod, periods: usize) -> AnyElement {
        let db = self.store.db();
        let points = query::report::history(db, self.store.ledger(), now(), by, periods);
        let created: usize = points.iter().map(|point| point.created).sum();
        let completed: usize = points.iter().map(|point| point.completed).sum();
        let reopened: usize = points.iter().map(|point| point.reopened).sum();
        let open_now = points.last().map(|point| point.open).unwrap_or(0);
        let window = period_window(by, periods);

        let stats = stat_row(
            theme,
            vec![
                charts::stat_card(
                    theme,
                    Icon::Plus,
                    theme.accent,
                    "CREATED",
                    created.to_string(),
                    format!("new tasks · {window}"),
                ),
                charts::stat_card(
                    theme,
                    Icon::Check,
                    theme.success,
                    "COMPLETED",
                    completed.to_string(),
                    format!("finished · {window}"),
                ),
                charts::stat_card(
                    theme,
                    Icon::Repeat,
                    theme.warning,
                    "REOPENED",
                    reopened.to_string(),
                    format!("back to open · {window}"),
                ),
                charts::stat_card(
                    theme,
                    Icon::ChartLine,
                    accent_shift(theme, 0.12),
                    "OPEN NOW",
                    open_now.to_string(),
                    "at the latest period".to_string(),
                ),
            ],
        );

        let labels = chart_labels(by, &points);
        let flow_series = vec![
            ChartSeries {
                values: points.iter().map(|point| point.created as f64).collect(),
                color: theme.accent,
                fill: true,
            },
            ChartSeries {
                values: points.iter().map(|point| point.completed as f64).collect(),
                color: theme.success,
                fill: true,
            },
        ];
        let flow = charts::card(theme)
            .child(charts::chart_header(
                theme,
                "Task flow",
                "Created and completed tasks per bucket",
                &[
                    ("Created".to_string(), theme.accent),
                    ("Completed".to_string(), theme.success),
                ],
            ))
            .child(charts::area_chart(
                theme,
                flow_series,
                labels.clone(),
                230.0,
            ));

        let open_color = accent_shift(theme, 0.12);
        let open = charts::card(theme)
            .child(charts::chart_header(
                theme,
                "Open tasks",
                "Remaining open work at the end of each bucket",
                &[("Open".to_string(), open_color)],
            ))
            .child(charts::area_chart(
                theme,
                vec![ChartSeries {
                    values: points.iter().map(|point| point.open as f64).collect(),
                    color: open_color,
                    fill: true,
                }],
                labels,
                175.0,
            ));

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .px_4()
            .pb_6()
            .child(stats)
            .child(flow)
            .child(open)
            .child(section_heading(theme, "DATA TABLE", None))
            .child(history_table(theme, by, &points))
            .into_any_element()
    }

    fn burndown_content(&self, theme: Theme, by: ReportPeriod, periods: usize) -> AnyElement {
        let db = self.store.db();
        let points = query::report::history(db, self.store.ledger(), now(), by, periods);
        let open_now = points.last().map(|point| point.open).unwrap_or(0) as i64;
        let first_open = points.first().map(|point| point.open).unwrap_or(0) as i64;
        let peak = points.iter().map(|point| point.open).max().unwrap_or(0);
        let completed: usize = points.iter().map(|point| point.completed).sum();
        let net = open_now - first_open;
        let window = period_window(by, periods);
        let open_color = accent_shift(theme, 0.12);
        let net_color = if net > 0 {
            theme.danger
        } else if net < 0 {
            theme.success
        } else {
            theme.text_dim
        };

        let stats = stat_row(
            theme,
            vec![
                charts::stat_card(
                    theme,
                    Icon::ChartLine,
                    open_color,
                    "OPEN NOW",
                    open_now.to_string(),
                    "remaining today".to_string(),
                ),
                charts::stat_card(
                    theme,
                    Icon::Flagged,
                    theme.warning,
                    "PEAK",
                    peak.to_string(),
                    format!("highest open · {window}"),
                ),
                charts::stat_card(
                    theme,
                    Icon::ChartLine,
                    net_color,
                    "NET CHANGE",
                    signed(net),
                    format!("from first to latest · {window}"),
                ),
                charts::stat_card(
                    theme,
                    Icon::Check,
                    theme.success,
                    "COMPLETED",
                    completed.to_string(),
                    format!("finished · {window}"),
                ),
            ],
        );

        let labels = chart_labels(by, &points);
        let trend = if net < 0 {
            format!("Down {} over the {window}", net.abs())
        } else if net > 0 {
            format!("Up {net} over the {window}")
        } else {
            format!("Unchanged over the {window}")
        };
        let remaining = charts::card(theme)
            .child(charts::chart_header(
                theme,
                "Remaining work",
                &trend,
                &[("Open tasks".to_string(), open_color)],
            ))
            .child(charts::area_chart(
                theme,
                vec![ChartSeries {
                    values: points.iter().map(|point| point.open as f64).collect(),
                    color: open_color,
                    fill: true,
                }],
                labels.clone(),
                280.0,
            ));

        let throughput = charts::card(theme)
            .child(charts::chart_header(
                theme,
                "Completed each period",
                &format!("Finished tasks per {}", by.slug()),
                &[("Completed".to_string(), theme.success)],
            ))
            .child(charts::bar_chart(
                theme,
                points.iter().map(|point| point.completed as f64).collect(),
                labels,
                theme.success,
                145.0,
            ));

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .px_4()
            .pb_6()
            .child(stats)
            .child(remaining)
            .child(throughput)
            .child(section_heading(theme, "DATA TABLE", None))
            .child(burndown_table(theme, by, &points))
            .into_any_element()
    }

    fn list_content(
        &self,
        theme: Theme,
        groups: &[Group],
        requirements: &BTreeMap<String, f32>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let db = self.store.db();
        let today = local_date(now());
        let tasks: BTreeSet<flowlist_core::ids::TaskId> = groups
            .iter()
            .flat_map(|group| group.rows.iter().map(|row| row.id.clone()))
            .collect();
        let mut open = 0usize;
        let mut overdue = 0usize;
        let mut due_today = 0usize;
        let mut high = 0usize;
        let mut completed = 0usize;
        for id in &tasks {
            let Some(task) = db.tasks.get(id) else {
                continue;
            };
            if task.completed {
                completed += 1;
                continue;
            }
            if task.is_trashed() {
                continue;
            }
            open += 1;
            if task.priority == Some(Priority::High) {
                high += 1;
            }
            if let Some(due) = db.effective_due(id) {
                let date = due.local_date();
                if date < today {
                    overdue += 1;
                } else if date == today {
                    due_today += 1;
                }
            }
        }
        let other_open = open.saturating_sub(overdue + due_today);
        let total = open + completed;

        let stats = stat_row(
            theme,
            vec![
                charts::stat_card(
                    theme,
                    Icon::ListChecks,
                    theme.accent,
                    "OPEN",
                    open.to_string(),
                    "in this report".to_string(),
                ),
                charts::stat_card(
                    theme,
                    Icon::Clock,
                    theme.danger,
                    "OVERDUE",
                    overdue.to_string(),
                    if overdue > 0 {
                        "past due".to_string()
                    } else {
                        "nothing late".to_string()
                    },
                ),
                charts::stat_card(
                    theme,
                    Icon::Calendar,
                    theme.warning,
                    "DUE TODAY",
                    due_today.to_string(),
                    if due_today > 0 {
                        "on today's list".to_string()
                    } else {
                        "clear today".to_string()
                    },
                ),
                charts::stat_card(
                    theme,
                    Icon::Flagged,
                    theme.danger,
                    "HIGH PRIORITY",
                    high.to_string(),
                    "open in this report".to_string(),
                ),
            ],
        );

        let segments = status_segments(theme, overdue, due_today, other_open, completed);
        let (insight, insight_color) = if total == 0 {
            (String::new(), theme.text_faint)
        } else if overdue > 0 {
            (
                format!(
                    "{overdue} of {open} open task{} {} overdue.",
                    if open == 1 { "" } else { "s" },
                    if overdue == 1 { "is" } else { "are" }
                ),
                theme.danger,
            )
        } else if due_today > 0 {
            (
                format!("Nothing overdue · {due_today} due today."),
                theme.warning,
            )
        } else {
            (format!("{open} open · nothing overdue."), theme.success)
        };
        let status = status_card(
            theme,
            "Status at a glance",
            "Tasks matched by this report",
            total.to_string(),
            "TASKS",
            &segments,
            insight,
            insight_color,
        );

        let mut content = div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .px_4()
            .pb_6()
            .child(stats)
            .child(status);
        if groups.len() > 1 {
            content = content.child(self.list_groups_card(theme, groups, cx));
        }
        content = content.child(section_heading(
            theme,
            "TASKS",
            Some(format!(
                "{} task{}",
                tasks.len(),
                if tasks.len() == 1 { "" } else { "s" }
            )),
        ));
        if self.layout == RowLayout::Columns && groups.iter().any(|group| !group.rows.is_empty()) {
            content = content.child(self.render_column_header(requirements, cx));
        }
        content = content.child(self.render_groups(groups, requirements, cx));
        content.into_any_element()
    }

    fn list_groups_card(
        &self,
        theme: Theme,
        groups: &[Group],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut counts: Vec<(String, usize)> = groups
            .iter()
            .map(|group| (group.title.clone(), group.rows.len()))
            .filter(|(_, count)| *count > 0)
            .collect();
        counts.sort_by(|left, right| {
            right
                .1
                .cmp(&left.1)
                .then_with(|| left.0.to_lowercase().cmp(&right.0.to_lowercase()))
        });
        let total_groups = counts.len();
        counts.truncate(8);
        let max = counts.iter().map(|(_, count)| *count).max().unwrap_or(0);
        let subtitle = if total_groups > counts.len() {
            format!("Top {} of {total_groups} groups", counts.len())
        } else {
            format!("Matched tasks in each of {total_groups} groups")
        };
        let mut body = div().flex().flex_col().gap_2().px_4().pb_4();
        for (index, (title, count)) in counts.iter().enumerate() {
            body = body.child(
                div()
                    .id(sid(format!("list-group-bar:{index}")))
                    .flex()
                    .items_center()
                    .gap_3()
                    .min_h(px(30.))
                    .px_1()
                    .rounded_md()
                    .hover(|style| style.bg(theme.hover))
                    .flow_tip(
                        self,
                        cx,
                        theme,
                        format!(
                            "{title} · {count} task{}",
                            if *count == 1 { "" } else { "s" }
                        ),
                    )
                    .child(
                        div()
                            .w(px(180.))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_sm()
                            .text_color(theme.text)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .h(px(12.))
                            .flex_1()
                            .min_w(px(120.))
                            .rounded_full()
                            .overflow_hidden()
                            .bg(theme.field)
                            .child(
                                div()
                                    .h_full()
                                    .w(fraction(*count, max))
                                    .rounded_full()
                                    .bg(theme.accent),
                            ),
                    )
                    .child(
                        div()
                            .w(px(44.))
                            .flex_shrink_0()
                            .flex()
                            .justify_end()
                            .text_sm()
                            .text_color(theme.text_dim)
                            .child(count.to_string()),
                    ),
            );
        }
        charts::card(theme)
            .child(charts::chart_header(
                theme,
                "Tasks by group",
                &subtitle,
                &[],
            ))
            .child(body)
            .into_any_element()
    }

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
                    .child(
                        div()
                            .size(px(32.))
                            .rounded_lg()
                            .bg(theme.accent.opacity(0.14))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icons::icon(icon, 17.0, theme.accent)),
                    )
                    .child(
                        div()
                            .min_w(px(0.))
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

        let mut body = div().flex().flex_col().w_full();
        let is_list = matches!(report.kind, ReportKind::List { .. });
        let empty_list = is_list
            && (groups.is_empty()
                || groups
                    .iter()
                    .all(|group| group.rows.is_empty() && group.projects.is_empty()));
        if empty_list {
            body = body.child(div().px_4().pb_6().w_full().child(self.render_empty(
                "No tasks match this report",
                "Adjust the saved filter with flowlist report edit, or choose another report.",
            )));
        } else {
            body = body.child(match &report.kind {
                ReportKind::Summary { by } => self.summary_content(theme, *by, &report.filter, cx),
                ReportKind::History { by, periods } => self.history_content(theme, *by, *periods),
                ReportKind::Burndown { by, periods } => self.burndown_content(theme, *by, *periods),
                ReportKind::List { .. } => self.list_content(theme, groups, requirements, cx),
            });
        }

        let column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(header)
            .child(self.report_chips(cx));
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
