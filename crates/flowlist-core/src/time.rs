//! Time primitives.
//!
//! Each date carries its own time-zone mode. A **floating** stamp stores a
//! wall-clock date/time (encoded as UTC fields in `at`) so it keeps the same
//! clock time wherever the device travels. A **fixed** stamp stores a real UTC
//! instant in `at` plus the IANA zone it belongs to, so its moment in time is
//! stable while display, sorting and reminders convert it to the device zone.
//! Legacy stamps without a zone are migrated on deserialization to fixed
//! stamps in the current device zone, preserving their old instant behaviour.

use chrono::{
    DateTime, Datelike, Duration, Local, LocalResult, Months, NaiveDate, NaiveDateTime, NaiveTime,
    TimeZone, Utc, Weekday,
};
use chrono_tz::Tz;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub fn now() -> DateTime<Utc> {
    Utc::now()
}

pub fn local_now() -> DateTime<Local> {
    Local::now()
}

pub fn local_date(at: DateTime<Utc>) -> NaiveDate {
    at.with_timezone(&Local).date_naive()
}

pub fn local_time(at: DateTime<Utc>) -> NaiveTime {
    at.with_timezone(&Local).time()
}

pub fn local_naive(at: DateTime<Utc>) -> NaiveDateTime {
    at.with_timezone(&Local).naive_local()
}

/// Convert a local wall-clock date and time to a UTC instant, handling DST
/// gaps by moving forward one hour and DST overlaps by taking the first
/// occurrence.
pub fn local_to_utc(date: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
    let naive = date.and_time(time);
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(dt) => dt.with_timezone(&Utc),
        LocalResult::Ambiguous(first, _second) => first.with_timezone(&Utc),
        LocalResult::None => {
            let shifted = naive + Duration::hours(1);
            match Local.from_local_datetime(&shifted) {
                LocalResult::Single(dt) => dt.with_timezone(&Utc),
                LocalResult::Ambiguous(first, _) => first.with_timezone(&Utc),
                LocalResult::None => Utc.from_utc_datetime(&naive),
            }
        }
    }
}

/// Convert a wall-clock date and time in a specific IANA zone to a UTC
/// instant with the same DST gap/overlap rules as `local_to_utc`.
pub fn zoned_to_utc(zone: Tz, date: NaiveDate, time: NaiveTime) -> DateTime<Utc> {
    let naive = date.and_time(time);
    match zone.from_local_datetime(&naive) {
        LocalResult::Single(dt) => dt.with_timezone(&Utc),
        LocalResult::Ambiguous(first, _second) => first.with_timezone(&Utc),
        LocalResult::None => {
            let shifted = naive + Duration::hours(1);
            match zone.from_local_datetime(&shifted) {
                LocalResult::Single(dt) => dt.with_timezone(&Utc),
                LocalResult::Ambiguous(first, _) => first.with_timezone(&Utc),
                LocalResult::None => Utc.from_utc_datetime(&naive),
            }
        }
    }
}

pub fn start_of_day(date: NaiveDate) -> DateTime<Utc> {
    local_to_utc(date, NaiveTime::MIN)
}

/// The device's current IANA time zone, falling back to UTC if the platform
/// does not report a usable zone name.
pub fn current_zone() -> Tz {
    iana_time_zone::get_timezone()
        .ok()
        .and_then(|name| name.parse::<Tz>().ok())
        .unwrap_or(Tz::UTC)
}

pub fn current_zone_name() -> String {
    current_zone().name().to_string()
}

/// Parse an IANA zone name (for example `America/New_York`).
pub fn parse_zone(name: &str) -> Option<Tz> {
    name.trim().parse::<Tz>().ok()
}

/// Every selectable IANA zone name, sorted alphabetically.
pub fn zone_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = chrono_tz::TZ_VARIANTS
        .iter()
        .map(|zone| zone.name())
        .collect();
    names.sort_unstable();
    names
}

