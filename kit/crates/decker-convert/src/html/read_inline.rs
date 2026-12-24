//! The text of an HTML page: spaces, styles, links, formulas.

use decker_text::{CharStyle, Inline, InlineKind, Script, Text};
use dom_query::NodeRef;

use super::read::Reader;
use crate::math::from_latex::to_typst;

/// The value of an attribute, empty when the element has none.
pub(super) fn attribute(node: &NodeRef, name: &str) -> String {
    node.attr(name).map(|value| value.to_string()).unwrap_or_default()
}

/// The elements of a given name inside a node, in the order of the page.
pub(super) fn descendants_named<'a>(node: &NodeRef<'a>, name: &str) -> Vec<NodeRef<'a>> {
    let named = |inner: &NodeRef| inner.node_name().is_some_and(|found| found.eq_ignore_ascii_case(name));
    node.descendants().into_iter().filter(named).collect()
}

/// The declarations of a `style` attribute: lowercase name and value pairs.
pub(super) fn declarations(node: &NodeRef) -> Vec<(String, String)> {
    attribute(node, "style")
        .split(';')
        .filter_map(|declaration| {
            let (name, value) = declaration.split_once(':')?;
            Some((name.trim().to_lowercase(), value.trim().to_lowercase()))
        })
        .collect()
}

/// Whether the page hides an element from the reader: Word's conditional text and the
/// marker of its list items (`mso-list:Ignore`, read before by `read_word`).
pub(super) fn hidden(node: &NodeRef) -> bool {
    declarations(node).iter().any(|(name, value)| {
        (name == "display" && value.starts_with("none"))
            || (name == "mso-hide" && value == "all")
            || (name == "mso-list" && value == "ignore")
    })
}

/// The style of the text of an element: what its tag says, then what its `style` changes
/// (`<b style="font-weight:normal">`, as Google Docs writes, is not bold).
pub(super) fn style_of(node: &NodeRef, name: &str, parent: &CharStyle) -> CharStyle {
    let mut style = parent.clone();
    match name {
        "b" | "strong" => style.bold = true,
        "i" | "em" | "cite" | "var" | "dfn" => style.italic = true,
        "u" | "ins" => style.underline = true,
        "s" | "strike" | "del" => style.strike = true,
        "code" | "kbd" | "samp" | "tt" => style.code = true,
        "sub" => style.script = Script::Subscript,
        "sup" => style.script = Script::Superscript,
        "a" => style.link = link_of(&attribute(node, "href")).or(style.link),
        _ => {}
    }
    for (property, value) in declarations(node) {
        match property.as_str() {
            "font-weight" => {
                style.bold = value == "bold" || value == "bolder" || value.parse::<u32>().is_ok_and(|w| w >= 600)
            }
            "font-style" => style.italic = value.starts_with("italic") || value.starts_with("oblique"),
            "text-decoration" | "text-decoration-line" => {
                style.underline = value.contains("underline");
                style.strike = value.contains("line-through");
            }
            "vertical-align" => match value.as_str() {
                "super" => style.script = Script::Superscript,
                "sub" => style.script = Script::Subscript,
                "baseline" => style.script = Script::Normal,
                _ => {}
            },
            "font-family" => {
                style.code = ["mono", "courier", "consolas", "menlo"].iter().any(|font| value.contains(font))
            }
            _ => {}
        }
    }
    style
}

/// The address of a link decker keeps: web and mail addresses. Anchors inside the page,
/// `javascript:` and addresses of files on the sender's computer mean nothing here.
fn link_of(address: &str) -> Option<String> {
    let address = address.trim();
    let lower = address.to_lowercase();
    let allowed = ["http://", "https://", "mailto:"].iter().any(|scheme| lower.starts_with(scheme));
    allowed.then(|| address.to_string())
}

