//! SmartArt of a Word document (`word/diagrams/data1.xml`, its data
//! model) as Typst figures: the text and its structure, drawn by the kind
//! of its layout with cetz and cetz-plot (a cycle, a process, a
//! hierarchy, else boxes). The look of Word's layouts is not copied.

use super::chart::markup;
use roxmltree::Document;
use std::collections::HashMap;

const NS_DGM: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// A node of the diagram: its text and its children.
#[derive(Debug, Default, Clone, PartialEq)]
struct Node {
    text: String,
    children: Vec<Node>,
}

/// The diagram of a data model part as the source of a Typst figure, or
/// `None` when it holds no text.
pub fn typst(xml: &str) -> Option<String> {
    let doc = Document::parse(xml).ok()?;
    let mut kinds = HashMap::new();
    let mut texts = HashMap::new();
    let mut root = None;
    let mut layout = String::new();
    for pt in doc.descendants().filter(|n| n.has_tag_name((NS_DGM, "pt"))) {
        let Some(id) = pt.attribute("modelId") else { continue };
        let kind = pt.attribute("type").unwrap_or("node");
        if kind == "doc" {
            root = Some(id.to_string());
            layout = pt
                .children()
                .find(|n| n.has_tag_name((NS_DGM, "prSet")))
                .and_then(|p| p.attribute("loTypeId"))
                .unwrap_or("")
                .to_string();
        }
        kinds.insert(id.to_string(), kind.to_string());
        let paragraphs: Vec<String> = pt
            .children()
            .filter(|n| n.has_tag_name((NS_DGM, "t")))
            .flat_map(|t| t.descendants().filter(|n| n.has_tag_name((NS_A, "p"))))
            .map(|p| {
                let text: String =
                    p.descendants().filter(|n| n.has_tag_name((NS_A, "t"))).filter_map(|n| n.text()).collect();
                text.split_whitespace().collect::<Vec<_>>().join(" ")
            })
            .filter(|p| !p.is_empty())
            .collect();
        texts.insert(id.to_string(), paragraphs.join(" "));
    }
    // The connections from a parent to its children, in their order.
    let mut children: HashMap<String, Vec<(i64, String)>> = HashMap::new();
    for cxn in doc.descendants().filter(|n| n.has_tag_name((NS_DGM, "cxn"))) {
        if cxn.attribute("type").unwrap_or("parOf") != "parOf" {
            continue;
        }
        let (Some(from), Some(to)) = (cxn.attribute("srcId"), cxn.attribute("destId")) else { continue };
        let order = cxn.attribute("srcOrd").and_then(|o| o.parse().ok()).unwrap_or(0);
        children.entry(from.to_string()).or_default().push((order, to.to_string()));
    }
    fn build(
        id: &str,
        texts: &HashMap<String, String>,
        kinds: &HashMap<String, String>,
        children: &HashMap<String, Vec<(i64, String)>>,
        depth: usize,
    ) -> Node {
        let mut list = children.get(id).cloned().unwrap_or_default();
        list.sort();
        let nodes = list
            .iter()
            .filter(|(_, c)| matches!(kinds.get(c).map(String::as_str), Some("node" | "asst")) && depth < 16)
            .map(|(_, c)| build(c, texts, kinds, children, depth + 1))
            .filter(|n| !n.text.is_empty() || !n.children.is_empty())
            .collect();
        Node { text: texts.get(id).cloned().unwrap_or_default(), children: nodes }
    }
    let root = build(&root?, &texts, &kinds, &children, 0);
    if root.children.is_empty() {
        return None;
    }
    let name = layout.rsplit('/').next().unwrap_or("").to_lowercase();
    let mut out = String::from(
        "// A SmartArt diagram read from a Word document: its text is below, to edit.\n\
         #import \"@preview/cetz:0.5.2\": canvas, draw, tree\n\
         #import \"@preview/cetz-plot:0.1.4\": smartart\n",
    );
    let steps = || {
        let steps: Vec<String> = root.children.iter().map(step).collect();
        format!("({},)", steps.join(", "))
    };
    if name.contains("hierarchy") || name.contains("orgchart") {
        let direction = if name.contains("hierarchy2") || name.contains("hierarchy5") { "right" } else { "down" };
        out.push_str(
            "#let draw-node(node) = draw.content((), box(fill: luma(235), stroke: 0.5pt + luma(120), inset: 5pt, radius: 2pt, node.content))\n",
        );
        // A tree for each top node, side by side.
        let trees: Vec<String> = root
            .children
            .iter()
            .map(|n| {
                format!(
                    "  canvas({{\n    tree.tree({}, direction: \"{direction}\", grow: 1.4, spread: 2.2, draw-node: draw-node)\n  }})",
                    branch(n)
                )
            })
            .collect();
        out.push_str(&format!("#stack(dir: ltr, spacing: 1em,\n{},\n)\n", trees.join(",\n")));
    } else if name.contains("cycle") || name.contains("radial") {
        out.push_str(&format!("#canvas({{\n  smartart.cycle.basic({}, radius: 3)\n}})\n", steps()));
    } else if name.contains("chevron") {
        out.push_str(&format!("#canvas({{\n  smartart.process.chevron({})\n}})\n", steps()));
    } else if name.contains("bending") {
        out.push_str(&format!("#canvas({{\n  smartart.process.bending({})\n}})\n", steps()));
    } else if name.contains("process") || name.contains("arrow") {
        let vertical = name.starts_with('v') || name.contains("vprocess");
        let dir = if vertical { ", dir: ttb" } else { "" };
        out.push_str(&format!("#canvas({{\n  smartart.process.basic({}{dir}, equal-height: true)\n}})\n", steps()));
    } else {
        // Lists and the rest: a box for each item, its children in it.
        let columns = root.children.len().min(4);
        let boxes: Vec<String> = root
            .children
            .iter()
            .map(|n| {
                format!(
                    "  block(width: 100%, fill: luma(235), stroke: 0.5pt + luma(120), inset: 8pt, radius: 2pt, {})",
                    step(n)
                )
            })
            .collect();
        out.push_str(&format!("#grid(columns: {columns}, gutter: 8pt,\n{},\n)\n", boxes.join(",\n")));
    }
    Some(out)
}

