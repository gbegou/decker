//! Names of files that every system takes.

/// The characters Windows refuses in a name.
const REFUSED: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// The names Windows keeps for its devices, whatever their extension.
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];

/// A name for a new file, as close to `name` as every system allows: a document made on Linux with a picture
/// `a:b?.png` could not be unpacked on Windows. `name` is the last part of a path, without its folders.
///
/// ```
/// use decker_disk::portable;
///
/// assert_eq!(portable("Größe 2.png"), "Größe 2.png");
/// assert_eq!((portable("a:b?.png"), portable("CON.png")), ("a-b-.png".into(), "_CON.png".into()));
/// // Windows drops the dots and the spaces at the end of a name.
/// assert_eq!(portable("tank. "), "tank");
/// ```
#[must_use]
pub fn portable(name: &str) -> String {
    let kept: String = name.chars().map(|c| if REFUSED.contains(&c) || c.is_control() { '-' } else { c }).collect();
    let kept = kept.trim_end_matches(['.', ' ']);
    let stem = kept.split('.').next().unwrap_or_default().trim_end().to_lowercase();
    // `COM1` to `COM9` and `LPT1` to `LPT9`.
    let port = stem.strip_prefix("com").or_else(|| stem.strip_prefix("lpt"));
    let is_port = port.is_some_and(|number| matches!(number.as_bytes(), [b'1'..=b'9']));
    if DEVICES.contains(&stem.as_str()) || is_port {
        format!("_{kept}")
    } else {
        kept.to_string()
    }
}
