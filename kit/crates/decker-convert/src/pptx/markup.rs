//! Small pieces of DrawingML and PresentationML, the XML of PowerPoint, and its units.
//!
//! PowerPoint measures in several units: positions and sizes in English Metric Units
//! (12 700 to the point, as Word's pictures), sizes of type in hundredths of a point,
//! angles in 60 000ths of a degree, and shares (a crop, a scale) in 100 000ths. The
//! functions here turn decker's values into each; the importer turns them back.
//!
//! Shapes, text and colors are DrawingML (`a:`), shared with Word's pictures; slides,
//! layouts and placeholders are PresentationML (`p:`).

use decker_slides::{Dash, Rect, Stroke};
use decker_text::{Color, Paint, Role, Shade, Tone, Way};

pub(super) use crate::docx::markup::{emu, HEAD};
pub(super) use crate::math::omml::xml;

/// The namespaces of the parts that hold shapes: PowerPoint's own (`p:`), DrawingML
/// (`a:`), relationships (`r:`), math (`m:`), and the extensions of Office 2010 a
/// formula and a transition need (`a14:`, `p14:`), with the markup that offers them to
/// the programs that know them (`mc:`).
pub(super) const NAMESPACES: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
     xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
     xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" \
     xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\" \
     xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" \
     xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\" \
     xmlns:p14=\"http://schemas.microsoft.com/office/powerpoint/2010/main\"";

/// The namespace of DrawingML alone, for the theme part.
pub(super) const DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// The name of the colors of a theme that chose none: decker's own, which the importer takes as no
/// choice either.
pub(crate) const OWN_COLORS: &str = "decker";

/// The name Office gives its own colors and fonts in a theme: what is so named is not
/// a choice of the presentation's (see `from_pptx`).
pub(crate) const OFFICE: &str = "Office";

/// The start of every list of shapes (`p:spTree`): the group the list itself is, which
/// PowerPoint wants with id 1 and no size.
pub(super) const TREE_START: &str = "<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/>\
     </p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/>\
     <a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";

/// A size of type in points as hundredths of a point, PowerPoint's unit for sizes of type.
pub(super) fn hundredths(points: f64) -> i64 {
    // `as` turns the rounded number into an integer; sizes of type fit easily.
    (points * 100.0).round() as i64
}

/// An angle in degrees as 60 000ths of a degree, PowerPoint's unit for rotations.
pub(super) fn angle(degrees: f64) -> i64 {
    (degrees * 60_000.0).round() as i64
}

/// A share (0.25 for a quarter) as 100 000ths, PowerPoint's unit for crops and scales.
pub(super) fn share(fraction: f64) -> i64 {
    (fraction * 100_000.0).round() as i64
}

/// The name DrawingML has for the color of a role: those of text and backgrounds are the names the
/// master maps (`p:clrMap`), and the palette follows the accent.
pub(crate) fn slot(role: Role) -> &'static str {
    match role {
        Role::Text => "tx1",
        Role::Background => "bg1",
        Role::Quiet => "tx2",
        Role::Accent => "accent1",
        Role::Color1 => "accent2",
        Role::Color2 => "accent3",
        Role::Color3 => "accent4",
        Role::Color4 => "accent5",
        Role::Color5 => "accent6",
    }
}

/// A color as DrawingML writes it: `<a:srgbClr val="1F4E79"/>`, or `<a:schemeClr val="accent1"/>` for a
/// color of the theme. Of a gradient, the first color: this is for the places where the file can only have one.
pub(super) fn rgb(paint: impl Into<Paint>) -> String {
    let (shade, seen) = paint.into().parts();
    let part = |name: &str, percent: i8| format!("<a:{name} val=\"{}\"/>", i32::from(percent) * 1000);
    let (kind, value, mut changes) = match shade {
        Shade::Fixed(color) => ("srgbClr", hex(color), String::new()),
        Shade::Theme(role) => ("schemeClr", slot(role).to_string(), String::new()),
        Shade::Toned(Tone { role, light }) => {
            let added = if light > 0 { part("lumOff", light) } else { String::new() };
            ("schemeClr", slot(role).to_string(), part("lumMod", 100 - light.abs()) + &added)
        }
    };
    if seen < 100 {
        changes += &format!("<a:alpha val=\"{}\"/>", u32::from(seen) * 1000);
    }
    if changes.is_empty() {
        format!("<a:{kind} val=\"{value}\"/>")
    } else {
        format!("<a:{kind} val=\"{value}\">{changes}</a:{kind}>")
    }
}