/// A stamp's time-zone mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StampZone {
    /// Wall-clock time: the same date and time everywhere.
    Floating,
    /// Absolute instant associated with an IANA zone.
    Fixed(Tz),
}

impl Default for StampZone {
    fn default() -> Self {
        Self::Floating
    }
}

impl StampZone {
    pub fn fixed_local() -> Self {
        Self::Fixed(current_zone())
    }

    pub fn parse(name: &str) -> Result<Self, String> {
        let trimmed = name.trim();
        if trimmed.eq_ignore_ascii_case("floating") {
            return Ok(Self::Floating);
        }
        trimmed
            .parse::<Tz>()
            .map(Self::Fixed)
            .map_err(|_| format!("Unknown time zone “{trimmed}”"))
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Floating => "floating",
            Self::Fixed(zone) => zone.name(),
        }
    }

    pub fn is_floating(&self) -> bool {
        matches!(self, Self::Floating)
    }

    pub fn fixed_zone(&self) -> Option<Tz> {
        match self {
            Self::Floating => None,
            Self::Fixed(zone) => Some(*zone),
        }
    }

    /// Short human label: "Floating" or the IANA zone name.
    pub fn label(&self) -> String {
        match self {
            Self::Floating => "Floating".to_string(),
            Self::Fixed(zone) => zone.name().to_string(),
        }
    }
}

impl Serialize for StampZone {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for StampZone {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(&value).map_err(D::Error::custom)
    }
}

/// A user-facing date: date-only or a date with a time, carrying its own
/// floating/fixed time-zone mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// For fixed stamps: the real UTC instant. For floating stamps: the
    /// wall-clock date/time encoded as UTC fields (see `local_naive`).
    pub at: DateTime<Utc>,
    pub has_time: bool,
    pub zone: StampZone,
}

impl Serialize for Stamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("Stamp", 3)?;
        state.serialize_field("at", &self.at)?;
        state.serialize_field("has_time", &self.has_time)?;
        state.serialize_field("zone", &self.zone.as_str())?;
        state.end()
    }
}

impl<'de> Deserialize<'de> for Stamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Helper {
            at: DateTime<Utc>,
            #[serde(default)]
            has_time: bool,
            #[serde(default)]
            zone: Option<String>,
        }
        let helper = Helper::deserialize(deserializer)?;
        let zone = match helper.zone {
            Some(name) => StampZone::parse(&name).map_err(D::Error::custom)?,
            // Pre-zone data stored a system-zone instant; keep that moment
            // fixed in the current device zone.
            None => StampZone::fixed_local(),
        };
        Ok(Self {
            at: helper.at,
            has_time: helper.has_time,
            zone,
        })
    }
}

impl Stamp {
    fn floating_wall(date: NaiveDate, time: NaiveTime, has_time: bool) -> Self {
        let time = if has_time { time } else { NaiveTime::MIN };
        Self {
            at: Utc.from_utc_datetime(&date.and_time(time)),
            has_time,
            zone: StampZone::Floating,
        }
    }

    /// Build a stamp from displayed date/time parts while keeping a chosen
    /// zone mode and `has_time` flag. Floating stays wall-clock; fixed resolves
    /// the wall clock in the device zone and keeps the zone tag.
    pub fn from_parts(zone: StampZone, has_time: bool, date: NaiveDate, time: NaiveTime) -> Self {
        Self::instant_at_local(zone, date.and_time(time), has_time)
    }

    fn instant_at_local(zone: StampZone, naive: NaiveDateTime, has_time: bool) -> Self {
        let naive = if has_time {
            naive
        } else {
            naive.date().and_time(NaiveTime::MIN)
        };
        match zone {
            StampZone::Floating => Self {
                at: Utc.from_utc_datetime(&naive),
                has_time,
                zone,
            },
            StampZone::Fixed(tz) => Self {
                at: local_to_utc(naive.date(), naive.time()),
                has_time,
                zone: StampZone::Fixed(tz),
            },
        }
    }

