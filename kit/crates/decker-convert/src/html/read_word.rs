//! Word's lists.
//!
//! Word does not put its lists in `<ul>` and `<ol>`: each item is a paragraph with a
//! style `mso-list:l0 level2 lfo1`, whose first characters are the bullet or the number
//! it draws itself, in a span marked `mso-list:Ignore`. The level is in the style and
//! whether the list is numbered is read from that marker.

use dom_query::NodeRef;

use super::read::Role;
use super::read_inline::{declarations, descendants_named};

/// The role of a paragraph that Word made an item of a list; `None` for any other.
pub(super) fn list_role(paragraph: &NodeRef) -> Option<Role> {
    let value = declarations(paragraph).into_iter().find(|(name, _)| name == "mso-list").map(|(_, value)| value)?;
    if value == "ignore" || value == "none" {
        return None;
    }
    // "l0 level2 lfo1": the number after `level` counts from 1.
    let level = value
        .split_whitespace()
        .find_map(|word| word.strip_prefix("level")?.parse::<u8>().ok())
        .map_or(0, |level| level.saturating_sub(1));
    Some(Role::Item { level, ordered: is_numbered(&marker_of(paragraph)), start: None, done: false })
}

/// What Word wrote as the bullet or the number of an item: the text of the span it marked
/// `mso-list:Ignore`.
fn marker_of(paragraph: &NodeRef) -> String {
    descendants_named(paragraph, "span")
        .iter()
        .find(|span| declarations(span).iter().any(|(name, value)| name == "mso-list" && value == "ignore"))
        .map(|span| span.text().trim().to_string())
        .unwrap_or_default()
}

/// Whether a marker is a number or a letter ("1.", "a)", "iv.") rather than a bullet
/// (a dot, a square, a dash in a symbol font).
fn is_numbered(marker: &str) -> bool {
    let body = marker.trim_end_matches(['.', ')']);
    body.len() < marker.len() && !body.is_empty() && body.len() <= 4 && body.chars().all(char::is_alphanumeric)
}