/// A color as six hexadecimal digits.
pub(super) fn hex(color: Color) -> String {
    crate::docx::markup::color(color)
}

/// What something is painted with: one color, or a gradient.
pub(super) fn solid(color: impl Into<Paint>) -> String {
    let color = color.into();
    if let Paint::Blend(blend) = color {
        let stops: String = (blend.stops().iter())
            .map(|stop| format!("<a:gs pos=\"{}\">{}</a:gs>", u32::from(stop.at) * 1000, rgb(stop.paint())))
            .collect();
        let way = match blend.way {
            // Angles are in sixty-thousandths of a degree.
            Way::Line(angle) => format!("<a:lin ang=\"{}\" scaled=\"0\"/>", u32::from(angle) * 60_000),
            // The point, as a rectangle without a size: how far each of its sides is from that of the shape.
            Way::Around(x, y) => {
                let far = |percent: i16| i32::from(percent) * 1000;
                format!(
                    "<a:path path=\"circle\"><a:fillToRect l=\"{}\" t=\"{}\" r=\"{}\" b=\"{}\"/></a:path>",
                    far(x),
                    far(y),
                    far(100 - x),
                    far(100 - y)
                )
            }
        };
        return format!("<a:gradFill rotWithShape=\"1\"><a:gsLst>{stops}</a:gsLst>{way}</a:gradFill>");
    }
    format!("<a:solidFill>{}</a:solidFill>", rgb(color))
}

/// The inside of a shape: a color, or nothing. "Nothing" is written, so that the shape
/// does not take the style of the theme's shapes.
pub(super) fn fill(color: Option<Paint>) -> String {
    color.map_or_else(|| String::from("<a:noFill/>"), solid)
}

/// The dashes of a line (`a:prstDash`), after its color; nothing for a line in one piece.
pub(super) fn dash(dash: Dash) -> &'static str {
    match dash {
        Dash::Solid => "",
        Dash::Dashed => "<a:prstDash val=\"dash\"/>",
        Dash::Dotted => "<a:prstDash val=\"sysDot\"/>",
        Dash::DashDotted => "<a:prstDash val=\"dashDot\"/>",
    }
}

/// The space above, under and between the lines of a paragraph, as the first children of its properties.
pub(super) fn spacing(lines: Option<f64>, before: Option<f64>, after: Option<f64>) -> String {
    let lines = lines.map(|lines| format!("<a:lnSpc><a:spcPct val=\"{}\"/></a:lnSpc>", (lines * 100_000.0).round()));
    let space = |tag: &str, points: f64| format!("<a:{tag}><a:spcPts val=\"{}\"/></a:{tag}>", hundredths(points));
    let (before, after) = (before.map(|one| space("spcBef", one)), after.map(|one| space("spcAft", one)));
    [lines, before, after].into_iter().flatten().collect()
}

/// The outline of a shape (`a:ln`), with the arrowheads `ends` (empty for none) after its
/// color, as the schema orders them.
pub(super) fn outline(stroke: Option<Stroke>, ends: &str) -> String {
    match stroke {
        Some(stroke) => {
            format!("<a:ln w=\"{}\">{}{}{ends}</a:ln>", emu(stroke.width), solid(stroke.color), dash(stroke.dash))
        }
        None => format!("<a:ln><a:noFill/>{ends}</a:ln>"),
    }
}

/// How a shape is rotated and flipped, in the attributes of its frame.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Orientation {
    /// Clockwise, in degrees.
    pub rotation: f64,
    /// Flipped left to right.
    pub flip_horizontal: bool,
    /// Flipped top to bottom.
    pub flip_vertical: bool,
}

