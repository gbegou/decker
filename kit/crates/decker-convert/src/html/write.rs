//! Blocks and texts as HTML for the clipboard.
//!
//! The HTML is a fragment (no `<html>` or `<body>`): the clipboard of the system and the
//! program that receives it add what they need. Lists are written as nested `<ul>` and
//! `<ol>`, tables with a border so that Word and mail programs draw them, and pictures
//! as a line naming the picture, since a file in the document's folder means nothing to
//! another program.

use std::collections::BTreeMap;

use decker_doc::{Align, Block, BlockId, BlockKind, Figure, Heading, ListItem, Table, Theorem};
use decker_science::notations::NotationSet;
use decker_science::values::EXERCISE_POINTS;
use decker_science::Values;
use decker_text::Text;

use super::write_inline::{escape, text_html, Fragment};

/// What a fragment of a document is written with: the document's notations and language,
/// so that formulas and acronyms print as in the document.
#[derive(Debug, Clone, Copy, Default)]
pub struct Context<'a> {
    /// The notations of the document, if it has some.
    pub notations: Option<&'a NotationSet>,
    /// Its named values.
    pub values: Option<&'a Values>,
    /// What `val.exercisePoints` is in each block that prints it (`decker_doc::exercise_points`).
    pub by_exercise: Option<&'a BTreeMap<BlockId, f64>>,
    /// The language of the document (`Metadata::language`).
    pub language: &'a str,
}

impl<'a> Context<'a> {
    /// The values with the points of the exercise a block is in; `None` when the block does not print them.
    fn values_in(&self, block: BlockId) -> Option<Values> {
        let points = self.by_exercise?.get(&block)?;
        Some(self.values.cloned().unwrap_or_default().with_number(EXERCISE_POINTS, *points))
    }

    /// The fragment a writing starts with, in a block of language `block`.
    fn fragment(&self, block: Option<&str>) -> Fragment<'a> {
        Fragment {
            notations: self.notations,
            values: self.values,
            language: self.language.to_string(),
            block: block.map(String::from),
            ..Fragment::default()
        }
    }
}

/// A text, such as the words selected inside a paragraph, as inline HTML: no paragraph
/// around it, so that it joins the text where it is pasted.
pub fn write_text(text: &Text) -> String {
    write_words(text, None, &Context::default())
}

/// Words of a document, in the block of the first number (its language beside, when it has one), as inline
/// HTML: [`write_text`], formulas and acronyms printed as the document prints them.
pub fn write_words(text: &Text, block: Option<(BlockId, Option<&str>)>, context: &Context<'_>) -> String {
    let own = block.and_then(|(block, _)| context.values_in(block));
    let mut fragment = context.fragment(block.and_then(|(_, language)| language));
    fragment.values = own.as_ref().or(context.values);
    let mut out = text_html(text, &mut fragment);
    out.push_str(&notes_html(&fragment));
    out
}

/// Blocks as an HTML fragment.
///
/// ```
/// use decker_convert::html::write_blocks;
/// use decker_doc::{BlockKind, Paragraph};
/// use decker_text::Text;
///
/// let blocks = [BlockKind::Paragraph(Paragraph { text: Text::plain("a < b") })];
/// assert_eq!(write_blocks(&blocks), "<p>a &lt; b</p>");
/// ```
pub fn write_blocks(blocks: &[BlockKind]) -> String {
    let mut writer = Writer { fragment: Fragment::default(), out: String::new(), lists: Vec::new() };
    for block in blocks {
        writer.block(block);
    }
    writer.finish()
}

/// Blocks of a document as an HTML fragment: [`write_blocks`], formulas and acronyms
/// printed as the document prints them, in the language of each block.
pub fn write_document_blocks(blocks: &[Block], context: &Context<'_>) -> String {
    let own: Vec<Option<Values>> = blocks.iter().map(|block| context.values_in(block.id)).collect();
    let mut writer = Writer { fragment: context.fragment(None), out: String::new(), lists: Vec::new() };
    for (block, own) in blocks.iter().zip(&own) {
        writer.fragment.block = block.attrs.language.clone();
        writer.fragment.values = own.as_ref().or(context.values);
        writer.block(&block.kind);
    }
    writer.finish()
}

