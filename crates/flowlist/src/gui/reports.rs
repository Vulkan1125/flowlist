//! Read-only report views: built-in summary, history and burndown plus saved
//! report definitions. Reports are evaluated from the same core query helpers
//! as the CLI and MCP tools, then presented as flat, chart-led report pages.

use std::collections::{BTreeMap, BTreeSet};

use gpui::{
    AnyElement, Context, DefiniteLength, Div, Hsla, IntoElement, ParentElement, Styled, div,
    prelude::*, px,
};

use flowlist_core::db::Db;
use flowlist_core::ledger::LedgerEventKind;
use flowlist_core::model::{
    BuiltinPerspective, FilterNode, Priority, ReportDef, ReportKind, ReportPeriod, SummaryBy,
};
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
        ReportKind::History { .. } | ReportKind::Burndown { .. } | ReportKind::Flow { .. } => {
            Icon::ChartLine
        }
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
        ReportKind::Flow { by, periods, .. } => {
            format!(
                "Board WIP aging, cycle time and cumulative flow · {} buckets over the last {periods} periods.",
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

fn format_flow_hours(hours: f64) -> String {
    if hours >= 24.0 {
        format!("{:.1}d", hours / 24.0)
    } else {
        format!("{:.1}h", hours)
    }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        one.to_string()
    } else {
        many.to_string()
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

fn full_period_label(period: ReportPeriod, point: &HistoryPoint) -> String {
    match period {
        ReportPeriod::Day => point.start.format("%d %b %Y").to_string(),
        ReportPeriod::Week => format!(
            "{} – {}",
            point.start.format("%d %b"),
            point.end.format("%d %b %Y")
        ),
        ReportPeriod::Month => point.start.format("%b %Y").to_string(),
        ReportPeriod::Year => point.start.format("%Y").to_string(),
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

fn static_legend(theme: Theme, legend: &[(String, Hsla)]) -> AnyElement {
    let mut row = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap_3()
        .justify_end();
    for (label, color) in legend {
        row = row.child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(div().size(px(8.)).rounded_full().bg(*color))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.text_dim)
                        .child(label.clone()),
                ),
        );
    }
    row.into_any_element()
}

fn report_lead(theme: Theme, text: String) -> AnyElement {
    div()
        .w_full()
        .text_base()
        .line_height(px(23.))
        .text_color(theme.text_dim)
        .child(text)
        .into_any_element()
}

fn report_meta(theme: Theme, text: String) -> AnyElement {
    div()
        .w_full()
        .text_xs()
        .text_color(theme.text_faint)
        .child(text)
        .into_any_element()
}

fn figures_line(theme: Theme, figures: &[(&str, String, Hsla)]) -> AnyElement {
    let mut row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(26.))
        .gap_y(px(6.))
        .w_full()
        .py_3()
        .border_t_1()
        .border_b_1()
        .border_color(theme.border_soft);
    for (label, value, color) in figures {
        row = row.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .h(px(24.))
                .child(
                    div()
                        .text_xs()
                        .line_height(px(16.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text_faint)
                        .child((*label).to_string()),
                )
                .child(
                    div()
                        .text_size(px(20.))
                        .line_height(px(24.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(*color)
                        .child(value.clone()),
                ),
        );
    }
    row.into_any_element()
}

fn figure_panel(
    theme: Theme,
    number: &str,
    title: &str,
    caption: &str,
    right: Option<AnyElement>,
    body: AnyElement,
) -> AnyElement {
    let heading = div()
        .flex()
        .items_start()
        .justify_between()
        .gap_4()
        .px_4()
        .pt_4()
        .pb_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .min_w(px(0.))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.accent)
                        .child(format!("FIGURE {number}")),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(title.to_string()),
                )
                .when(!caption.is_empty(), |this| {
                    this.child(
                        div()
                            .text_xs()
                            .line_height(px(18.))
                            .text_color(theme.text_dim)
                            .child(caption.to_string()),
                    )
                }),
        )
        .when_some(right, |this, right| this.child(right));
    charts::card(theme)
        .child(heading)
        .child(body)
        .into_any_element()
}

fn chart_with_detail(chart: AnyElement, detail: Option<AnyElement>) -> AnyElement {
    let mut column = div().flex().flex_col().w_full().child(chart);
    if let Some(detail) = detail {
        column = column.child(detail);
    }
    column.into_any_element()
}

fn section_heading(theme: Theme, label: &str, detail: Option<String>) -> AnyElement {
    div()
        .flex()
        .items_end()
        .justify_between()
        .gap_3()
        .w_full()
        .pt_2()
        .pb_2()
        .border_b_1()
        .border_color(theme.border_soft)
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.text_dim)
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

// ------------------------------------------------------------------ tables

