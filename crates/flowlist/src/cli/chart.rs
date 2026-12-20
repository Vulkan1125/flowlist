//! Terminal charts for the history and burndown reports.
//!
//! Both charts use the same small plotting grid: a rounded integer y-axis,
//! one row per scaled count, real period labels, a legend and generous
//! whitespace. Colour is optional; when colour is off (or ASCII is requested)
//! each series still has its own glyph pattern, so a piped report stays
//! readable.

use chrono::{Datelike, Duration, NaiveDate};
use flowlist_core::query::report::{BurndownPoint, HistoryPoint, ReportPeriod};

use super::{Paint, locale_is_utf8, table_width};

trait PeriodPoint {
    fn start(&self) -> NaiveDate;
    fn end(&self) -> NaiveDate;
}

impl PeriodPoint for HistoryPoint {
    fn start(&self) -> NaiveDate {
        self.start
    }
    fn end(&self) -> NaiveDate {
        self.end
    }
}

impl PeriodPoint for BurndownPoint {
    fn start(&self) -> NaiveDate {
        self.start
    }
    fn end(&self) -> NaiveDate {
        self.end
    }
}

fn period_title(period: ReportPeriod) -> &'static str {
    match period {
        ReportPeriod::Day => "Daily",
        ReportPeriod::Week => "Weekly",
        ReportPeriod::Month => "Monthly",
        ReportPeriod::Year => "Annual",
    }
}

/// Round an axis ceiling the way Taskwarrior's text charts do: small counts
/// round to 2, then 10, then 20, then 10% steps of the next magnitude.
fn nice_axis_max(max: usize) -> usize {
    if max == 0 {
        return 2;
    }
    if max < 20 {
        return ((max + 1) / 2) * 2;
    }
    if max < 50 {
        return ((max + 9) / 10) * 10;
    }
    if max < 100 {
        return ((max + 19) / 20) * 20;
    }
    let magnitude = 10f64.powf((max as f64).log10().floor()) as usize;
    let step = (magnitude / 10).max(1);
    ((max + step - 1) / step) * step
}

/// Keep the plot proportionate to its width and leave room for the header,
/// labels and footer inside the terminal.
fn plot_height(bars: usize) -> usize {
    let desired = match bars {
        0..=4 => 6,
        5..=10 => 8,
        11..=16 => 10,
        _ => 12,
    };
    let available = terminal_size::terminal_size()
        .map(|(_, height)| (height.0 as usize).saturating_sub(12))
        .unwrap_or(24);
    desired.min(available.max(5)).max(5)
}

/// Column pitch for the bars: wider when there are only a few periods so the
/// chart uses its available width instead of hugging the y-axis.
fn slot_width(available: usize, bars: usize) -> usize {
    if bars == 0 {
        return 3;
    }
    (available / bars).clamp(3, 7)
}

fn scaled_rows(value: usize, top: usize, height: usize) -> usize {
    if value == 0 {
        return 0;
    }
    ((value * height + top / 2) / top).clamp(1, height)
}

fn minor_label(period: ReportPeriod, date: NaiveDate) -> String {
    match period {
        ReportPeriod::Day => format!("{:02}", date.day()),
        ReportPeriod::Week => format!("{:02}", date.iso_week().week()),
        ReportPeriod::Month => format!("{:02}", date.month()),
        ReportPeriod::Year => format!("{:02}", date.year().rem_euclid(100)),
    }
}

fn major_label(
    period: ReportPeriod,
    date: NaiveDate,
    previous: Option<NaiveDate>,
) -> Option<String> {
    match period {
        ReportPeriod::Day => {
            if previous
                .is_none_or(|prev| prev.month() != date.month() || prev.year() != date.year())
            {
                Some(date.format("%b").to_string())
            } else {
                None
            }
        }
        ReportPeriod::Week | ReportPeriod::Month => {
            if previous.is_none_or(|prev| prev.year() != date.year()) {
                Some(date.year().to_string())
            } else {
                None
            }
        }
        ReportPeriod::Year => None,
    }
}

fn write_label(line: &mut [char], column: usize, label: &str) {
    for (offset, ch) in label.chars().enumerate() {
        if let Some(cell) = line.get_mut(column + offset) {
            *cell = ch;
        }
    }
}

