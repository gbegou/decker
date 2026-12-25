//! Reading PowerPoint's XML: its namespaces, small helpers to find nodes, its units, and
//! its colors.
//!
//! PowerPoint's parts mix PresentationML (`p:`, slides and placeholders) and DrawingML
//! (`a:`, shapes, text and colors). A node is tested with [`is`] and found with
//! [`child`]; markup that offers a choice to the programs that know an extension
//! (`mc:AlternateContent`) is read through [`chosen`].
//!
//! Colors are written as they are (`a:srgbClr`), as one of the theme's twelve
//! (`a:schemeClr val="accent1"`), or as a color of the system (`a:sysClr`), and may be
//! changed by children: lighter or darker (`a:lumMod`, `a:lumOff`, `a:tint`, `a:shade`).
//! [`Scheme`] holds the theme's twelve and works out the color meant.

use std::collections::HashMap;

use decker_slides::Colors;
use decker_text::{Color, Paint, Role};
use roxmltree::Node;

/// PresentationML, PowerPoint's own namespace (`p:`).
pub(super) const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

/// DrawingML, the namespace of shapes, text and colors (`a:`).
pub(super) const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// The namespace of relationships (`r:`), whose ids name pictures, links and parts.
pub(super) const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// The namespace of markup compatibility (`mc:`), which offers extensions.
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The extensions this reader understands in `mc:AlternateContent`: Office 2010's
/// drawings (formulas) and presentations (lengths of transitions).
const KNOWN_EXTENSIONS: [&str; 2] = ["a14", "p14"];

/// English Metric Units in a point.
const EMU_PER_POINT: f64 = 12_700.0;

/// Whether a node is the element `name` of the namespace `namespace`.
pub(super) fn is(node: Node<'_, '_>, namespace: &str, name: &str) -> bool {
    node.is_element() && node.tag_name().namespace() == Some(namespace) && node.tag_name().name() == name
}

/// The first child of a node that is the element `name` of `namespace`.
///
/// `'a` and `'input` are the lifetimes of the tree and of the text it was read from: the
/// child found lives as long as the node it was found in.
pub(super) fn child<'a, 'input>(node: Node<'a, 'input>, namespace: &str, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|candidate| is(*candidate, namespace, name))
}

/// The children of a node that are the element `name` of `namespace`.
pub(super) fn children<'a, 'input>(
    node: Node<'a, 'input>,
    namespace: &'a str,
    name: &'a str,
) -> impl Iterator<Item = Node<'a, 'input>> + 'a {
    node.children().filter(move |candidate| is(*candidate, namespace, name))
}

/// The first node under a node (at any depth) that is the element `name` of `namespace`.
pub(super) fn descendant<'a, 'input>(node: Node<'a, 'input>, namespace: &str, name: &str) -> Option<Node<'a, 'input>> {
    node.descendants().find(|candidate| is(*candidate, namespace, name))
}

/// A number written in an attribute; `None` when there is none or it is not a number.
pub(super) fn number(node: Node<'_, '_>, name: &str) -> Option<f64> {
    node.attribute(name)?.trim().parse().ok()
}

/// An attribute of the namespace of relationships (`r:id`, `r:embed`).
pub(super) fn relation<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attribute((R, name))
}

/// Whether a switch is on: `b="1"` or `b="true"`.
pub(super) fn on(node: Node<'_, '_>, name: &str) -> Option<bool> {
    node.attribute(name).map(|value| matches!(value, "1" | "true" | "on"))
}

/// A length in English Metric Units as points.
pub(super) fn points(emu: f64) -> f64 {
    emu / EMU_PER_POINT
}

/// A number of points brought to the nearest English Metric Unit, the grid PowerPoint
/// measures on: a length worked out from others comes back as it was written.
pub(super) fn on_grid(points: f64) -> f64 {
    (points * EMU_PER_POINT).round() / EMU_PER_POINT
}

/// The children of a node to read, with each `mc:AlternateContent` among them replaced
/// by what it offers that this reader understands (see [`chosen`]).
pub(super) fn elements<'a, 'input>(node: Node<'a, 'input>) -> Vec<Node<'a, 'input>> {
    let mut out = Vec::new();
    for candidate in node.children().filter(Node::is_element) {
        if is(candidate, MC, "AlternateContent") {
            if let Some(choice) = chosen(candidate) {
                out.extend(choice.children().filter(Node::is_element));
            }
        } else {
            out.push(candidate);
        }
    }
    out
}