fn text_head(theme: Theme, label: &str) -> Div {
    div()
        .flex_1()
        .min_w(px(0.))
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
        .min_w(px(0.))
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
    #[allow(clippy::too_many_arguments)]
    fn status_legend(
        &self,
        theme: Theme,
        cx: &mut Context<Self>,
        chart_id: &str,
        panel_key: &str,
        selected: Option<usize>,
        segments: &[(String, usize, Hsla)],
    ) -> AnyElement {
        let total: usize = segments.iter().map(|(_, value, _)| *value).sum();
        let mut list = div().flex().flex_col().gap_1().w_full();
        for (index, (label, value, color)) in segments.iter().enumerate() {
            let percent = if total > 0 {
                format!("{:.0}%", *value as f32 / total as f32 * 100.0)
            } else {
                "—".to_string()
            };
            let is_selected = selected == Some(index);
            let tip = if is_selected {
                format!(
                    "{label} · {value} {} · {percent} of all tasks · click to show all",
                    plural(*value, "task", "tasks")
                )
            } else {
                format!(
                    "{label} · {value} {} · {percent} of all tasks · click to focus",
                    plural(*value, "task", "tasks")
                )
            };
            let click_key = panel_key.to_string();
            list = list.child(
                div()
                    .id(sid(format!("status-legend:{chart_id}:{index}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .when(is_selected, |this| this.bg(theme.selection))
                    .hover(|style| style.bg(theme.hover))
                    .flow_tip(self, cx, theme, tip)
                    .child(
                        div()
                            .size(px(9.))
                            .rounded_full()
                            .bg(if selected.is_some() && !is_selected {
                                color.opacity(0.35)
                            } else {
                                *color
                            })
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_sm()
                            .text_color(if is_selected {
                                theme.text
                            } else if selected.is_some() {
                                theme.text_faint
                            } else {
                                theme.text_dim
                            })
                            .child(label.clone()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(if selected.is_some() && !is_selected {
                                theme.text_faint
                            } else {
                                theme.text
                            })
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
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let pair = (click_key.clone(), index);
                        this.report_donut_selected =
                            if this.report_donut_selected.as_ref() == Some(&pair) {
                                None
                            } else {
                                Some(pair)
                            };
                        cx.notify();
                    })),
            );
        }
        list.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn status_panel(
        &self,
        theme: Theme,
        cx: &mut Context<Self>,
        figure: &str,
        chart_id: &str,
        caption: String,
        center_value: String,
        center_label: &str,
        segments: &[(String, usize, Hsla)],
    ) -> AnyElement {
        let total: usize = segments.iter().map(|(_, value, _)| *value).sum();
        let panel_key = format!("{}:{chart_id}", self.view.key());
        let selected = self
            .report_donut_selected
            .as_ref()
            .filter(|(key, _)| key == &panel_key)
            .map(|(_, index)| *index)
            .filter(|index| *index < segments.len());
        let body =
            if total == 0 {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px_4()
                    .pb_8()
                    .pt_2()
                    .w_full()
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.text_faint)
                            .child("No tasks match this report yet."),
                    )
                    .into_any_element()
            } else {
                let display_segments: Vec<(String, usize, Hsla)> = segments
                    .iter()
                    .enumerate()
                    .map(|(index, (label, value, color))| {
                        let color = if selected.is_some() && selected != Some(index) {
                            color.opacity(0.22)
                        } else {
                            *color
                        };
                        (label.clone(), *value, color)
                    })
                    .collect();
                let (donut_value, donut_label) = match selected {
                    Some(index) => (
                        segments[index].1.to_string(),
                        segments[index].0.to_uppercase(),
                    ),
                    None => (center_value, center_label.to_string()),
                };
                let donut_tip = match selected {
                    Some(index) => format!(
                        "{}: {} {} · click a legend row to show all",
                        segments[index].0,
                        segments[index].1,
                        plural(segments[index].1, "task", "tasks")
                    ),
                    None => {
                        let combined: Vec<String> = segments
                            .iter()
                            .map(|(label, value, _)| format!("{label}: {value}"))
                            .collect();
                        format!(
                            "{} · click a legend row to focus a status",
                            combined.join(" · ")
                        )
                    }
                };
                let donut = div()
                    .id(sid(format!("status-donut:{panel_key}")))
                    .flow_tip(self, cx, theme, donut_tip)
                    .child(charts::donut_chart(
                        theme,
                        &display_segments,
                        donut_value,
                        &donut_label,
                        190.0,
                    ));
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
                    .child(div().flex().flex_col().flex_1().min_w(px(220.)).child(
                        self.status_legend(theme, cx, chart_id, &panel_key, selected, segments),
                    ))
                    .into_any_element()
            };
        figure_panel(theme, figure, "Status mix", &caption, None, body)
    }

    fn summary_group_view(&self, by: SummaryBy, name: &str) -> Option<View> {
        let db = self.store.db();
        match by {
            SummaryBy::Project => {
                if name == "Inbox" {
                    Some(View::Builtin(BuiltinPerspective::Inbox))
                } else {
                    db.projects
                        .values()
                        .find(|project| db.project_path(&project.id) == name)
                        .map(|project| View::Project(project.id.clone()))
                }
            }
            SummaryBy::Folder => db
                .folders
                .values()
                .find(|folder| db.folder_path(&folder.id) == name)
                .map(|folder| View::Folder(folder.id.clone())),
            SummaryBy::Tag => db
                .tags
                .values()
                .find(|tag| db.tag_path(&tag.id) == name)
                .map(|tag| View::Tag(tag.id.clone())),
        }
    }

    fn flow_content(
        &self,
        theme: Theme,
        board: Option<&flowlist_core::ids::BoardId>,
        by: ReportPeriod,
        periods: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let at = now();
        let Some(flow) = query::report::flow_report(
            self.store.db(),
            self.store.ledger(),
            at,
            board,
            by,
            periods,
        ) else {
            return div()
                .px_4()
                .pb_6()
                .w_full()
                .child(self.render_empty(
                    "No boards yet",
                    "Create a board and place cards to see cycle time, WIP aging and cumulative flow.",
                ))
                .into_any_element();
        };
        let total_cards: usize = flow.aging.iter().map(|column| column.count).sum();
        let done_cards: usize = flow
            .aging
            .iter()
            .filter(|column| column.kind == flowlist_core::model::BoardColumnKind::Done)
            .map(|column| column.count)
            .sum();
        let wip_card = flow
            .aging
            .iter()
            .find(|column| {
                column.kind != flowlist_core::model::BoardColumnKind::Done && column.over_wip
            })
            .map(|column| column.name.clone());
        let lead = format!(
            "{} has {} {} in flow ({} in Done) across {} {}. Average cycle time is {}.",
            flow.name,
            total_cards,
            plural(total_cards, "card", "cards"),
            done_cards,
            flow.columns.len(),
            plural(flow.columns.len(), "column", "columns"),
            flow.cycle
                .avg_hours
                .map(format_flow_hours)
                .unwrap_or_else(|| "—".to_string()),
        );
        let meta = format!(
            "Board flow · last {periods} {} {} · ledger board moves",
            by.slug(),
            plural(periods, "bucket", "buckets")
        );
        let figures = figures_line(
            theme,
            &[
                ("IN FLOW", total_cards.to_string(), theme.accent),
                (
                    "AVG CYCLE",
                    flow.cycle
                        .avg_hours
                        .map(format_flow_hours)
                        .unwrap_or_else(|| "—".to_string()),
                    theme.success,
                ),
                (
                    "MEDIAN",
                    flow.cycle
                        .median_hours
                        .map(format_flow_hours)
                        .unwrap_or_else(|| "—".to_string()),
                    accent_shift(theme, 0.12),
                ),
                (
                    "P90",
                    flow.cycle
                        .p90_hours
                        .map(format_flow_hours)
                        .unwrap_or_else(|| "—".to_string()),
                    theme.warning,
                ),
            ],
        );
        let mut aging_panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.raised);
        aging_panel = aging_panel.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child("WIP aging"),
                )
                .when_some(wip_card, |this, column| {
                    this.child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.danger)
                            .child(format!("Over WIP: {column}")),
                    )
                }),
        );
        for column in &flow.aging {
            let limit = column
                .wip_limit
                .map(|limit| format!(" / {limit}"))
                .unwrap_or_default();
            let ages = match (column.avg_age_hours, column.oldest_age_hours) {
                (Some(avg), Some(oldest)) => format!(
                    " · avg {} · oldest {}",
                    format_flow_hours(avg),
                    format_flow_hours(oldest)
                ),
                _ => String::new(),
            };
            let mut column_block = div()
                .flex()
                .flex_col()
                .gap_1()
                .py_1()
                .border_t_1()
                .border_color(theme.border_soft)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.text)
                                .child(format!("{}{limit} · {}", column.name, column.count)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if column.over_wip {
                                    theme.danger
                                } else {
                                    theme.text_faint
                                })
                                .child(ages),
                        ),
                );
            if column.cards.is_empty() {
                column_block = column_block.child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child("No cards"),
                );
            } else {
                for card in column.cards.iter().take(6) {
                    column_block = column_block.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .text_xs()
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_color(theme.text_dim)
                                    .child(card.title.clone()),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_color(theme.text_faint)
                                    .child(format_flow_hours(card.age_hours)),
                            ),
                    );
                }
                if column.cards.len() > 6 {
                    column_block = column_block.child(
                        div()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child(format!("+{} more", column.cards.len() - 6)),
                    );
                }
            }
            aging_panel = aging_panel.child(column_block);
        }
        let mut cycle_panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.raised)
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(format!(
                        "Cycle time · {} completed {}",
                        flow.cycle.count,
                        plural(flow.cycle.count, "card", "cards")
                    )),
            );
        if flow.cycle.completed.is_empty() {
            cycle_panel = cycle_panel.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("Move cards into a Done column to measure cycle time."),
            );
        } else {
            for item in flow.cycle.completed.iter().take(8) {
                cycle_panel = cycle_panel.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .py_0p5()
                        .border_t_1()
                        .border_color(theme.border_soft)
                        .text_xs()
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_color(theme.text_dim)
                                .child(item.title.clone()),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_color(theme.text_faint)
                                .child(format_flow_hours(item.cycle_hours)),
                        ),
                );
            }
            if flow.cycle.completed.len() > 8 {
                cycle_panel = cycle_panel.child(
                    div()
                        .text_xs()
                        .text_color(theme.text_faint)
                        .child(format!("+{} more", flow.cycle.completed.len() - 8)),
                );
            }
        }
        let mut cumulative_panel = div()
            .flex()
            .flex_col()
            .gap_1()
            .w_full()
            .p_3()
            .rounded_lg()
            .border_1()
            .border_color(theme.border_soft)
            .bg(theme.raised)
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child("Cumulative flow"),
            );
        let mut header = div()
            .flex()
            .items_center()
            .gap_2()
            .pt_1()
            .border_t_1()
            .border_color(theme.border_soft);
        header = header.child(
            div()
                .w(px(160.))
                .flex_shrink_0()
                .text_xs()
                .text_color(theme.text_faint)
                .child("Period"),
        );
        for column in &flow.columns {
            header = header.child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_right()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child(column.name.clone()),
            );
        }
        header = header.child(
            div()
                .w(px(48.))
                .flex_shrink_0()
                .text_right()
                .text_xs()
                .text_color(theme.text_faint)
                .child("Total"),
        );
        cumulative_panel = cumulative_panel.child(header);
        for point in &flow.cumulative {
            let label = period_label(by, point.start, point.end);
            let mut row = div().flex().items_center().gap_2().py_0p5();
            row = row.child(
                div()
                    .w(px(160.))
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(theme.text_dim)
                    .child(label),
            );
            for count in &point.counts {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_right()
                        .text_xs()
                        .text_color(theme.text)
                        .child(count.to_string()),
                );
            }
            row = row.child(
                div()
                    .w(px(48.))
                    .flex_shrink_0()
                    .text_right()
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.accent)
                    .child(point.total.to_string()),
            );
            cumulative_panel = cumulative_panel.child(row);
        }
        let aging_key = Some(format!("flow-aging:{}", flow.board));
        let _ = aging_key;
        let mut content = div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .px_4()
            .pb_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(report_lead(theme, lead))
                    .child(report_meta(theme, meta))
                    .child(figures),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .w_full()
                    .child(div().flex_1().min_w(px(320.)).child(aging_panel))
                    .child(div().flex_1().min_w(px(320.)).child(cycle_panel)),
            )
            .child(cumulative_panel);
        let _ = cx;
        content.into_any_element()
    }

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
        let group_word = match by {
            SummaryBy::Project => plural(rows.len(), "project", "projects"),
            SummaryBy::Folder => plural(rows.len(), "folder", "folders"),
            SummaryBy::Tag => plural(rows.len(), "tag", "tags"),
        };
        let lead = if total == 0 {
            "No tasks match this report yet.".to_string()
        } else {
            format!(
                "{} open {} across {} {}. {} overdue, {} due today, and {} completed in the last {} {}.",
                open,
                plural(open, "task", "tasks"),
                rows.len(),
                group_word,
                overdue,
                due_today,
                completed,
                days,
                plural(days as usize, "day", "days")
            )
        };
        let meta = format!(
            "Grouped by {} · completed window: last {} {}",
            by.slug(),
            days,
            plural(days as usize, "day", "days")
        );
        let figures = figures_line(
            theme,
            &[
                ("OPEN", open.to_string(), theme.accent),
                ("OVERDUE", overdue.to_string(), theme.danger),
                ("DUE TODAY", due_today.to_string(), theme.warning),
                ("COMPLETED", completed.to_string(), theme.success),
            ],
        );
        let (insight, insight_color) = if total == 0 {
            (String::new(), theme.text_faint)
        } else if overdue > 0 {
            (
                format!(
                    "{overdue} of {open} open {} {} overdue.",
                    plural(open, "task", "tasks"),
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
        let segments = status_segments(theme, overdue, due_today, other_open, completed);
        let status = self.status_panel(
            theme,
            cx,
            "1",
            "summary-status",
            insight.clone(),
            open.to_string(),
            "OPEN",
            &segments,
        );
        let _ = insight_color;
        let workload = self.summary_workload_panel(theme, &rows, by, cx);

        let mut content = div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .px_4()
            .pb_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(report_lead(theme, lead))
                    .child(report_meta(theme, meta))
                    .child(figures),
            )
            .child(status)
            .child(workload)
            .child(section_heading(
                theme,
                "DATA TABLE",
                Some(format!(
                    "{} {} · full counts",
                    rows.len(),
                    plural(rows.len(), "group", "groups")
                )),
            ))
            .child(summary_table(theme, &rows));
        content = content.flex();
        content.into_any_element()
    }

    fn summary_workload_panel(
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
                "Top {} of {total_groups} groups by workload · full counts in the table below",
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
                let target = self.summary_group_view(by, &row.name);
                let tip = format!(
                    "{} · {} open ({} overdue, {} due today) · {} completed{}",
                    row.name,
                    row.open,
                    row.overdue,
                    row.due_today,
                    row.completed,
                    if target.is_some() {
                        " · click to open"
                    } else {
                        ""
                    }
                );
                let mut row_div = div()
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
                    );
                if let Some(view) = target {
                    row_div = row_div.cursor_pointer().on_click(
                        cx.listener(move |this, _, _, cx| this.open_view(view.clone(), cx)),
                    );
                }
                body = body.child(row_div);
            }
        }
        figure_panel(
            theme,
            "2",
            "Workload",
            &subtitle,
            Some(static_legend(theme, &legend)),
            body.into_any_element(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn series_legend(
        &self,
        theme: Theme,
        cx: &mut Context<Self>,
        items: Vec<(&'static str, Hsla, bool, String, String)>,
    ) -> AnyElement {
        let mut row = div().flex().items_center().gap_1().justify_end();
        for (label, color, shown, self_key, other_key) in items {
            let tip = if shown {
                format!("Hide {label} from this chart")
            } else {
                format!("Show {label} on this chart")
            };
            let self_for_click = self_key.clone();
            let other_for_click = other_key.clone();
            row = row.child(
                div()
                    .id(sid(format!("chart-legend:{self_key}")))
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .when(!shown, |this| this.opacity(0.45))
                    .hover(|style| style.bg(theme.hover))
                    .flow_tip(self, cx, theme, tip)
                    .child(div().size(px(8.)).rounded_full().bg(color))
                    .child(div().text_xs().text_color(theme.text_dim).child(label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.report_hidden_series.contains(&self_for_click) {
                            this.report_hidden_series.remove(&self_for_click);
                        } else if !this.report_hidden_series.contains(&other_for_click) {
                            this.report_hidden_series.insert(self_for_click.clone());
                        }
                        cx.notify();
                    })),
            );
        }
        row.into_any_element()
    }

    fn selected_bucket(&self, selection_key: &str, len: usize) -> Option<usize> {
        self.report_bucket_selected
            .as_ref()
            .filter(|(key, index)| key == selection_key && *index < len)
            .map(|(_, index)| *index)
    }

    #[allow(clippy::too_many_arguments)]
    fn bucket_detail_panel(
        &self,
        theme: Theme,
        cx: &mut Context<Self>,
        selection_key: &str,
        period: ReportPeriod,
        points: &[HistoryPoint],
        selected: Option<usize>,
    ) -> Option<AnyElement> {
        let index = selected?;
        let point = points.get(index)?;
        let db = self.store.db();
        let start = point.start;
        let end = point.end;
        let mut events: Vec<_> = self
            .store
            .ledger()
            .events
            .iter()
            .filter(|event| {
                let date = flowlist_core::time::local_date(event.at);
                date >= start && date <= end
            })
            .collect();
        events.sort_by(|left, right| {
            left.at
                .cmp(&right.at)
                .then_with(|| left.revision.cmp(&right.revision))
        });
        let total_events = events.len();
        let label = full_period_label(period, point);
        let clear_key = selection_key.to_string();
        let mut counts = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(16.))
            .gap_y(px(4.));
        for (name, value, color) in [
            ("Created", point.created, theme.accent),
            ("Completed", point.completed, theme.success),
            ("Reopened", point.reopened, theme.warning),
            ("Trashed", point.trashed, theme.text_dim),
            ("Restored", point.restored, theme.text_dim),
            ("Deleted", point.deleted, theme.danger),
            ("Open at end", point.open, accent_shift(theme, 0.12)),
        ] {
            counts = counts.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().text_xs().text_color(theme.text_faint).child(name))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(color)
                            .child(value.to_string()),
                    ),
            );
        }
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .border_t_1()
            .border_color(theme.border_soft)
            .px_4()
            .pt_3()
            .pb_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.accent)
                            .child(format!("SELECTED PERIOD · {label}")),
                    )
                    .child(
                        div()
                            .id(sid(format!("clear-bucket:{selection_key}")))
                            .cursor_pointer()
                            .rounded_md()
                            .px_1()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .hover(|style| style.bg(theme.hover).text_color(theme.text))
                            .child("Clear")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.report_bucket_selected = None;
                                cx.notify();
                            })),
                    ),
            )
            .child(counts);
        if events.is_empty() {
            panel = panel.child(
                div()
                    .text_xs()
                    .text_color(theme.text_faint)
                    .child("No ledger events fall in this period."),
            );
        } else {
            let mut list = div().flex().flex_col().gap_0p5().w_full();
            for (event_index, event) in events.iter().take(12).enumerate() {
                let existing = db.tasks.get(&event.task);
                let title = existing
                    .map(|task| task.title.clone())
                    .unwrap_or_else(|| format!("Deleted task {}", event.task.short()));
                let color = match event.kind {
                    LedgerEventKind::Created => theme.accent,
                    LedgerEventKind::Completed => theme.success,
                    LedgerEventKind::Reopened => theme.warning,
                    LedgerEventKind::Trashed | LedgerEventKind::Deleted => theme.danger,
                    LedgerEventKind::Restored => accent_shift(theme, 0.12),
                    LedgerEventKind::Started => theme.accent,
                    LedgerEventKind::Stopped => theme.text_dim,
                    LedgerEventKind::BoardMoved => accent_shift(theme, 0.12),
                };
                let when = event
                    .at
                    .with_timezone(&chrono::Local)
                    .format("%d %b, %H:%M")
                    .to_string();
                let mut row = div()
                    .id(sid(format!("bucket-event:{selection_key}:{event_index}")))
                    .flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .px_1()
                    .py_0p5()
                    .rounded_md()
                    .child(
                        div()
                            .w(px(64.))
                            .flex_shrink_0()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(color)
                            .child(event.kind.slug().to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_xs()
                            .text_color(if existing.is_some() {
                                theme.text_dim
                            } else {
                                theme.text_faint
                            })
                            .child(title),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(theme.text_faint)
                            .child(when),
                    );
                if existing.is_some() {
                    let task_id = event.task.clone();
                    row = row
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.hover))
                        .flow_tip(self, cx, theme, "Open task")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.reveal_task(task_id.clone(), cx);
                        }));
                }
                list = list.child(row);
            }
            if total_events > 12 {
                list = list.child(div().text_xs().text_color(theme.text_faint).child(format!(
                    "+{} more {}",
                    total_events - 12,
                    plural(total_events - 12, "event", "events")
                )));
            }
            panel = panel.child(list);
        }
        Some(panel.into_any_element())
    }

    fn history_content(
        &self,
        theme: Theme,
        by: ReportPeriod,
        periods: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let db = self.store.db();
        let points = query::report::history(db, self.store.ledger(), now(), by, periods);
        let created: usize = points.iter().map(|point| point.created).sum();
        let completed: usize = points.iter().map(|point| point.completed).sum();
        let reopened: usize = points.iter().map(|point| point.reopened).sum();
        let open_now = points.last().map(|point| point.open).unwrap_or(0);
        let window = period_window(by, periods);
        let lead = format!(
            "Over the {window}, {created} {} created and {completed} completed; {reopened} reopened. {open_now} {} remain open at the end of the latest period.",
            plural(created, "task was", "tasks were"),
            plural(open_now, "task", "tasks"),
        );
        let meta = match (points.first(), points.last()) {
            (Some(first), Some(last)) => format!(
                "{} – {} · {} {}",
                first.start.format("%d %b %Y"),
                last.end.format("%d %b %Y"),
                points.len(),
                plural(points.len(), "bucket", "buckets")
            ),
            _ => format!("{} · {} periods", by.slug(), periods),
        };
        let figures = figures_line(
            theme,
            &[
                ("CREATED", created.to_string(), theme.accent),
                ("COMPLETED", completed.to_string(), theme.success),
                ("REOPENED", reopened.to_string(), theme.warning),
                ("OPEN NOW", open_now.to_string(), accent_shift(theme, 0.12)),
            ],
        );
        let view_key = self.view.key();
        let created_key = format!("{view_key}:created");
        let completed_key = format!("{view_key}:completed");
        let created_shown = !self.report_hidden_series.contains(&created_key);
        let completed_shown = !self.report_hidden_series.contains(&completed_key);
        let legend = self.series_legend(
            theme,
            cx,
            vec![
                (
                    "Created",
                    theme.accent,
                    created_shown,
                    created_key.clone(),
                    completed_key.clone(),
                ),
                (
                    "Completed",
                    theme.success,
                    completed_shown,
                    completed_key.clone(),
                    created_key.clone(),
                ),
            ],
        );
        let labels = chart_labels(by, &points);
        let flow_tooltips: Vec<String> = points
            .iter()
            .map(|point| {
                let mut parts = vec![full_period_label(by, point)];
                if created_shown {
                    parts.push(format!("Created {}", point.created));
                }
                if completed_shown {
                    parts.push(format!("Completed {}", point.completed));
                }
                parts.join(" · ")
            })
            .collect();
        let mut flow_series = Vec::new();
        if created_shown {
            flow_series.push(ChartSeries {
                values: points.iter().map(|point| point.created as f64).collect(),
                color: theme.accent,
                fill: true,
            });
        }
        if completed_shown {
            flow_series.push(ChartSeries {
                values: points.iter().map(|point| point.completed as f64).collect(),
                color: theme.success,
                fill: true,
            });
        }
        let flow_key = format!("{}:flow", self.view.key());
        let flow_selected = self.selected_bucket(&flow_key, points.len());
        let flow_body = charts::area_chart(
            self,
            cx,
            "history-flow",
            &flow_key,
            flow_selected,
            theme,
            flow_series,
            labels.clone(),
            flow_tooltips,
            230.0,
        );
        let flow_detail =
            self.bucket_detail_panel(theme, cx, &flow_key, by, &points, flow_selected);
        let flow = figure_panel(
            theme,
            "1",
            "Task flow",
            &format!(
                "Created and completed tasks per {}. Hover or click a point for details.",
                by.slug()
            ),
            Some(legend),
            chart_with_detail(flow_body, flow_detail),
        );

        let open_color = accent_shift(theme, 0.12);
        let open_tooltips: Vec<String> = points
            .iter()
            .map(|point| {
                format!(
                    "{} · {} open · {} created · {} completed",
                    full_period_label(by, point),
                    point.open,
                    point.created,
                    point.completed
                )
            })
            .collect();
        let open_key = format!("{}:open", self.view.key());
        let open_selected = self.selected_bucket(&open_key, points.len());
        let open_body = charts::area_chart(
            self,
            cx,
            "history-open",
            &open_key,
            open_selected,
            theme,
            vec![ChartSeries {
                values: points.iter().map(|point| point.open as f64).collect(),
                color: open_color,
                fill: true,
            }],
            labels,
            open_tooltips,
            175.0,
        );
        let open_detail =
            self.bucket_detail_panel(theme, cx, &open_key, by, &points, open_selected);
        let open = figure_panel(
            theme,
            "2",
            "Open tasks",
            "Remaining open work at the end of each bucket. Hover or click a point for details.",
            Some(static_legend(theme, &[("Open".to_string(), open_color)])),
            chart_with_detail(open_body, open_detail),
        );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .px_4()
            .pb_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(report_lead(theme, lead))
                    .child(report_meta(theme, meta))
                    .child(figures),
            )
            .child(flow)
            .child(open)
            .child(section_heading(
                theme,
                "DATA TABLE",
                Some(format!(
                    "{} {} · full counts",
                    points.len(),
                    plural(points.len(), "bucket", "buckets")
                )),
            ))
            .child(history_table(theme, by, &points))
            .into_any_element()
    }

    fn burndown_content(
        &self,
        theme: Theme,
        by: ReportPeriod,
        periods: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        let trend = if net < 0 {
            format!("Open work fell {} over the {window}.", net.abs())
        } else if net > 0 {
            format!("Open work rose {net} over the {window}.")
        } else {
            format!("Open work was unchanged over the {window}.")
        };
        let lead = format!(
            "{} Open work went from {first_open} to {open_now}, peaking at {peak}. {completed} {} completed during the period.",
            trend,
            plural(completed, "task was", "tasks were")
        );
        let meta = match (points.first(), points.last()) {
            (Some(first), Some(last)) => format!(
                "{} – {} · {} {}",
                first.start.format("%d %b %Y"),
                last.end.format("%d %b %Y"),
                points.len(),
                plural(points.len(), "bucket", "buckets")
            ),
            _ => format!("{} · {} periods", by.slug(), periods),
        };
        let figures = figures_line(
            theme,
            &[
                ("OPEN NOW", open_now.to_string(), open_color),
                ("PEAK", peak.to_string(), theme.warning),
                ("NET CHANGE", signed(net), net_color),
                ("COMPLETED", completed.to_string(), theme.success),
            ],
        );
        let labels = chart_labels(by, &points);
        let remaining_tooltips: Vec<String> = points
            .iter()
            .map(|point| {
                format!(
                    "{} · {} open · {} created · {} completed",
                    full_period_label(by, point),
                    point.open,
                    point.created,
                    point.completed
                )
            })
            .collect();
        let remaining_key = format!("{}:remaining", self.view.key());
        let remaining_selected = self.selected_bucket(&remaining_key, points.len());
        let remaining_body = charts::area_chart(
            self,
            cx,
            "burndown-remaining",
            &remaining_key,
            remaining_selected,
            theme,
            vec![ChartSeries {
                values: points.iter().map(|point| point.open as f64).collect(),
                color: open_color,
                fill: true,
            }],
            labels.clone(),
            remaining_tooltips,
            260.0,
        );
        let remaining_detail =
            self.bucket_detail_panel(theme, cx, &remaining_key, by, &points, remaining_selected);
        let remaining = figure_panel(
            theme,
            "1",
            "Remaining work",
            &format!(
                "Open tasks at the end of each {}. Hover or click a point for details.",
                by.slug()
            ),
            Some(static_legend(
                theme,
                &[("Open tasks".to_string(), open_color)],
            )),
            chart_with_detail(remaining_body, remaining_detail),
        );
        let completed_tooltips: Vec<String> = points
            .iter()
            .map(|point| {
                format!(
                    "{} · {} completed · {} created",
                    full_period_label(by, point),
                    point.completed,
                    point.created
                )
            })
            .collect();
        let completed_key = format!("{}:completed", self.view.key());
        let completed_selected = self.selected_bucket(&completed_key, points.len());
        let completed_body = charts::bar_chart(
            self,
            cx,
            "burndown-completed",
            &completed_key,
            completed_selected,
            theme,
            points.iter().map(|point| point.completed as f64).collect(),
            labels,
            completed_tooltips,
            theme.success,
            145.0,
        );
        let completed_detail =
            self.bucket_detail_panel(theme, cx, &completed_key, by, &points, completed_selected);
        let throughput_caption = match points
            .iter()
            .max_by_key(|point| point.completed)
            .filter(|point| point.completed > 0)
        {
            Some(best) => format!(
                "{} completed in total. Busiest {}: {} ({}).",
                completed,
                by.slug(),
                full_period_label(by, best),
                best.completed
            ),
            None => format!("No tasks were completed in the {window}."),
        };
        let throughput = figure_panel(
            theme,
            "2",
            "Completed each period",
            &throughput_caption,
            Some(static_legend(
                theme,
                &[("Completed".to_string(), theme.success)],
            )),
            chart_with_detail(completed_body, completed_detail),
        );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .px_4()
            .pb_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(report_lead(theme, lead))
                    .child(report_meta(theme, meta))
                    .child(figures),
            )
            .child(remaining)
            .child(throughput)
            .child(section_heading(
                theme,
                "DATA TABLE",
                Some(format!(
                    "{} {} · full counts",
                    points.len(),
                    plural(points.len(), "bucket", "buckets")
                )),
            ))
            .child(burndown_table(theme, by, &points))
            .into_any_element()
    }

    fn list_content(
        &self,
        theme: Theme,
        groups: &[Group],
        requirements: &BTreeMap<String, f32>,
        meta: String,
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
        let lead = if total == 0 {
            "No tasks match this report.".to_string()
        } else {
            format!(
                "{} {} match this report. {} open, {} overdue, {} due today, and {} high priority{}.",
                tasks.len(),
                plural(tasks.len(), "task", "tasks"),
                open,
                overdue,
                due_today,
                high,
                if completed > 0 {
                    format!(", with {completed} completed included")
                } else {
                    String::new()
                }
            )
        };
        let figures = figures_line(
            theme,
            &[
                ("OPEN", open.to_string(), theme.accent),
                ("OVERDUE", overdue.to_string(), theme.danger),
                ("DUE TODAY", due_today.to_string(), theme.warning),
                ("HIGH PRIORITY", high.to_string(), theme.danger),
            ],
        );
        let (insight, _) = if total == 0 {
            (String::new(), theme.text_faint)
        } else if overdue > 0 {
            (
                format!(
                    "{overdue} of {open} open {} {} overdue.",
                    plural(open, "task", "tasks"),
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
        let segments = status_segments(theme, overdue, due_today, other_open, completed);
        let status = self.status_panel(
            theme,
            cx,
            "1",
            "list-status",
            insight,
            total.to_string(),
            "TASKS",
            &segments,
        );

        let mut content = div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .px_4()
            .pb_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(report_lead(theme, lead))
                    .child(report_meta(theme, meta))
                    .child(figures),
            )
            .child(status);
        if groups.len() > 1 {
            content = content.child(self.list_groups_panel(theme, groups, cx));
        }
        content = content.child(section_heading(
            theme,
            "TASKS",
            Some(format!(
                "{} {}",
                tasks.len(),
                plural(tasks.len(), "task", "tasks")
            )),
        ));
        if self.layout == RowLayout::Columns && groups.iter().any(|group| !group.rows.is_empty()) {
            content = content.child(self.render_column_header(requirements, cx));
        }
        content = content.child(self.render_groups(groups, requirements, cx));
        content.into_any_element()
    }

    fn list_groups_panel(
        &self,
        theme: Theme,
        groups: &[Group],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut counts: Vec<(String, String, usize)> = groups
            .iter()
            .map(|group| (group.title.clone(), group.key.clone(), group.rows.len()))
            .filter(|(_, _, count)| *count > 0)
            .collect();
        counts.sort_by(|left, right| {
            right
                .2
                .cmp(&left.2)
                .then_with(|| left.0.to_lowercase().cmp(&right.0.to_lowercase()))
        });
        let total_groups = counts.len();
        counts.truncate(8);
        let max = counts.iter().map(|(_, _, count)| *count).max().unwrap_or(0);
        let caption = if total_groups > counts.len() {
            format!(
                "Top {} of {total_groups} groups. Hover a bar for counts; click to open a group.",
                counts.len()
            )
        } else {
            format!(
                "Matched tasks in each of {total_groups} {}.",
                plural(total_groups, "group", "groups")
            )
        };
        let mut body = div().flex().flex_col().gap_2().px_4().pb_4();
        for (index, (title, key, count)) in counts.iter().enumerate() {
            let target = View::from_key(self.store.db(), key);
            let tip = format!(
                "{title} · {count} {}{}",
                plural(*count, "task", "tasks"),
                if target.is_some() {
                    " · click to open"
                } else {
                    ""
                }
            );
            let mut row = div()
                .id(sid(format!("list-group-bar:{index}")))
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
                );
            if let Some(view) = target {
                row = row
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_view(view.clone(), cx);
                    }));
            }
            body = body.child(row);
        }
        figure_panel(
            theme,
            if groups.len() > 1 { "2" } else { "1" },
            "Tasks by group",
            &caption,
            None,
            body.into_any_element(),
        )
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
                    .child(icons::icon(icon, 20.0, theme.accent))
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
                    ),
            )
            .when(!report.description.trim().is_empty(), |this| {
                this.child(
                    div()
                        .text_sm()
                        .text_color(theme.text_dim)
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
                ReportKind::History { by, periods } => {
                    self.history_content(theme, *by, *periods, cx)
                }
                ReportKind::Burndown { by, periods } => {
                    self.burndown_content(theme, *by, *periods, cx)
                }
                ReportKind::Flow { board, by, periods } => {
                    self.flow_content(theme, board.as_ref(), *by, *periods, cx)
                }
                ReportKind::List {
                    group_by,
                    sort,
                    show_completed,
                    ..
                } => {
                    let mut meta =
                        format!("Grouped by {} · sorted by {}", group_by.slug(), sort.slug());
                    if *show_completed {
                        meta.push_str(" · includes completed");
                    }
                    self.list_content(theme, groups, requirements, meta, cx)
                }
            });
        }

        let full_width = is_list && self.layout == RowLayout::Columns;
        let mut header_doc = div()
            .flex()
            .flex_col()
            .w_full()
            .child(header)
            .child(self.report_chips(cx));
        if !full_width {
            header_doc = header_doc.max_w(px(1160.));
        }
        let mut body_doc = div().flex().flex_col().w_full().child(body);
        if !full_width {
            body_doc = body_doc.max_w(px(1160.));
        }
        let scrolled = div()
            .id("report-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(div().flex().justify_center().w_full().child(body_doc));
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(div().flex().justify_center().w_full().child(header_doc))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .child(scrolled)
                    .child(self.content_scrollbar(theme, cx)),
            )
            .into_any_element()
    }
}
