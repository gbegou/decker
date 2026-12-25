//! The texts of a SmartArt diagram as Typst, for a file that does not have its shapes.
//!
//! The texts are points (`dgm:pt`) joined by connections from a parent to its children
//! (`dgm:cxn`), under one point that stands for the diagram and names its layout. They are
//! drawn by the family of the layout, not by its exact look: a tree for a hierarchy, a circle
//! of boxes for a cycle, a row of boxes with arrows for a process, a grid of boxes for a list.

use std::collections::HashMap;
use std::fmt::Write as _;

use roxmltree::Node;

use super::xml::{children, A};

/// The namespace of the texts of a diagram (`dgm:`).
const DGM: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";

/// How deep a diagram is read: more is a damaged file, whose connections make a circle.
const DEEPEST: usize = 12;

/// A text of a diagram, with those under it.
#[derive(Debug, Clone, PartialEq, Default)]
struct Item {
    /// The text.
    text: String,
    /// The items under it.
    children: Vec<Item>,
}

/// The functions every source starts with: how an item is boxed, with those under it as lines.
const BOXES: &str = "\
// A SmartArt diagram, read from an Office file: change its texts in `items`.
#import \"@preview/cetz:0.5.2\": canvas, draw, tree
#set text(size: 9pt)
#let boxed(item, ..options) = box(fill: luma(235), stroke: 0.5pt + luma(120), inset: 6pt, radius: 2pt, ..options)[
  #set align(center)
  #strong(item.first())
  #for under in item.slice(1) [\\ #under.flatten().join(\", \")]
]
";

/// The source of the diagram of a part of texts; `None` when it has no text.
pub(super) fn typst(model: Node<'_, '_>) -> Option<String> {
    let (items, layout) = items(model)?;
    let mut out = format!("{BOXES}// Each item: its text, then the items under it.\n#let items = (\n");
    for item in &items {
        let _ = writeln!(out, "  {},", source(item));
    }
    out.push_str(")\n");
    let drawing = if layout.contains("hierarchy") || layout.contains("orgchart") {
        "#let node(item) = (box(fill: luma(235), stroke: 0.5pt + luma(120), inset: 5pt, radius: 2pt, item.first()), \
         ..item.slice(1).map(node))\n#align(center, stack(dir: ltr, spacing: 1em, ..items.map(item => canvas({\n  \
         tree.tree(node(item), grow: 1.4, spread: 2.4, draw-node: (node, ..) => draw.content((), node.content))\n}))))\n"
    } else if layout.contains("cycle") || layout.contains("radial") {
        "#align(center, canvas({\n  let place(i) = (90deg - i * 360deg / items.len(), 2.6)\n  draw.circle((0, 0), radius: \
         2.6, stroke: 1pt + luma(120))\n  for (i, item) in items.enumerate() { draw.content(place(i), boxed(item)) }\n}))\n"
    } else if layout.contains("process") || layout.contains("arrow") || layout.contains("chevron") {
        "#align(center + horizon, grid(columns: items.len() * 2 - 1, gutter: 6pt, align: horizon, \
         ..items.map(item => boxed(item)).intersperse(sym.arrow.r)))\n"
    } else {
        "#align(center, grid(columns: calc.min(items.len(), 4), gutter: 8pt, ..items.map(item => boxed(item, width: \
         100%))))\n"
    };
    out.push_str(drawing);
    Some(out)
}

/// The top items of a diagram, and the name of its layout in lower case.
fn items(model: Node<'_, '_>) -> Option<(Vec<Item>, String)> {
    let points: HashMap<&str, Node<'_, '_>> = model
        .descendants()
        .filter(|node| node.has_tag_name((DGM, "pt")))
        .filter_map(|node| Some((node.attribute("modelId")?, node)))
        .collect();
    let (root, point) = points.iter().find(|(_, point)| point.attribute("type") == Some("doc"))?;
    let layout = children(*point, DGM, "prSet").find_map(|set| set.attribute("loTypeId")).unwrap_or_default();
    let mut under: HashMap<&str, Vec<(u32, &str)>> = HashMap::new();
    for link in model.descendants().filter(|node| node.has_tag_name((DGM, "cxn"))) {
        // The other kinds tie a text to the shapes that show it.
        if !matches!(link.attribute("type"), None | Some("parOf")) {
            continue;
        }
        if let (Some(from), Some(to)) = (link.attribute("srcId"), link.attribute("destId")) {
            let order = link.attribute("srcOrd").and_then(|order| order.parse().ok()).unwrap_or(0);
            under.entry(from).or_default().push((order, to));
        }
    }
    for list in under.values_mut() {
        list.sort_unstable();
    }
    let top = below(root, &points, &under, 0);
    let layout = layout.rsplit('/').next().unwrap_or_default().to_lowercase();
    (!top.is_empty()).then_some((top, layout))
}

/// The items under the point `id`.
fn below(
    id: &str,
    points: &HashMap<&str, Node<'_, '_>>,
    under: &HashMap<&str, Vec<(u32, &str)>>,
    depth: usize,
) -> Vec<Item> {
    if depth >= DEEPEST {
        return Vec::new();
    }
    let list = under.get(id).into_iter().flatten();
    list.filter_map(|(_, id)| Some((*id, points.get(id)?)))
        .filter(|(_, point)| matches!(point.attribute("type"), None | Some("node" | "asst")))
        .map(|(id, point)| Item { text: words(*point), children: below(id, points, under, depth + 1) })
        .filter(|item| !item.text.is_empty() || !item.children.is_empty())
        .collect()
}

/// The words of a point, on one line.
fn words(point: Node<'_, '_>) -> String {
    let mut words = String::new();
    for node in children(point, DGM, "t").flat_map(|text| text.descendants()).filter(Node::is_element) {
        match (node.tag_name().namespace(), node.tag_name().name()) {
            (Some(A), "t") => words.push_str(node.text().unwrap_or_default()),
            (Some(A), "p" | "br") => words.push(' '),
            _ => {}
        }
    }
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// An item as Typst: a list of its text and of the items under it.
fn source(item: &Item) -> String {
    let text = item.text.replace('\\', "\\\\").replace('"', "\\\"");
    let under: String = item.children.iter().map(|item| format!(" {},", source(item))).collect();
    format!("(\"{text}\",{under})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_of_connections_ends() {
        let model = format!(
            "<dgm:dataModel xmlns:dgm=\"{DGM}\" xmlns:a=\"{A}\"><dgm:pt modelId=\"0\" type=\"doc\"/><dgm:pt modelId=\"1\">\
             <dgm:t><a:p><a:r><a:t>One</a:t></a:r></a:p></dgm:t></dgm:pt><dgm:cxn srcId=\"0\" destId=\"1\"/><dgm:cxn \
             srcId=\"1\" destId=\"1\"/></dgm:dataModel>"
        );
        let tree = roxmltree::Document::parse(&model).expect("well formed");
        let source = typst(tree.root_element()).expect("a diagram");
        assert!(source.contains("(\"One\", (\"One\","), "{source}");
    }
}