/// The Typst source of a MathML formula: from the LaTeX it carries (`annotation` of KaTeX,
/// the `alttext` of Wikipedia), else its characters.
pub(super) fn math_source(node: &NodeRef) -> Option<String> {
    let latex = descendants_named(node, "annotation")
        .iter()
        .find(|annotation| attribute(annotation, "encoding").contains("tex"))
        .map(|annotation| annotation.text().to_string())
        .or_else(|| node.attr("alttext").map(|alt| alt.to_string()))
        .map(|latex| latex.trim().trim_start_matches("{\\displaystyle").trim_end_matches('}').trim().to_string());
    let source = match latex {
        Some(latex) if !latex.is_empty() => to_typst(&latex).typst,
        _ => node.text().split_whitespace().collect::<Vec<_>>().join(" "),
    };
    (!source.is_empty()).then_some(source)
}

impl Reader {
    /// Adds characters of the page to the text being gathered: runs of white space are
    /// one space, and a space at the start of a block or after another space is dropped.
    pub(super) fn text(&mut self, raw: &str, style: &CharStyle) {
        let mut collapsed = String::new();
        for character in raw.chars() {
            if matches!(character, '\u{200b}' | '\u{feff}') {
                continue;
            }
            // `is_whitespace` holds for the no-break space too, which Word uses everywhere.
            if character.is_whitespace() {
                if !collapsed.ends_with(' ') {
                    collapsed.push(' ');
                }
            } else {
                collapsed.push(character);
            }
        }
        if collapsed.starts_with(' ') && self.at_space() {
            collapsed.remove(0);
        }
        if !collapsed.is_empty() {
            self.inlines.push(Inline::run(&collapsed, style.clone()));
        }
    }

    /// Whether the text gathered is empty or ends in a space or a line break.
    fn at_space(&self) -> bool {
        match self.inlines.last().map(|inline| &inline.kind) {
            None | Some(InlineKind::LineBreak) => true,
            Some(InlineKind::Run(run)) => run.text.ends_with(' '),
            Some(_) => false,
        }
    }

    /// A `<br>`: a line break, except at the start of a block.
    pub(super) fn line_break(&mut self) {
        if !self.inlines.is_empty() {
            self.inlines.push(Inline::new(InlineKind::LineBreak));
        }
    }

    /// Gives away the text gathered, without the spaces and line breaks at its ends.
    pub(super) fn take_inlines(&mut self) -> Vec<Inline> {
        let mut inlines = std::mem::take(&mut self.inlines);
        while inlines.last().is_some_and(|inline| matches!(inline.kind, InlineKind::LineBreak)) {
            inlines.pop();
        }
        if let Some(InlineKind::Run(run)) = inlines.last_mut().map(|inline| &mut inline.kind) {
            run.text.truncate(run.text.trim_end().len());
        }
        inlines.retain(|inline| !inline.is_empty());
        inlines
    }

    /// The text of what is inside an element, blocks joined by a space: a table cell.
    pub(super) fn text_of(&self, node: &NodeRef) -> Text {
        let mut reader = Reader::default();
        reader.depth = self.depth;
        reader.children(node, &CharStyle::default());
        reader.flush();
        let mut inlines = Vec::new();
        for kind in std::mem::take(&mut reader.blocks) {
            let Some(text) = kind_text(&kind) else { continue };
            if !inlines.is_empty() {
                inlines.push(Inline::run(" ", CharStyle::default()));
            }
            inlines.extend(text.into_inlines());
        }
        Text::from_inlines(inlines)
    }
}

/// The text of a block of a cell; code and formulas are kept as their characters.
fn kind_text(kind: &decker_doc::BlockKind) -> Option<Text> {
    use decker_doc::{BlockKind, Part};
    match kind {
        BlockKind::Code(code) => Some(Text::plain(&code.source)),
        BlockKind::Equation(equation) => Some(Text::from_inlines(vec![Inline::math(&equation.source)])),
        other => other.text(&Part::Body).cloned(),
    }
}
