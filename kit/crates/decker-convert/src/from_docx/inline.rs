//! The content of a paragraph: runs of text with their style, and what stands among them
//! (notes, formulas, pictures, bookmarks, tracked changes, the passages of comments).
//!
//! A paragraph (`<w:p>`) holds runs (`<w:r>`), each with its properties (`<w:rPr>`) and
//! its content (`<w:t>`, a tab, a break, a note's mark, a drawing). Around runs come
//! `<w:ins>` and `<w:del>` (tracked changes), `<w:hyperlink>`, the marks of comments and
//! bookmarks, and fields (see `fields.rs`). [`Importer::line`] reads all of it into a
//! [`Line`]: the elements of a decker text, and beside them what is not text.

use decker_text::{Change, CharStyle, Color, Inline, InlineKind, Paint, Revision, Run, Script, Text};
use roxmltree::Node;

use super::floats::Drawing;
use super::package::{attr, child, is, on, value, R, W};
use super::Importer;
use crate::languages::{from_office, same, NO_PROOFING};
use crate::math::from_omml;
use crate::symbol_fonts;

/// What a paragraph holds, read.
#[derive(Debug, Clone, Default)]
pub(super) struct Line {
    /// The elements of its text, in order, each run as Word had it (not yet merged with
    /// its neighbors, so that the citations of decker's export can be told by their
    /// runs).
    pub inlines: Vec<Inline>,
    /// The bookmarks it holds.
    pub bookmarks: Vec<String>,
    /// Its displayed formulas (`m:oMathPara`), as Typst.
    pub display: Vec<String>,
    /// Its pictures.
    pub drawings: Vec<Drawing>,
    /// It holds a page break.
    pub page_break: bool,
    /// The page break comes after some text: the page ends after the paragraph.
    pub break_after_text: bool,
    /// The counter of a `SEQ` field it holds (`Figure`, `Table`): what its caption is of.
    pub sequence: Option<String>,
    /// A list the document builds (a table of contents, the index) starts here.
    pub listing: Option<decker_doc::Listing>,
    /// The tracked change of its mark: the paragraph was inserted or deleted.
    pub mark: Option<Revision>,
    /// It is the credit of the picture before it, in a cell.
    pub is_credit: bool,
}

impl Line {
    /// The text of the paragraph, its runs merged.
    pub(super) fn text(&self) -> Text {
        Text::from_inlines(self.inlines.clone())
    }

    /// Its characters, without the spaces at their ends.
    pub(super) fn plain(&self) -> String {
        self.text().to_plain().trim().to_string()
    }
}

/// Whether words of a color would be lost on white paper.
fn is_light(color: Color) -> bool {
    [color.red, color.green, color.blue].iter().all(|part| *part > 0xC0)
}

