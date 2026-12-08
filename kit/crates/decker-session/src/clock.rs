//! The date and time, written as tracked changes and comments are signed.

use std::time::{SystemTime, UNIX_EPOCH};

/// Now, as ISO 8601 in UTC: `2026-12-07T14:30:00Z`.
pub fn now() -> String {
    // The system counts seconds since the start of 1970. A clock set before that gives
    // an error, read here as 0.
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    iso(seconds)
}

/// A number of seconds since the start of 1970, as ISO 8601 in UTC.
fn iso(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = date(days);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// The year, month and day of a number of days since 1 January 1970.
///
/// The standard library has no calendar. This is the usual way to count one: years are
/// taken to start on 1 March, so that the day a leap year adds comes last, and time is
/// cut in stretches of 400 years (146 097 days), which all have the same shape.
fn date(days: u64) -> (u64, u64, u64) {
    // Days since 1 March of year 0.
    let days = days + 719_468;
    let (era, day_of_era) = (days / 146_097, days % 146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // The month counted from March (0) to February (11).
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let (month, next_year) = if month < 10 { (month + 3, 0) } else { (month - 9, 1) };
    (era * 400 + year_of_era + next_year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_are_written_as_a_date_and_a_time() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z", "a leap day");
        assert_eq!(iso(1_796_653_799), "2026-12-07T14:29:59Z");
        assert_eq!(now().len(), 20);
    }
}