fn axis_label_lines(
    paint: &Paint,
    period: ReportPeriod,
    points: &[impl PeriodPoint],
    axis_width: usize,
    grid_width: usize,
    slot: usize,
) -> Vec<String> {
    let margin = " ".repeat(2 + axis_width + 3);
    let mut minor = vec![' '; grid_width];
    let mut major = vec![' '; grid_width];
    let mut previous = None;
    for (index, point) in points.iter().enumerate() {
        let column = index * slot;
        write_label(&mut minor, column, &minor_label(period, point.start()));
        if let Some(label) = major_label(period, point.start(), previous) {
            let end = column + label.chars().count();
            if end <= grid_width && (column..end).all(|cell| major[cell] == ' ') {
                write_label(&mut major, column, &label);
            }
        }
        previous = Some(point.start());
    }
    let mut lines = Vec::new();
    let minor_text: String = minor.into_iter().collect();
    let minor_text = minor_text.trim_end();
    if !minor_text.is_empty() {
        lines.push(format!("{}{}", margin, paint.dim(minor_text)));
    }
    let major_text: String = major.into_iter().collect();
    let major_text = major_text.trim_end();
    if !major_text.is_empty() {
        lines.push(format!("{}{}", margin, paint.dim(major_text)));
    }
    lines
}

fn y_axis_row(
    paint: &Paint,
    axis_width: usize,
    label: Option<String>,
    border: &str,
    content: &str,
) -> String {
    let label = label.unwrap_or_default();
    format!(
        "  {} {} {}",
        paint.dim(&format!("{:>axis_width$}", label)),
        paint.dim(border),
        content
    )
}

fn baseline_row(
    paint: &Paint,
    axis_width: usize,
    corner: &str,
    horizontal: &str,
    width: usize,
) -> String {
    format!(
        "  {} {} {}",
        paint.dim(&format!("{:>axis_width$}", "0")),
        paint.dim(corner),
        paint.dim(&horizontal.repeat(width))
    )
}

fn join_cells(cells: &[String], gap: &str) -> String {
    let Some(last) = cells.iter().rposition(|cell| !cell.is_empty()) else {
        return String::new();
    };
    let mut line = String::new();
    for (index, cell) in cells.iter().take(last + 1).enumerate() {
        if index > 0 {
            line.push_str(gap);
        }
        line.push_str(cell);
    }
    line
}

fn sparkline(values: &[usize], ascii: bool, paint: &Paint) -> String {
    let unicode_chars = if ascii || !locale_is_utf8() {
        None
    } else {
        Some(['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'])
    };
    let ascii_chars = ['.', '_', '-', '~', '=', '+', '*', '#'];
    let max = values.iter().copied().max().unwrap_or(0);
    if max == 0 {
        return paint.dim(&(if unicode_chars.is_some() { "▁" } else { "." }).repeat(values.len()));
    }
    let mut text = String::new();
    for value in values {
        let index = ((value * 7 + max / 2) / max).min(7);
        if let Some(chars) = unicode_chars {
            text.push(chars[index]);
        } else {
            text.push(ascii_chars[index]);
        }
    }
    paint.blue(&text)
}

fn point_range(points: &[impl PeriodPoint]) -> Option<(NaiveDate, NaiveDate)> {
    let first = points.first()?.start();
    let last = points.last()?.end();
    Some((first, last))
}

fn visible_slice<T>(points: &[T], max: usize) -> (&[T], bool) {
    if points.len() > max {
        (&points[points.len() - max..], true)
    } else {
        (points, false)
    }
}

struct Geometry {
    axis_width: usize,
    bars: usize,
    slot: usize,
    gap: String,
    grid_width: usize,
    height: usize,
}

fn geometry(axis_top: usize, count: usize) -> Geometry {
    let axis_width = axis_top.to_string().len().max(1);
    let available = table_width().saturating_sub(2 + axis_width + 3);
    let slot = slot_width(available, count.max(1));
    Geometry {
        axis_width,
        bars: count.max(1),
        slot,
        gap: " ".repeat(slot.saturating_sub(2)),
        grid_width: (count.max(1) - 1) * slot + 2,
        height: plot_height(count.max(1)),
    }
}