impl Importer<'_> {
    /// Reads a paragraph, or any element that holds runs, into a new line.
    pub(super) fn line(&mut self, node: Node<'_, '_>) -> Line {
        let mut line = Line { mark: mark_revision(child(node, "pPr")), ..Line::default() };
        self.content(node, &mut line);
        line.inlines = {
            let cut = super::pieces::cut(std::mem::take(&mut line.inlines), &self.kept.authors);
            super::citations::gather(cut, &self.kept.in_order())
        };
        settle_languages(&mut line.inlines);
        let words = decker_layout::words(&self.document.meta.language);
        super::fields::designators(&mut line.inlines, words);
        line
    }

    /// Reads the content of an element that holds runs into `line`.
    pub(super) fn content(&mut self, node: Node<'_, '_>, line: &mut Line) {
        for element in node.children().filter(Node::is_element) {
            if element.tag_name().namespace() == Some(from_omml::MATH) {
                self.math(element, line);
                continue;
            }
            if element.tag_name().namespace() != Some(W) {
                continue;
            }
            match element.tag_name().name() {
                "r" => self.run(element, line),
                "hyperlink" => self.hyperlink(element, line),
                "fldSimple" => self.simple_field(element, line),
                "bookmarkStart" => {
                    let name = attr(element, "name").unwrap_or_default();
                    // `_RefN…`: around the number alone, inside that of the whole name.
                    if !name.is_empty() && name != "_GoBack" && !name.starts_with("_RefN") {
                        line.bookmarks.push(name.to_string());
                    }
                }
                "commentRangeStart" => self.comment_mark(element, true),
                "commentRangeEnd" => self.comment_mark(element, false),
                "ins" | "moveTo" | "del" | "moveFrom" => self.tracked(element, line),
                "smartTag" | "customXml" | "sdtContent" | "dir" | "bdo" => self.content(element, line),
                "sdt" => {
                    if let Some(inside) = child(element, "sdtContent") {
                        self.content(inside, line);
                    }
                }
                _ => {}
            }
        }
    }

    /// A formula: displayed (`m:oMathPara`) or in the line (`m:oMath`).
    fn math(&mut self, node: Node<'_, '_>, line: &mut Line) {
        match node.tag_name().name() {
            "oMathPara" => {
                let source = from_omml::colored(node, &math_color, None);
                line.display.push(self.checked(source));
            }
            "oMath" => {
                let source = from_omml::colored(node, &math_color, None);
                let source = self.checked(source);
                self.emit(line, InlineKind::Math(decker_text::Math { source }));
            }
            _ => {}
        }
    }

    /// A formula that Typst reads, or its text in quotes, reported.
    pub(super) fn checked(&mut self, source: String) -> String {
        let Some(error) = crate::math::mistake(&source) else { return source };
        let short: String = source.chars().take(60).collect();
        self.warn(
            "docx.formula",
            format!("Could not convert a Word formula to Typst ({error}). The formula text is kept: {short}"),
        );
        format!("\"{}\"", source.replace('\\', "\\\\").replace('"', "\\\""))
    }

    /// Runs inside a tracked change: inserted or deleted, by whom and when.
    fn tracked(&mut self, node: Node<'_, '_>, line: &mut Line) {
        let change =
            if matches!(node.tag_name().name(), "ins" | "moveTo") { Change::Inserted } else { Change::Deleted };
        let revision = revision(node, change);
        let outer = self.revision.replace(revision);
        self.content(node, line);
        self.revision = outer;
    }

    /// The start or the end of the passage of a comment.
    fn comment_mark(&mut self, node: Node<'_, '_>, start: bool) {
        let Some(id) = attr(node, "id").and_then(|id| self.comment_ids.get(id)).copied() else { return };
        if start {
            if !self.open_comments.contains(&id) {
                self.open_comments.push(id);
                self.open_comments.sort_unstable();
            }
        } else {
            self.open_comments.retain(|open| *open != id);
        }
    }

    /// Puts an element where it goes: in the result of the field being read, or in the
    /// line; with the tracked change and the comments being read.
    pub(super) fn emit(&mut self, line: &mut Line, kind: InlineKind) {
        let inline =
            Inline { kind, revision: self.revision.clone(), comments: self.open_comments.clone(), unread: None };
        match self.fields.last_mut() {
            Some(field) if field.showing => field.shown.push(inline),
            // The instruction of a field is not text.
            Some(_) => {}
            None => line.inlines.push(inline),
        }
    }

    /// A run: its style, then its content.
    fn run(&mut self, node: Node<'_, '_>, line: &mut Line) {
        let style = self.style(child(node, "rPr"));
        // A run in a font of signs (Symbol, Wingdings) shows others than its letters.
        let signs = child(node, "rPr").and_then(|properties| child(properties, "rFonts"));
        let signs = signs.and_then(|fonts| attr(fonts, "ascii")).filter(|font| symbol_fonts::is_of_signs(font));
        let mut characters = String::new();
        for element in node.children().filter(Node::is_element) {
            if element.tag_name().namespace() == Some(from_omml::MATH) {
                self.flush(line, &mut characters, &style);
                self.math(element, line);
                continue;
            }
            if super::graphics::is_choice(element) {
                self.flush(line, &mut characters, &style);
                self.choice(element, line);
            }
            if element.tag_name().namespace() != Some(W) {
                continue;
            }
            match element.tag_name().name() {
                // The mark of a note that has one of its own is not of the text.
                "t" if follows_note(element) => {}
                "t" | "delText" => {
                    let text = element.text().unwrap_or_default();
                    match signs {
                        Some(font) => characters.push_str(&symbol_fonts::shown(font, text)),
                        None => characters.push_str(text),
                    }
                }
                "tab" | "ptab" => characters.push('\t'),
                "noBreakHyphen" => characters.push('-'),
                "sym" => characters.extend(sym(element)),
                "br" | "cr" => self.line_break(element, line, &mut characters, &style),
                _ => {
                    self.flush(line, &mut characters, &style);
                    self.atom(element, line);
                }
            }
        }
        self.flush(line, &mut characters, &style);
    }

    /// A break: of the line, or of the page.
    fn line_break(&mut self, node: Node<'_, '_>, line: &mut Line, characters: &mut String, style: &CharStyle) {
        self.flush(line, characters, style);
        match attr(node, "type") {
            Some("page") => {
                line.break_after_text |= !line.plain().is_empty();
                line.page_break = true;
            }
            Some("column") => {}
            _ => self.emit(line, InlineKind::LineBreak),
        }
    }

    /// What a run holds besides characters: a field's parts, a note's mark, a drawing.
    pub(super) fn atom(&mut self, node: Node<'_, '_>, line: &mut Line) {
        match node.tag_name().name() {
            "fldChar" => self.field_character(node, line),
            "instrText" | "delInstrText" => {
                if let Some(field) = self.fields.last_mut().filter(|field| !field.showing) {
                    field.instruction.push_str(node.text().unwrap_or_default());
                }
            }
            "footnoteReference" | "endnoteReference" => {
                let endnote = node.tag_name().name() == "endnoteReference";
                let id = attr(node, "id").unwrap_or_default().to_string();
                match self.notes.get(&(endnote, id)).cloned() {
                    Some(content) => self.emit(line, InlineKind::Note(decker_text::Note { content })),
                    None => self.once("docx.note", "A footnote mark without a footnote was left out."),
                }
            }
            "drawing" => {
                if let Some(drawing) = self.drawing(node) {
                    line.drawings.push(drawing);
                }
            }
            "pict" | "object" => {
                if let Some(drawing) = self.vml(node) {
                    line.drawings.push(drawing);
                }
            }
            _ => {}
        }
    }

    /// Puts the characters gathered so far in the line, as a run of their style.
    fn flush(&mut self, line: &mut Line, characters: &mut String, style: &CharStyle) {
        if characters.is_empty() {
            return;
        }
        let text = std::mem::take(characters);
        self.emit(line, InlineKind::Run(Run { text, style: style.clone() }));
    }

    /// The style of the characters of a run, from its properties.
    pub(super) fn style(&self, properties: Option<Node<'_, '_>>) -> CharStyle {
        let named = value(properties, "rStyle").and_then(|id| Some((id, self.styles.get(id)?)));
        let code_style = named.is_some_and(|(id, style)| {
            id == "VerbatimChar" || matches!(style.name.to_lowercase().as_str(), "verbatim char" | "html code")
        });
        let own = named.filter(|(_, style)| style.custom && style.character).map(|(_, style)| style.name.clone());
        let builtin = named.map(|(_, style)| style.name.to_lowercase()).unwrap_or_default();
        let vertical = value(properties, "vertAlign").unwrap_or_default();
        let code = code_style || monospaced(properties);
        CharStyle {
            bold: on(properties, "b") || builtin == "strong",
            italic: on(properties, "i") || builtin == "emphasis",
            underline: on(properties, "u") && builtin != "hyperlink",
            strike: on(properties, "strike") || on(properties, "dstrike"),
            small_caps: on(properties, "smallCaps"),
            code,
            script: match vertical {
                "superscript" => Script::Superscript,
                "subscript" => Script::Subscript,
                _ => Script::Normal,
            },
            color: value(properties, "color")
                .filter(|color| *color != "auto" && *color != "000000")
                .and_then(|color| Color::from_hex(&format!("#{color}")))
                .filter(|color| !(self.in_box && is_light(*color)))
                .map(Paint::Fixed),
            highlight: highlight(properties).map(Paint::Fixed),
            named: own,
            link: self.link.clone(),
            language: self.run_language(properties).filter(|_| !code),
            unread: None,
        }
    }

    /// The language of a run, when it is not the document's: its `w:lang`, or "no proofing"
    /// when the run switches proofing off (`w:noProof`). Word marks a stray word with the
    /// language of whatever was typed last; `settle_languages` drops those short passages.
    fn run_language(&self, properties: Option<Node<'_, '_>>) -> Option<String> {
        if on(properties, "noProof") {
            return Some(NO_PROOFING.to_string());
        }
        let tag = value(properties, "lang").and_then(from_office)?;
        (!same(&tag, &self.document.meta.language)).then_some(tag)
    }

    /// Reads the notes of `word/footnotes.xml` and `word/endnotes.xml`, each as a text,
    /// before the body that names them.
    pub(super) fn notes(&mut self) {
        for (part, endnote) in [("word/footnotes.xml", false), ("word/endnotes.xml", true)] {
            let Some(text) = self.package.text(part) else { continue };
            let Ok(tree) = roxmltree::Document::parse(&text) else { continue };
            self.relationships = self.package.relationships(part);
            let tag = if endnote { "endnote" } else { "footnote" };
            for note in tree.root_element().children().filter(|node| is(*node, tag)) {
                // The separators Word draws its lines with are notes of their own type.
                if attr(note, "type").is_some_and(|kind| kind != "normal") {
                    continue;
                }
                let Some(id) = attr(note, "id") else { continue };
                let content = self.note_content(note);
                self.notes.insert((endnote, id.to_string()), content);
            }
        }
    }

    /// The text of a note: its paragraphs one after the other, without the mark Word
    /// puts at its start and the space after it. No comment is read inside a note.
    fn note_content(&mut self, note: Node<'_, '_>) -> Text {
        let comments = std::mem::take(&mut self.open_comments);
        let mut content = Text::new();
        for paragraph in note.children().filter(|node| is(*node, "p")) {
            let line = self.line(paragraph);
            let text = super::text::trimmed(line.text());
            if text.is_empty() {
                continue;
            }
            if !content.is_empty() {
                content.append(Text::plain(" "));
            }
            content.append(text);
        }
        self.open_comments = comments;
        content
    }
}

