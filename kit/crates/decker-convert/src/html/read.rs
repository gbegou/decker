//! HTML from other programs as blocks.
//!
//! The clipboard of Word, of a browser or of a mail program holds HTML written for
//! their own styles. Only what the document model has is taken from it: headings,
//! paragraphs, lists, tables, quotations, code, and the bold, italic, underline, strike,
//! code, sub- and superscript, and links of the text. Everything else (fonts, colors,
//! sizes, `mso-` properties, comments, `<style>`, `<script>`, pictures) is dropped, and no
//! markup is ever left in the text.
//!
//! The walk goes down the tree once. Text is gathered in `Reader::inlines` until a
//! block element ends it; the *role* on top of `Reader::roles` says what the gathered
//! text becomes (a heading, an item of a list, a quotation, or a paragraph).

use decker_doc::{BlockKind, Code, Equation, Heading, ListItem, Paragraph, Quote};
use decker_text::{CharStyle, Inline, Text};
use dom_query::{Document, NodeRef};

use super::read_inline::{attribute, descendants_named, hidden, math_source, style_of};

/// What the text gathered so far becomes when a block ends.
#[derive(Debug, Clone)]
pub(super) enum Role {
    /// A heading of this level.
    Heading(u8),
    /// A quotation.
    Quote,
    /// An item of a list. The first text of the item is the item; what follows a list
    /// nested in it is a paragraph (`done`).
    Item {
        /// 0 for the outermost list.
        level: u8,
        /// Numbered rather than bulleted.
        ordered: bool,
        /// The number the list starts at, when it is not 1 (the first item only).
        start: Option<u32>,
        /// The item has been made already.
        done: bool,
    },
}

/// A list being read: how its items are numbered.
#[derive(Debug, Clone)]
struct ListState {
    /// Numbered rather than bulleted.
    ordered: bool,
    /// Where the numbering starts when it is not at 1; the first item takes it.
    start: Option<u32>,
}

/// The state of one walk through an HTML tree.
#[derive(Debug, Default)]
pub(super) struct Reader {
    /// The blocks made so far.
    pub(super) blocks: Vec<BlockKind>,
    /// The text gathered for the block being read.
    pub(super) inlines: Vec<Inline>,
    /// What the gathered text becomes, the innermost last; empty for a paragraph.
    pub(super) roles: Vec<Role>,
    /// The lists open around the place being read, the innermost last.
    lists: Vec<ListState>,
    /// How many elements the reading is inside of.
    pub(super) depth: usize,
}

/// How many elements inside one another are read. Beyond, only their text is: each level
/// takes some of the stack, and a full stack ends the program.
const DEEPEST: usize = 128;

/// Elements whose content is never text of the document.
const SKIPPED: &[&str] = &[
    "head", "style", "script", "title", "meta", "link", "noscript", "template", "svg", "iframe", "object", "embed",
    "button", "select", "input", "textarea", "canvas", "video", "audio", "img", "picture", "map", "datalist",
];

/// Elements that make their content a block of its own without meaning anything else.
const BLOCKISH: &[&str] = &[
    "html",
    "body",
    "div",
    "p",
    "section",
    "article",
    "header",
    "footer",
    "main",
    "nav",
    "aside",
    "figure",
    "figcaption",
    "form",
    "fieldset",
    "address",
    "center",
    "details",
    "summary",
    "dl",
    "dt",
    "dd",
    "hgroup",
    "caption",
    "legend",
    "tr",
    "td",
    "th",
    "thead",
    "tbody",
    "tfoot",
    "colgroup",
    "col",
];

/// Reads HTML (a whole page as Word and browsers put it on the clipboard, or a fragment)
/// as blocks. What cannot be used is dropped; an HTML with no text gives no block.
///
/// ```
/// use decker_convert::html::read_blocks;
/// use decker_doc::BlockKind;
///
/// let blocks = read_blocks("<h1>Title</h1><p>Some <b>bold</b> words</p>");
/// assert!(matches!(&blocks[0], BlockKind::Heading(heading) if heading.level == 1));
/// assert_eq!(blocks.len(), 2);
/// ```
pub fn read_blocks(html: &str) -> Vec<BlockKind> {
    let document = Document::from(html);
    let mut reader = Reader::default();
    if let Some(body) = document.body() {
        reader.children(&body, &CharStyle::default());
    }
    reader.flush();
    reader.blocks
}

impl Reader {
    /// Reads what is inside an element.
    pub(super) fn children(&mut self, node: &NodeRef, style: &CharStyle) {
        if self.depth > DEEPEST {
            self.text(&node.text(), style);
            return;
        }
        self.depth += 1;
        for child in node.children() {
            if child.is_text() {
                self.text(&child.text(), style);
            } else if child.is_element() {
                self.element(&child, style);
            }
        }
        self.depth -= 1;
    }

