//! Colors that are seen through, and gradients: what a [`Paint`] can be beside one full color.
//!
//! Both are written as one word in the files (`accent/40`), as a plain color is, so that every place
//! that takes a color takes them too. They are built of [`Shade`]s: a gradient of colors of the theme
//! follows the theme.

use serde::{Deserialize, Serialize};

use crate::paint::{Paint, Role, Tone};
use crate::style::Color;

/// One full color: whatever a [`Paint`] can be, but a gradient or a color that is seen through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shade {
    /// A color of its own.
    Fixed(Color),
    /// The color the theme gives a role.
    Theme(Role),
    /// That color made lighter or darker.
    Toned(Tone),
}

impl From<Shade> for Paint {
    fn from(shade: Shade) -> Paint {
        match shade {
            Shade::Fixed(color) => Paint::Fixed(color),
            Shade::Theme(role) => Paint::Theme(role),
            Shade::Toned(tone) => Paint::Toned(tone),
        }
    }
}

/// A color that is seen through.
///
/// ```
/// use decker_text::{Clear, Role, Shade};
///
/// let clear = Clear::parse("accent/40").unwrap();
/// assert_eq!((clear.shade, clear.seen), (Shade::Theme(Role::Accent), 40));
/// assert_eq!(clear.to_string(), "accent/40");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
// Written as one word, as a tone is.
#[serde(into = "String", try_from = "String")]
pub struct Clear {
    /// The color.
    pub shade: Shade,
    /// How much of it is seen, in percent: 0 for nothing, 99 for nearly all.
    pub seen: u8,
}

impl Clear {
    /// Reads `accent/40`: a color and a percentage below 100. `None` for anything else.
    pub fn parse(text: &str) -> Option<Clear> {
        let (shade, seen) = text.split_once('/')?;
        let seen = whole(seen, 99)?;
        Some(Clear { shade: Paint::parse_shade(shade)?, seen })
    }
}

/// As [`Clear::parse`] reads it.
impl std::fmt::Display for Clear {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}/{}", Paint::from(self.shade), self.seen)
    }
}

/// A whole number in digits alone, up to `most`.
fn whole<N: std::str::FromStr + PartialOrd>(digits: &str, most: N) -> Option<N> {
    let plain = !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit());
    digits.parse().ok().filter(|number| plain && *number <= most)
}

/// A place of the point of a gradient, in percent: as far out as twice the size of what it fills.
fn place(text: &str) -> Option<i16> {
    let far: i16 = whole(text.strip_prefix('-').unwrap_or(text), 300)?;
    let place = if text.starts_with('-') { -far } else { far };
    (place >= Way::FARTHEST.0 && place <= Way::FARTHEST.1).then_some(place)
}

/// One color of a gradient.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stop {
    /// The color.
    pub shade: Shade,
    /// How much of it is seen, in percent: 100 for a full color.
    pub seen: u8,
    /// Where it is on the way, in percent.
    pub at: u8,
}

impl Stop {
    /// A stop of this paint at a place; of a gradient, its first color is taken.
    pub fn of(paint: Paint, at: u8) -> Stop {
        let (shade, seen) = paint.parts();
        Stop { shade, seen, at }
    }

    /// The color alone.
    pub fn paint(self) -> Paint {
        Paint::from(self.shade).seen_at(self.seen)
    }
}

/// How a gradient goes from its first color to its last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Way {
    /// Along a line, in degrees from 0 to 359: 0 to the right, 90 down, as PowerPoint counts.
    Line(u16),
    /// In circles around a point, in percent of the width and of the height: `50, 50` is the middle, `50, -80` is
    /// above. They reach the farthest corner, and are as wide for their height as what they fill.
    Around(i16, i16),
}

impl Way {
    /// The lowest and the highest place of a point.
    pub const FARTHEST: (i16, i16) = (-200, 300);
}