/// Whether a text is the mark of a note that Word does not count: right after the reference to it, or at the start of
/// the note itself, in the style of the marks.
fn follows_note(text: Node<'_, '_>) -> bool {
    let is_note = |name: &str| matches!(name, "footnote" | "endnote");
    let mut before = text.prev_siblings().skip(1).filter(Node::is_element);
    let is_reference = |node: Node<'_, '_>| {
        node.tag_name().name().ends_with("noteReference")
            && attr(node, "customMarkFollows").is_some_and(|value| !matches!(value, "0" | "false" | "off"))
    };
    if before.next().is_some_and(is_reference) {
        return true;
    }
    let Some(run) = text.parent_element() else { return false };
    let Some(paragraph) = run.parent_element() else { return false };
    let is_first = paragraph.children().find(|node| is(*node, "r")) == Some(run)
        && paragraph.parent_element().is_some_and(|note| is_note(note.tag_name().name()));
    is_first && value(child(run, "rPr"), "rStyle").is_some_and(|style| style.ends_with("noteReference"))
}

/// The tracked change of a `w:ins` or `w:del` (or a paragraph mark's).
pub(super) fn revision(node: Node<'_, '_>, change: Change) -> Revision {
    // LibreOffice writes `0-00-00T00:00:00Z` for a change without a date.
    let date = attr(node, "date").filter(|date| !date.starts_with("0-") && !date.starts_with("0000"));
    Revision {
        change,
        author: attr(node, "author").unwrap_or_default().to_string(),
        date: date.unwrap_or_default().to_string(),
    }
}