    /// Reads one element: a block, a list, a table, or a style to put on its text.
    fn element(&mut self, node: &NodeRef, style: &CharStyle) {
        let name = node.node_name().map(|name| name.to_lowercase()).unwrap_or_default();
        let class = attribute(node, "class");
        // KaTeX writes a formula twice, as MathML and as boxes: the boxes are skipped.
        if SKIPPED.contains(&name.as_str()) || hidden(node) || class.contains("katex-html") {
            return;
        }
        match name.as_str() {
            "br" => self.line_break(),
            "hr" => self.flush(),
            "pre" => self.code(node),
            "table" => self.table(node),
            "math" => self.formula(node),
            "ul" | "ol" => self.list(node, &name, style),
            "li" => self.item(node, style),
            "blockquote" => self.with_role(Role::Quote, node, style),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = name.as_bytes().get(1).map_or(1, |digit| digit - b'0');
                self.with_role(Role::Heading(level), node, style);
            }
            _ if node.has_attr("data-typst") => self.decker_formula(node, &class),
            _ if BLOCKISH.contains(&name.as_str()) => self.block(node, style),
            _ => self.children(node, &style_of(node, &name, style)),
        }
    }

    /// An element that makes its content one or several blocks: a paragraph, a `<div>`.
    /// A paragraph that Word made an item of a list is read as such.
    fn block(&mut self, node: &NodeRef, style: &CharStyle) {
        if let Some(role) = super::read_word::list_role(node) {
            self.with_role(role, node, style);
            return;
        }
        self.flush();
        let name = node.node_name().map(|name| name.to_lowercase()).unwrap_or_default();
        self.children(node, &style_of(node, &name, style));
        self.flush();
    }

    /// Reads an element with a role for its text: what it holds becomes that kind of block.
    fn with_role(&mut self, role: Role, node: &NodeRef, style: &CharStyle) {
        self.flush();
        self.roles.push(role);
        let name = node.node_name().map(|name| name.to_lowercase()).unwrap_or_default();
        self.children(node, &style_of(node, &name, style));
        self.flush();
        self.roles.pop();
    }

    /// A list: its items are at the next level down.
    fn list(&mut self, node: &NodeRef, name: &str, style: &CharStyle) {
        self.flush();
        let start = attribute(node, "start").trim().parse::<u32>().ok().filter(|start| *start != 1);
        self.lists.push(ListState { ordered: name == "ol", start });
        self.children(node, style);
        self.flush();
        self.lists.pop();
    }

    /// An item of the list around it (a bulleted one when it is in none).
    fn item(&mut self, node: &NodeRef, style: &CharStyle) {
        let level = u8::try_from(self.lists.len().saturating_sub(1)).unwrap_or(u8::MAX);
        let (ordered, start) = match self.lists.last_mut() {
            Some(list) => (list.ordered, list.start.take()),
            None => (false, None),
        };
        self.with_role(Role::Item { level, ordered, start, done: false }, node, style);
    }

    /// A block of code, as it is written.
    fn code(&mut self, node: &NodeRef) {
        self.flush();
        let mut source = String::new();
        verbatim(node, &mut source);
        let source = source.trim_matches('\n').trim_end().to_string();
        if source.trim().is_empty() {
            return;
        }
        // Pages say the language as a class of the `<code>` inside: `language-rust`.
        let language = descendants_named(node, "code")
            .first()
            .map(|code| attribute(code, "class"))
            .and_then(|class| {
                class.split_whitespace().find_map(|word| {
                    word.strip_prefix("language-").or_else(|| word.strip_prefix("lang-")).map(str::to_string)
                })
            })
            .unwrap_or_default();
        self.blocks.push(BlockKind::Code(Code { source, language, caption: Text::new() }));
    }

    /// A formula of MathML: displayed when it says so, else in the line.
    fn formula(&mut self, node: &NodeRef) {
        let Some(source) = math_source(node) else { return };
        if attribute(node, "display") == "block" {
            self.flush();
            self.blocks.push(BlockKind::Equation(Equation { source, numbered: false, ..Equation::default() }));
        } else {
            self.inlines.push(Inline::math(&source));
        }
    }

    /// A formula written by decker itself: its Typst source is in the element.
    fn decker_formula(&mut self, node: &NodeRef, class: &str) {
        let source = attribute(node, "data-typst");
        if class.split_whitespace().any(|word| word == "equation") {
            self.flush();
            self.blocks.push(BlockKind::Equation(Equation { source, numbered: false, ..Equation::default() }));
        } else {
            self.inlines.push(Inline::math(&source));
        }
    }

    /// Ends the block being read: the text gathered becomes what the role says.
    pub(super) fn flush(&mut self) {
        let inlines = self.take_inlines();
        if inlines.is_empty() {
            return;
        }
        let text = |inlines: Vec<Inline>| Text::from_inlines(inlines);
        let kind = match self.roles.last_mut() {
            Some(Role::Heading(level)) => {
                // A heading is bold already: the bold is the style, not part of the text.
                let plain = inlines.into_iter().map(unbolded).collect();
                BlockKind::Heading(Heading { level: *level, text: text(plain), numbered: true, appendix: false })
            }
            Some(Role::Quote) => BlockKind::Quote(Quote { text: text(inlines) }),
            Some(Role::Item { level, ordered, start, done: done @ false }) => {
                *done = true;
                BlockKind::ListItem(ListItem {
                    level: *level,
                    ordered: *ordered,
                    start: start.take(),
                    text: text(inlines),
                })
            }
            _ => BlockKind::Paragraph(Paragraph { text: text(inlines) }),
        };
        self.blocks.push(kind);
    }
}

/// An element of text without the bold in its runs.
fn unbolded(mut inline: Inline) -> Inline {
    if let decker_text::InlineKind::Run(run) = &mut inline.kind {
        run.style.bold = false;
    }
    inline
}

/// The text of a node as written, line breaks included: the content of a block of code.
fn verbatim(node: &NodeRef, out: &mut String) {
    for child in node.children() {
        if child.is_text() {
            out.push_str(&child.text());
        } else if child.is_element() {
            if child.node_name().is_some_and(|name| name.eq_ignore_ascii_case("br")) {
                out.push('\n');
            } else {
                verbatim(&child, out);
            }
        }
    }
}
