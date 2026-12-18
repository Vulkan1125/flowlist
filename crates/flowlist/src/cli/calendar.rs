//! The terminal calendar: month grids, day markers and their colours.
//!
//! A day cell is three characters — a right-aligned two-digit day and one
//! marker — so every signal survives a pipe. Colour only emphasises what the
//! marker already says: `@` today, `!` overdue, `~` due soon, `*` due and `.`
//! planned.

use std::collections::BTreeMap;

use chrono::{Datelike, Duration, Months, NaiveDate, Weekday};
use flowlist_core::db::Db;
use flowlist_core::ids::ProjectId;

use super::Paint;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DayCounts {
    pub overdue: usize,
    pub due: usize,
    pub planned: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Today,
    Overdue,
    DueSoon,
    Due,
    Planned,
}

impl Marker {
    pub const ALL: [Marker; 5] = [
        Marker::Today,
        Marker::Overdue,
        Marker::DueSoon,
        Marker::Due,
        Marker::Planned,
    ];

    pub fn glyph(self) -> char {
        match self {
            Marker::Today => '@',
            Marker::Overdue => '!',
            Marker::DueSoon => '~',
            Marker::Due => '*',
            Marker::Planned => '.',
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Marker::Today => "today",
            Marker::Overdue => "overdue",
            Marker::DueSoon => "due soon",
            Marker::Due => "due",
            Marker::Planned => "planned",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Marker::Today => "today",
            Marker::Overdue => "overdue",
            Marker::DueSoon => "due_soon",
            Marker::Due => "due",
            Marker::Planned => "planned",
        }
    }
}

/// Open task counts for each date, counting `due` and `planned` independently.
pub fn day_counts(
    db: &Db,
    today: NaiveDate,
    project: Option<&ProjectId>,
) -> BTreeMap<NaiveDate, DayCounts> {
    let mut days: BTreeMap<NaiveDate, DayCounts> = BTreeMap::new();
    for task in db.tasks.values() {
        if task.completed || task.is_trashed() || !db.task_project_is_open(&task.id) {
            continue;
        }
        if let Some(project) = project
            && db.effective_project(&task.id).as_ref() != Some(project)
        {
            continue;
        }
        if let Some(due) = db.effective_due(&task.id) {
            let date = due.local_date();
            let counts = days.entry(date).or_default();
            if date < today {
                counts.overdue += 1;
            } else {
                counts.due += 1;
            }
        }
        if let Some(planned) = db.effective_planned(&task.id) {
            days.entry(planned.local_date()).or_default().planned += 1;
        }
    }
    days
}

/// The one marker a day shows, in precedence order.
pub fn marker_for(
    date: NaiveDate,
    today: NaiveDate,
    soon_days: u32,
    counts: DayCounts,
) -> Option<Marker> {
    if date == today {
        return Some(Marker::Today);
    }
    if counts.overdue > 0 {
        return Some(Marker::Overdue);
    }
    if counts.due > 0 {
        let soon = today + Duration::days(soon_days as i64);
        return Some(if date <= soon {
            Marker::DueSoon
        } else {
            Marker::Due
        });
    }
    if counts.planned > 0 {
        return Some(Marker::Planned);
    }
    None
}

/// Every week of a month, padded with the neighbouring days. Each row starts
/// on `week_start`.
pub fn month_weeks(year: i32, month: u32, week_start: Weekday) -> Vec<[NaiveDate; 7]> {
    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("a valid month");
    let last = first + Months::new(1) - Duration::days(1);
    let offset =
        (first.weekday().num_days_from_monday() + 7 - week_start.num_days_from_monday()) % 7;
    let mut start = first - Duration::days(offset as i64);
    let mut weeks = Vec::new();
    while start <= last {
        let mut week = [start; 7];
        for (index, cell) in week.iter_mut().enumerate() {
            *cell = start + Duration::days(index as i64);
        }
        weeks.push(week);
        start += Duration::days(7);
    }
    weeks
}