/// What an `mc:AlternateContent` offers that this reader understands: the first choice
/// whose extensions it knows, else the fallback.
pub(super) fn chosen<'a, 'input>(node: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    let known = |choice: &Node<'_, '_>| {
        choice
            .attribute("Requires")
            .is_some_and(|needs| needs.split_whitespace().all(|one| KNOWN_EXTENSIONS.contains(&one)))
    };
    children(node, MC, "Choice").find(known).or_else(|| child(node, MC, "Fallback"))
}

/// The twelve colors of a theme, by their names (`dk1`, `accent1`, `hlink`), with the
/// names text and backgrounds use for them (`tx1` is `dk1`, `bg1` is `lt1`).
#[derive(Debug, Clone, Default)]
pub(super) struct Scheme {
    /// The colors, by name.
    colors: HashMap<String, Color>,
    /// What the roles of the theme are where the scheme is used, once the theme is read.
    pub roles: Option<Colors>,
}

impl Scheme {
    /// The colors of a theme's `a:clrScheme`.
    pub(super) fn read(scheme: Node<'_, '_>) -> Scheme {
        let mut colors = HashMap::new();
        let empty = Scheme::default();
        for entry in scheme.children().filter(Node::is_element) {
            if let Some(color) = empty.color_in(entry) {
                colors.insert(entry.tag_name().name().to_string(), color);
            }
        }
        let mut scheme = Scheme { colors, roles: None };
        // The names of Office's usual mapping, for a master that has none.
        scheme.map([("tx1", "dk1"), ("bg1", "lt1"), ("tx2", "dk2"), ("bg2", "lt2")].into_iter());
        scheme
    }

    /// Gives names to colors of the scheme, as the mapping of a master does (`p:clrMap`): a dark
    /// design maps its background (`bg1`) to the dark color (`dk1`).
    pub(super) fn map<'n>(&mut self, names: impl Iterator<Item = (&'n str, &'n str)>) {
        let found: Vec<_> = names.filter_map(|(alias, name)| Some((alias.to_string(), self.named(name)?))).collect();
        self.colors.extend(found);
    }

    /// As [`Scheme::color_in`], but a color of the theme that decker has a role for stays one: when it is
    /// used as it is, and the role has that very color.
    pub(super) fn paint_in(&self, holder: Node<'_, '_>) -> Option<Paint> {
        let node = holder.children().filter(Node::is_element).find(|node| self.color(*node).is_some())?;
        let color = self.color(node)?;
        Some(self.role(node, color).map_or(Paint::Fixed(color), Paint::Theme))
    }

    /// The role a color node names, `color` being the color it means.
    fn role(&self, node: Node<'_, '_>, color: Color) -> Option<Role> {
        let roles = self.roles.as_ref()?;
        let changes = node.children().any(|child| child.is_element());
        let name = node.attribute("val").filter(|_| node.tag_name().name() == "schemeClr" && !changes)?;
        let candidates = match name {
            "tx1" | "dk1" => vec![Role::Text, Role::Background],
            "bg1" | "lt1" => vec![Role::Background, Role::Text],
            "tx2" | "dk2" => vec![Role::Quiet],
            _ => Role::ALL.into_iter().filter(|role| crate::pptx::markup::slot(*role) == name).collect(),
        };
        candidates.into_iter().find(|role| roles.role(*role) == color)
    }

    /// A color of the scheme by its name.
    pub(super) fn named(&self, name: &str) -> Option<Color> {
        self.colors.get(name).copied()
    }

    /// The color inside a node that holds one (`a:solidFill`, `a:accent1`, `a:to`): its
    /// first child that is a color, changed by that child's own children.
    pub(super) fn color_in(&self, holder: Node<'_, '_>) -> Option<Color> {
        holder.children().filter(Node::is_element).find_map(|node| self.color(node))
    }

    /// A color node (`a:srgbClr`, `a:schemeClr`…) as the color it means.
    pub(super) fn color(&self, node: Node<'_, '_>) -> Option<Color> {
        if node.tag_name().namespace() != Some(A) {
            return None;
        }
        let base = match node.tag_name().name() {
            "srgbClr" => hex(node.attribute("val")?)?,
            "schemeClr" => self.named(node.attribute("val")?)?,
            "sysClr" => hex(node.attribute("lastClr").unwrap_or("000000"))?,
            "prstClr" => preset(node.attribute("val")?)?,
            "scrgbClr" => {
                let part = |name: &str| (number(node, name).unwrap_or(0.0) / 100_000.0 * 255.0).round() as u8;
                Color { red: part("r"), green: part("g"), blue: part("b") }
            }
            _ => return None,
        };
        Some(changed(base, node))
    }
}