/// A step's content: its text in bold over its children's.
fn step(node: &Node) -> String {
    let mut lines = vec![];
    if !node.text.is_empty() {
        let text = markup(&node.text);
        lines.push(if node.children.is_empty() { text } else { format!("*{text}*") });
    }
    for child in &node.children {
        lines.push(markup(&flat(child)));
    }
    format!("[{}]", lines.join(" \\ "))
}

/// A node's text with its descendants'.
fn flat(node: &Node) -> String {
    let mut parts = vec![node.text.clone()];
    parts.extend(node.children.iter().map(flat));
    parts.retain(|p| !p.is_empty());
    parts.join(", ")
}

/// A subtree as cetz's tree data: `([text], ([child]…))`.
fn branch(node: &Node) -> String {
    let text = format!("[{}]", markup(&node.text));
    if node.children.is_empty() {
        return text;
    }
    let children: Vec<String> = node.children.iter().map(branch).collect();
    format!("({text}, {})", children.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(layout: &str, items: &[(&str, &[&str])]) -> String {
        let mut pts = format!(
            r#"<dgm:pt modelId="doc" type="doc"><dgm:prSet loTypeId="urn:microsoft.com/office/officeart/2005/8/layout/{layout}"/><dgm:t><a:p/></dgm:t></dgm:pt>"#
        );
        let mut cxns = String::new();
        let mut n = 0;
        for (i, (text, children)) in items.iter().enumerate() {
            pts.push_str(&format!(
                r#"<dgm:pt modelId="n{i}"><dgm:t><a:p><a:r><a:t>{text}</a:t></a:r></a:p></dgm:t></dgm:pt>"#
            ));
            // Word lists the children in any order: srcOrd orders them.
            cxns.push_str(&format!(r#"<dgm:cxn modelId="c{n}" srcId="doc" destId="n{i}" srcOrd="{i}"/>"#));
            pts.push_str(&format!(r#"<dgm:pt modelId="p{i}" type="pres"/>"#));
            cxns.push_str(&format!(r#"<dgm:cxn modelId="x{i}" type="presOf" srcId="n{i}" destId="p{i}"/>"#));
            n += 1;
            for (j, child) in children.iter().enumerate() {
                pts.push_str(&format!(
                    r#"<dgm:pt modelId="n{i}-{j}"><dgm:t><a:p><a:r><a:t>{child}</a:t></a:r></a:p></dgm:t></dgm:pt>"#
                ));
                cxns.push_str(&format!(r#"<dgm:cxn modelId="c{n}" srcId="n{i}" destId="n{i}-{j}" srcOrd="{j}"/>"#));
                n += 1;
            }
        }
        format!(
            r#"<dgm:dataModel xmlns:dgm="{NS_DGM}" xmlns:a="{NS_A}"><dgm:ptLst>{pts}</dgm:ptLst><dgm:cxnLst>{cxns}</dgm:cxnLst></dgm:dataModel>"#
        )
    }

    #[cfg(feature = "typst")]
    fn draws(source: &str) {
        let engine = deck_typst::Engine::new();
        let image = engine.render_figure("", source, 400.0, &deck_core::TextDefaults::default());
        assert!(image.is_ok(), "{:?}\n{source}", image.err());
    }

    #[test]
    fn layouts() {
        let items: &[(&str, &[&str])] = &[("Plan", &["goals", "budget"]), ("Do", &[]), ("Check", &[]), ("Act", &[])];
        let cycle = typst(&data("cycle2", items)).unwrap();
        assert!(cycle.contains("smartart.cycle.basic(([*Plan* \\ goals \\ budget], [Do], [Check], [Act],)"), "{cycle}");
        let process = typst(&data("process1", items)).unwrap();
        assert!(process.contains("smartart.process.basic(") && !process.contains("ttb"), "{process}");
        let vertical = typst(&data("vProcess5", items)).unwrap();
        assert!(vertical.contains("dir: ttb"), "{vertical}");
        let chevron = typst(&data("chevron1", items)).unwrap();
        assert!(chevron.contains("smartart.process.chevron("), "{chevron}");
        let org = typst(&data("orgChart1", &[("Head", &["Left", "Right"])])).unwrap();
        assert!(org.contains("tree.tree(([Head], [Left], [Right])"), "{org}");
        let list = typst(&data("default", items)).unwrap();
        assert!(list.contains("#grid(columns: 4"), "{list}");
        assert_eq!(typst(&data("default", &[])), None);
        #[cfg(feature = "typst")]
        for source in [&cycle, &process, &vertical, &chevron, &org, &list] {
            draws(source);
        }
    }
}
