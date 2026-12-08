//! Dates, as stored and as planned.

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};

use crate::model::state::{Recipe, State};

/// A stored day, `2006-01-02`, as year, month and day of the month.
fn year_month_day(day: &str) -> Option<(i32, u32, u32)> {
    let b = day.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<u32> {
        let digits = &b[from..to];
        digits
            .iter()
            .all(u8::is_ascii_digit)
            .then(|| digits.iter().fold(0, |n, d| n * 10 + u32::from(d - b'0')))
    };
    let year = number(0, 4)?;
    let month = number(5, 7)?;
    let dom = number(8, 10)?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    (1..=days)
        .contains(&dom)
        .then_some((i32::try_from(year).ok()?, month, dom))
}

/// A stored day, `2006-01-02`.
pub fn parse_day(day: &str) -> Option<Date> {
    let (year, month, dom) = year_month_day(day)?;
    Date::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(dom).ok()?,
    )
    .ok()
}

/// When a recipe is planned. Stored as text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Day {
    #[default]
    Unplanned,
    On(Date),
    /// Anything else found in old data, such as "Mon", until it is migrated.
    Other(String),
}

impl Day {
    /// A day a user may choose: a date, or empty for none.
    pub fn parse(text: &str) -> Option<Self> {
        match Self::stored(text) {
            Day::Other(_) => None,
            day => Some(day),
        }
    }

    /// Whatever is in the database.
    pub fn stored(text: &str) -> Self {
        if text.is_empty() {
            Day::Unplanned
        } else {
            parse_day(text).map_or_else(|| Day::Other(text.into()), Day::On)
        }
    }

    pub fn to_stored(&self) -> String {
        match self {
            Day::Unplanned => String::new(),
            Day::On(date) => date.to_string(),
            Day::Other(text) => text.clone(),
        }
    }

    pub fn date(&self) -> Option<Date> {
        match self {
            Day::On(date) => Some(*date),
            _ => None,
        }
    }

    pub fn is_unplanned(&self) -> bool {
        *self == Day::Unplanned
    }
}

/// The date now in the named zone, or in UTC when it is empty or unknown.
pub fn today(zone: &str) -> Date {
    // Recorded tests pin the date. Only a demo- project, which holds no real
    // data, can do that.
    let demo = std::env::var("FIRESTORE_PROJECT_ID").is_ok_and(|p| p.starts_with("demo-"));
    if demo
        && let Ok(fake) = std::env::var("FAKE_TODAY")
        && let Some(day) = parse_day(&fake)
    {
        return day;
    }
    today_at(Timestamp::now(), zone)
}

fn today_at(now: Timestamp, zone: &str) -> Date {
    // "Local" is Go's name for the server's own zone.
    let zone = match zone {
        "" => TimeZone::UTC,
        "Local" => TimeZone::system(),
        // jiff ignores case where Go does not.
        name => TimeZone::get(name)
            .ok()
            .filter(|z| z.iana_name() == Some(name))
            .unwrap_or(TimeZone::UTC),
    };
    now.to_zoned(zone).date()
}

/// `date` moved by `days`, stopping at the first or last date there is.
pub fn add_days(date: Date, days: i64) -> Date {
    date.saturating_add(days.days())
}

/// The Monday of the week containing `day`.
pub fn week_start(day: Date) -> Date {
    add_days(day, -i64::from(day.weekday().to_monday_zero_offset()))
}

/// The seven dates of the week starting on `monday`.
pub fn week_days(monday: Date) -> [Date; 7] {
    std::array::from_fn(|i| add_days(monday, i as i64))
}

impl State {
    /// Turns days saved as weekday names into dates in the week starting on
    /// `monday`, and reports whether anything changed.
    pub fn migrate_legacy_days(&mut self, monday: Date) -> bool {
        let mut changed = false;
        for r in &mut self.recipes {
            let Day::Other(name) = &r.day else {
                continue;
            };
            let weekday = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
                .iter()
                .position(|day| day == name);
            r.day = weekday.map_or(Day::Unplanned, |offset| {
                Day::On(add_days(monday, offset as i64))
            });
            changed = true;
        }
        changed
    }
}

/// Recipes in date order, unplanned last, keeping the order added within a day.
pub fn by_day(recipes: &[Recipe]) -> Vec<Recipe> {
    let mut sorted = recipes.to_vec();
    // Dates in the stored form sort as strings.
    let key = |r: &Recipe| (r.day.is_unplanned(), r.day.to_stored());
    sorted.sort_by_key(key);
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> Date {
        parse_day(s).expect("a date")
    }

    fn planned(days: &[&str]) -> State {
        State {
            recipes: days
                .iter()
                .map(|d| Recipe {
                    day: Day::stored(d),
                    ..Recipe::default()
                })
                .collect(),
            ..State::default()
        }
    }

    fn days(recipes: &[Recipe]) -> Vec<String> {
        recipes.iter().map(|r| r.day.to_stored()).collect()
    }

    #[test]
    fn weeks_start_on_monday() {
        for (given, monday) in [
            ("2026-11-07", "2026-11-02"),
            ("2026-11-08", "2026-11-02"),
            ("2026-11-09", "2026-11-09"),
            ("2026-12-31", "2026-12-28"),
        ] {
            assert_eq!(week_start(day(given)), day(monday));
        }
        let week = week_days(day("2026-11-09"));
        assert_eq!((week[0], week[6]), (day("2026-11-09"), day("2026-11-15")));
    }

    #[test]
    fn today_follows_the_zone_and_falls_back_to_utc() {
        let now: Timestamp = "2026-12-09T03:00:00Z".parse().expect("a time");
        assert_eq!(today_at(now, "America/Chicago"), day("2026-12-08"));
        for unknown in [
            "",
            "UTC",
            "not/a-zone",
            "america/chicago",
            "America%2FChicago",
        ] {
            assert_eq!(today_at(now, unknown), day("2026-12-09"), "{unknown}");
        }
    }

    #[test]
    fn a_day_is_written_in_full_and_exists() {
        assert!(parse_day("2024-02-29").is_some());
        assert!(parse_day("2026-02-29").is_none());
        assert!(parse_day("2026-1-9").is_none());
    }

    #[test]
    fn only_dates_and_empty_can_be_chosen() {
        for (value, ok) in [
            ("", true),
            ("2026-11-09", true),
            ("Mon", false),
            ("2026-13-01", false),
        ] {
            assert_eq!(Day::parse(value).is_some(), ok, "{value}");
        }
        assert_eq!(Day::stored("Mon").to_stored(), "Mon");
    }

    #[test]
    fn legacy_days_move_onto_the_week_once() {
        let mut s = planned(&["Mon", "Sun", "2026-11-20", "", "junk"]);
        assert!(s.migrate_legacy_days(day("2026-11-02")));
        assert_eq!(
            days(&s.recipes),
            ["2026-11-02", "2026-11-08", "2026-11-20", "", ""]
        );
        assert!(!s.migrate_legacy_days(day("2026-11-02")));
    }

    #[test]
    fn by_day_puts_unplanned_last() {
        let s = planned(&["", "2026-11-16", "2026-11-09"]);
        assert_eq!(days(&by_day(&s.recipes)), ["2026-11-09", "2026-11-16", ""]);
    }
}
