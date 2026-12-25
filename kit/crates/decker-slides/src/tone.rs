//! Colors made lighter or darker, as PowerPoint does it: by their lightness, with their hue and
//! their saturation kept.

use decker_text::Color;

/// Red, green and blue (0 to 1) as hue (0 to 1), saturation and lightness.
pub fn to_hsl([red, green, blue]: [f64; 3]) -> (f64, f64, f64) {
    let (high, low) = (red.max(green).max(blue), red.min(green).min(blue));
    let lightness = (high + low) / 2.0;
    let spread = high - low;
    if spread == 0.0 {
        return (0.0, 0.0, lightness);
    }
    let saturation = spread / (1.0 - (2.0 * lightness - 1.0).abs());
    let hue = if high == red {
        ((green - blue) / spread).rem_euclid(6.0)
    } else if high == green {
        (blue - red) / spread + 2.0
    } else {
        (red - green) / spread + 4.0
    };
    (hue / 6.0, saturation, lightness)
}

/// Hue, saturation and lightness (0 to 1) as red, green and blue.
pub fn from_hsl(hue: f64, saturation: f64, lightness: f64) -> [f64; 3] {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue * 6.0;
    let second = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
    let (red, green, blue) = match sector as u8 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let base = lightness - chroma / 2.0;
    [red + base, green + base, blue + base]
}

/// A color made lighter by a percentage of the way to white, or darker when it is negative: the "Lighter 40%"
/// and "Darker 25%" of PowerPoint.
///
/// ```
/// use decker_slides::toned;
/// use decker_text::Color;
///
/// let blue = Color::from_hex("#4472c4").unwrap();
/// assert_eq!(toned(blue, 40).to_hex(), "#8faadc");
/// assert_eq!(toned(blue, -25).to_hex(), "#2f5597");
/// ```
pub fn toned(color: Color, light: i8) -> Color {
    let share = f64::from(light) / 100.0;
    let (hue, saturation, lightness) = to_hsl([color.red, color.green, color.blue].map(|part| f64::from(part) / 255.0));
    let kept = lightness * (1.0 - share.abs());
    let channels = from_hsl(hue, saturation, if share > 0.0 { kept + share } else { kept });
    let [red, green, blue] = channels.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color { red, green, blue }
}