/// The frame of a shape (`a:xfrm`, `p:xfrm` for a table): where it stands, in points of
/// the slide or of its group, and how it is rotated.
pub(super) fn frame(tag: &str, rect: Rect, orientation: Orientation) -> String {
    let mut attributes = String::new();
    if orientation.rotation != 0.0 {
        attributes.push_str(&format!(" rot=\"{}\"", angle(orientation.rotation)));
    }
    if orientation.flip_horizontal {
        attributes.push_str(" flipH=\"1\"");
    }
    if orientation.flip_vertical {
        attributes.push_str(" flipV=\"1\"");
    }
    format!(
        "<{tag}{attributes}><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></{tag}>",
        emu(rect.x),
        emu(rect.y),
        emu(rect.width.max(0.0)),
        emu(rect.height.max(0.0))
    )
}

/// A preset geometry (`rect`, `ellipse`, `line`), with no adjustment.
pub(super) fn geometry(preset: &str) -> String {
    format!("<a:prstGeom prst=\"{preset}\"><a:avLst/></a:prstGeom>")
}

/// The relationships of a part being written: what its ids (`rId2`) name.
#[derive(Debug, Default)]
pub(super) struct Relations {
    /// Each relationship: its type (the end of it, `image`), its target, and whether the
    /// target is outside the package (a link).
    list: Vec<(String, String, bool)>,
}

/// The start of the types of PowerPoint's relationships.
pub(super) const KINDS: &str = crate::docx::package::KINDS;

impl Relations {
    /// The id of a relationship, added the first time. `kind` is the end of its type
    /// (`image`, `slideLayout`), `target` the part relative to the part that names it.
    pub(super) fn id(&mut self, kind: &str, target: &str) -> String {
        self.find_or_add(kind, target, false)
    }

    /// The id of a link to an address on the web.
    pub(super) fn link(&mut self, address: &str) -> String {
        self.find_or_add("hyperlink", address, true)
    }

    /// The id of a relationship, added if it is not there yet.
    fn find_or_add(&mut self, kind: &str, target: &str, external: bool) -> String {
        let same = |(own_kind, own_target, _): &(String, String, bool)| own_kind == kind && own_target == target;
        let rank = match self.list.iter().position(same) {
            Some(rank) => rank,
            None => {
                self.list.push((kind.to_string(), target.to_string(), external));
                self.list.len() - 1
            }
        };
        format!("rId{}", rank + 1)
    }

    /// The part of the relationships (`_rels/….rels`).
    pub(super) fn part(&self) -> String {
        let mut out = format!("{HEAD}<Relationships xmlns=\"{}\">", crate::docx::package::RELATIONSHIPS);
        for (rank, (kind, target, external)) in self.list.iter().enumerate() {
            let mode = if *external { " TargetMode=\"External\"" } else { "" };
            out.push_str(&format!(
                "<Relationship Id=\"rId{}\" Type=\"{}\" Target=\"{}\"{mode}/>",
                rank + 1,
                type_of(kind),
                xml(target)
            ));
        }
        out.push_str("</Relationships>");
        out
    }
}

/// The full type of a relationship from the end of it: most are Office's, the media of a
/// video is Microsoft's.
fn type_of(kind: &str) -> String {
    match kind {
        "media" => String::from("http://schemas.microsoft.com/office/2007/relationships/media"),
        _ => format!("{KINDS}/{kind}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_are_powerpoint_s() {
        assert_eq!((emu(1.0), hundredths(24.5), angle(90.0), share(0.25)), (12_700, 2450, 5_400_000, 25_000));
    }

    #[test]
    fn a_relationship_asked_twice_has_one_id() {
        let mut relations = Relations::default();
        assert_eq!(relations.id("slideLayout", "../slideLayouts/slideLayout1.xml"), "rId1");
        assert_eq!(relations.link("https://example.org/?a=1&b=2"), "rId2");
        assert_eq!(relations.id("slideLayout", "../slideLayouts/slideLayout1.xml"), "rId1");
        let part = relations.part();
        assert!(part.contains("Target=\"https://example.org/?a=1&amp;b=2\" TargetMode=\"External\""), "{part}");
    }

    #[test]
    fn a_frame_says_its_rotation() {
        let written =
            frame("a:xfrm", Rect::new(1.0, 2.0, 3.0, 4.0), Orientation { rotation: 45.0, ..Orientation::default() });
        assert_eq!(
            written,
            "<a:xfrm rot=\"2700000\"><a:off x=\"12700\" y=\"25400\"/><a:ext cx=\"38100\" cy=\"50800\"/></a:xfrm>"
        );
    }
}
