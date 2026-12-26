//! Lengths: a page width, a margin, a font size.
//!
//! One type for all of them, so that an option of the page can be given in any unit and is never
//! mistaken for a number of something else. It is written back in the unit that says it best.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Points in a millimeter. A point is 1/72 of an inch, an inch 25.4 mm.
const POINTS_PER_MM: f64 = 72.0 / 25.4;

/// How far a length may be from a round number of millimeters and still be written in
/// millimeters, in points. A hundredth of a point cannot be seen on a page.
const TOLERANCE: f64 = 0.01;

/// A length. It is kept in points (1/72 of an inch), the unit of type; in a file it is
/// written with its unit, `25mm` or `11pt`, the way a person would say it.
///
/// `Length(pub f64)` is a "newtype": a number wrapped in a type of its own, so that a
/// length cannot be mistaken for a ratio or a count.
///
/// ```
/// use decker_layout::Length;
///
/// let margin: Length = "25mm".parse()?;
/// assert!((margin.points() - 70.87).abs() < 0.01);
/// assert_eq!(margin.to_string(), "25mm");
/// assert_eq!(Length::points_of(11.0).to_string(), "11pt");
/// # Ok::<(), decker_layout::LengthError>(())
/// ```
// A window receives a length as it is written in a file: a text such as "25mm".
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default, ts_rs::TS, schemars::JsonSchema)]
#[ts(type = "string")]
#[schemars(with = "String")]
pub struct Length(pub f64);

/// A text that is not a length.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a length. Enter a number and a unit, such as 25mm, 11pt, 2.5cm or 1in.")]
pub struct LengthError(pub String);

impl Length {
    /// A length of so many points.
    pub fn points_of(points: f64) -> Length {
        Length(points)
    }

    /// A length of so many millimeters.
    pub fn mm(millimetres: f64) -> Length {
        Length(millimetres * POINTS_PER_MM)
    }

    /// The length in points.
    pub fn points(self) -> f64 {
        self.0
    }
}

/// `Display` is the trait behind `to_string()` and `{}` in `format!`: how a value is
/// printed for a person.
impl fmt::Display for Length {
    /// Writes the length in the unit that says it best: points when it is a whole number
    /// of points, millimeters when it is a whole or half number of millimeters, points
    /// with their decimals otherwise.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let points = self.0;
        if (points - points.round()).abs() < f64::EPSILON * 1024.0 {
            return write!(f, "{}pt", points.round());
        }
        let half_mm = (points / POINTS_PER_MM * 2.0).round() / 2.0;
        if (half_mm * POINTS_PER_MM - points).abs() < TOLERANCE {
            return write!(f, "{half_mm}mm");
        }
        write!(f, "{points}pt")
    }
}

/// `FromStr` is the trait behind `"25mm".parse()`.
impl std::str::FromStr for Length {
    type Err = LengthError;

    /// Reads a number and its unit: `pt`, `mm`, `cm` or `in`. A number alone is in
    /// points.
    fn from_str(text: &str) -> Result<Length, LengthError> {
        let text = text.trim();
        let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let unit = &text[digits.len()..];
        let number: f64 = digits.trim().parse().map_err(|_| LengthError(text.to_string()))?;
        let points = match unit {
            "pt" | "" => number,
            "mm" => number * POINTS_PER_MM,
            "cm" => number * 10.0 * POINTS_PER_MM,
            "in" => number * 72.0,
            _ => return Err(LengthError(text.to_string())),
        };
        Ok(Length(points))
    }
}

/// How a length is written in a file: as its text, `25mm`.
///
/// `Serialize` and `Deserialize` are the traits of the `serde` library, which turns values
/// into TOML and back. Most types get them from `#[derive(…)]`; they are written by hand
/// here because a length is a text in the file and a number in memory.
impl Serialize for Length {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Length {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Length, D::Error> {
        /// What a length may be in a file: a text with a unit, or a bare number of points.
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            /// `25mm`.
            Text(String),
            /// `70.87`.
            Number(f64),
        }
        match Written::deserialize(deserializer)? {
            Written::Text(text) => text.parse().map_err(serde::de::Error::custom),
            Written::Number(points) => Ok(Length(points)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_read_in_any_of_its_units() {
        let points = |text: &str| text.parse::<Length>().map(Length::points);
        assert_eq!(points("11pt"), Ok(11.0));
        assert_eq!(points(" 12 "), Ok(12.0));
        assert_eq!(points("1in"), Ok(72.0));
        assert!((points("2.5cm").unwrap() - 70.866).abs() < 0.001);
        assert_eq!(points("wide"), Err(LengthError("wide".into())));
        assert_eq!(points("3 parsecs"), Err(LengthError("3 parsecs".into())));
    }

    #[test]
    fn a_length_is_written_in_the_unit_that_says_it_best() {
        assert_eq!(Length::mm(210.0).to_string(), "210mm");
        assert_eq!(Length::mm(12.5).to_string(), "12.5mm");
        assert_eq!(Length(612.0).to_string(), "612pt");
        assert_eq!(Length(70.87).to_string(), "25mm", "close enough to 25 mm");
        assert_eq!(Length(11.96).to_string(), "11.96pt");
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        for length in [Length::mm(25.0), Length::mm(0.5), Length(11.0), Length(11.96), Length(0.0), Length::mm(297.0)] {
            let back: Length = length.to_string().parse().unwrap();
            assert_eq!(back, length, "{length}");
        }
    }
}