pub struct View<'a> {
    pub counts: &'a BTreeMap<NaiveDate, DayCounts>,
    pub today: NaiveDate,
    pub soon_days: u32,
    pub start: NaiveDate,
    pub months: usize,
    pub weeks: bool,
    pub week_start: Weekday,
    pub width: usize,
    pub paint: &'a Paint,
}

/// Months shown for a width: auto-fit to the requested maximum, or exactly
/// the request (which the renderer wraps onto further rows).
pub fn fit_months(width: usize, weeks: bool, requested: usize, auto: bool) -> usize {
    let block = if weeks { 31 } else { 28 };
    let fit = ((width + 3) / (block + 3)).max(1);
    if auto { requested.min(fit) } else { requested }
}

pub fn render(view: &View) -> String {
    let block_width = if view.weeks { 31 } else { 28 };
    let gap = 3;
    let per_row = ((view.width + gap) / (block_width + gap)).max(1);
    let mut seen = [false; 5];
    let blocks: Vec<Vec<String>> = (0..view.months)
        .map(|index| {
            let month = view.start + Months::new(index as u32);
            month_block(view, month, block_width, &mut seen)
        })
        .collect();

    let mut lines: Vec<String> = Vec::new();
    for (row, chunk) in blocks.chunks(per_row).enumerate() {
        if row > 0 {
            lines.push(String::new());
        }
        let height = chunk.iter().map(Vec::len).max().unwrap_or(0);
        for line in 0..height {
            let mut out = String::new();
            for (index, block) in chunk.iter().enumerate() {
                if index > 0 {
                    out.push_str(&" ".repeat(gap));
                }
                let text = block.get(line).map(String::as_str).unwrap_or("");
                out.push_str(text);
                let used = super::strip_ansi(text).chars().count();
                out.push_str(&" ".repeat(block_width.saturating_sub(used)));
            }
            lines.push(out.trim_end().to_string());
        }
    }

    let present: Vec<Marker> = Marker::ALL
        .into_iter()
        .filter(|marker| seen[marker_index(*marker)])
        .collect();
    if !present.is_empty() {
        let mut legend = String::from("Legend: ");
        for (index, marker) in present.iter().enumerate() {
            if index > 0 {
                legend.push_str("   ");
            }
            legend.push_str(&styled_glyph(*marker, view.paint));
            legend.push(' ');
            legend.push_str(marker.word());
        }
        lines.push(String::new());
        lines.push(legend);
    }
    lines.join("\n")
}

fn marker_index(marker: Marker) -> usize {
    match marker {
        Marker::Today => 0,
        Marker::Overdue => 1,
        Marker::DueSoon => 2,
        Marker::Due => 3,
        Marker::Planned => 4,
    }
}

fn month_block(
    view: &View,
    month: NaiveDate,
    block_width: usize,
    seen: &mut [bool; 5],
) -> Vec<String> {
    let title = format!("{} {}", month.format("%B"), month.year());
    let mut lines = Vec::new();
    let pad = block_width.saturating_sub(title.chars().count()) / 2;
    lines.push(format!("{}{}", " ".repeat(pad), view.paint.bold(&title)));
    lines.push(String::new());
    if view.weeks {
        lines.push(format!("   {}", weekday_header(view.week_start)));
    } else {
        lines.push(weekday_header(view.week_start));
    }
    for week in month_weeks(month.year(), month.month(), view.week_start) {
        let mut line = String::new();
        if view.weeks {
            line.push_str(
                &view
                    .paint
                    .dim(&format!("{:>2} ", week[0].iso_week().week())),
            );
        }
        for date in week {
            if date.month() != month.month() || date.year() != month.year() {
                line.push_str("    ");
                continue;
            }
            let marker = marker_for(
                date,
                view.today,
                view.soon_days,
                view.counts.get(&date).copied().unwrap_or_default(),
            );
            if let Some(marker) = marker {
                seen[marker_index(marker)] = true;
            }
            let glyph = marker.map(Marker::glyph).unwrap_or(' ');
            let cell = format!("{:>2}{} ", date.day(), glyph);
            line.push_str(&style_cell(cell, marker, date, view));
        }
        lines.push(line);
    }
    lines
}