    pub fn date_only(date: NaiveDate) -> Self {
        Self::floating_wall(date, NaiveTime::MIN, false)
    }

    pub fn on(date: NaiveDate, time: NaiveTime) -> Self {
        Self::floating_wall(date, time, true)
    }

    pub fn from_local(naive: NaiveDateTime) -> Self {
        Self::floating_wall(naive.date(), naive.time(), true)
    }

    /// Fixed-zone stamp resolved from a wall-clock date/time in `zone`.
    pub fn fixed(zone: Tz, date: NaiveDate, time: NaiveTime, has_time: bool) -> Self {
        let instant = if has_time {
            zoned_to_utc(zone, date, time)
        } else {
            zoned_to_utc(zone, date, NaiveTime::MIN)
        };
        Self {
            at: instant,
            has_time,
            zone: StampZone::Fixed(zone),
        }
    }

    pub fn fixed_date_only(zone: Tz, date: NaiveDate) -> Self {
        Self::fixed(zone, date, NaiveTime::MIN, false)
    }

    pub fn fixed_on(zone: Tz, date: NaiveDate, time: NaiveTime) -> Self {
        Self::fixed(zone, date, time, true)
    }

    pub fn fixed_from_local(zone: Tz, naive: NaiveDateTime) -> Self {
        Self::fixed_on(zone, naive.date(), naive.time())
    }

    /// Build a fixed stamp from an existing UTC instant.
    pub fn fixed_at(at: DateTime<Utc>, has_time: bool, zone: Tz) -> Self {
        Self {
            at,
            has_time,
            zone: StampZone::Fixed(zone),
        }
    }

    pub fn is_floating(&self) -> bool {
        self.zone.is_floating()
    }

    /// The actual UTC moment this stamp refers to. Floating wall clocks are
    /// resolved in the device's current zone.
    pub fn instant(&self) -> DateTime<Utc> {
        match self.zone {
            StampZone::Floating => {
                let wall = self.at.naive_utc();
                local_to_utc(wall.date(), wall.time())
            }
            StampZone::Fixed(_) => self.at,
        }
    }

    pub fn local_date(&self) -> NaiveDate {
        match self.zone {
            StampZone::Floating => self.at.naive_utc().date(),
            StampZone::Fixed(_) => local_date(self.at),
        }
    }

    pub fn local_time(&self) -> NaiveTime {
        match self.zone {
            StampZone::Floating => self.at.naive_utc().time(),
            StampZone::Fixed(_) => local_time(self.at),
        }
    }

    pub fn local_naive(&self) -> NaiveDateTime {
        match self.zone {
            StampZone::Floating => self.at.naive_utc(),
            StampZone::Fixed(_) => local_naive(self.at),
        }
    }

    pub fn to_local(&self) -> DateTime<Local> {
        self.instant().with_timezone(&Local)
    }

    /// Replace the displayed wall clock while preserving the zone mode.
    pub fn replacing_local(&self, date: NaiveDate, time: NaiveTime) -> Self {
        Self::instant_at_local(self.zone, date.and_time(time), self.has_time)
    }

    /// Attach a default time to a date-only stamp, preserving its zone mode.
    pub fn with_time(self, time: NaiveTime) -> Self {
        if self.has_time {
            self
        } else {
            Self::instant_at_local(self.zone, self.local_date().and_time(time), true)
        }
    }

    /// Change this stamp's time-zone mode while keeping its displayed wall
    /// clock. A fixed zone interprets that wall clock in the chosen zone.
    pub fn with_zone(self, zone: StampZone) -> Self {
        let date = self.local_date();
        let time = if self.has_time {
            self.local_time()
        } else {
            NaiveTime::MIN
        };
        match zone {
            StampZone::Floating => Self::floating_wall(date, time, self.has_time),
            StampZone::Fixed(tz) => {
                if self.has_time {
                    Self::fixed_on(tz, date, time)
                } else {
                    Self::fixed_date_only(tz, date)
                }
            }
        }
    }