/// A gradient: a color that becomes another, and maybe others in between.
///
/// ```
/// use decker_text::{Blend, Role, Shade, Way};
///
/// let blend = Blend::parse("accent to #ffffff at 90").unwrap();
/// assert_eq!((blend.stops()[0].shade, blend.way), (Shade::Theme(Role::Accent), Way::Line(90)));
/// assert_eq!(blend.to_string(), "accent to #ffffff at 90");
/// let light = Blend::parse("#ffffff to accent/50 30% to accent/0 around 50 50").unwrap();
/// assert_eq!((light.stops()[1].at, light.stops()[2].seen, light.way), (30, 0, Way::Around(50, 50)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
// Written as a few words: a file and a script say it where they say a color.
#[serde(into = "String", try_from = "String")]
pub struct Blend {
    /// The colors, in their order; those from `count` on mean nothing, and are all the same.
    colors: [Stop; Blend::MOST],
    /// How many there are, 2 at least.
    count: u8,
    /// How it goes.
    pub way: Way,
}

/// What fills the places of colors a gradient does not have.
const NO_STOP: Stop = Stop { shade: Shade::Theme(Role::Text), seen: 100, at: 0 };

impl Blend {
    /// How many colors a gradient has at most. A paint is copied often: it has its colors in itself.
    pub const MOST: usize = 6;

    /// A gradient of these colors. `None` with fewer than two, with more than [`Blend::MOST`], or when they are not in
    /// the order of their places.
    pub fn new(stops: &[Stop], way: Way) -> Option<Blend> {
        if stops.len() < 2 || stops.len() > Blend::MOST || !stops.is_sorted_by_key(|stop| stop.at) {
            return None;
        }
        let mut colors = [NO_STOP; Blend::MOST];
        colors.iter_mut().zip(stops).for_each(|(place, stop)| *place = *stop);
        Some(Blend { colors, count: stops.len() as u8, way })
    }

    /// Its colors, two at least, in the order of their places.
    pub fn stops(&self) -> &[Stop] {
        self.colors.get(..usize::from(self.count)).unwrap_or(&self.colors)
    }

    /// Reads `accent to #ffffff at 90` or `accent to #ffffff around 50 50`: colors, each with its place (`30%`) or
    /// else at the same distance from its neighbors, then an angle below 360 or a point. `None` for anything else.
    pub fn parse(text: &str) -> Option<Blend> {
        let (colors, way) = match text.split_once(" around ") {
            Some((colors, point)) => {
                let (x, y) = point.split_once(' ')?;
                (colors, Way::Around(place(x)?, place(y)?))
            }
            None => {
                let (colors, angle) = text.split_once(" at ")?;
                (colors, Way::Line(whole(angle, 359)?))
            }
        };
        let words: Vec<&str> = colors.split(" to ").collect();
        let steps = words.len().saturating_sub(1).max(1);
        let stop = |(rank, word): (usize, &&str)| {
            let (paint, at) = match word.split_once(' ') {
                Some((paint, place)) => (paint, whole(place.strip_suffix('%')?, 100)?),
                None => (*word, u8::try_from(rank * 100 / steps).ok()?),
            };
            let paint = Paint::parse_shade(paint).map(Paint::from).or_else(|| Clear::parse(paint).map(Paint::Clear))?;
            Some(Stop::of(paint, at))
        };
        let stops: Option<Vec<Stop>> = words.iter().enumerate().map(stop).collect();
        Blend::new(&stops?, way)
    }

    /// The same gradient with its colors changed; how much of each is seen stays.
    #[must_use]
    pub fn map(mut self, change: impl Fn(Paint) -> Paint) -> Blend {
        for stop in self.colors.iter_mut().take(usize::from(self.count)) {
            stop.shade = change(stop.shade.into()).parts().0;
        }
        self
    }

