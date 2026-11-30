//! Weeks: ISO week ids ("2026-W49", Monday to Sunday), the Menu tabs (this week and the next two) and
//! Past weeks (everything before this week). Pure functions of a date, so tests pick "today".

use chrono::{Datelike, Duration, Local, NaiveDate, Weekday};

use crate::error::{CoreError, ErrorCode, Result};
use crate::types::{WeekId, WeekKind};

/// How many weeks the Menu tabs show: this week and the next two.
pub const TAB_WEEKS: usize = 3;

/// The person's date today (local time).
pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// The ISO week id of a date: "2026-W49".
pub fn week_id(date: NaiveDate) -> WeekId {
    let w = date.iso_week();
    format!("{}-W{:02}", w.year(), w.week())
}

/// The Monday a week id starts on. Rejects anything that isn't a real ISO week ("2026-W54", "W49").
pub fn monday(week: &str) -> Result<NaiveDate> {
    let bad = || {
        CoreError::new(
            ErrorCode::InvalidArgs,
            format!("not an ISO week id: {week:?}"),
        )
    };
    let (year, num) = week.split_once("-W").ok_or_else(bad)?;
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(year, 4) || !digits(num, 2) {
        return Err(bad());
    }
    let year: i32 = year.parse().map_err(|_| bad())?;
    let num: u32 = num.parse().map_err(|_| bad())?;
    NaiveDate::from_isoywd_opt(year, num, Weekday::Mon).ok_or_else(bad)
}

/// Checks a week id and returns it in canonical form.
pub fn parse(week: &str) -> Result<WeekId> {
    monday(week).map(week_id)
}

/// The week `n` weeks after `week` (negative for earlier).
pub fn shift(week: &str, n: i64) -> Result<WeekId> {
    Ok(week_id(monday(week)? + Duration::weeks(n)))
}

/// The Menu tabs' weeks for `today`: this week, then the next two.
pub fn tab_weeks(today: NaiveDate) -> Vec<WeekId> {
    let this = week_id(today);
    (0..TAB_WEEKS as i64)
        .map(|n| shift(&this, n).expect("a week id we just made"))
        .collect()
}

/// Past, current or upcoming, seen from `today`.
pub fn kind(week: &str, today: NaiveDate) -> Result<WeekKind> {
    let start = monday(week)?;
    let this = monday(&week_id(today))?;
    Ok(match start.cmp(&this) {
        std::cmp::Ordering::Less => WeekKind::Past,
        std::cmp::Ordering::Equal => WeekKind::Current,
        std::cmp::Ordering::Greater => WeekKind::Upcoming,
    })
}

/// A week's Monday and Sunday as "YYYY-MM-DD", and its label ("Nov 30 – Dec 6", "Nov 23 – 29").
pub fn dates(week: &str) -> Result<(String, String, String)> {
    let start = monday(week)?;
    let end = start + Duration::days(6);
    let label = if start.month() == end.month() {
        format!("{} – {}", start.format("%b %-d"), end.day())
    } else {
        format!("{} – {}", start.format("%b %-d"), end.format("%b %-d"))
    };
    Ok((
        start.format("%Y-%m-%d").to_string(),
        end.format("%Y-%m-%d").to_string(),
        label,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn ids_and_labels() {
        assert_eq!(week_id(d(2026, 11, 30)), "2026-W49");
        assert_eq!(week_id(d(2026, 12, 6)), "2026-W49");
        assert_eq!(week_id(d(2021, 1, 3)), "2020-W53");
        assert_eq!(
            dates("2026-W49").unwrap(),
            (
                "2026-11-30".into(),
                "2026-12-06".into(),
                "Nov 30 – Dec 6".into()
            )
        );
        assert_eq!(dates("2026-W48").unwrap().2, "Nov 23 – 29");
        assert!(monday("2026-W54").is_err());
        assert!(monday("2026-49").is_err());
        assert!(monday("2026-W4").is_err());
        assert!(monday("+026-W01").is_err());
        assert!(monday("2026-W+1").is_err());
        assert_eq!(parse("2026-W01").unwrap(), "2026-W01");
    }

    #[test]
    fn tabs_roll_across_the_year() {
        assert_eq!(
            tab_weeks(d(2026, 12, 23)),
            ["2026-W52", "2026-W53", "2027-W01"]
        );
        assert_eq!(kind("2026-W48", d(2026, 12, 1)).unwrap(), WeekKind::Past);
        assert_eq!(kind("2026-W49", d(2026, 12, 1)).unwrap(), WeekKind::Current);
        assert_eq!(
            kind("2026-W51", d(2026, 12, 1)).unwrap(),
            WeekKind::Upcoming
        );
    }
}