/// A grouped vertical chart of created and completed tasks per period.
pub fn history(
    paint: &Paint,
    period: ReportPeriod,
    points: &[HistoryPoint],
    ascii: bool,
) -> String {
    if points.is_empty() {
        return "No history yet.\n".to_string();
    }
    let unicode = !ascii && locale_is_utf8();
    let border = if unicode { "│" } else { "|" };
    let corner = if unicode { "└" } else { "+" };
    let horizontal = if unicode { "─" } else { "-" };
    let max_value = points
        .iter()
        .map(|point| point.created.max(point.completed))
        .max()
        .unwrap_or(0);
    let axis_top = nice_axis_max(max_value);
    let axis_width = axis_top.to_string().len().max(1);
    let available = table_width().saturating_sub(2 + axis_width + 3);
    let max_bars = (available / 3).max(1);
    let (visible, truncated) = visible_slice(points, max_bars);
    let g = geometry(axis_top, visible.len());

    let created_total: usize = points.iter().map(|point| point.created).sum();
    let completed_total: usize = points.iter().map(|point| point.completed).sum();
    let reopened_total: usize = points.iter().map(|point| point.reopened).sum();
    let open_now = points.last().map(|point| point.open).unwrap_or(0);
    let (created_glyph, completed_glyph) = if ascii {
        ("C", "D")
    } else if paint.is_enabled() {
        ("█", "█")
    } else {
        ("▒", "█")
    };
    let created_cell = if paint.is_enabled() {
        paint.cyan(created_glyph)
    } else {
        created_glyph.to_string()
    };
    let completed_cell = if paint.is_enabled() {
        paint.green(completed_glyph)
    } else {
        completed_glyph.to_string()
    };
    let created_rows: Vec<usize> = visible
        .iter()
        .map(|point| scaled_rows(point.created, axis_top, g.height))
        .collect();
    let completed_rows: Vec<usize> = visible
        .iter()
        .map(|point| scaled_rows(point.completed, axis_top, g.height))
        .collect();

    let mut out = String::new();
    let (start, end) = point_range(points).unwrap_or((points[0].start, points[0].end));
    out.push_str(&format!(
        "{}\n",
        paint.bold(&format!(
            "History · {} · {} – {}",
            period_title(period).to_lowercase(),
            start.format("%d %b %Y"),
            end.format("%d %b %Y")
        ))
    ));
    out.push_str(&format!(
        "Created {} · Completed {} · Reopened {} · Open now {}{}\n\n",
        created_total,
        completed_total,
        reopened_total,
        open_now,
        if truncated {
            format!(
                " · showing last {} of {} periods",
                visible.len(),
                points.len()
            )
        } else {
            String::new()
        }
    ));

    for row in 0..g.height {
        let level = g.height - row;
        let mut buckets = Vec::with_capacity(g.bars);
        for index in 0..g.bars {
            let c = if level <= created_rows[index] {
                created_cell.clone()
            } else {
                " ".to_string()
            };
            let d = if level <= completed_rows[index] {
                completed_cell.clone()
            } else {
                " ".to_string()
            };
            buckets.push(format!("{c}{d}"));
        }
        let label = if row == 0 {
            Some(axis_top.to_string())
        } else if row == g.height / 2 {
            Some((axis_top / 2).to_string())
        } else {
            None
        };
        out.push_str(&y_axis_row(
            paint,
            g.axis_width,
            label,
            border,
            &join_cells(&buckets, &g.gap),
        ));
        out.push('\n');
    }
    out.push_str(&baseline_row(
        paint,
        g.axis_width,
        corner,
        horizontal,
        g.grid_width,
    ));
    out.push('\n');
    for line in axis_label_lines(paint, period, visible, g.axis_width, g.grid_width, g.slot) {
        out.push_str(&line);
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&format!(
        "  {} Created   {} Completed\n",
        created_cell, completed_cell
    ));
    let opens: Vec<usize> = visible.iter().map(|point| point.open).collect();
    let open_peak = points.iter().map(|point| point.open).max().unwrap_or(0);
    out.push_str(&format!(
        "  Open trend  {}  now {} · peak {}\n\n",
        sparkline(&opens, ascii, paint),
        open_now,
        open_peak
    ));
    out
}

fn format_days(days: i64) -> String {
    if days <= 1 {
        "1 day".to_string()
    } else if days < 14 {
        format!("{days} days")
    } else if days < 60 {
        format!("{:.0} weeks", days as f64 / 7.0)
    } else if days < 730 {
        format!("{:.0} months", days as f64 / 30.44)
    } else {
        format!("{:.1} years", days as f64 / 365.25)
    }
}