    /// Zone abbreviation at this stamp's instant, for fixed stamps (e.g. IST).
    pub fn zone_abbreviation(&self) -> Option<String> {
        match self.zone {
            StampZone::Floating => None,
            StampZone::Fixed(zone) => Some(self.at.with_timezone(&zone).format("%Z").to_string()),
        }
    }

    /// A compact phrase used by the CLI, inspector and list rows.
    pub fn label(&self, reference: DateTime<Utc>) -> String {
        human_date(self, reference)
    }

    /// Round-trips as `YYYY-MM-DD` or `YYYY-MM-DD HH:MM` in local time.
    pub fn to_input_string(&self) -> String {
        let naive = self.local_naive();
        if self.has_time {
            naive.format("%Y-%m-%d %H:%M").to_string()
        } else {
            naive.format("%Y-%m-%d").to_string()
        }
    }
}

pub fn human_date(stamp: &Stamp, reference: DateTime<Utc>) -> String {
    let today = local_date(reference);
    let date = stamp.local_date();
    let relative = (date - today).num_days();
    let day = match relative {
        -1 => "Yesterday".to_string(),
        0 => "Today".to_string(),
        1 => "Tomorrow".to_string(),
        2..=6 => weekday_name(date.weekday()).to_string(),
        n if n < -1 => format!("{} ({}d ago)", date.format("%b %-d"), -n),
        n if n > 6 && n <= 13 => {
            format!("{} {}", weekday_name(date.weekday()), date.format("%b %-d"))
        }
        _ => {
            if date.year() == today.year() {
                date.format("%b %-d").to_string()
            } else {
                date.format("%b %-d, %Y").to_string()
            }
        }
    };

    if stamp.has_time {
        format!("{day}, {}", stamp.local_time().format("%-I:%M %p"))
    } else {
        day
    }
}

pub fn weekday_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Monday",
        Weekday::Tue => "Tuesday",
        Weekday::Wed => "Wednesday",
        Weekday::Thu => "Thursday",
        Weekday::Fri => "Friday",
        Weekday::Sat => "Saturday",
        Weekday::Sun => "Sunday",
    }
}

