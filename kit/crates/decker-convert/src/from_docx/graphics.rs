//! Charts, SmartArt and text boxes in the text of a Word file.
//!
//! A chart or a SmartArt diagram becomes a figure whose picture is a drawing of decker
//! (`figures/chart1.drawing`), which opens in the canvas of decker Stage: a chart is a Typst
//! element with its numbers, a diagram the shapes it was drawn with. They are read by the
//! PowerPoint importer, whose files hold the same parts. Shapes drawn by hand are read so too (`shapes.rs`).
//!
//! Word wraps what older programs do not know in a choice (`mc:AlternateContent`): the new
//! way, then a fallback, most often a picture. The new way is taken when decker reads it, the
//! fallback otherwise. A text box is such a choice: its paragraphs are read as those of the
//! text, just after the paragraph that holds it.

use roxmltree::Node;

use super::floats::{Drawing, Source};
use super::inline::Line;
use super::package::{is, A, WP};
use super::shapes::is_drawn;
use super::{File, Importer};
use crate::from_pptx::smartart::{as_drawing, Around, Drawn};

/// The namespace of choices (`mc:`).
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// The size of a chart that says none, in points: that of a new chart of Word.
const USUAL: (f64, f64) = (432.0, 252.0);

/// Points in an English Metric Unit.
const POINTS_PER_EMU: f64 = 1.0 / 12_700.0;

/// The code of what is said of a chart or a diagram read.
const GRAPHIC: &str = "docx.graphic";

/// Whether a node is a choice between ways to say one thing.
pub(super) fn is_choice(node: Node<'_, '_>) -> bool {
    node.has_tag_name((MC, "AlternateContent"))
}

/// The children of a branch of a choice, by its name (`Choice`, `Fallback`).
fn branch<'a, 'input>(choice: Node<'a, 'input>, name: &'static str) -> impl Iterator<Item = Node<'a, 'input>> {
    let branches = choice.children().filter(move |node| node.has_tag_name((MC, name)));
    branches.flat_map(|branch| branch.children()).filter(Node::is_element)
}

/// What a drawing holds, as the address of its kind; empty for none.
fn graphic_of<'a>(drawing: Node<'a, '_>) -> &'a str {
    let data = drawing.descendants().find(|node| node.has_tag_name((A, "graphicData")));
    data.and_then(|data| data.attribute("uri")).unwrap_or_default()
}

/// Whether decker reads a drawing: it has a picture, a text box, a chart or a diagram.
fn is_read(drawing: Node<'_, '_>) -> bool {
    let kind = graphic_of(drawing);
    kind.ends_with("/chart")
        || kind.ends_with("/diagram")
        || is_drawn(drawing)
        || drawing.descendants().any(|inner| inner.has_tag_name((A, "blip")) || is(inner, "txbxContent"))
}

/// Whether a node is inside a text box that is itself inside `top`.
pub(super) fn is_boxed(node: Node<'_, '_>, top: Node<'_, '_>) -> bool {
    node.ancestors().take_while(|above| *above != top).any(|above| is(above, "txbxContent"))
}

/// The contents of the text boxes of a paragraph (`w:txbxContent`), each once: not those in
/// the fallback of a choice, which says the same, nor those inside another box.
pub(super) fn text_boxes<'a, 'input>(paragraph: Node<'a, 'input>) -> Vec<Node<'a, 'input>> {
    let first = |node: &Node<'_, '_>| {
        let mut above = node.ancestors().skip(1).take_while(|above| *above != paragraph);
        !above.any(|above| above.has_tag_name((MC, "Fallback")) || is(above, "txbxContent"))
    };
    paragraph.descendants().filter(|node| is(*node, "txbxContent")).filter(first).collect()
}