/// A stacked pending / started / done burndown chart with net fix rate and
/// estimated completion, in the spirit of Taskwarrior's burndown reports.
pub fn burndown(
    paint: &Paint,
    period: ReportPeriod,
    points: &[BurndownPoint],
    ascii: bool,
    today: NaiveDate,
) -> String {
    if points.is_empty() {
        return "No history yet.\n".to_string();
    }
    let unicode = !ascii && locale_is_utf8();
    let border = if unicode { "│" } else { "|" };
    let corner = if unicode { "└" } else { "+" };
    let horizontal = if unicode { "─" } else { "-" };
    let max_value = points
        .iter()
        .map(|point| point.pending + point.started + point.done)
        .max()
        .unwrap_or(0);
    let axis_top = nice_axis_max(max_value);
    let axis_width = axis_top.to_string().len().max(1);
    let available = table_width().saturating_sub(2 + axis_width + 3);
    let max_bars = (available / 3).max(1);
    let (visible, truncated) = visible_slice(points, max_bars);
    let g = geometry(axis_top, visible.len());

    let (pending_glyph, started_glyph, done_glyph) = if ascii {
        ("..", "++", "##")
    } else if paint.is_enabled() {
        ("██", "██", "██")
    } else {
        ("░░", "▒▒", "██")
    };
    let pending_cell = if paint.is_enabled() {
        paint.red(pending_glyph)
    } else {
        pending_glyph.to_string()
    };
    let started_cell = if paint.is_enabled() {
        paint.yellow(started_glyph)
    } else {
        started_glyph.to_string()
    };
    let done_cell = if paint.is_enabled() {
        paint.green(done_glyph)
    } else {
        done_glyph.to_string()
    };

    let mut out = String::new();
    let (start, end) = point_range(points).unwrap_or((points[0].start, points[0].end));
    out.push_str(&format!(
        "{}\n",
        paint.bold(&format!(
            "{} Burndown · {} – {}",
            period_title(period),
            start.format("%d %b %Y"),
            end.format("%d %b %Y")
        ))
    ));
    let current = points.last().expect("non-empty points");
    let current_open = current.open;
    let peak = points.iter().map(|point| point.open).max().unwrap_or(0);
    out.push_str(&format!(
        "Open {} · Pending {} · Started {} · Done {}{}\n\n",
        current_open,
        current.pending,
        current.started,
        current.done,
        if truncated {
            format!(
                " · showing last {} of {} periods",
                visible.len(),
                points.len()
            )
        } else {
            String::new()
        }
    ));

    let mut scaled = Vec::with_capacity(g.bars);
    for point in visible {
        let p_end = scaled_rows(point.pending, axis_top, g.height);
        let s_end = scaled_rows(point.pending + point.started, axis_top, g.height).max(p_end);
        let d_end = scaled_rows(
            point.pending + point.started + point.done,
            axis_top,
            g.height,
        )
        .max(s_end);
        scaled.push((p_end, s_end, d_end));
    }
    for row in 0..g.height {
        let level = g.height - row;
        let mut buckets = Vec::with_capacity(g.bars);
        for (p_end, s_end, d_end) in &scaled {
            let cell = if level <= *p_end {
                pending_cell.clone()
            } else if level <= *s_end {
                started_cell.clone()
            } else if level <= *d_end {
                done_cell.clone()
            } else {
                String::new()
            };
            buckets.push(cell);
        }
        let label = if row == 0 {
            Some(axis_top.to_string())
        } else if row == g.height / 2 {
            Some((axis_top / 2).to_string())
        } else {
            None
        };
        out.push_str(&y_axis_row(
            paint,
            g.axis_width,
            label,
            border,
            &join_cells(&buckets, &g.gap),
        ));
        out.push('\n');
    }
    out.push_str(&baseline_row(
        paint,
        g.axis_width,
        corner,
        horizontal,
        g.grid_width,
    ));
    out.push('\n');
    for line in axis_label_lines(paint, period, visible, g.axis_width, g.grid_width, g.slot) {
        out.push_str(&line);
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&format!(
        "  {} Pending   {} Started   {} Done\n",
        pending_cell, started_cell, done_cell
    ));

    // Same convergence idea as Taskwarrior's burndown: only project a finish
    // when open work has dropped since the peak and the peak is old enough.
    let peak_date = points
        .iter()
        .rev()
        .find(|point| point.open == peak)
        .map(|point| point.end.min(today))
        .unwrap_or(today);
    let days_since_peak = (today - peak_date).num_days();
    let projected = if current_open == 0 {
        "Open work is clear.".to_string()
    } else if peak > current_open && days_since_peak > 3 {
        let rate = (peak - current_open) as f64 / days_since_peak as f64;
        let remaining_days = (current_open as f64 / rate).ceil() as i64;
        let finish = today + Duration::days(remaining_days.max(0));
        format!(
            "Net fix rate {:.1} tasks/day · Estimated completion {} ({})",
            rate,
            finish.format("%d %b %Y"),
            format_days(remaining_days)
        )
    } else {
        "Net fix rate — · Estimated completion: no convergence yet".to_string()
    };
    out.push_str(&format!("  Peak open {}\n", peak));
    out.push_str(&format!("  {}\n\n", projected));
    out
}