pub fn weekday_short(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

pub fn parse_weekday(input: &str) -> Option<Weekday> {
    let lower = input.to_ascii_lowercase();
    let lower = lower.trim_end_matches('.');
    match lower {
        "mon" | "monday" | "mo" => Some(Weekday::Mon),
        "tue" | "tues" | "tuesday" | "tu" => Some(Weekday::Tue),
        "wed" | "weds" | "wednesday" | "we" => Some(Weekday::Wed),
        "thu" | "thur" | "thurs" | "thursday" | "th" => Some(Weekday::Thu),
        "fri" | "friday" | "fr" => Some(Weekday::Fri),
        "sat" | "saturday" | "sa" => Some(Weekday::Sat),
        "sun" | "sunday" | "su" => Some(Weekday::Sun),
        _ => None,
    }
}

/// The next occurrence of `target`, at least `min_days` away.
pub fn next_weekday(from: NaiveDate, target: Weekday, strictly_next: bool) -> NaiveDate {
    let current = from.weekday().num_days_from_monday() as i64;
    let wanted = target.num_days_from_monday() as i64;
    let mut delta = (wanted - current).rem_euclid(7);
    if strictly_next && delta == 0 {
        delta = 7;
    }
    if strictly_next && delta > 0 && delta < 7 {
        // "next friday" from a Monday is the Friday of next week, not this one.
        delta += 7;
    }
    from + Duration::days(delta)
}

pub fn start_of_week(date: NaiveDate, week_starts_on: Weekday) -> NaiveDate {
    let current = date.weekday().num_days_from_monday() as i64;
    let start = week_starts_on.num_days_from_monday() as i64;
    let delta = (current - start).rem_euclid(7);
    date - Duration::days(delta)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntervalUnit {
    Minutes,
    Hours,
    Days,
    Weeks,
    Months,
    Years,
}

impl IntervalUnit {
    pub fn label(self, every: u32) -> String {
        let unit = match self {
            IntervalUnit::Minutes => "minute",
            IntervalUnit::Hours => "hour",
            IntervalUnit::Days => "day",
            IntervalUnit::Weeks => "week",
            IntervalUnit::Months => "month",
            IntervalUnit::Years => "year",
        };
        if every == 1 {
            format!("every {unit}")
        } else {
            format!("every {every} {unit}s")
        }
    }
}

/// Calendar-aware date addition. Months clamp to the end of the target month.
pub fn add_interval(date: NaiveDate, every: u32, unit: IntervalUnit) -> NaiveDate {
    let every = every.max(1);
    match unit {
        // Sub-day units need a clock time; date-only rules never reach here.
        IntervalUnit::Minutes | IntervalUnit::Hours => date,
        IntervalUnit::Days => date + Duration::days(every as i64),
        IntervalUnit::Weeks => date + Duration::days(every as i64 * 7),
        IntervalUnit::Months => date.checked_add_months(Months::new(every)).unwrap_or(date),
        IntervalUnit::Years => date
            .checked_add_months(Months::new(every.saturating_mul(12)))
            .unwrap_or(date),
    }
}

/// Apply a date interval while preserving wall-clock time-of-day and the
/// stamp's floating/fixed zone mode.
pub fn add_interval_to_stamp(stamp: Stamp, every: u32, unit: IntervalUnit) -> Stamp {
    let every = every.max(1);
    match unit {
        // Sub-day repeats move the clock, not the calendar. A date-only stamp
        // has no clock to move; callers reject that combination.
        IntervalUnit::Minutes | IntervalUnit::Hours => {
            if !stamp.has_time {
                return stamp;
            }
            let minutes = if unit == IntervalUnit::Hours {
                i64::from(every) * 60
            } else {
                i64::from(every)
            };
            match stamp.zone {
                StampZone::Floating => Stamp {
                    at: Utc.from_utc_datetime(&(stamp.at.naive_utc() + Duration::minutes(minutes))),
                    has_time: true,
                    zone: StampZone::Floating,
                },
                StampZone::Fixed(tz) => {
                    Stamp::fixed_at(stamp.at + Duration::minutes(minutes), true, tz)
                }
            }
        }
        _ => {
            let date = add_interval(stamp.local_date(), every, unit);
            let time = if stamp.has_time {
                stamp.local_time()
            } else {
                NaiveTime::MIN
            };
            stamp.replacing_local(date, time)
        }
    }
}

pub fn format_duration(minutes: u32) -> String {
    let hours = minutes / 60;
    let mins = minutes % 60;
    match (hours, mins) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

pub fn format_clock(time: NaiveTime) -> String {
    time.format("%-I:%M %p").to_string()
}

/// Days from `reference`'s local date, negative for the past.
pub fn days_from_today(date: NaiveDate, reference: DateTime<Utc>) -> i64 {
    (date - local_date(reference)).num_days()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_day_intervals_keep_the_clock_across_midnight() {
        let date = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        let evening = Stamp::on(date, NaiveTime::from_hms_opt(23, 30, 0).unwrap());
        let next = add_interval_to_stamp(evening, 2, IntervalUnit::Hours);
        assert_eq!(
            next.local_date(),
            NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
        );
        assert_eq!(
            next.local_time(),
            NaiveTime::from_hms_opt(1, 30, 0).unwrap()
        );

        let all_day = Stamp::date_only(date);
        assert!(!add_interval_to_stamp(all_day, 2, IntervalUnit::Hours).has_time);
    }

    #[test]
    fn month_arithmetic_clamps() {
        let jan31 = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(
            add_interval(jan31, 1, IntervalUnit::Months),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
        let leap = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        assert_eq!(
            add_interval(leap, 1, IntervalUnit::Years),
            NaiveDate::from_ymd_opt(2025, 2, 28).unwrap()
        );
    }

    #[test]
    fn stamps_roundtrip_local_wall_clock() {
        let date = NaiveDate::from_ymd_opt(2026, 11, 12).unwrap();
        let time = NaiveTime::from_hms_opt(17, 30, 0).unwrap();
        let stamp = Stamp::on(date, time);
        assert_eq!(stamp.local_date(), date);
        assert_eq!(stamp.local_time(), time);
        assert!(stamp.has_time);
        assert_eq!(stamp.to_input_string(), "2026-11-12 17:30");
    }

    #[test]
    fn floating_stamps_keep_their_wall_clock_in_json() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let time = NaiveTime::from_hms_opt(9, 30, 0).unwrap();
        let stamp = Stamp::on(date, time);
        assert_eq!(stamp.local_date(), date);
        assert_eq!(stamp.local_time(), time);
        assert_eq!(stamp.instant(), local_to_utc(date, time));
        let json = serde_json::to_value(stamp).unwrap();
        assert_eq!(json["zone"], "floating");
        assert_eq!(json["at"], "2026-12-20T09:30:00Z");
        let back: Stamp = serde_json::from_value(json).unwrap();
        assert_eq!(back, stamp);
    }

    #[test]
    fn fixed_zone_stamps_resolve_dst_and_roundtrip() {
        let new_york = parse_zone("America/New_York").unwrap();
        let winter = Stamp::fixed_on(
            new_york,
            NaiveDate::from_ymd_opt(2027, 1, 15).unwrap(),
            NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        );
        let summer = Stamp::fixed_on(
            new_york,
            NaiveDate::from_ymd_opt(2027, 7, 15).unwrap(),
            NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        );
        assert_eq!(winter.instant().to_rfc3339(), "2027-01-15T14:00:00+00:00");
        assert_eq!(summer.instant().to_rfc3339(), "2027-07-15T13:00:00+00:00");
        let json = serde_json::to_value(winter).unwrap();
        assert_eq!(json["zone"], "America/New_York");
        let back: Stamp = serde_json::from_value(json).unwrap();
        assert_eq!(back, winter);
        assert_eq!(back.instant(), winter.instant());
        // Fixed stamps display in the device zone, so converting the
        // wall clock 09:00 to Asia/Kolkata changes the underlying moment.
        let kolkata = parse_zone("Asia/Kolkata").unwrap();
        let rezoned = Stamp::on(
            NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        )
        .with_zone(StampZone::Fixed(kolkata));
        assert_eq!(rezoned.instant().to_rfc3339(), "2026-12-20T03:30:00+00:00");
    }

    #[test]
    fn legacy_stamps_without_a_zone_migrate_to_fixed_instants() {
        let at = local_to_utc(
            NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            NaiveTime::from_hms_opt(9, 30, 0).unwrap(),
        );
        let json = serde_json::json!({ "at": at, "has_time": true });
        let stamp: Stamp = serde_json::from_value(json).unwrap();
        assert!(!stamp.is_floating());
        assert_eq!(stamp.instant(), at);
        assert_eq!(stamp.local_date(), local_date(at));
        assert_eq!(stamp.local_time(), local_time(at));
    }

    #[test]
    fn next_weekday_is_strict() {
        let monday = NaiveDate::from_ymd_opt(2026, 11, 9).unwrap();
        assert_eq!(
            next_weekday(monday, Weekday::Fri, false),
            NaiveDate::from_ymd_opt(2026, 11, 13).unwrap()
        );
        assert_eq!(
            next_weekday(monday, Weekday::Fri, true),
            NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()
        );
        assert_eq!(
            next_weekday(monday, Weekday::Mon, true),
            NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
        );
    }

    #[test]
    fn human_labels_are_relative() {
        let now = Utc::now();
        let today = local_date(now);
        assert_eq!(
            human_date(&Stamp::date_only(today), now),
            "Today".to_string()
        );
        assert_eq!(
            human_date(&Stamp::date_only(today + Duration::days(1)), now),
            "Tomorrow".to_string()
        );
    }
}