/// Six hexadecimal digits as a color.
pub(super) fn hex(value: &str) -> Option<Color> {
    let value = value.trim().trim_start_matches('#');
    if value.len() != 6 {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(value.get(at..at + 2)?, 16).ok();
    Some(Color { red: part(0)?, green: part(2)?, blue: part(4)? })
}

/// The few named colors of DrawingML (`a:prstClr`) that files use.
fn preset(name: &str) -> Option<Color> {
    let (red, green, blue) = match name {
        "black" => (0, 0, 0),
        "white" => (255, 255, 255),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "blue" => (0, 0, 255),
        "yellow" => (255, 255, 0),
        "gray" | "grey" => (128, 128, 128),
        _ => return None,
    };
    Some(Color { red, green, blue })
}

/// A color changed by the children of its node: brightness scaled and moved (`lumMod`,
/// `lumOff`), mixed with white (`tint`) or black (`shade`). Transparency is not kept.
fn changed(color: Color, node: Node<'_, '_>) -> Color {
    let mut channels = [f64::from(color.red), f64::from(color.green), f64::from(color.blue)].map(|c| c / 255.0);
    for change in node.children().filter(Node::is_element) {
        let Some(value) = number(change, "val").map(|value| value / 100_000.0) else { continue };
        match change.tag_name().name() {
            "lumMod" | "lumOff" => {
                let (hue, saturation, lightness) = to_hsl(channels);
                let lightness =
                    if change.tag_name().name() == "lumMod" { lightness * value } else { lightness + value };
                channels = from_hsl(hue, saturation, lightness.clamp(0.0, 1.0));
            }
            "tint" => channels = channels.map(|c| c + (1.0 - c) * (1.0 - value)),
            "shade" => channels = channels.map(|c| c * value),
            _ => {}
        }
    }
    let [red, green, blue] = channels.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color { red, green, blue }
}

/// Red, green and blue (0 to 1) as hue (0 to 1), saturation and lightness.
fn to_hsl([red, green, blue]: [f64; 3]) -> (f64, f64, f64) {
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
fn from_hsl(hue: f64, saturation: f64, lightness: f64) -> [f64; 3] {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_read_with_their_changes() {
        let text = format!(
            "<a:x xmlns:a=\"{A}\"><a:srgbClr val=\"FF0000\"/><a:schemeClr val=\"accent1\"><a:lumMod val=\"50000\"/>\
             </a:schemeClr><a:srgbClr val=\"000000\"><a:tint val=\"50000\"/></a:srgbClr></a:x>"
        );
        let tree = roxmltree::Document::parse(&text).expect("well formed");
        let mut scheme = Scheme::default();
        scheme.colors.insert("accent1".into(), Color { red: 0x44, green: 0x72, blue: 0xC4 });
        let found: Vec<Option<Color>> = tree.root_element().children().map(|node| scheme.color(node)).collect();
        assert_eq!(found[0], Some(Color { red: 255, green: 0, blue: 0 }));
        assert_eq!(found[1], Some(Color { red: 0x20, green: 0x38, blue: 0x64 }));
        assert_eq!(found[2], Some(Color { red: 128, green: 128, blue: 128 }));
    }

    #[test]
    fn lengths_come_back_on_the_grid() {
        assert_eq!(points(731_520.0), 57.6);
        assert_eq!(on_grid(57.600_000_000_1), 57.6);
    }
}