/// The tracked change of a paragraph's mark (`<w:pPr><w:rPr><w:ins …/>`), if any.
pub(super) fn mark_revision(properties: Option<Node<'_, '_>>) -> Option<Revision> {
    let marks = properties.and_then(|properties| child(properties, "rPr"))?;
    if let Some(inserted) = child(marks, "ins") {
        return Some(revision(inserted, Change::Inserted));
    }
    child(marks, "del").map(|deleted| revision(deleted, Change::Deleted))
}

/// Whether a run is set in a monospaced font: code.
fn monospaced(properties: Option<Node<'_, '_>>) -> bool {
    let fonts = properties.and_then(|properties| child(properties, "rFonts"));
    let font = fonts.and_then(|fonts| attr(fonts, "ascii").or_else(|| attr(fonts, "hAnsi"))).unwrap_or_default();
    let font = font.to_lowercase();
    ["consolas", "courier", "menlo", "monaco", "source code", "lucida console", "dejavu sans mono", "mono"]
        .iter()
        .any(|monospace| font.contains(monospace))
}

/// The color behind the characters: Word's highlighter (sixteen named colors) or a
/// shading, which decker's export writes.
fn highlight(properties: Option<Node<'_, '_>>) -> Option<Color> {
    if let Some(name) = value(properties, "highlight") {
        let hex = match name {
            "yellow" => "#ffff00",
            "green" => "#00ff00",
            "cyan" => "#00ffff",
            "magenta" => "#ff00ff",
            "blue" => "#0000ff",
            "red" => "#ff0000",
            "darkBlue" => "#000080",
            "darkCyan" => "#008080",
            "darkGreen" => "#008000",
            "darkMagenta" => "#800080",
            "darkRed" => "#800000",
            "darkYellow" => "#808000",
            "darkGray" => "#808080",
            "lightGray" => "#c0c0c0",
            "black" => "#000000",
            _ => return None,
        };
        return Color::from_hex(hex);
    }
    let shading = properties.and_then(|properties| child(properties, "shd"))?;
    let fill = attr(shading, "fill")?;
    if matches!(fill.to_lowercase().as_str(), "auto" | "ffffff" | "") {
        return None;
    }
    Color::from_hex(&format!("#{}", fill.to_lowercase()))
}

