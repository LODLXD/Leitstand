//! Calendar boundaries in Europe/Berlin. Times are unix seconds throughout.

use chrono::{Datelike, Duration, NaiveTime, TimeZone};
use chrono_tz::Europe::Berlin;

/// A working day ends at 4 am, not at midnight: a session from 10 pm to
/// 1 am belongs to the evening it started in, and the clock on the device
/// does not jump to zero at midnight. Only the "today" and "week" counters
/// use this; the calendar shows plain calendar days.
pub const DAY_START_HOUR: u32 = 4;

fn at_day_start(date: chrono::NaiveDate) -> i64 {
    let t = date.and_time(NaiveTime::from_hms_opt(DAY_START_HOUR, 0, 0).expect("valid hour"));
    // 4 am is never inside a DST gap in Berlin (it switches at 2 to 3 am)
    Berlin.from_local_datetime(&t).earliest().expect("4 am exists").timestamp()
}

/// The local date whose working day contains `now`.
fn working_date(now: i64) -> chrono::NaiveDate {
    let local = Berlin.timestamp_opt(now, 0).single().expect("valid timestamp");
    (local - Duration::hours(DAY_START_HOUR as i64)).date_naive()
}

/// Start of the working day that contains `now`.
pub fn day_start(now: i64) -> i64 {
    at_day_start(working_date(now))
}

/// Start of the working week (Monday, 4 am) that contains `now`.
pub fn week_start(now: i64) -> i64 {
    let date = working_date(now);
    at_day_start(date - Duration::days(date.weekday().num_days_from_monday() as i64))
}

/// `1:42:07`
pub fn clock(secs: i64) -> String {
    let s = secs.max(0);
    format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

/// `4:15h`
pub fn hours(secs: i64) -> String {
    let s = secs.max(0);
    format!("{}:{:02}h", s / 3600, s % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2026-11-25 17:30 in Berlin (CET, UTC+1), a Wednesday
    const NOW: i64 = 1_795_624_200;

    #[test]
    fn day_and_week_start_in_berlin() {
        assert_eq!(day_start(NOW), 1_795_561_200 + 4 * 3600); // 2026-11-25 04:00 CET
        assert_eq!(week_start(NOW), 1_795_388_400 + 4 * 3600); // Monday 2026-11-23 04:00 CET
    }

    #[test]
    fn the_night_belongs_to_the_evening_before() {
        let one_am_thursday = 1_795_561_200 + 86_400 + 3600; // 2026-11-26 01:00 CET
        assert_eq!(day_start(one_am_thursday), 1_795_561_200 + 4 * 3600); // still Wednesday
        // Monday 2 am still belongs to the week before
        let monday_2am = 1_795_388_400 + 2 * 3600;
        assert_eq!(week_start(monday_2am), 1_795_388_400 - 7 * 86_400 + 4 * 3600);
    }

    #[test]
    fn formats() {
        assert_eq!(clock(6127), "1:42:07");
        assert_eq!(hours(15_300), "4:15h");
        assert_eq!(clock(-5), "0:00:00");
    }
}
