//! The time as the log and the names of its files write it, in UTC.
//!
//! Written by hand from the seconds since 1970, to need no date library for one line.

use std::time::{SystemTime, UNIX_EPOCH};

/// A moment as the log writes it: `2026-12-22T14:05:09.123Z`.
pub(crate) fn timestamp(moment: SystemTime) -> String {
    let since = moment.duration_since(UNIX_EPOCH).unwrap_or_default();
    let (days, rest) = (since.as_secs() / 86_400, since.as_secs() % 86_400);
    let (year, month, day) = civil_date(days);
    let (hours, minutes, seconds) = (rest / 3600, rest % 3600 / 60, rest % 60);
    format!("{year:04}-{month:02}-{day:02}T{hours:02}:{minutes:02}:{seconds:02}.{:03}Z", since.subsec_millis())
}

/// The present moment as the name of a file: `2026-12-22-140509`.
pub(crate) fn file_stamp() -> String {
    timestamp(SystemTime::now()).chars().take(19).filter(|c| *c != ':').collect::<String>().replace('T', "-")
}

/// The year, month and day of a number of days since 1970-01-01: the method of Howard
/// Hinnant's `civil_from_days` (eras of 400 years, years starting in March).
fn civil_date(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_moment_is_written_in_utc() {
        assert_eq!(timestamp(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        // 2024-02-29 (a leap day) at 12:34:56 and a quarter.
        assert_eq!(timestamp(UNIX_EPOCH + Duration::from_millis(1_709_210_096_250)), "2024-02-29T12:34:56.250Z");
        assert_eq!(timestamp(UNIX_EPOCH + Duration::from_secs(1_798_761_599)), "2026-12-31T23:59:59.000Z");
    }

    #[test]
    fn a_file_is_named_by_the_moment_without_colons() {
        let stamp = file_stamp();
        assert_eq!(stamp.len(), "2026-12-22-140509".len());
        assert!(stamp.chars().all(|c| c.is_ascii_digit() || c == '-'), "{stamp}");
    }
}