/// The character of a `w:sym`: a code, from the private area when the font is a
/// symbol font.
fn sym(node: Node<'_, '_>) -> Option<char> {
    let code = attr(node, "char").and_then(|code| u32::from_str_radix(code, 16).ok())?;
    let code = if code >= 0xf000 { code - 0xf000 } else { code };
    let character = char::from_u32(code)?;
    let font = attr(node, "font").unwrap_or_default();
    symbol_fonts::shown(font, &character.to_string()).chars().next()
}

/// The address of an external link of `w:hyperlink`, from the relationships of the part.
pub(super) fn link_target(node: Node<'_, '_>, importer: &Importer<'_>) -> Option<String> {
    let id = node.attribute((R, "id"))?;
    importer.relationships.get(id).filter(|relationship| relationship.external).map(|link| link.target.clone())
}

/// How many words a stretch in another language needs to be taken for a passage in it. Word
/// tags a stray word, a name, with the language of the keyboard it was typed on; a person
/// who writes in two languages writes at least a short sentence in the other.
const MIN_WORDS: usize = 4;

/// Drops the language of the stretches of a paragraph that are too short to be a passage in
/// another language: runs that follow each other in the same language (formulas and notes
/// between them do not end a stretch) are counted together. "No proofing" is a choice, kept
/// whatever its length.
fn settle_languages(inlines: &mut [Inline]) {
    // The runs, with the place, the language and the number of words of each.
    let mut runs: Vec<(usize, Option<String>, usize)> = Vec::new();
    for (at, inline) in inlines.iter().enumerate() {
        if let InlineKind::Run(run) = &inline.kind {
            runs.push((at, run.style.language.clone(), run.text.split_whitespace().count()));
        }
    }
    let mut start = 0;
    while start < runs.len() {
        let mut end = start + 1;
        while end < runs.len() && runs[end].1 == runs[start].1 {
            end += 1;
        }
        let words: usize = runs[start..end].iter().map(|(_, _, words)| words).sum();
        let short = matches!(&runs[start].1, Some(tag) if tag != NO_PROOFING) && words < MIN_WORDS;
        if short {
            for (at, _, _) in &runs[start..end] {
                if let InlineKind::Run(run) = &mut inlines[*at].kind {
                    run.style.language = None;
                }
            }
        }
        start = end;
    }
}

/// The color that a run of a formula has of its own.
fn math_color(run: Node<'_, '_>) -> Option<Color> {
    Color::from_hex(&format!("#{}", value(child(run, "rPr"), "color")?))
}