fn weekday_header(week_start: Weekday) -> String {
    const NAMES: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
    let start = week_start.num_days_from_monday() as usize;
    (0..7)
        .map(|index| format!("{:<4}", NAMES[(start + index) % 7]))
        .collect()
}

fn style_cell(cell: String, marker: Option<Marker>, date: NaiveDate, view: &View) -> String {
    match marker {
        Some(Marker::Today) => view.paint.reverse(&view.paint.bold(&cell)),
        Some(Marker::Overdue) => view.paint.red(&cell),
        Some(Marker::DueSoon) => view.paint.yellow(&cell),
        Some(Marker::Due) => view.paint.bold(&cell),
        Some(Marker::Planned) => view.paint.blue(&cell),
        None if matches!(date.weekday(), Weekday::Sat | Weekday::Sun) => view.paint.dim(&cell),
        None => cell,
    }
}

fn styled_glyph(marker: Marker, paint: &Paint) -> String {
    let glyph = marker.glyph().to_string();
    match marker {
        Marker::Today => paint.reverse(&paint.bold(&glyph)),
        Marker::Overdue => paint.red(&glyph),
        Marker::DueSoon => paint.yellow(&glyph),
        Marker::Due => paint.bold(&glyph),
        Marker::Planned => paint.blue(&glyph),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monday() -> Weekday {
        Weekday::Mon
    }

    #[test]
    fn february_starts_and_ends_inside_its_weeks() {
        let weeks = month_weeks(2028, 2, monday());
        assert_eq!(
            weeks.first().unwrap()[0],
            NaiveDate::from_ymd_opt(2028, 1, 31).unwrap()
        );
        assert_eq!(
            weeks.last().unwrap()[1],
            NaiveDate::from_ymd_opt(2028, 2, 29).unwrap()
        );
        assert_eq!(weeks.len(), 5, "leap February needs five Monday weeks");
    }

    #[test]
    fn a_four_week_month_is_four_rows() {
        let weeks = month_weeks(2021, 2, monday());
        assert_eq!(weeks.len(), 4, "Feb 2021 starts Monday and has 28 days");
    }

    #[test]
    fn the_week_start_rotates_the_header() {
        let sunday = month_weeks(2026, 12, Weekday::Sun);
        assert_eq!(sunday[0][0], NaiveDate::from_ymd_opt(2026, 11, 29).unwrap());
        assert_eq!(sunday[0][0].weekday(), Weekday::Sun);
    }

    #[test]
    fn months_fit_and_auto_fit() {
        assert_eq!(fit_months(100, false, 4, true), 3);
        assert_eq!(fit_months(200, false, 4, true), 4);
        assert_eq!(fit_months(60, false, 4, false), 4);
        assert_eq!(fit_months(60, true, 4, false), 4);
        assert_eq!(fit_months(100, true, 4, true), 3);
        assert_eq!(fit_months(40, true, 4, true), 1);
    }

    #[test]
    fn markers_follow_precedence() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
        let overdue = DayCounts {
            overdue: 2,
            due: 0,
            planned: 0,
        };
        let due = DayCounts {
            overdue: 0,
            due: 1,
            planned: 1,
        };
        let planned = DayCounts {
            overdue: 0,
            due: 0,
            planned: 1,
        };
        assert_eq!(marker_for(today, today, 7, overdue), Some(Marker::Today));
        assert_eq!(
            marker_for(
                NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
                today,
                7,
                overdue
            ),
            Some(Marker::Overdue)
        );
        assert_eq!(
            marker_for(NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(), today, 7, due),
            Some(Marker::DueSoon)
        );
        assert_eq!(
            marker_for(
                NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
                today,
                7,
                due
            ),
            Some(Marker::Due)
        );
        assert_eq!(
            marker_for(
                NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
                today,
                7,
                planned
            ),
            Some(Marker::Planned)
        );
    }
}