/// What a fragment is made of while it is written.
struct Writer<'a> {
    /// The HTML so far.
    out: String,
    /// The lists that are open, outermost first; each is `true` when numbered. A list item
    /// stays open while the item after it, or the list inside it, is written.
    lists: Vec<bool>,
    /// The notes met, written after the last block, and what the texts are written with.
    fragment: Fragment<'a>,
}

impl Writer<'_> {
    /// Writes a block. A list item goes into its list; any other block ends the lists.
    fn block(&mut self, kind: &BlockKind) {
        if let BlockKind::ListItem(item) = kind {
            self.item(item);
            return;
        }
        self.close_lists(0);
        match kind {
            BlockKind::Paragraph(paragraph) => self.element("p", &paragraph.text),
            BlockKind::Styled(styled) => self.element("p", &styled.text),
            BlockKind::Quote(quote) => {
                let inner = text_html(&quote.text, &mut self.fragment);
                self.out.push_str(&format!("<blockquote><p>{inner}</p></blockquote>"));
            }
            BlockKind::Heading(heading) => self.heading(heading),
            BlockKind::Equation(equation) => {
                let math = self.fragment.math(&equation.source, true, None);
                self.out
                    .push_str(&format!("<p class=\"equation\" data-typst=\"{}\">{math}</p>", escape(&equation.source)));
            }
            BlockKind::Code(code) => self.code(&code.source, &code.language),
            BlockKind::Table(table) => self.table(table),
            BlockKind::Figure(figure) => self.figure(figure),
            BlockKind::Theorem(theorem) if theorem.is_plain() => self.element("p", &theorem.text),
            BlockKind::Theorem(theorem) => self.theorem(theorem),
            // Nobody writes in what is pasted: the points alone.
            BlockKind::Answer(answer) => {
                let points = answer.points_said(self.fragment.block.as_deref().unwrap_or_default());
                points.into_iter().for_each(|points| self.out.push_str(&format!("<p>{}</p>", escape(&points))));
            }
            BlockKind::PageBreak => self.out.push_str("<hr>"),
            // A list built from the document, or markup for another program: nothing a
            // reader of the clipboard can use.
            BlockKind::ListItem(_) | BlockKind::Listing(_) | BlockKind::Raw(_) => {}
        }
    }

    /// The end of the fragment: the lists are closed, the notes follow as a numbered list.
    fn finish(mut self) -> String {
        self.close_lists(0);
        let notes = notes_html(&self.fragment);
        self.out.push_str(&notes);
        self.out
    }

    /// An element holding a text.
    fn element(&mut self, tag: &str, text: &Text) {
        let inner = text_html(text, &mut self.fragment);
        self.out.push_str(&format!("<{tag}>{inner}</{tag}>"));
    }

    /// A heading: `<h1>` to `<h6>`, deeper levels being `<h6>`.
    fn heading(&mut self, heading: &Heading) {
        let tag = format!("h{}", heading.level.clamp(1, 6));
        self.element(&tag, &heading.text);
    }

    /// A block of code, with its language as the class HTML pages use for it.
    fn code(&mut self, source: &str, language: &str) {
        let class =
            if language.is_empty() { String::new() } else { format!(" class=\"language-{}\"", escape(language)) };
        self.out.push_str(&format!("<pre><code{class}>{}</code></pre>", escape(source)));
    }

    /// A figure: a line naming each picture, then the caption.
    fn figure(&mut self, figure: &Figure) {
        self.out.push_str("<figure>");
        for picture in &figure.pictures {
            let name = if picture.alt.is_empty() { picture.source.as_str() } else { picture.alt.as_str() };
            self.out.push_str(&format!("<p>[Picture: {}]</p>", escape(name)));
        }
        let caption = text_html(&figure.caption, &mut self.fragment);
        self.out.push_str(&format!("<figcaption>{caption}</figcaption></figure>"));
    }

    /// A theorem: its kind and name in bold, then its text.
    fn theorem(&mut self, theorem: &Theorem) {
        let mut kind = theorem.kind.clone();
        if let Some(first) = kind.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        let name = if theorem.name.is_empty() { String::new() } else { format!(" ({})", theorem.name) };
        let inner = text_html(&theorem.text, &mut self.fragment);
        self.out.push_str(&format!("<p><strong>{}.</strong> {inner}</p>", escape(&format!("{kind}{name}"))));
    }

    /// A list item, opening or closing the lists around it as its level asks.
    fn item(&mut self, item: &ListItem) {
        let depth = usize::from(item.level) + 1;
        self.close_lists(depth);
        if self.lists.len() == depth && self.lists[depth - 1] != item.ordered {
            self.close_lists(depth - 1);
        }
        if self.lists.len() == depth {
            self.out.push_str("</li>");
        }
        while self.lists.len() < depth {
            let first = self.lists.len() + 1 == depth;
            let tag = if item.ordered { "ol" } else { "ul" };
            match item.start {
                Some(start) if first && item.ordered => self.out.push_str(&format!("<ol start=\"{start}\">")),
                _ => self.out.push_str(&format!("<{tag}>")),
            }
            self.lists.push(item.ordered);
        }
        let inner = text_html(&item.text, &mut self.fragment);
        self.out.push_str(&format!("<li>{inner}"));
    }

    /// Closes the open lists down to `depth` of them.
    fn close_lists(&mut self, depth: usize) {
        while self.lists.len() > depth {
            let ordered = self.lists.pop().unwrap_or(false);
            self.out.push_str(if ordered { "</li></ol>" } else { "</li></ul>" });
        }
    }

    /// A table, with a thin border so that other programs draw its grid.
    fn table(&mut self, table: &Table) {
        self.out.push_str("<table border=\"1\" cellspacing=\"0\" cellpadding=\"4\">");
        if !table.caption.is_empty() {
            let caption = text_html(&table.caption, &mut self.fragment);
            self.out.push_str(&format!("<caption>{caption}</caption>"));
        }
        for (row, cells) in table.rows.iter().enumerate() {
            self.out.push_str("<tr>");
            for column in 0..cells.len() {
                self.cell(table, row, column);
            }
            self.out.push_str("</tr>");
        }
        self.out.push_str("</table>");
    }

    /// One cell: nothing when a merged cell covers it, `<th>` in the header rows.
    fn cell(&mut self, table: &Table, row: usize, column: usize) {
        if table.is_covered(row, column) {
            return;
        }
        let tag = if row < table.header_rows { "th" } else { "td" };
        let mut attributes = String::new();
        if let Some(merge) = table.merge_at(row, column) {
            if merge.columns > 1 {
                attributes.push_str(&format!(" colspan=\"{}\"", merge.columns));
            }
            if merge.rows > 1 {
                attributes.push_str(&format!(" rowspan=\"{}\"", merge.rows));
            }
        }
        match table.columns.get(column).map(|column| column.align) {
            Some(Align::Center) => attributes.push_str(" style=\"text-align:center\""),
            Some(Align::Right) => attributes.push_str(" style=\"text-align:right\""),
            _ => {}
        }
        let inner = table.cell(row, column).map(|text| text_html(text, &mut self.fragment)).unwrap_or_default();
        self.out.push_str(&format!("<{tag}{attributes}>{inner}</{tag}>"));
    }
}

/// The notes of a fragment as a numbered list, after the text; empty when there are none.
fn notes_html(notes: &Fragment<'_>) -> String {
    if notes.items.is_empty() {
        return String::new();
    }
    let items: String = notes.items.iter().map(|note| format!("<li>{note}</li>")).collect();
    format!("<ol class=\"notes\">{items}</ol>")
}