impl Importer<'_> {
    /// A choice in a run: what decker reads of the new way, else the picture of the fallback.
    pub(super) fn choice(&mut self, node: Node<'_, '_>, line: &mut Line) {
        let new: Vec<_> = branch(node, "Choice").collect();
        let old: Vec<_> = branch(node, "Fallback").collect();
        // A chart of Office 2016: its numbers, else its picture.
        if let Some(chart) = new.iter().find(|new| graphic_of(**new).ends_with("/chartex")) {
            if let Some(drawing) = self.graphic(*chart) {
                line.drawings.push(drawing);
                return;
            }
        }
        let pictured = old.iter().any(|old| old.descendants().any(|inner| inner.has_tag_name((A, "blip"))));
        let take_old = new.is_empty() || (pictured && !new.iter().any(|new| is_read(*new)));
        if take_old && new.iter().any(|new| graphic_of(*new).ends_with("/chartex")) {
            self.once(
                "docx.chart-picture",
                "Some charts were imported as pictures: decker does not read their kind, so their numbers cannot be \
                 edited.",
            );
        }
        for inner in if take_old { old } else { new } {
            self.atom(inner, line);
        }
    }

    /// A chart or a SmartArt diagram, made a drawing beside the document; `None` for another
    /// graphic, or for one that cannot be read, which is said.
    pub(super) fn graphic(&mut self, node: Node<'_, '_>) -> Option<Drawing> {
        let data = node.descendants().find(|inner| inner.has_tag_name((A, "graphicData")))?;
        let uri = data.attribute("uri").unwrap_or_default();
        let is_chart = uri.ends_with("/chart") || uri.ends_with("/chartex");
        if !is_chart && !uri.ends_with("/diagram") {
            return None;
        }
        let extent = node.descendants().find(|inner| inner.has_tag_name((WP, "extent")));
        let side = |name: &str| extent.and_then(|extent| extent.attribute(name)?.parse::<f64>().ok());
        let size = match (side("cx"), side("cy")) {
            (Some(width), Some(height)) if width > 0.0 && height > 0.0 => {
                (width * POINTS_PER_EMU, height * POINTS_PER_EMU)
            }
            _ => USUAL,
        };
        let drawn = as_drawing(self.around(), data, size)?;
        self.once(
            GRAPHIC,
            "Charts and SmartArt were converted to drawings. A chart has its numbers in the source of the drawing, no \
             longer in a worksheet.",
        );
        Some(self.drawing_made(node, if is_chart { "chart" } else { "diagram" }, drawn, size))
    }

    /// What a drawing is read with: the file, its relationships and its theme.
    pub(super) fn around(&self) -> Around<'_> {
        let theme = self.relationships.values().find(|link| link.kind == "theme").map(|link| link.target.as_str());
        Around { package: self.package, relationships: &self.relationships, theme }
    }

    /// A drawing made of a node, of `size` points: its files written beside the document, under a name that says `what`
    /// it is.
    pub(super) fn drawing_made(&mut self, node: Node<'_, '_>, what: &str, drawn: Drawn, size: (f64, f64)) -> Drawing {
        let source = self.free_drawing(what);
        let name = decker_doc::drawing_file(&source);
        self.files.push(File { name, content: drawn.drawing.into_bytes() });
        for file in drawn.files {
            self.files.push(File { name: format!("{source}/{}", file.name), content: file.content });
        }
        self.diagnostics.extend(drawn.diagnostics);
        let properties = node.descendants().find(|inner| inner.has_tag_name((WP, "docPr")));
        let description = properties.and_then(|node| node.attribute("descr")).unwrap_or_default().trim().to_string();
        Drawing {
            source: Source::Made { drawing: source, width: size.0 },
            width: Some(size.0),
            description,
            title: String::new(),
            name: String::new(),
            crop: [0.0; 4],
        }
    }

    /// A name for a new drawing, that no file has: `figures/chart1.drawing`.
    fn free_drawing(&self, what: &str) -> String {
        let taken = |name: &str| self.files.iter().any(|file| file.name.starts_with(&format!("{name}/")));
        let mut rank = 1;
        loop {
            let name = format!("figures/{what}{rank}.drawing");
            if !taken(&name) {
                return name;
            }
            rank += 1;
        }
    }

    /// The text boxes of a paragraph, read after it as paragraphs of the text.
    pub(super) fn boxed(&mut self, paragraph: Node<'_, '_>) {
        for content in text_boxes(paragraph) {
            // The words of a shape are in its drawing.
            let drawing = content.ancestors().find(|above| is(*above, "drawing"));
            if drawing.is_some_and(is_drawn) && !self.is_apart(content) {
                continue;
            }
            self.once(
                "docx.text-box",
                "Text boxes were converted to paragraphs, placed after the text they stood beside.",
            );
            self.in_box = true;
            self.body(content);
            self.in_box = false;
        }
    }
}
