//! Document model, native format and SVG renderer of decker.
//!
//! The native format is a folder `<name>.deck/` holding `deck.json` (the
//! [`Deck`] model, serialized, with a `version` field) and `assets/` for
//! binary files (images). A single-file zip of that folder comes later.
//!
//! Coordinates are in points (1/72 inch), origin at the top-left corner of
//! the slide. A 16:9 slide is 960 x 540 points.

pub mod bib;
pub mod cite;
pub mod model;
pub mod native;
pub mod notations;
pub mod paper;
pub mod svg;
pub mod text;
pub mod themes;
pub mod transfer;
pub mod vars;

pub use model::*;
pub use svg::{MathImage, MathRenderer, NoMath};
pub use themes::{ThemeSet, PLACEHOLDER_PROPS};

/// Now, as ISO 8601 in UTC (`2026-12-06T10:30:00Z`): the date of a
/// tracked change.
pub fn iso_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    iso_date(secs)
}

/// Seconds since 1970 as ISO 8601 in UTC (the days by Howard Hinnant's
/// civil-from-days).
pub fn iso_date(secs: u64) -> String {
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

#[cfg(test)]
mod date_tests {
    #[test]
    fn dates_are_iso() {
        assert_eq!(super::iso_date(0), "1970-01-01T00:00:00Z");
        assert_eq!(super::iso_date(1_796_576_026), "2026-12-06T16:53:46Z");
        assert_eq!(super::iso_date(951_782_400), "2000-02-29T00:00:00Z");
    }
}
