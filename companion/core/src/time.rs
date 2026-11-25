//! Calendar boundaries in Europe/Berlin. Times are unix seconds throughout.

use chrono::{Datelike, Duration, NaiveTime, TimeZone};
use chrono_tz::Europe::Berlin;

/// Start of the local day that contains `now`.
pub fn day_start(now: i64) -> i64 {
    let local = Berlin.timestamp_opt(now, 0).single().expect("valid timestamp");
    let midnight = local.date_naive().and_time(NaiveTime::MIN);
    // A day can start in a DST gap only in theory (Berlin switches at 2-3 am)
    Berlin.from_local_datetime(&midnight).earliest().expect("midnight exists").timestamp()
}

/// Start of the local week (Monday) that contains `now`.
pub fn week_start(now: i64) -> i64 {
    let local = Berlin.timestamp_opt(now, 0).single().expect("valid timestamp");
    let days_back = local.weekday().num_days_from_monday() as i64;
    let monday = (local.date_naive() - Duration::days(days_back)).and_time(NaiveTime::MIN);
    Berlin.from_local_datetime(&monday).earliest().expect("midnight exists").timestamp()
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
        assert_eq!(day_start(NOW), 1_795_561_200); // 2026-11-25 00:00 CET
        assert_eq!(week_start(NOW), 1_795_388_400); // Monday 2026-11-23 00:00 CET
    }

    #[test]
    fn formats() {
        assert_eq!(clock(6127), "1:42:07");
        assert_eq!(hours(15_300), "4:15h");
        assert_eq!(clock(-5), "0:00:00");
    }
}