    /// The colors on both sides of the middle, and how far the middle is from the first to the second, from 0 to 1.
    pub fn around_middle(&self) -> (Stop, Stop, f64) {
        let stops = self.stops();
        let after = stops.iter().position(|stop| stop.at >= 50).unwrap_or(stops.len() - 1);
        let (one, other) = (stops[after.saturating_sub(1)], stops[after]);
        let way = f64::from(other.at) - f64::from(one.at);
        let share = if way > 0.0 { (50.0 - f64::from(one.at)) / way } else { 1.0 };
        (one, other, share.clamp(0.0, 1.0))
    }
}

/// As [`Blend::parse`] reads it, with the places that are not the usual ones.
impl std::fmt::Display for Blend {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let steps = usize::from(self.count).saturating_sub(1).max(1);
        for (rank, stop) in self.stops().iter().enumerate() {
            if rank > 0 {
                out.write_str(" to ")?;
            }
            write!(out, "{}", stop.paint())?;
            if usize::from(stop.at) != rank * 100 / steps {
                write!(out, " {}%", stop.at)?;
            }
        }
        match self.way {
            Way::Line(angle) => write!(out, " at {angle}"),
            Way::Around(x, y) => write!(out, " around {x} {y}"),
        }
    }
}

/// How a paint that is written in words travels: as those words, whose form the schema says.
macro_rules! in_words {
    ($kind:ident, $pattern:literal, $what:literal) => {
        impl From<$kind> for String {
            fn from(paint: $kind) -> String {
                paint.to_string()
            }
        }

        impl TryFrom<String> for $kind {
            type Error = String;

            fn try_from(text: String) -> Result<$kind, String> {
                $kind::parse(&text).ok_or_else(|| format!("{text:?} is not {}", $what))
            }
        }

        impl schemars::JsonSchema for $kind {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                stringify!($kind).into()
            }

            fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
                schemars::json_schema!({ "type": "string", "pattern": $pattern })
            }
        }
    };
}

in_words!(Clear, "^[^ /]+/[0-9]{1,2}$", "a color that is seen through");
in_words!(Blend, "^\\S+( [0-9]+%)?( to \\S+( [0-9]+%)?)+ (at [0-9]+|around -?[0-9]+ -?[0-9]+)$", "a gradient");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again() {
        for text in [
            "accent/40",
            "#ff0000/0",
            "accent-25/99",
            "accent to #ffffff at 90",
            "accent to text to #ffffff at 0",
            "accent/50 10% to text+10 35% to #ffffff/0 at 359",
            "accent to #ffffff around 50 -80",
            "text to quiet to color1 to color2 to color3 to color4 at 1",
        ] {
            assert_eq!(Paint::parse(text).map(|paint| paint.to_string()).as_deref(), Some(text));
        }
        let evenly = Blend::parse("accent 0% to text 50% to #ffffff 100% at 0").expect("a gradient");
        assert_eq!(evenly.to_string(), "accent to text to #ffffff at 0");
    }

    #[test]
    fn what_is_neither_is_refused() {
        for wrong in [
            "accent/",
            "accent/100",
            "accent/+4",
            "accent/40/40",
            "accent to white at 3",
            "accent to text",
            "accent at 3",
            "accent to text at 360",
            "accent to text around 50",
            "accent to text around 50 301",
            "accent 60% to text 40% at 0",
            "accent 60 to text at 0",
            "text to text at 1 to text at 2",
            "text to text to text to text to text to text to text at 1",
        ] {
            assert_eq!(Paint::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_middle_is_between_its_neighbors() {
        let middle = |text: &str| {
            let (one, other, share) = Blend::parse(text).expect("a gradient").around_middle();
            (one.at, other.at, share)
        };
        assert_eq!(middle("text to accent at 0"), (0, 100, 0.5));
        assert_eq!(middle("text to accent 40% to quiet at 0"), (40, 100, 10.0 / 60.0));
        assert_eq!(middle("text to accent 20% at 0"), (0, 20, 1.0));
        assert_eq!(middle("text 70% to accent at 0"), (70, 70, 1.0));
    }
}
