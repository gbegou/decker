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

use decker_slides::{from_hsl, to_hsl, Colors};
use decker_text::{Color, Paint, Role, Tone};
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
/// drawings (formulas) and presentations (lengths of transitions), and the charts of
/// Office 2016 but maps (`cx4`), whose picture is taken.
const KNOWN_EXTENSIONS: [&str; 5] = ["a14", "p14", "cx", "cx1", "cx2"];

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
    /// The role of the color that `phClr` stands for, in the fills of the theme part.
    standing: Option<Role>,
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
        let mut scheme = Scheme { colors, ..Scheme::default() };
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

    /// The roles the color of a name may be, the likeliest first.
    fn roles_of(&self, name: &str) -> Vec<Role> {
        if name == STANDING {
            self.standing.into_iter().collect()
        } else {
            roles_of(name)
        }
    }

    /// As [`Scheme::map`], from the attributes of the node that says the names.
    pub(super) fn map_as(&mut self, names: Node<'_, '_>) {
        self.map(names.attributes().map(|one| (one.name(), one.value())));
    }

    /// The names a layout gives the colors in the place of its master's. Gives the color its text has then.
    pub(super) fn rename(&mut self, names: Node<'_, '_>) -> Option<Color> {
        self.map_as(names);
        let text = self.named("tx1");
        if let Some(roles) = &mut self.roles {
            roles.text = text.unwrap_or(roles.text);
        }
        text
    }

    /// As [`Scheme::color_in`], but a color of the theme that decker has a role for stays one, made lighter
    /// or darker or not: when the role gives that very color. One that is seen through stays so.
    pub(super) fn paint_in(&self, holder: Node<'_, '_>) -> Option<Paint> {
        let node = holder.children().filter(Node::is_element).find(|node| self.color(*node).is_some())?;
        let color = self.color(node)?;
        Some(self.themed(node, color).unwrap_or(Paint::Fixed(color)).seen_at(seen(node)))
    }

    /// The color of the theme a color node names, as it is or made lighter or darker, `color` being the
    /// color it means.
    fn themed(&self, node: Node<'_, '_>, color: Color) -> Option<Paint> {
        let roles = self.roles.as_ref()?;
        let name = node.attribute("val").filter(|_| node.tag_name().name() == "schemeClr")?;
        let light = lightened(node)?;
        let paint = |role| if light == 0 { Paint::Theme(role) } else { Paint::Toned(Tone { role, light }) };
        self.roles_of(name).into_iter().map(paint).find(|paint| roles.color(*paint) == color)
    }

    /// As [`Scheme::paint_in`], for a color that is a shade of the theme's, paler (`a:tint`). The nearest shade decker
    /// has of that role is taken, so that it follows the theme; when none is near, the color itself.
    pub(super) fn softened(&self, holder: Node<'_, '_>) -> Option<Paint> {
        let exact = self.paint_in(holder)?;
        if exact.role().is_some() {
            return Some(exact);
        }
        let node = holder.children().filter(Node::is_element).find(|node| self.color(*node).is_some())?;
        let near = self.nearest(node, self.color(node)?);
        Some(near.map_or(exact, |near| near.seen_at(exact.parts().1)))
    }

    /// The shade of a color of the theme that is nearest to `color`, a color made from the one a node names.
    fn nearest(&self, node: Node<'_, '_>, color: Color) -> Option<Paint> {
        let roles = self.roles.as_ref()?;
        let name = node.attribute("val").filter(|_| node.tag_name().name() == "schemeClr")?;
        let named = self.named(name)?;
        let role = self.roles_of(name).into_iter().find(|role| roles.role(*role) == named)?;
        let shades = (-19..=19).map(|step| Tone { role, light: step * 5 }).map(|tone| match tone.light {
            0 => Paint::Theme(role),
            _ => Paint::Toned(tone),
        });
        let far = |paint: &Paint| distance(roles.color(*paint), color);
        shades.min_by_key(far).filter(|paint| far(paint) <= NEAR)
    }

    /// Gives the color of a reference to the name it has inside the theme part (`phClr`).
    pub(super) fn stand_for(&mut self, paint: Paint, color: Color) {
        self.colors.insert(STANDING.to_string(), color);
        self.standing = if let Paint::Theme(role) = paint { Some(role) } else { None };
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

/// The name a fill of the theme part gives the color of what refers to it.
const STANDING: &str = "phClr";

/// How far apart two colors may be, on the channel where they differ most (of 255), for one to be taken for the
/// other: a difference that is seen only side by side.
const NEAR: u8 = 12;

/// The roles a color of the theme may be, by its name in the file, the likeliest first.
fn roles_of(name: &str) -> Vec<Role> {
    match name {
        "tx1" | "dk1" => vec![Role::Text, Role::Background],
        "bg1" | "lt1" => vec![Role::Background, Role::Text],
        "tx2" | "dk2" => vec![Role::Quiet],
        _ => Role::ALL.into_iter().filter(|role| crate::pptx::markup::slot(*role) == name).collect(),
    }
}

/// The largest difference between two colors on one channel.
fn distance(one: Color, other: Color) -> u8 {
    let channels = [(one.red, other.red), (one.green, other.green), (one.blue, other.blue)];
    channels.into_iter().map(|(one, other)| one.abs_diff(other)).max().unwrap_or(0)
}

/// How much of a color is seen (`a:alpha` in its node), in percent.
fn seen(color: Node<'_, '_>) -> u8 {
    let alpha = child(color, A, "alpha").and_then(|alpha| number(alpha, "val"));
    // Between 0 and 100, it fits.
    alpha.map_or(100, |alpha| (alpha / 1000.0).clamp(0.0, 100.0).round() as u8)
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

/// How much lighter (or darker, below 0) a color of the theme is made, in percent: 40 for `lumMod` 60 % and
/// `lumOff` 40 %, -25 for `lumMod` 75 % alone, 0 for none. `None` for any other change.
fn lightened(node: Node<'_, '_>) -> Option<i8> {
    let is_change = |child: &Node<'_, '_>| child.is_element() && child.tag_name().name() != "alpha";
    let changes: Vec<_> = node.children().filter(is_change).collect();
    let percent = |change: &Node<'_, '_>, name: &str| {
        let value = number(*change, "val").filter(|_| change.tag_name().name() == name)? / 1000.0;
        // A share with decimals is no choice of PowerPoint's palette: the color itself is kept.
        ((0.0..=100.0).contains(&value) && value.fract() == 0.0).then_some(value as i8)
    };
    match changes.as_slice() {
        [] => Some(0),
        [kept] => percent(kept, "lumMod").map(|kept| kept - 100).filter(|light| *light > -100),
        [kept, added] => {
            let (kept, added) = (percent(kept, "lumMod")?, percent(added, "lumOff")?);
            (kept + added == 100 && (1..100).contains(&added)).then_some(added)
        }
        _ => None,
    }
}

/// The light a channel of a color gives (both from 0 to 1), as sRGB defines it.
fn to_light(channel: f64) -> f64 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// The channel that gives this light: the reverse of [`to_light`].
fn from_light(light: f64) -> f64 {
    if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    }
}

/// A color changed by the children of its node: brightness scaled and moved (`lumMod`,
/// `lumOff`), saturation scaled (`satMod`), mixed with white (`tint`) or black (`shade`). How much of it is seen is read apart ([`seen`]).
///
/// PowerPoint mixes with white and black as light does, not as the numbers of the channels do: the blue
/// `4472C4` with a tint of 40 % is `CFD5EA` on its slides.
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
            "satMod" => {
                let (hue, saturation, lightness) = to_hsl(channels);
                channels = from_hsl(hue, (saturation * value).clamp(0.0, 1.0), lightness);
            }
            "tint" => channels = channels.map(|c| from_light(to_light(c) * value + 1.0 - value)),
            "shade" => channels = channels.map(|c| from_light(to_light(c) * value)),
            _ => {}
        }
    }
    let [red, green, blue] = channels.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color { red, green, blue }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_read_with_their_changes() {
        let text = format!(
            "<a:x xmlns:a=\"{A}\"><a:srgbClr val=\"FF0000\"/><a:schemeClr val=\"accent1\"><a:lumMod val=\"50000\"/>\
             </a:schemeClr><a:schemeClr val=\"accent1\"><a:tint val=\"40000\"/></a:schemeClr>\
             <a:srgbClr val=\"FFFFFF\"><a:shade val=\"50000\"/></a:srgbClr></a:x>"
        );
        let tree = roxmltree::Document::parse(&text).expect("well formed");
        let mut scheme = Scheme::default();
        scheme.colors.insert("accent1".into(), Color { red: 0x44, green: 0x72, blue: 0xC4 });
        let found: Vec<Option<Color>> = tree.root_element().children().map(|node| scheme.color(node)).collect();
        assert_eq!(found[0], Some(Color { red: 255, green: 0, blue: 0 }));
        assert_eq!(found[1], Some(Color { red: 0x20, green: 0x38, blue: 0x64 }));
        // The colors PowerPoint shows.
        assert_eq!(found[2], Some(Color { red: 0xCF, green: 0xD5, blue: 0xEA }));
        assert_eq!(found[3], Some(Color { red: 0xBC, green: 0xBC, blue: 0xBC }));
    }

    #[test]
    fn lengths_come_back_on_the_grid() {
        assert_eq!(points(731_520.0), 57.6);
        assert_eq!(on_grid(57.600_000_000_1), 57.6);
    }
}
