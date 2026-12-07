//! A written document (`deck_core::paper`) typeset by Typst: its markup,
//! its pages for the screen, its PDF.
//!
//! [`source`] writes the whole document as one Typst source, remembering
//! where each block and each of its characters went. After Typst has
//! typeset it, every glyph of the pages says which piece of source it
//! comes from (its span): that gives the box of every character of every
//! block ([`BlockGeometry`]), the geometry a caret and a selection need,
//! across paragraphs and pages.
//!
//! Typing retypesets the whole document, fast: the engine keeps the
//! source between two calls and edits it in place, so that Typst reuses
//! what it computed for everything the edit did not touch, and a page
//! whose content did not change is not drawn again.

pub mod layout;

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use typst::foundations::Bytes;
use typst::layout::{Frame, FrameItem, PagedDocument, Point};
use typst::syntax::{FileId, Source, Span, SyntaxNode, VirtualPath};

use deck_core::model::RevisionKind;
use deck_core::paper::drawing::{drawing_picture, inline_pictures, is_drawing, Drawing};
use deck_core::paper::{notes, Block, BlockKind, Linked, Paper};
use deck_core::{Align, Run};

use crate::{Binaries, Engine, Error, Sandbox};

/// What `@name` may stand for in a document's text, besides the labels of
/// its own blocks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Names {
    /// The keys of the bibliography file.
    pub bib_keys: Vec<String>,
    /// The acronyms of the notation file.
    pub acronyms: Vec<String>,
}

/// The document as Typst markup: the layout's setup, the title block,
/// then the blocks. `@name` resolves to the document's labels only: see
/// [`source_with`] and [`Engine::paper_source`] for citations and acronyms.
pub fn source(paper: &Paper) -> String {
    source_with(paper, &Names::default())
}

/// [`source`] with the bibliography keys and the acronyms `@name` may
/// stand for. The bibliography is printed at the end when a key is cited.
pub fn source_with(paper: &Paper, names: &Names) -> String {
    build(paper, names, paper.notations.is_some(), &HashMap::new(), None, &[]).text
}

/// The key of [`Engine::compile_paper`]'s failures that stands for the
/// layout's Typst template: no block has this id.
const TEMPLATE_FAILED: u64 = u64::MAX;

/// The named arguments decker passes a template's function.
const TEMPLATE_ARGUMENTS: [&str; 6] = ["title", "authors", "affiliations", "abstract", "keywords", "date"];

/// The label a figure's or a table's body carries in the typeset pages,
/// so that its box is found there.
const BODY_LABEL: &str = "dkb-";

/// The rows from which a table goes on over the pages (as LaTeX's
/// longtable in the LaTeX export).
pub const LONG_TABLE: usize = 30;

/// The rule that lets a long table go on over the pages.
pub const BREAKABLE: &str = "#show figure: set block(breakable: true)";
/// The label of the box a reference is in, followed by its block and its
/// offset there: what a reference prints does not say where it comes from.
const REF_LABEL: &str = "dkr-";
/// The label of an entry of a table of contents (or of a list of figures):
/// what it shows is a copy of a heading's text (or a caption's), which is
/// not where the caret goes.
const ENTRY_LABEL: &str = "dko";
/// The rule that labels them, for the editor only.
const ENTRY_RULE: &str = "#show outline.entry: it => [#block(it) <dko>]\n";
/// The color of a block shown as its source because it does not compile.
const ERROR_COLOR: &str = "#b3261e";
/// The color of a formula, a note or a name shown as its source while
/// the caret is in it.
/// The color of links, as hyperref's `linkcolor`/`urlcolor` blue.
const LINK_COLOR: &str = "#1F4E9A";
const SOURCE_COLOR: &str = "#3b5bdb";

/// How the glyphs of a piece of source map to characters of a block.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Piece {
    /// The source is the block's text, character for character.
    Text { ascii: bool },
    /// Whatever the source draws stands at the piece's first character
    /// (an escaped character, a citation, a converted formula).
    Unit,
    /// Drawn for a block without text: where its caret goes.
    Anchor,
}

/// A piece of the source that draws characters of a block's text.
#[derive(Debug, Clone)]
struct Segment {
    src: Range<usize>,
    /// The index of the block in [`Built::blocks`].
    block: usize,
    /// The offset in the block's text of the piece's first character.
    char0: usize,
    chars: usize,
    piece: Piece,
}

/// Where a block went in the source.
#[derive(Debug, Clone)]
struct BlockSpan {
    id: u64,
    src: Range<usize>,
    /// The number of characters of `Block::text()`.
    chars: usize,
    /// Where the pieces of that text after the first one start (the cells
    /// of a table, see `Block::pieces`).
    pieces: Vec<usize>,
    /// The number of columns of a table whose rows all have that many
    /// cells; 0 otherwise.
    columns: usize,
}

/// The document's source and the map from it back to the blocks.
struct Built {
    text: String,
    /// In the order of the document, their ranges disjoint and ascending.
    blocks: Vec<BlockSpan>,
    /// Ascending by range.
    segments: Vec<Segment>,
}

/// A string as a Typst string literal.
fn string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// The picture of a figure's file: an image, a decker drawing (the
/// picture the slide renderer makes of it) or a Typst source, at a width.
fn picture(src: &str, width: Option<&str>, alt: &str) -> String {
    cropped_picture(src, width, alt, None)
}

/// [`picture`], cut by `crop` (points off its left, bottom, right and top
/// edges, as LaTeX's `trim`): the part left is shown at the width.
fn cropped_picture(src: &str, width: Option<&str>, alt: &str, crop: Option<[f64; 4]>) -> String {
    let path = format!("/{}", src.trim_start_matches("./").trim_start_matches('/'));
    if src.ends_with(".typ") {
        let width = width.map(|w| format!("width: {w}")).unwrap_or_default();
        return format!("#block({width})[#include {}]", string(&path));
    }
    let path = if is_drawing(src) { drawing_picture(&path) } else { path };
    let alt = if alt.trim().is_empty() { String::new() } else { format!(", alt: {}", string(alt.trim())) };
    if let Some([left, bottom, right, top]) = crop.filter(|c| c.iter().any(|v| *v != 0.0)) {
        // The picture's own size, less what is cut, scaled to the width;
        // moved by a negative padding (a picture moved by a transform in a
        // clipped box is clipped where it was before it moved).
        let target = width.map_or("calc.min(w, size.width)".to_string(), |w| format!("{w} * size.width"));
        return format!(
            "#block(layout(size => {{ let full = measure(image({path})); \
             let (l, b, r, t) = ({left}pt, {bottom}pt, {right}pt, {top}pt); \
             let w = full.width - l - r; let h = full.height - t - b; let k = ({target}) / w; \
             box(width: w * k, height: h * k, clip: true, \
             pad(left: -l * k, top: -t * k, image({path}, width: full.width * k{alt}))) }}))",
            path = string(&path),
        );
    }
    let width = width.map(|w| format!(", width: {w}")).unwrap_or_default();
    format!("#block[#image({}{width}{alt})]", string(&path))
}

/// What a figure is called in a language, as Typst calls it.
fn figure_word(language: &str) -> String {
    let word = match language.split(['-', '_']).next().unwrap_or("") {
        "de" => "Abbildung",
        "es" | "it" | "pt" => "Figura",
        "nl" => "Figuur",
        "sv" | "da" | "nb" | "nn" => "Figur",
        "pl" => "Rysunek",
        "ru" => "Рисунок",
        _ => "Figure",
    };
    word.to_string()
}

/// Whether `label` can be written `<label>` in Typst markup.
fn valid_label(label: &str) -> bool {
    !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || "_-:.".contains(c))
}

/// The words the title block prints, in the document's language.
fn words(language: &str) -> (&'static str, &'static str) {
    match language.split(['-', '_']).next().unwrap_or("") {
        "fr" => ("Résumé", "Mots-clés :"),
        "de" => ("Zusammenfassung", "Schlagwörter:"),
        "es" => ("Resumen", "Palabras clave:"),
        _ => ("Abstract", "Keywords:"),
    }
}

/// What a known `@name` is.
#[derive(Clone, Copy)]
enum Name {
    Label,
    Cite,
    Acronym,
}

struct Writer<'a> {
    out: String,
    /// The language of the document: the words of theorems.
    language: String,
    /// What the layout calls a figure, or the language's word.
    figure_name: String,
    /// How a figure's number starts when figures are numbered by section:
    /// `1`, then `A` in the appendices; empty when they are not.
    figure_section: &'static str,
    /// Tables ruled around every cell.
    paper_grid: bool,
    blocks: Vec<BlockSpan>,
    segments: Vec<Segment>,
    names: &'a Names,
    /// The labels `@label` can refer to: numbered things.
    labels: HashSet<&'a str>,
    /// Those of them that panels of figures carry, until written.
    panel_labels: HashSet<&'a str>,
    /// The blocks that do not compile, with what Typst said.
    failed: &'a HashMap<u64, String>,
    /// Whether what is written belongs to the text of the last block.
    track: bool,
    /// The offset in the block's text of what is written next.
    pos: usize,
    /// 1 at the start of a line, 2 when only digits were written since (a
    /// dot would start a numbered list), 0 further on.
    lead: u8,
    cited: bool,
    /// The blocks whose label another block before them has: written
    /// without it.
    duplicates: HashSet<u64>,
    /// Whether the block being written is one of them.
    unlabelled: bool,
    /// Where the caret is: a formula, a note or a name around it is
    /// written as its source, to be edited.
    raw: Option<TextPosition>,
    /// What starts the appendices; empty once written.
    appendix_rules: String,
    /// The block where the main matter starts, numbered from 1 again.
    main_matter: Option<(u64, String)>,
    /// The paragraph styles the document's definitions define.
    styles: Vec<String>,
    /// Formulas carry their source as their alternative text (PDF/UA).
    alt_maths: bool,
    /// The notes are endnotes (`#decker-endnote`).
    endnotes: bool,
    /// A note was written.
    noted: bool,
}

impl<'a> Writer<'a> {
    fn name(&self, key: &str) -> Option<Name> {
        if self.names.bib_keys.iter().any(|k| k == key) {
            Some(Name::Cite)
        } else if self.labels.contains(key) {
            Some(Name::Label)
        } else if self.names.acronyms.iter().any(|k| k == key) {
            Some(Name::Acronym)
        } else {
            None
        }
    }

    /// Starts a block: what follows, while tracked, is its text.
    fn begin(&mut self, id: u64) {
        self.blocks.push(BlockSpan { id, src: self.out.len()..self.out.len(), chars: 0, pieces: vec![], columns: 0 });
        self.track = true;
        self.pos = 0;
    }

    fn end(&mut self, chars: usize) {
        self.track = false;
        if let Some(b) = self.blocks.last_mut() {
            b.src.end = self.out.len();
            b.chars = chars;
        }
    }

    /// Writes `code`, which draws `chars` characters of the block's text.
    fn piece(&mut self, code: &str, chars: usize, piece: Piece) {
        let start = self.out.len();
        self.out.push_str(code);
        if self.track {
            let block = self.blocks.len() - 1;
            self.segments.push(Segment { src: start..self.out.len(), block, char0: self.pos, chars, piece });
            self.pos += chars;
        }
    }

    /// Writes a character that is itself in Typst markup.
    fn plain(&mut self, c: char) {
        let at = self.out.len();
        self.out.push(c);
        if !self.track {
            return;
        }
        let block = self.blocks.len() - 1;
        match self.segments.last_mut() {
            Some(Segment { src, block: b, char0, chars, piece: Piece::Text { ascii } })
                if src.end == at && *b == block && *char0 + *chars == self.pos =>
            {
                src.end = self.out.len();
                *chars += 1;
                *ascii &= c.is_ascii();
            }
            _ => self.segments.push(Segment {
                src: at..self.out.len(),
                block,
                char0: self.pos,
                chars: 1,
                piece: Piece::Text { ascii: c.is_ascii() },
            }),
        }
        self.pos += 1;
    }

    /// Writes one character of text, escaped when markup gives it a meaning.
    fn character(&mut self, c: char) {
        let digit = c.is_ascii_digit();
        if c == deck_core::text::RAW_DOLLAR {
            self.piece("\\$", 1, Piece::Unit);
        } else if c == '\n' {
            self.piece("\\\n", 1, Piece::Unit);
        } else if crate::MARKUP_SPECIALS.contains(c)
            || (c == '.' && self.lead == 2)
            // Right after `#super[1]`, `(` would be more of the call.
            || (c == '(' && (self.out.ends_with(']') || self.out.ends_with(')')) && !self.out.ends_with("\\]"))
        {
            self.piece(&format!("\\{c}"), 1, Piece::Unit);
        } else {
            self.plain(c);
        }
        self.lead = match (self.lead, c) {
            (_, '\n') | (1, ' ') => 1,
            (1 | 2, _) if digit => 2,
            _ => 0,
        };
    }

    /// Writes text as it is, with no meaning given to `$` and `@`.
    fn verbatim(&mut self, text: &str) {
        self.lead = 1;
        text.chars().for_each(|c| self.character(c));
    }

    /// Writes text, its known `@name` made references, citations, acronyms.
    fn text(&mut self, part: &str) {
        let cites = deck_core::cite::citations(part, &|k| self.name(k).is_some());
        let mut cites = cites.into_iter().peekable();
        let mut chars = part.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            let Some((_, end, key)) = cites.next_if(|(start, _, _)| *start == at) else {
                self.character(c);
                continue;
            };
            // `@key[p. 12]`, `@fig:a[Fig.]`: the supplement goes with the name.
            let named = self.name(key);
            let (end, supplement) = match deck_core::cite::supplement(part, end) {
                Some((after, text)) if !matches!(named, Some(Name::Acronym)) => (after, Some(text)),
                _ => (end, None),
            };
            // `@fig:a[page]`: the page it is on.
            let page = matches!(named, Some(Name::Label)) && supplement.is_some_and(deck_core::cite::is_page);
            let supplement = match supplement {
                _ if page => ", form: \"page\"".to_string(),
                Some("") => ", supplement: none".to_string(),
                Some(text) => format!(", supplement: {}", string(text)),
                None => String::new(),
            };
            if self.around_caret(part[at..end].chars().count()) {
                self.source(&part[at..end]);
                while chars.next_if(|(b, _)| *b < end).is_some() {}
                continue;
            }
            let code = match named {
                Some(Name::Label) if self.track => format!(
                    "#box[#ref(label({}){supplement})]<{REF_LABEL}{}-{}>",
                    string(key),
                    self.blocks.last().map(|b| b.id).unwrap_or(0),
                    self.pos
                ),
                Some(Name::Label) => format!("#ref(label({}){supplement});", string(key)),
                Some(Name::Acronym) => format!("#{key};"),
                _ => {
                    self.cited = true;
                    // A citation's supplement is its locator: no supplement is none.
                    let supplement = if supplement.ends_with("none") { String::new() } else { supplement };
                    format!("#cite(label({}){supplement});", string(key))
                }
            };
            self.piece(&code, part[at..end].chars().count(), Piece::Unit);
            while chars.next_if(|(b, _)| *b < end).is_some() {}
            self.lead = 0;
        }
    }

    /// Whether the caret is inside the next `chars` characters of the
    /// block's text (not at their ends).
    fn around_caret(&self, chars: usize) -> bool {
        self.track
            && self.raw.is_some_and(|raw| {
                self.blocks.last().is_some_and(|b| b.id == raw.block)
                    && self.pos < raw.offset
                    && raw.offset < self.pos + chars
            })
    }

    /// Writes a piece of the text as its source, in the color of what is
    /// being edited: the formula, the note or the name the caret is in.
    fn source(&mut self, text: &str) {
        self.out.push_str(&format!("#text(fill: rgb(\"{SOURCE_COLOR}\"))["));
        text.chars().for_each(|c| self.character(c));
        self.out.push_str("];");
        self.lead = 0;
    }

    /// Writes a footnote, `^[its text]` in the block's text: the mark in
    /// the line stands for all of it.
    fn note(&mut self, part: &str) {
        let chars = part.chars().count();
        if self.around_caret(chars) {
            return self.source(part);
        }
        let (track, mark) = (self.track, self.out.len());
        self.track = false;
        self.noted = true;
        self.out.push_str(if self.endnotes { "#decker-endnote[" } else { "#footnote[" });
        self.parts(&part[2..part.len() - 1]);
        self.out.push_str("];");
        self.track = track;
        let code = self.out.split_off(mark);
        self.piece(&code, chars, Piece::Unit);
        self.lead = 0;
    }

    /// Writes a link, `[label](url)` or an address: the whole of it is
    /// one mark for the caret, shown as its source when the caret is in it.
    fn link(&mut self, source: &str, label: Option<&str>, url: &str) {
        let chars = source.chars().count();
        if self.around_caret(chars) {
            return self.source(source);
        }
        let (track, mark) = (self.track, self.out.len());
        self.track = false;
        self.out.push_str(&format!("#link({})[", string(&deck_core::paper::link_target(url))));
        match label {
            Some(label) => self.text(label),
            None => url.chars().for_each(|c| self.character(c)),
        }
        self.out.push_str("];");
        self.track = track;
        let code = self.out.split_off(mark);
        self.piece(&code, chars, Piece::Unit);
        self.lead = 0;
    }

    /// Writes text with its formulas, `$…$`.
    fn parts(&mut self, text: &str) {
        for (math, part) in crate::inline_math(text) {
            if !math {
                for piece in deck_core::paper::links(part) {
                    match piece {
                        Linked::Text(text) => self.text(text),
                        Linked::Link { source, label, url } => self.link(source, label, url),
                    }
                }
            } else if self.around_caret(part.chars().count() + 2) {
                self.source(&format!("${part}$"));
            } else {
                // The dollars are characters of the text, drawn by nothing.
                self.pos += usize::from(self.track);
                self.math(part);
                self.pos += usize::from(self.track);
            }
        }
    }

    /// Writes an inline formula, between dollars.
    fn math(&mut self, formula: &str) {
        self.alt(formula);
        self.out.push('$');
        let typst = crate::latex_names(formula);
        let piece = if typst == formula { Piece::Text { ascii: formula.is_ascii() } } else { Piece::Unit };
        self.piece(&typst, formula.chars().count(), piece);
        self.out.push('$');
        self.lead = 0;
    }

    /// The alternative text of the formula written next, its source, when
    /// the PDF is to be accessible (screen readers read it out).
    fn alt(&mut self, formula: &str) {
        if self.alt_maths {
            let text = formula.split_whitespace().collect::<Vec<_>>().join(" ");
            self.out.push_str(&format!("#set math.equation(alt: {});", string(&text)));
        }
    }

    /// Writes styled text: runs with their style, `$…$` as formulas.
    fn runs(&mut self, runs: &[Run]) {
        for run in runs {
            // An entry of the index: where it is, for `#decker-index()`.
            if let Some(term) = deck_core::paper::index_term(run) {
                self.out.push_str(&format!("#metadata({})<decker-index>", string(&term)));
            }
            // A character style of the document's own: its function.
            let own = run.style.as_ref().filter(|s| self.styles.contains(s));
            if let Some(own) = own {
                self.out.push_str(&format!("#{own}["));
            }
            let style = crate::run_style(run);
            if !style.is_empty() {
                self.out.push_str(&format!("#text({})[", style.join(", ")));
            }
            let mut decorations: Vec<String> = crate::run_decorations(run).into_iter().map(String::from).collect();
            // A tracked change: underlined (inserted) or struck (deleted),
            // in the colour of its author.
            if let Some(revision) = &run.revision {
                let mark = match revision.kind {
                    RevisionKind::Insertion => "underline",
                    RevisionKind::Deletion => "strike",
                };
                decorations
                    .insert(0, format!("text(fill: rgb(\"{}\"))", deck_core::paper::author_color(&revision.author)));
                decorations.insert(1, mark.to_string());
            }
            for decoration in &decorations {
                self.out.push_str(&format!("#{decoration}["));
            }
            self.lead = 1;
            if run.math {
                self.math(&run.text);
            } else {
                for (note, part) in notes(&run.text) {
                    if note {
                        self.note(part);
                    } else {
                        self.parts(part);
                    }
                }
            }
            for _ in &decorations {
                self.out.push_str("];");
            }
            if !style.is_empty() {
                self.out.push_str("];");
            }
            if own.is_some() {
                self.out.push_str("];");
            }
        }
    }

    /// Writes the text of a heading, a paragraph or a list item as block
    /// `block`: something is drawn even without text, for the caret.
    fn body(&mut self, block: &Block, runs: &[Run]) {
        let text = block.text();
        let failed = self.failed.contains_key(&block.id);
        if failed {
            self.out.push_str(&format!("#text(fill: rgb(\"{ERROR_COLOR}\"))["));
        }
        self.begin(block.id);
        if text.trim().is_empty() {
            self.piece("~", 0, Piece::Anchor);
        } else if failed {
            self.verbatim(&text);
        } else {
            self.runs(runs);
        }
        self.end(text.chars().count());
        if failed {
            self.out.push_str("];");
        }
    }

    /// A block that does not compile, as a note and its text.
    fn failure(&mut self, block: &Block, what: &str) {
        let message = self.failed.get(&block.id).cloned().unwrap_or_default();
        self.out.push_str(&format!("#text(fill: rgb(\"{ERROR_COLOR}\"))["));
        self.verbatim(&format!("[{what}: {message}] "));
        let text = block.text();
        self.begin(block.id);
        self.verbatim(&text);
        self.end(text.chars().count());
        self.out.push_str("]\n\n");
    }

    fn label(&mut self, label: &str) {
        if self.labels.contains(label) && !self.unlabelled {
            self.out.push_str(&format!(" <{label}>"));
        }
    }

    /// The caption and the end of a figure started with `#figure(`.
    fn caption(&mut self, block: &Block, caption: &[Run], label: &str) {
        let text = block.text();
        if caption.iter().any(|r| !r.text.trim().is_empty()) {
            self.out.push_str(", caption: [");
            self.track = true;
            self.pos = 0;
            self.runs(caption);
            self.out.push(']');
        }
        self.out.push(')');
        self.end(text.chars().count());
        self.label(label);
        self.out.push_str("\n\n");
    }

    /// Consecutive list items from `i` on, at `level`, as Typst lists;
    /// returns the index after the last one written.
    fn list(&mut self, items: &[(&Block, u8)], mut i: usize, level: u8) -> usize {
        while i < items.len() && items[i].1 == level {
            let BlockKind::ListItem { ordered, .. } = items[i].0.kind else { break };
            self.out.push_str(if ordered { "#enum(\n" } else { "#list(\n" });
            while i < items.len() && items[i].1 == level {
                let BlockKind::ListItem { ordered: o, runs, start, .. } = &items[i].0.kind else { break };
                if *o != ordered {
                    break;
                }
                // An item numbered on its own: the next ones count on.
                match start.filter(|_| ordered) {
                    Some(n) => self.out.push_str(&format!("enum.item({n})[")),
                    None => self.out.push('['),
                }
                self.body(items[i].0, runs);
                i += 1;
                if i < items.len() && items[i].1 > level {
                    self.out.push('\n');
                    i = self.list(items, i, level + 1);
                }
                self.out.push_str("],\n");
            }
            self.out.push_str(")\n");
        }
        i
    }

    fn block(&mut self, block: &Block) {
        let failed = self.failed.contains_key(&block.id);
        self.unlabelled = self.duplicates.contains(&block.id);
        match &block.kind {
            BlockKind::Heading { level, runs, numbered, label, appendix } => {
                if let Some((_, rules)) = self.main_matter.take_if(|(id, _)| *id == block.id) {
                    // The pages are numbered 1, 2… from here on.
                    self.out.push_str(&rules);
                }
                if *appendix && *level == 1 {
                    // Once: the sections are lettered from here on.
                    self.out.push_str(&std::mem::take(&mut self.appendix_rules));
                    if !self.figure_section.is_empty() {
                        self.figure_section = "A";
                    }
                }
                let numbering = if *numbered { "" } else { ", numbering: none" };
                self.out.push_str(&format!("#heading(level: {}{numbering})[", (*level).clamp(1, 6)));
                self.body(block, runs);
                self.out.push(']');
                self.label(label);
                self.out.push_str("\n\n");
            }
            BlockKind::Paragraph(p) => {
                let (open, close) = match p.align {
                    Align::Left => ("", ""),
                    Align::Center => ("#align(center)[", "]"),
                    Align::Right => ("#align(right)[", "]"),
                    Align::Justify => ("#par(justify: true)[", "]"),
                };
                self.out.push_str(open);
                self.body(block, &p.runs);
                self.out.push_str(close);
                self.out.push_str("\n\n");
            }
            BlockKind::Theorem { kind, name, runs, label } if kind == "proof" => {
                let _ = label;
                let head = if name.trim().is_empty() {
                    deck_core::paper::theorem_word(kind, &self.language)
                } else {
                    name.trim().to_string()
                };
                self.out.push_str(&format!("#block(width: 100%)[#emph[#{}.] ", string(&head)));
                self.body(block, runs);
                self.out.push_str(" #h(1fr) $square$]\n\n");
            }
            BlockKind::Theorem { kind, name, runs, label } => {
                let word = string(&deck_core::paper::theorem_word(kind, &self.language));
                let name = if name.trim().is_empty() { String::new() } else { format!(" (#{})", string(name.trim())) };
                // One counter for all, kept by the figures of kind `theorem`.
                self.out.push_str(&format!(
                    "#figure(kind: \"theorem\", supplement: {word}, numbering: \"1\", outlined: false, \
                     block(width: 100%, align(left)[#strong[#{word} #context counter(figure.where(kind: \"theorem\")).display()]{name}. "
                ));
                let slanted = matches!(kind.as_str(), "theorem" | "lemma" | "proposition" | "corollary");
                self.out.push_str(if slanted { "#emph[" } else { "#[" });
                self.body(block, runs);
                self.out.push_str("]]))");
                self.label(label);
                self.out.push_str("\n\n");
            }
            // A quotation: indented, as Typst sets a block quote.
            BlockKind::Quote { runs } => {
                self.out.push_str("#quote(block: true)[");
                self.body(block, runs);
                self.out.push_str("]\n\n");
            }
            // The style's function of the definitions; a plain paragraph
            // while it is not defined.
            BlockKind::Styled { style, runs } => {
                let function = if self.styles.contains(style) { style.as_str() } else { "block" };
                self.out.push_str(&format!("#{function}["));
                self.body(block, runs);
                self.out.push_str("]\n\n");
            }
            // Lists are written by `list`, from the first of their items.
            BlockKind::ListItem { .. } => {}
            BlockKind::Equation { .. } if failed => self.failure(block, "equation"),
            BlockKind::Equation { source, numbered, label } => {
                if !numbered {
                    self.out.push_str("#[#set math.equation(numbering: none); ");
                }
                self.alt(source);
                self.begin(block.id);
                self.out.push_str("$ ");
                self.piece(source, source.chars().count(), Piece::Text { ascii: source.is_ascii() });
                self.out.push_str(" $");
                self.end(source.chars().count());
                if *numbered {
                    self.label(label);
                } else {
                    self.out.push(']');
                }
                self.out.push_str("\n\n");
            }
            BlockKind::Figure { src, .. } if failed => self.failure(block, if src.is_empty() { "figure" } else { src }),
            BlockKind::Figure { src, caption, label, width, panels, alt, crop, .. } => {
                let width = width.map(|w| format!("{}%", (w.clamp(0.01, 1.0) * 100.0).round()));
                let mark = format!("<{BODY_LABEL}{}>", block.id);
                self.begin(block.id);
                self.track = false;
                self.out.push_str("#figure(kind: image, ");
                if panels.is_empty() {
                    self.out.push_str(&format!("[{} {mark}]", cropped_picture(src, width.as_deref(), alt, *crop)));
                    self.caption(block, caption, label);
                    return;
                }
                // Panels side by side, lettered (a), (b)… under them; `@`
                // refers to one as "Figure 1a". Their counter holds the
                // figure's number times 100 plus theirs, which a reference
                // reads wherever it stands.
                let width = width.map(|w| format!("(width: {w})")).unwrap_or_default();
                let supplement = string(&self.figure_name);
                let numbering = if self.figure_section.is_empty() {
                    "numbering(\"1a\", calc.quo(n, 100), calc.rem(n, 100))".to_string()
                } else {
                    format!(
                        "numbering(\"{}.1a\", counter(heading).get().first(), calc.quo(n, 100), calc.rem(n, 100))",
                        self.figure_section
                    )
                };
                self.out.push_str(&format!(
                    "[#block{width}[#context counter(figure.where(kind: \"subfigure\")).update(\
                     counter(figure.where(kind: image)).get().first() * 100)#grid(columns: {}, \
                     column-gutter: 1em, row-gutter: 0.8em, align: center + bottom,\n",
                    if panels.len() == 1 { "1".to_string() } else { format!("(1fr,) * {}", panels.len().min(4)) }
                ));
                let pieces = block.pieces();
                for (k, panel) in panels.iter().enumerate() {
                    self.out.push_str(&format!(
                        "[#figure(kind: \"subfigure\", supplement: {supplement}, numbering: n => {numbering}, \
                         outlined: false, [{}])",
                        picture(&panel.src, Some("100%"), "")
                    ));
                    if self.panel_labels.remove(panel.label.as_str()) {
                        self.out.push_str(&format!(" <{}>", panel.label));
                    }
                    self.out.push_str(
                        " #block(above: 0.5em)[(#context numbering(\"a\", calc.rem(counter(figure.where(kind: \"subfigure\")).get().first(), 100)))",
                    );
                    if let Some((start, len)) = pieces.get(k + 1) {
                        self.out.push(' ');
                        self.track = true;
                        self.pos = *start;
                        if *len == 0 {
                            self.piece("~", 0, Piece::Anchor);
                        } else {
                            self.runs(&panel.caption);
                        }
                        self.track = false;
                    }
                    self.out.push_str("]],\n");
                }
                self.out.push_str(&format!(")] {mark}]"));
                self.caption(block, caption, label);
            }
            BlockKind::Table { .. } if failed => self.failure(block, "table"),
            BlockKind::Table { rows, header, align, spans, widths, caption, label, .. } => {
                let columns = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
                // Each column as wide as its text, or a share of the text's width.
                let sizes = if widths.is_empty() {
                    columns.to_string()
                } else {
                    let each: Vec<String> = (0..columns)
                        .map(|c| match widths.get(c) {
                            Some(w) if *w > 0.0 => format!("{}%", (w * 1000.0).round() / 10.0),
                            _ => "auto".into(),
                        })
                        .collect();
                    format!("({},)", each.join(", "))
                };
                // A merged cell does not cross the line under the header.
                let spans: Vec<&deck_core::paper::Span> =
                    spans.iter().filter(|s| !*header || s.row > 0 || s.rows == 1).collect();
                // A long table goes on over the next pages, its header
                // repeated; a short one moves whole to the next page.
                let long = rows.len() > LONG_TABLE;
                if long {
                    self.out.push_str(&format!("#[{BREAKABLE}\n"));
                }
                self.begin(block.id);
                self.track = false;
                let align = if align.is_empty() {
                    String::new()
                } else {
                    let each: Vec<&str> = (0..columns)
                        .map(|c| match align.get(c) {
                            Some(Align::Center) => "center",
                            Some(Align::Right) => "right",
                            _ => "left",
                        })
                        .collect();
                    format!("align: ({},), ", each.join(", "))
                };
                // Ruled around every cell, else rules above, below and
                // under the header only.
                let stroke = if self.paper_grid { "0.5pt" } else { "none" };
                self.out.push_str(&format!(
                    "#figure(kind: table, [#block[#table(columns: {sizes}, {align}stroke: {stroke}, table.hline(),\n"
                ));
                // The cells are text of the block, after its caption.
                let pieces = block.pieces();
                let mut piece = pieces.iter().skip(1);
                for (r, row) in rows.iter().enumerate() {
                    let is_header = *header && r == 0;
                    if is_header {
                        self.out.push_str("table.header(");
                    }
                    for c in 0..columns {
                        let this = piece.next();
                        if spans.iter().any(|s| s.covers(r, c)) {
                            continue;
                        }
                        match spans.iter().find(|s| (s.row, s.column) == (r, c)) {
                            Some(s) => {
                                self.out.push_str(&format!("table.cell(colspan: {}, rowspan: {})[", s.columns, s.rows))
                            }
                            None => self.out.push('['),
                        }
                        if let (Some(cell), Some((start, len))) = (row.get(c), this) {
                            self.track = true;
                            self.pos = *start;
                            if *len == 0 {
                                // Something is drawn for the caret.
                                self.piece("~", 0, Piece::Anchor);
                            } else {
                                self.runs(cell);
                            }
                            self.track = false;
                        }
                        self.out.push_str("], ");
                    }
                    self.out.push_str(if is_header { "), table.hline(stroke: 0.5pt),\n" } else { "\n" });
                }
                self.out.push_str(&format!("table.hline())] <{BODY_LABEL}{}>]", block.id));
                self.caption(block, caption, label);
                if long {
                    self.out.push_str("]\n\n");
                }
                let span = self.blocks.iter_mut().rev().find(|b| b.id == block.id);
                if let Some(span) = span {
                    span.pieces = pieces.iter().skip(1).map(|p| p.0).collect();
                    let even = spans.is_empty() && rows.iter().all(|row| row.len() == columns);
                    span.columns = if even { columns } else { 0 };
                }
            }
            BlockKind::Code { .. } if failed => self.failure(block, "listing"),
            BlockKind::Code { source, language, caption, label } => {
                self.begin(block.id);
                self.track = false;
                let lang = if language.is_empty() { String::new() } else { format!(", lang: {}", string(language)) };
                self.out.push_str(&format!(
                    "#figure(kind: raw, [#block(width: 100%, inset: (x: 0.6em, y: 0.5em), fill: luma(246), \
                     radius: 2pt, align(left, raw(block: true{lang}, {}))) <{BODY_LABEL}{}>]",
                    string(source),
                    block.id
                ));
                self.caption(block, caption, label);
            }
            BlockKind::Raw { .. } if failed => self.failure(block, "Typst"),
            BlockKind::Raw { typst, .. } => {
                self.begin(block.id);
                self.piece(typst, typst.chars().count(), Piece::Text { ascii: typst.is_ascii() });
                self.end(typst.chars().count());
                self.out.push_str("\n\n");
            }
        }
    }

    /// The title, the authors with the marks of their affiliations, the
    /// affiliations, the date, the abstract and the keywords.
    fn title_block(&mut self, paper: &Paper) {
        let meta = &paper.meta;
        let mut head = String::new();
        let mut part = |w: &mut Writer, open: &str, write: &dyn Fn(&mut Writer)| {
            let start = w.out.len();
            w.out.push_str(open);
            write(w);
            w.out.push_str("]\n\n");
            head.push_str(&w.out.split_off(start));
        };
        if !meta.title.trim().is_empty() {
            part(self, "#text(size: 1.6em, weight: \"bold\")[", &|w| w.runs(&[Run::plain(&meta.title)]));
        }
        let marked = meta.affiliations.len() > 1;
        if !meta.authors.is_empty() {
            part(self, "#text(size: 1.1em)[", &|w| {
                for (i, a) in meta.authors.iter().enumerate() {
                    if i > 0 {
                        w.out.push_str(", ");
                    }
                    w.verbatim(&a.name);
                    let mut marks: Vec<String> = if marked {
                        a.affiliations
                            .iter()
                            .filter(|k| **k < meta.affiliations.len())
                            .map(|k| (k + 1).to_string())
                            .collect()
                    } else {
                        vec![]
                    };
                    if a.corresponding && !a.email.is_empty() {
                        marks.push("\\*".into());
                    }
                    if !marks.is_empty() {
                        w.out.push_str(&format!("#super[{}]", marks.join(",")));
                    }
                }
            });
        }
        let emails: Vec<&str> =
            meta.authors.iter().filter(|a| a.corresponding && !a.email.is_empty()).map(|a| a.email.as_str()).collect();
        if !meta.affiliations.is_empty() || !emails.is_empty() {
            part(self, "#text(size: 0.9em)[", &|w| {
                for (k, affiliation) in meta.affiliations.iter().enumerate() {
                    if marked {
                        w.out.push_str(&format!("#super[{}]", k + 1));
                    }
                    w.verbatim(affiliation);
                    w.out.push_str(" \\\n");
                }
                for email in &emails {
                    w.out.push_str(&format!("#super[\\*]#link({})[", string(&format!("mailto:{email}"))));
                    w.verbatim(email);
                    w.out.push_str("] ");
                }
            });
        }
        if !meta.date.trim().is_empty() {
            part(self, "#[", &|w| w.verbatim(&meta.date));
        }
        let (abstract_word, keywords_word) = words(&meta.language);
        let mut summary = String::new();
        if !meta.abstract_text.trim().is_empty() {
            let start = self.out.len();
            self.out.push_str(&format!("#strong[{abstract_word}.] "));
            self.runs(&[Run::plain(&meta.abstract_text)]);
            self.out.push_str("\n\n");
            summary.push_str(&self.out.split_off(start));
        }
        if !meta.keywords.is_empty() {
            let start = self.out.len();
            self.out.push_str(&format!("#strong[{keywords_word}] "));
            self.verbatim(&meta.keywords.join(", "));
            self.out.push_str("\n\n");
            summary.push_str(&self.out.split_off(start));
        }
        if head.is_empty() && summary.is_empty() {
            return;
        }
        let mut block = String::new();
        if paper.layout.title_page && !head.is_empty() {
            // A page of its own, unnumbered, the text centred on it; the
            // next one is page 1.
            self.out.push_str(&format!(
                "#page(numbering: none, header: none, footer: none, columns: 1)[#align(center + horizon)[\n{head}]]\n#counter(page).update(1)\n"
            ));
            head.clear();
        }
        if !head.is_empty() {
            block.push_str(&format!("#align(center)[\n{head}]\n"));
        }
        if !summary.is_empty() {
            block.push_str(&format!("#pad(x: 2em)[#set text(size: 0.92em)\n{summary}]\n"));
        }
        if paper.layout.columns > 1 {
            // Across the columns, at the top of the first page.
            self.out.push_str(&format!(
                "#place(top + center, float: true, scope: \"parent\", clearance: 2em)[#set align(left)\n{block}]\n"
            ));
        } else {
            self.out.push_str(&block);
            self.out.push_str("#v(1em)\n");
        }
    }
}

impl Writer<'_> {
    /// The title block as the arguments of a template's function (see
    /// the contract in [`layout`]), which wraps the rest of the document.
    fn template_call(&mut self, paper: &Paper, file: &str, dropped: &[String]) {
        let meta = &paper.meta;
        let content = |w: &mut Writer, write: &dyn Fn(&mut Writer)| -> String {
            let start = w.out.len();
            w.out.push('[');
            write(w);
            w.out.push(']');
            w.out.split_off(start)
        };
        let mut arguments: Vec<String> = vec![];
        if !meta.title.trim().is_empty() {
            arguments.push(format!("title: {}", content(self, &|w| w.runs(&[Run::plain(&meta.title)]))));
        }
        let authors: Vec<String> = meta
            .authors
            .iter()
            .map(|a| {
                let mut fields = vec![format!("name: {}", string(&a.name))];
                let marks: Vec<String> = a
                    .affiliations
                    .iter()
                    .filter(|k| **k < meta.affiliations.len())
                    .map(|k| (k + 1).to_string())
                    .collect();
                fields.push(format!("affiliations: ({}{})", marks.join(", "), if marks.len() == 1 { "," } else { "" }));
                if !a.email.is_empty() {
                    fields.push(format!("email: {}", string(&a.email)));
                }
                if a.corresponding {
                    fields.push("corresponding: true".into());
                }
                format!("({})", fields.join(", "))
            })
            .collect();
        if !authors.is_empty() {
            arguments.push(format!("authors: ({},)", authors.join(", ")));
        }
        if !meta.affiliations.is_empty() {
            let list: Vec<String> = meta.affiliations.iter().map(|a| content(self, &|w| w.verbatim(a))).collect();
            arguments.push(format!("affiliations: ({},)", list.join(", ")));
        }
        if !meta.abstract_text.trim().is_empty() {
            arguments.push(format!("abstract: {}", content(self, &|w| w.runs(&[Run::plain(&meta.abstract_text)]))));
        }
        if !meta.keywords.is_empty() {
            let list: Vec<String> = meta.keywords.iter().map(|k| string(k)).collect();
            arguments.push(format!("keywords: ({},)", list.join(", ")));
        }
        if !meta.date.trim().is_empty() {
            arguments.push(format!("date: {}", content(self, &|w| w.verbatim(&meta.date))));
        }
        arguments.retain(|a| !dropped.iter().any(|d| a.starts_with(&format!("{d}: "))));
        // Equations are numbered unless the template says otherwise.
        self.out.push_str("#set math.equation(numbering: \"(1)\")\n");
        self.out.push_str(&format!("#import {}: template as decker-template\n", string(&format!("/{file}"))));
        if arguments.is_empty() {
            self.out.push_str("#show: decker-template\n");
        } else {
            self.out.push_str(&format!("#show: decker-template.with(\n  {},\n)\n", arguments.join(",\n  ")));
        }
    }
}

/// Writes the document. `notations`: the notation module can be imported.
/// `failed`: the blocks to show as their source, with the reason.
fn build(
    paper: &Paper,
    names: &Names,
    notations: bool,
    failed: &HashMap<u64, String>,
    raw: Option<TextPosition>,
    dropped: &[String],
) -> Built {
    // What `@label` can refer to: a numbered thing, the first with that
    // label. A key of the bibliography keeps its name.
    let mut labels: HashSet<&str> = HashSet::new();
    for b in &paper.blocks {
        let numbered = match &b.kind {
            BlockKind::Heading { numbered, .. } => *numbered && paper.layout.heading_numbers,
            BlockKind::Equation { numbered, .. } => *numbered,
            BlockKind::Figure { .. } | BlockKind::Table { .. } | BlockKind::Code { .. } => true,
            BlockKind::Theorem { kind, .. } => kind != "proof",
            _ => false,
        };
        let label = b.label();
        if numbered && valid_label(label) && !failed.contains_key(&b.id) && !names.bib_keys.iter().any(|k| k == label) {
            labels.insert(label);
        }
    }
    // The panels of figures: their labels, unless something else has them.
    let mut panel_labels: HashSet<&str> = HashSet::new();
    for b in &paper.blocks {
        if let BlockKind::Figure { panels, .. } = &b.kind {
            for label in panels.iter().map(|p| p.label.as_str()) {
                let free = !labels.contains(label) && !names.bib_keys.iter().any(|k| k == label);
                if valid_label(label) && free && !failed.contains_key(&b.id) {
                    labels.insert(label);
                    panel_labels.insert(label);
                }
            }
        }
    }
    // Only the first block with a label carries it.
    let mut seen: HashSet<&str> = HashSet::new();
    let duplicates: HashSet<u64> =
        paper.blocks.iter().filter(|b| labels.contains(b.label()) && !seen.insert(b.label())).map(|b| b.id).collect();

    // A template of the document's own, unless it failed.
    let template = paper
        .layout
        .typst_template
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty() && !failed.contains_key(&TEMPLATE_FAILED));
    let mut w = Writer {
        out: if template.is_some() { String::new() } else { layout::setup(&paper.layout) },
        language: paper.meta.language.clone(),
        figure_name: match paper.layout.figure_name.trim() {
            "" => figure_word(&paper.meta.language),
            name => name.to_string(),
        },
        figure_section: if paper.layout.figures_by_section { "1" } else { "" },
        paper_grid: paper.layout.table_grid,
        blocks: Vec::with_capacity(paper.blocks.len()),
        segments: vec![],
        names,
        labels,
        panel_labels,
        failed,
        track: false,
        pos: 0,
        lead: 1,
        cited: false,
        duplicates,
        unlabelled: false,
        raw,
        appendix_rules: layout::appendix_rules(&paper.layout, &paper.meta.language),
        styles: paper.paragraph_styles(),
        endnotes: paper.layout.endnotes,
        noted: false,
        alt_maths: paper.layout.pdf_standard.trim().to_ascii_lowercase().starts_with("ua"),
        main_matter: paper.main_matter_start().map(|i| (paper.blocks[i].id, layout::main_matter_rules(&paper.layout))),
    };
    let meta = &paper.meta;
    let authors: String = meta.authors.iter().map(|a| format!("{}, ", string(&a.name))).collect();
    let keywords: String = meta.keywords.iter().map(|k| format!("{}, ", string(k))).collect();
    w.out.push_str(&format!(
        "#set document(title: {}, author: ({authors}), keywords: ({keywords}))\n",
        string(&meta.title)
    ));
    let language = meta.language.trim();
    if !language.is_empty() && language.chars().all(|c| c.is_ascii_alphabetic()) {
        w.out.push_str(&format!("#set text(lang: {})\n", string(&language.to_ascii_lowercase())));
    }
    // Links in the color of hyperref's.
    if paper.blocks.iter().any(|b| {
        deck_core::paper::notes(&b.text()).iter().any(|(_, part)| {
            crate::inline_math(part)
                .into_iter()
                .any(|(math, t)| !math && deck_core::paper::links(t).iter().any(|l| matches!(l, Linked::Link { .. })))
        })
    }) {
        w.out.push_str(&format!("#show link: set text(fill: rgb(\"{LINK_COLOR}\"))\n"));
    }
    if notations {
        w.out.push_str(&format!("#import \"/{}\": *\n", deck_core::notations::NOTATIONS_MODULE));
    }
    if !paper.math_preamble.trim().is_empty() {
        w.out.push_str(&paper.math_preamble);
        w.out.push('\n');
    }
    match template {
        Some(file) => w.template_call(paper, file, dropped),
        None => w.title_block(paper),
    }
    if paper.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Raw { typst, .. } if deck_core::paper::is_index(typst)))
    {
        w.out.push_str(&index_function(&paper.meta.language));
    }

    if paper.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Raw { typst, .. } if typst.contains("outline("))) {
        w.out.push_str(ENTRY_RULE);
    }

    if paper.layout.endnotes {
        w.out.push_str(ENDNOTES);
    }

    let mut i = 0;
    while i < paper.blocks.len() {
        let block = &paper.blocks[i];
        if matches!(block.kind, BlockKind::ListItem { .. }) {
            // The items that follow, their levels made to nest.
            let mut items: Vec<(&Block, u8)> = vec![];
            for b in &paper.blocks[i..] {
                let BlockKind::ListItem { level, .. } = b.kind else { break };
                let deepest = items.last().map(|(_, l)| l + 1).unwrap_or(0);
                items.push((b, level.min(deepest)));
            }
            w.list(&items, 0, 0);
            w.out.push('\n');
            i += items.len();
        } else if block.landscape() {
            // A page of its own, turned sideways, in one column.
            w.out.push_str("#page(flipped: true, columns: 1)[\n");
            w.block(block);
            w.out.push_str("]\n\n");
            i += 1;
        } else if block.wide() && paper.layout.columns > 1 {
            // Across the columns, at the top of a page.
            w.out.push_str("#place(top + center, float: true, scope: \"parent\", clearance: 1.5em)[\n");
            w.block(block);
            w.out.push_str("]\n\n");
            i += 1;
        } else {
            w.block(block);
            i += 1;
        }
    }
    // The endnotes, after the text, before the references.
    if w.endnotes && w.noted {
        w.out
            .push_str(&format!("#decker-endnotes(title: [{}])\n\n", deck_core::cite::notes_word(&paper.meta.language)));
    }
    if w.cited {
        if let Some(bib) = &paper.bibliography {
            w.out.push_str(&format!(
                "#bibliography({}, style: {})\n",
                string(&format!("/{}", bib.file)),
                // A CSL file of one's own is read from the `typst/` folder.
                if deck_core::cite::is_csl_file(&bib.style) {
                    string(&format!("/{}", bib.style))
                } else {
                    string(&bib.style)
                }
            ));
        }
    }
    Built { text: w.out, blocks: w.blocks, segments: w.segments }
}

/// Endnotes: `#decker-endnote[…]` puts its number in the text (a link to
/// the note) and keeps the note, `#decker-endnotes()` prints them all,
/// each number a link back to its place.
const ENDNOTES: &str = r#"#let decker-endnote(body) = {
  counter("decker-endnote").step()
  context {
    let n = str(counter("decker-endnote").get().first())
    [#link(label("decker-endnote-" + n), super(n))#metadata(none)#label("decker-endnote-back-" + n)]
  }
  [#metadata(body)<decker-endnote>]
}
#let decker-endnotes(title: [Notes]) = {
  heading(numbering: none, title)
  context for (i, note) in query(<decker-endnote>).enumerate() {
    let n = str(i + 1)
    par(hanging-indent: 1.2em, first-line-indent: 0pt)[#metadata(none)#label("decker-endnote-" + n)#link(label("decker-endnote-back-" + n), super(n)) #note.value]
  }
}
"#;

/// `#decker-index()`: the terms marked in the text (`<decker-index>`
/// metadata), sorted, under their initials, with their pages linked.
fn index_function(language: &str) -> String {
    let title = if language.starts_with("de") { "Register" } else { "Index" };
    format!(
        r#"#let decker-index(title: [{title}]) = context {{
  let entries = (:)
  for m in query(<decker-index>) {{
    let shown = m.location().page-numbering()
    let page = numbering(if shown == none {{ "1" }} else {{ shown }}, ..counter(page).at(m.location()))
    let found = entries.at(m.value, default: ())
    if found.all(f => f.at(0) != page) {{ found.push((page, m.location())) }}
    entries.insert(m.value, found)
  }}
  if title != none {{ heading(numbering: none, title) }}
  let body = ()
  let initial = none
  for term in entries.keys().sorted(key: t => lower(t)) {{
    let first = upper(term.clusters().at(0, default: ""))
    if first != initial {{
      initial = first
      body.push(block(above: 0.9em, below: 0.4em, strong(first)))
    }}
    body.push(par(hanging-indent: 1em)[#term, #entries.at(term).map(((p, l)) => link(l, str(p))).join(", ")])
  }}
  columns(2, gutter: 1.5em, {{
    set par(first-line-indent: 0pt, justify: false, spacing: 0.35em)
    body.join()
  }})
}}
"#
    )
}

/// The formula, the footnote, the link or the `@name` of `text` that character
/// offset `offset` is inside (not at its ends), as a range of characters:
/// what may be shown as its source there.
fn source_piece(text: &str, offset: usize) -> Option<Range<usize>> {
    let inside = |start: usize, part: &str| {
        let chars = text[..start].chars().count();
        let range = chars..chars + part.chars().count();
        (range.start < offset && offset < range.end).then_some(range)
    };
    let at = |part: &str| part.as_ptr() as usize - text.as_ptr() as usize;
    for (note, part) in notes(text) {
        if note {
            if let Some(range) = inside(at(part), part) {
                return Some(range);
            }
            continue;
        }
        for (math, piece) in crate::inline_math(part) {
            if math {
                // With its dollars.
                let start = at(piece) - 1;
                if let Some(range) = inside(start, &text[start..start + piece.len() + 2]) {
                    return Some(range);
                }
            } else {
                for linked in deck_core::paper::links(piece) {
                    match linked {
                        Linked::Link { source, .. } => {
                            if let Some(range) = inside(at(source), source) {
                                return Some(range);
                            }
                        }
                        Linked::Text(plain) => {
                            for (a, b, _) in deck_core::cite::citations(plain, &|_| true) {
                                if let Some(range) = inside(at(plain) + a, &plain[a..b]) {
                                    return Some(range);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

/// The markup of [`build`] without what only the editor reads: the labels
/// that mark a figure's body and the boxes around references.
fn project_source(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let text = text.replacen(ENTRY_RULE, "", 1);
    let mut rest = text.as_str();
    // `#box[#ref(label("x"))]<dkr-3-52>` is `#ref(label("x"));`: the
    // semicolon ends the call, so text after it (a `;`, a `(`) stays text.
    let (open, close) = ("#box[#ref(", format!("]<{REF_LABEL}"));
    while let Some(at) = rest.find(open) {
        let Some(end) = rest[at..].find(&close) else { break };
        let after = at + end + close.len();
        let Some(tail) = rest[after..].find('>') else { break };
        out.push_str(&rest[..at]);
        out.push_str(&rest[at + "#box[".len()..at + end]);
        out.push(';');
        rest = &rest[after + tail + 1..];
    }
    out.push_str(rest);
    // ` <dkb-12>` marks a body.
    let mark = format!(" <{BODY_LABEL}");
    let mut clean = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(at) = rest.find(&mark) {
        let digits = rest[at + mark.len()..].chars().take_while(char::is_ascii_digit).count();
        let end = at + mark.len() + digits;
        clean.push_str(&rest[..at]);
        if digits > 0 && rest[end..].starts_with('>') {
            rest = &rest[end + 1..];
        } else {
            clean.push_str(&rest[at..end]);
            rest = &rest[end..];
        }
    }
    clean.push_str(rest);
    clean
}

/// The pages of a typeset document and the geometry of its blocks.
/// Lengths are in points, positions from the top left corner of a page.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PaperPages {
    pub pages: Vec<PaperPage>,
    /// The blocks, in the order of the document.
    pub blocks: Vec<BlockGeometry>,
    /// The blocks Typst could not typeset, shown as their source.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<BlockError>,
    /// Why the layout's Typst template could not be applied: the
    /// layout's settings are, in its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_error: Option<String>,
}

/// One page.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PaperPage {
    pub width: f64,
    pub height: f64,
    /// A fingerprint of what the page shows: the same as before an edit
    /// when the edit did not change the page.
    pub hash: String,
    /// The left and right edges of its columns of text.
    pub columns: Vec<[f32; 2]>,
    /// The page as the content of an `<svg>` element whose view box is
    /// `0 0 width height` (as `MathImage::content`); `None` for a page
    /// the caller said it has (see [`Engine::typeset_paper_since`]).
    pub svg: Option<String>,
}

/// A block Typst could not typeset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockError {
    pub id: u64,
    pub message: String,
}

/// A rectangle of a page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageRect {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Consecutive characters of a block's text on one line (or part of a
/// line: a change of font starts another one).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharLine {
    pub page: usize,
    /// The offset, in characters of `Block::text()`, of the first one.
    pub start: usize,
    /// The top of the line box.
    pub y: f32,
    pub height: f32,
    /// The left edge of each character, then the right edge of the last:
    /// character `start + k` spans `xs[k]..xs[k + 1]`, and a caret at
    /// offset `start + k` stands at `xs[k]`. Never decreasing.
    pub xs: Vec<f32>,
}

impl CharLine {
    /// The number of characters on the line.
    pub fn len(&self) -> usize {
        self.xs.len().saturating_sub(1)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Where a block is on the pages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlockGeometry {
    /// `Block::id`.
    pub id: u64,
    /// The page it starts on.
    pub page: usize,
    /// Its bounding box on each page it is on; empty for a block that
    /// draws nothing.
    pub rects: Vec<PageRect>,
    /// The number of characters of `Block::text()`.
    pub chars: usize,
    /// The characters of its text, in order: every offset from 0 to
    /// `chars` (the caret after the last character) is on one line.
    /// Characters that draw nothing (a space a line break ate, the name
    /// of a citation) stand where the one before ends.
    pub lines: Vec<CharLine>,
    /// Where the pieces of the text after the first one start: the cells
    /// of a table, after its caption. A line holds characters of one
    /// piece only (and, at its end, the character that closes the piece).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<usize>,
    /// For a table whose rows all have as many cells: that number (its
    /// cells are the pieces, row by row); 0 otherwise.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub columns: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Where a caret stands.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Caret {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub height: f32,
}

/// A place in the text: a block and an offset in characters of its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextPosition {
    pub block: u64,
    pub offset: usize,
}

impl BlockGeometry {
    /// Where the caret stands at `offset` (clamped to the text): at the
    /// start of a line rather than at the end of the one before.
    pub fn caret(&self, offset: usize) -> Option<Caret> {
        let offset = offset.min(self.chars);
        let at = |l: &CharLine, k: usize| Caret { page: l.page, x: l.xs[k], y: l.y, height: l.height };
        let inside = self.lines.iter().find(|l| l.start <= offset && offset < l.start + l.len());
        let ending = || self.lines.iter().rev().find(|l| l.start <= offset && offset == l.start + l.len());
        inside.or_else(ending).map(|l| at(l, offset - l.start))
    }
}

impl PaperPages {
    pub fn block(&self, id: u64) -> Option<&BlockGeometry> {
        self.blocks.iter().find(|b| b.id == id)
    }

    /// Where the caret stands at `position`.
    pub fn caret(&self, position: TextPosition) -> Option<Caret> {
        self.block(position.block)?.caret(position.offset)
    }

    /// The place in the text nearest to point `(x, y)` of page `page`:
    /// where a click puts the caret. The line at that height (the nearest
    /// one otherwise) in the column under the point, then the nearest gap
    /// between two characters. `None` on a page without text.
    pub fn hit(&self, page: usize, x: f64, y: f64) -> Option<TextPosition> {
        let (x, y) = (x as f32, y as f32);
        // The column under the point, or the nearest one.
        let columns = self.pages.get(page).map(|p| p.columns.as_slice()).unwrap_or_default();
        let away = |c: &&[f32; 2]| (c[0] - x).max(x - c[1]).max(0.0);
        let column = columns.iter().min_by(|a, b| away(a).total_cmp(&away(b)));
        // (not in the column, vertical distance, horizontal distance)
        let mut best: Option<((bool, f32, f32), &BlockGeometry, &CharLine)> = None;
        for block in &self.blocks {
            // The columns of a table, as far as the text of their cells
            // reaches: a cell takes the clicks in its column.
            let cell = |l: &CharLine| block.pieces.iter().filter(|p| **p <= l.start).count().checked_sub(1);
            let mut bands = vec![(f32::MAX, f32::MIN); block.columns];
            for l in block.lines.iter().filter(|l| !l.xs.is_empty()) {
                if let Some(k) = cell(l) {
                    let band = &mut bands[k % block.columns.max(1)];
                    *band = (band.0.min(l.xs[0]), band.1.max(l.xs[l.xs.len() - 1]));
                }
            }
            for line in block.lines.iter().filter(|l| l.page == page && !l.xs.is_empty()) {
                let outside = column.is_some_and(|c| line.xs[0] < c[0] - 1.0 || line.xs[0] > c[1] + 1.0);
                let dy = (line.y - y).max(y - (line.y + line.height)).max(0.0);
                let (mut left, mut right) = (line.xs[0], line.xs[line.xs.len() - 1]);
                if let Some(c) = cell(line).filter(|_| block.columns > 0).map(|k| k % block.columns) {
                    left = if c == 0 { f32::MIN } else { (bands[c - 1].1 + bands[c].0) / 2.0 };
                    right = if c + 1 == bands.len() { f32::MAX } else { (bands[c].1 + bands[c + 1].0) / 2.0 };
                }
                let dx = (left - x).max(x - right).max(0.0);
                let score = (outside, dy, dx);
                if best.as_ref().is_none_or(|(s, _, _)| score < *s) {
                    best = Some((score, block, line));
                }
            }
        }
        let (_, block, line) = best?;
        // The gap nearest to x: after a character when past its middle.
        let mut k = 0;
        while k < line.len() && x > (line.xs[k] + line.xs[k + 1]) / 2.0 {
            k += 1;
        }
        // The end of a line that continues is before the space that broke it.
        let continues = block.lines.iter().any(|l| l.start == line.start + line.len());
        if k == line.len() && k > 0 && continues && line.xs[k - 1] == line.xs[k] {
            k -= 1;
        }
        Some(TextPosition { block: block.id, offset: line.start + k })
    }

    /// The lines of the blocks `allowed` keeps, in the order of the text.
    fn rows<'a>(&'a self, allowed: &'a dyn Fn(u64) -> bool) -> impl Iterator<Item = (&'a BlockGeometry, &'a CharLine)> {
        self.blocks.iter().filter(|b| allowed(b.id)).flat_map(|b| b.lines.iter().map(move |l| (b, l)))
    }

    /// The place one line up or down from `from` (the arrow keys), at the
    /// horizontal position `x` when given (the one the caret had before a
    /// run of such moves) or else under the caret; in the blocks `allowed`
    /// keeps only. Past the first or the last line: its start or its end.
    pub fn vertical(
        &self,
        from: TextPosition,
        x: Option<f32>,
        down: bool,
        allowed: &dyn Fn(u64) -> bool,
    ) -> Option<TextPosition> {
        let caret = self.caret(from)?;
        let x = x.unwrap_or(caret.x);
        let same = |l: &CharLine, page: usize, y: f32, height: f32| {
            l.page == page && (l.y - y).abs() < height.max(l.height) / 2.0
        };
        let rows: Vec<_> = self.rows(allowed).filter(|(_, l)| !l.xs.is_empty()).collect();
        // The caret's line among them, or where it would be.
        let here = rows.iter().position(|(b, l)| {
            b.id == from.block
                && same(l, caret.page, caret.y, caret.height)
                && l.start <= from.offset
                && from.offset <= l.start + l.len()
        });
        let mut order: Vec<usize> = match (here, down) {
            (Some(i), true) => (i + 1..rows.len()).collect(),
            (Some(i), false) => (0..i).rev().collect(),
            (None, _) => {
                let at = self.blocks.iter().position(|b| b.id == from.block)?;
                let before = self.blocks[..at].iter().filter(|b| allowed(b.id)).map(|b| b.lines.len()).sum::<usize>();
                if down {
                    (before..rows.len()).collect()
                } else {
                    (0..before).rev().collect()
                }
            }
        };
        order.retain(|&i| !same(rows[i].1, caret.page, caret.y, caret.height) || here.is_none());
        let Some(&first) = order.first() else {
            // No line that way: the start or the end of the text.
            here?;
            let target = if down { rows.last()? } else { rows.first()? };
            return Some(TextPosition { block: target.0.id, offset: if down { target.0.chars } else { 0 } });
        };
        let (page, y, height) = (rows[first].1.page, rows[first].1.y, rows[first].1.height);
        // The pieces of that line, and the gap nearest to x among them.
        let mut best: Option<(f32, TextPosition)> = None;
        for &i in order.iter().take_while(|&&i| same(rows[i].1, page, y, height)) {
            let (block, line) = rows[i];
            let continues = block.lines.iter().any(|l| l.start == line.start + line.len());
            for k in 0..=line.len() {
                if k == line.len() && k > 0 && continues && line.xs[k - 1] == line.xs[k] {
                    continue;
                }
                let d = (line.xs[k] - x).abs();
                if best.as_ref().is_none_or(|(b, _)| d < *b) {
                    best = Some((d, TextPosition { block: block.id, offset: line.start + k }));
                }
            }
        }
        best.map(|(_, p)| p)
    }

    /// The start (or the end) of the line the caret at `from` is on: the
    /// Home and End keys.
    pub fn line_edge(&self, from: TextPosition, end: bool) -> Option<TextPosition> {
        let caret = self.caret(from)?;
        let block = self.block(from.block)?;
        // In a table: the line of the cell.
        let piece = |offset: usize| block.pieces.iter().filter(|p| **p <= offset).count();
        let here = piece(from.offset.min(block.chars));
        let row = block.lines.iter().filter(|l| {
            l.page == caret.page && (l.y - caret.y).abs() < caret.height.max(l.height) / 2.0 && piece(l.start) == here
        });
        let offset = if end {
            let last = row.max_by_key(|l| l.start)?;
            let continues = block.lines.iter().any(|l| l.start == last.start + last.len());
            let k = last.len();
            // Before the space that broke the line.
            last.start + if k > 0 && continues && last.xs[k - 1] == last.xs[k] { k - 1 } else { k }
        } else {
            row.map(|l| l.start).min()?
        };
        Some(TextPosition { block: from.block, offset })
    }
}

/// A character's box while the pages are read.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spot {
    page: usize,
    x: f64,
    right: f64,
    top: f64,
    bottom: f64,
    /// The box of a reference, not of a glyph: its line is the one of the
    /// glyphs around it.
    boxed: bool,
}

/// A bounding box while the pages are read.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    page: usize,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

/// Reads the pages: which block, and which character of it, each thing
/// drawn comes from.
struct Reader<'a> {
    main: FileId,
    text: &'a str,
    built: &'a Built,
    /// The start in the source of every syntax node, by span number,
    /// ascending.
    nodes: Vec<(u64, usize)>,
    by_id: HashMap<u64, usize>,
    spots: Vec<Vec<Option<Spot>>>,
    bounds: Vec<Vec<Bounds>>,
    /// The last span looked up and where it starts.
    last: (u64, Option<usize>),
}

fn node_starts(node: &SyntaxNode, offset: usize, out: &mut Vec<(u64, usize)>) {
    out.push((node.span().into_raw().get(), offset));
    let mut at = offset;
    for child in node.children() {
        node_starts(child, at, out);
        at += child.len();
    }
}

fn round(v: f64) -> f32 {
    ((v * 100.0).round() / 100.0) as f32
}

impl<'a> Reader<'a> {
    fn new(source: &'a Source, built: &'a Built) -> Self {
        let mut nodes = Vec::with_capacity(source.text().len() / 4);
        node_starts(source.root(), 0, &mut nodes);
        // Span numbers follow the order of the source; were they not to,
        // looking them up would still work.
        if !nodes.is_sorted_by_key(|n| n.0) {
            nodes.sort_unstable_by_key(|n| n.0);
        }
        Reader {
            main: source.id(),
            text: source.text(),
            built,
            nodes,
            by_id: built.blocks.iter().enumerate().map(|(i, b)| (b.id, i)).collect(),
            spots: built.blocks.iter().map(|b| vec![None; b.chars + 1]).collect(),
            bounds: vec![vec![]; built.blocks.len()],
            last: (0, None),
        }
    }

    /// Where in the source the node of `span` starts.
    fn start(&mut self, span: Span) -> Option<usize> {
        if span.id() != Some(self.main) {
            return None;
        }
        if let Some(range) = span.range() {
            return Some(range.start);
        }
        let raw = span.into_raw().get();
        if self.last.0 != raw {
            let found = self.nodes.binary_search_by_key(&raw, |n| n.0).ok().map(|i| self.nodes[i].1);
            self.last = (raw, found);
        }
        self.last.1
    }

    /// The block whose source holds byte `at`.
    fn block_at(&self, at: usize) -> Option<usize> {
        let blocks = &self.built.blocks;
        let i = blocks.partition_point(|b| b.src.end <= at);
        (i < blocks.len() && blocks[i].src.start <= at).then_some(i)
    }

    fn segment_at(&self, at: usize) -> Option<&'a Segment> {
        let segments = &self.built.segments;
        let i = segments.partition_point(|s| s.src.end <= at);
        segments.get(i).filter(|s| s.src.start <= at)
    }

    fn extend(&mut self, block: usize, b: Bounds) {
        match self.bounds[block].iter_mut().find(|x| x.page == b.page) {
            Some(x) => {
                x.x0 = x.x0.min(b.x0);
                x.y0 = x.y0.min(b.y0);
                x.x1 = x.x1.max(b.x1);
                x.y1 = x.y1.max(b.y1);
            }
            None => self.bounds[block].push(b),
        }
    }

    /// Something drawn from `span` in the box given.
    fn drawn(&mut self, span: Span, b: Bounds) {
        if let Some(block) = self.start(span).and_then(|at| self.block_at(at)) {
            self.extend(block, b);
        }
    }

    fn frame(&mut self, frame: &Frame, offset: Point, page: usize) {
        for (pos, item) in frame.items() {
            let p = Point::new(offset.x + pos.x, offset.y + pos.y);
            let (x, y) = (p.x.to_pt(), p.y.to_pt());
            match item {
                // What an entry of a table of contents shows is a copy.
                FrameItem::Group(g) if g.label.is_some_and(|l| l.resolve().as_str() == ENTRY_LABEL) => {}
                FrameItem::Group(g) => {
                    // Only the translation of the transform matters here.
                    let p = Point::new(p.x + g.transform.tx, p.y + g.transform.ty);
                    let marked =
                        g.label.and_then(|l| l.resolve().as_str().strip_prefix(BODY_LABEL)?.parse::<u64>().ok());
                    if let Some(block) = marked.and_then(|id| self.by_id.get(&id).copied()) {
                        let (w, h) = (g.frame.width().to_pt(), g.frame.height().to_pt());
                        self.extend(
                            block,
                            Bounds { page, x0: p.x.to_pt(), y0: p.y.to_pt(), x1: p.x.to_pt() + w, y1: p.y.to_pt() + h },
                        );
                    }
                    self.reference(g, p, page);
                    self.frame(&g.frame, p, page);
                }
                FrameItem::Text(t) => {
                    let m = t.font.metrics();
                    let top = y - m.ascender.at(t.size).to_pt();
                    let bottom = y - m.descender.at(t.size).to_pt();
                    let mut x = x;
                    for g in &t.glyphs {
                        let right = x + g.x_advance.at(t.size).to_pt();
                        let covered = t.text.get(g.range()).map(|s| s.chars().count()).unwrap_or(1).max(1);
                        self.glyph(g.span, covered, Spot { page, x, right, top, bottom, boxed: false });
                        x = right;
                    }
                }
                FrameItem::Shape(shape, span) => {
                    let size = shape.geometry.bbox_size();
                    let (w, h) = (size.x.to_pt(), size.y.to_pt());
                    self.drawn(
                        *span,
                        Bounds { page, x0: x.min(x + w), y0: y.min(y + h), x1: x.max(x + w), y1: y.max(y + h) },
                    );
                }
                FrameItem::Image(_, size, span) => {
                    self.drawn(*span, Bounds { page, x0: x, y0: y, x1: x + size.x.to_pt(), y1: y + size.y.to_pt() });
                }
                _ => {}
            }
        }
    }

    /// The box of a reference, if `group` is one: it stands at the `@` of
    /// the reference in its block's text.
    fn reference(&mut self, group: &typst::layout::GroupItem, p: Point, page: usize) {
        let Some(label) = group.label else { return };
        let name = label.resolve();
        let Some((id, offset)) = name.as_str().strip_prefix(REF_LABEL).and_then(|rest| rest.split_once('-')) else {
            return;
        };
        let (Ok(id), Ok(offset)) = (id.parse::<u64>(), offset.parse::<usize>()) else { return };
        let Some(&block) = self.by_id.get(&id) else { return };
        let (x, y) = (p.x.to_pt(), p.y.to_pt());
        let (right, bottom) = (x + group.frame.width().to_pt(), y + group.frame.height().to_pt());
        self.extend(block, Bounds { page, x0: x, y0: y, x1: right, y1: bottom });
        if let Some(slot) = self.spots[block].get_mut(offset) {
            *slot = Some(Spot { page, x, right, top: y, bottom, boxed: true });
        }
    }

    /// A glyph drawn from `span` that shows `covered` characters.
    fn glyph(&mut self, span: (Span, u16), covered: usize, spot: Spot) {
        let Some(at) = self.start(span.0).map(|s| s + usize::from(span.1)) else { return };
        let Some(block) = self.block_at(at) else { return };
        self.extend(block, Bounds { page: spot.page, x0: spot.x, y0: spot.top, x1: spot.right, y1: spot.bottom });
        let Some(segment) = self.segment_at(at).filter(|s| s.block == block) else { return };
        let spots = &mut self.spots[block];
        match segment.piece {
            Piece::Text { ascii } => {
                let within = at - segment.src.start;
                let k = if ascii { within } else { self.text[segment.src.start..at].chars().count() };
                // A glyph may show several characters (a ligature): its
                // width is split. The first glyph of a character wins: a
                // hyphen added at a line break repeats the letter before it.
                let n = covered.min(segment.chars.saturating_sub(k)).max(1);
                let step = (spot.right - spot.x) / n as f64;
                for j in 0..n {
                    if let Some(slot @ None) = spots.get_mut(segment.char0 + k + j) {
                        let x = spot.x + step * j as f64;
                        *slot = Some(Spot { x, right: x + step, ..spot });
                    }
                }
            }
            Piece::Unit => match spots.get_mut(segment.char0) {
                Some(Some(s)) if s.page == spot.page && s.top == spot.top => {
                    s.x = s.x.min(spot.x);
                    s.right = s.right.max(spot.right);
                }
                Some(slot @ None) => *slot = Some(spot),
                _ => {}
            },
            Piece::Anchor => {
                if let Some(slot @ None) = spots.get_mut(segment.char0) {
                    *slot = Some(Spot { right: spot.x, ..spot });
                }
            }
        }
    }

    fn finish(self) -> Vec<BlockGeometry> {
        let mut out = Vec::with_capacity(self.built.blocks.len());
        for ((block, mut spots), bounds) in self.built.blocks.iter().zip(self.spots).zip(self.bounds) {
            let mut rects: Vec<PageRect> = bounds
                .iter()
                .map(|b| PageRect {
                    page: b.page,
                    x: round(b.x0),
                    y: round(b.y0),
                    width: round(b.x1 - b.x0),
                    height: round(b.y1 - b.y0),
                })
                .collect();
            rects.sort_by_key(|r| r.page);
            // A table without a caption: the caret of the caption stands
            // under the table, where typing makes one.
            if block.pieces.first() == Some(&1) && spots[0].is_none() {
                if let Some(b) = bounds.iter().max_by_key(|b| b.page) {
                    let height = spots.iter().flatten().next().map(|s| s.bottom - s.top).unwrap_or(10.0);
                    spots[0] = Some(Spot {
                        page: b.page,
                        x: b.x0,
                        right: b.x0,
                        top: b.y1 + 2.0,
                        bottom: b.y1 + 2.0 + height,
                        boxed: false,
                    });
                }
            }
            // A block that draws no text: the caret at the left of its box.
            if spots.iter().all(Option::is_none) {
                if let Some(b) = bounds.iter().min_by_key(|b| b.page) {
                    spots[0] = Some(Spot { page: b.page, x: b.x0, right: b.x0, top: b.y0, bottom: b.y1, boxed: false });
                }
            }
            // Characters that draw nothing stand where the one before
            // ends; those before the first drawn one, where it starts.
            let first = spots.iter().flatten().next().copied();
            let mut previous = first.map(|s| Spot { right: s.x, ..s });
            for slot in spots.iter_mut() {
                match (*slot, previous) {
                    (Some(mut s), _) => {
                        if let Some(p) =
                            previous.filter(|p| s.boxed && p.page == s.page && p.top < s.bottom && s.top < p.bottom)
                        {
                            (s.top, s.bottom) = (p.top, p.bottom);
                            *slot = Some(s);
                        }
                        previous = Some(s);
                    }
                    (None, Some(p)) => *slot = Some(Spot { x: p.right, ..p }),
                    (None, None) => {}
                }
            }
            let mut lines: Vec<CharLine> = vec![];
            // The right edge of the last character of the line being made.
            let mut edge: Option<f64> = None;
            let close = |lines: &mut Vec<CharLine>, edge: Option<f64>| {
                if let (Some(line), Some(edge)) = (lines.last_mut(), edge) {
                    line.xs.push(round(edge).max(*line.xs.last().unwrap_or(&0.0)));
                }
            };
            let open = |s: &Spot, start: usize| CharLine {
                page: s.page,
                start,
                y: round(s.top),
                height: round(s.bottom - s.top),
                xs: vec![round(s.x)],
            };
            for (i, s) in spots.iter().flatten().enumerate() {
                let fits = !block.pieces.contains(&i)
                    && lines.last().is_some_and(|l| {
                        l.page == s.page
                            && l.y == round(s.top)
                            && l.height == round(s.bottom - s.top)
                            && round(s.x) >= *l.xs.last().unwrap_or(&0.0)
                    });
                if i == block.chars {
                    // The caret after the text: the end of its line, or a
                    // line without characters.
                    if fits {
                        edge = Some(edge.unwrap_or(s.x).max(s.x));
                    } else {
                        close(&mut lines, edge.take());
                        lines.push(open(s, i));
                    }
                    break;
                }
                if fits {
                    lines.last_mut().unwrap().xs.push(round(s.x));
                } else {
                    close(&mut lines, edge.take());
                    lines.push(open(s, i));
                }
                edge = Some(s.right);
            }
            close(&mut lines, edge);
            let page = lines.first().map(|l| l.page).or(rects.first().map(|r| r.page)).unwrap_or(0);
            out.push(BlockGeometry {
                id: block.id,
                page,
                rects,
                chars: block.chars,
                lines,
                pieces: block.pieces.clone(),
                columns: block.columns,
            });
        }
        out
    }
}

/// The geometry of the blocks in the typeset document.
fn geometry(document: &PagedDocument, source: &Source, built: &Built) -> Vec<BlockGeometry> {
    let mut reader = Reader::new(source, built);
    for (i, page) in document.pages.iter().enumerate() {
        reader.frame(&page.frame, Point::zero(), i);
    }
    reader.finish()
}

/// The left and right edges of the columns of text of a layout's pages.
fn columns(l: &deck_core::paper::Layout) -> Vec<[f32; 2]> {
    let n = l.columns.max(1);
    let width = (l.width - l.margins.left - l.margins.right - l.gutter * f64::from(n - 1)) / f64::from(n);
    (0..n)
        .map(|i| {
            let x = l.margins.left + f64::from(i) * (width + l.gutter);
            [round(x), round(x + width)]
        })
        .collect()
}

/// A file of the document's folder, as last read.
struct Loaded {
    modified: Option<SystemTime>,
    len: u64,
    bytes: Bytes,
}

/// What typesetting a written document keeps between two calls, so that
/// the next one is fast.
#[derive(Default)]
pub(crate) struct Session {
    /// The source last compiled: edited in place, so that Typst sees what
    /// did not change as unchanged.
    source: Option<Source>,
    /// The pages drawn, by fingerprint.
    svgs: HashMap<u128, String>,
    /// The files of the document's folder its figures may read.
    files: HashMap<String, Loaded>,
    /// The pictures of the drawings among them, by the drawing's path:
    /// what they were made from (the file, the notations) and the SVG.
    drawings: HashMap<String, (u128, Bytes)>,
    /// The keys of the bibliography file, by its name.
    bib_keys: Option<(String, Vec<String>)>,
    /// The acronyms of the notation module.
    acronyms: Option<Vec<String>>,
    /// Where the caret is (see [`Engine::typeset_paper_at`]).
    raw: Option<TextPosition>,
}

/// The folders of a document whose files its figures may read.
const FIGURE_DIRS: [&str; 2] = ["assets", "figures"];

impl Session {
    /// Reads again the files of the figure folders that changed.
    fn refresh_files(&mut self, root: &std::path::Path) {
        fn walk(
            dir: &std::path::Path,
            name: &str,
            depth: u8,
            seen: &mut HashSet<String>,
            files: &mut HashMap<String, Loaded>,
        ) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for e in entries.flatten() {
                let path = format!("{name}/{}", e.file_name().to_string_lossy());
                let Ok(meta) = e.metadata() else { continue };
                if meta.is_dir() {
                    if depth < 4 {
                        walk(&e.path(), &path, depth + 1, seen, files);
                    }
                    continue;
                }
                let modified = meta.modified().ok();
                let fresh = files.get(&path).is_some_and(|l| l.modified == modified && l.len == meta.len());
                if !fresh {
                    let Ok(bytes) = std::fs::read(e.path()) else { continue };
                    files.insert(path.clone(), Loaded { modified, len: meta.len(), bytes: Bytes::new(bytes) });
                }
                seen.insert(path);
            }
        }
        let mut seen = HashSet::new();
        for dir in FIGURE_DIRS {
            walk(&root.join(dir), &format!("/{dir}"), 0, &mut seen, &mut self.files);
        }
        self.files.retain(|path, _| seen.contains(path));
    }
}

/// How long the steps of typesetting a document took.
#[derive(Debug, Clone, Copy, Default)]
struct Timings {
    /// Writing the source and compiling it.
    compile: std::time::Duration,
    geometry: std::time::Duration,
    svg: std::time::Duration,
}

/// A compiled document.
struct Compiled {
    document: PagedDocument,
    source: Source,
    built: Built,
    errors: Vec<BlockError>,
    template_error: Option<String>,
}

/// How many compilations a memoized result lives unused before it is
/// dropped.
const MEMO_AGE: usize = 30;

impl Engine {
    /// What `@name` may stand for in `paper`: the keys of its bibliography
    /// file and the acronyms of the notation module, as the engine serves
    /// them.
    pub fn paper_names(&self, paper: &Paper) -> Names {
        let mut session = self.inner.paper.lock().unwrap_or_else(|e| e.into_inner());
        self.names(paper, &mut session).0
    }

    /// The names, and whether the notation module can be imported.
    fn names(&self, paper: &Paper, session: &mut Session) -> (Names, bool) {
        let shared = &self.inner;
        let mut names = Names::default();
        if let Some(bib) = &paper.bibliography {
            if session.bib_keys.as_ref().is_none_or(|(file, _)| *file != bib.file) {
                let id = FileId::new(None, VirtualPath::new(format!("/{}", bib.file)));
                let keys = shared
                    .data
                    .get(&id)
                    .and_then(|bytes| std::str::from_utf8(bytes.as_slice()).ok().map(deck_core::cite::bib_keys))
                    .unwrap_or_default();
                session.bib_keys = Some((bib.file.clone(), keys));
            }
            names.bib_keys = session.bib_keys.as_ref().map(|(_, keys)| keys.clone()).unwrap_or_default();
        }
        let module = FileId::new(None, VirtualPath::new(format!("/{}", deck_core::notations::NOTATIONS_MODULE)));
        let notations = paper.notations.is_some() && shared.files.contains_key(&module);
        if notations {
            // The module defines each acronym as `notation-acronym("name", …)`.
            let acronyms = session.acronyms.get_or_insert_with(|| {
                let mut found = vec![];
                for source in shared.files.values() {
                    for line in source.text().lines().filter(|l| l.starts_with("#let ")) {
                        if let Some((_, rest)) = line.split_once("= notation-acronym(\"") {
                            if let Some((name, _)) = rest.split_once('"') {
                                found.push(name.to_string());
                            }
                        }
                    }
                }
                found.sort();
                found
            });
            names.acronyms = acronyms.clone();
        }
        (names, notations)
    }

    /// Writes the document as a Typst project in `out`: `main.typ` and
    /// what it reads (the pictures and figures of the document's folder,
    /// its bibliography, its Typst modules, the notation module, the
    /// fonts), to be compiled by Typst without decker. Returns the files
    /// written, relative to `out`.
    pub fn export_paper_project(&self, paper: &Paper, out: &std::path::Path) -> Result<Vec<String>, Error> {
        let io = |path: &std::path::Path, e: std::io::Error| Error::Typst(format!("{}: {e}", path.display()));
        let mut written = vec![];
        let mut write = |name: &str, bytes: &[u8]| -> Result<(), Error> {
            let path = out.join(name.trim_start_matches('/'));
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
            }
            std::fs::write(&path, bytes).map_err(|e| io(&path, e))?;
            written.push(name.trim_start_matches('/').to_string());
            Ok(())
        };
        let fonts = self.inner.root.as_ref().is_some_and(|r| r.join("fonts").is_dir());
        let mut text = String::from("// Written with decker. Compile with: typst compile main.typ");
        if fonts {
            text.push_str(" --font-path fonts");
        }
        text.push('\n');
        text.push_str(&project_source(&self.paper_source(paper)));
        write("main.typ", text.as_bytes())?;
        for (id, source) in &self.inner.files {
            write(&id.vpath().as_rooted_path().to_string_lossy(), source.text().as_bytes())?;
        }
        for (id, bytes) in &self.inner.data {
            write(&id.vpath().as_rooted_path().to_string_lossy(), bytes.as_slice())?;
        }
        {
            // The drawings as the pictures the source reads.
            let mut session = self.inner.paper.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(root) = &self.inner.root {
                session.refresh_files(root);
            }
            self.draw(paper, &mut session);
            for (path, (_, svg)) in &session.drawings {
                write(&drawing_picture(path), svg.as_slice())?;
            }
        }
        if let Some(root) = &self.inner.root {
            for folder in ["assets", "figures", "fonts"] {
                let mut pending = vec![root.join(folder)];
                while let Some(dir) = pending.pop() {
                    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            pending.push(path);
                        } else if let Ok(inside) = path.strip_prefix(root) {
                            let bytes = std::fs::read(&path).map_err(|e| io(&path, e))?;
                            write(&inside.to_string_lossy().replace('\\', "/"), &bytes)?;
                        }
                    }
                }
            }
        }
        written.sort();
        Ok(written)
    }

    /// The document as Typst markup (see [`source`]), `@name` resolved
    /// with the engine's bibliography and notation files.
    pub fn paper_source(&self, paper: &Paper) -> String {
        let mut session = self.inner.paper.lock().unwrap_or_else(|e| e.into_inner());
        let (names, notations) = self.names(paper, &mut session);
        build(paper, &names, notations, &HashMap::new(), None, &[]).text
    }

    /// A drawing (the text of a `.fig.json` file) as a picture: an SVG
    /// that stands alone, its formulas typeset with the document's
    /// notations, its text in the document's font. `read` gives a file of
    /// the document's folder (a picture the drawing shows).
    pub fn drawing_svg(
        &self,
        paper: &Paper,
        text: &str,
        read: impl Fn(&str) -> Option<Vec<u8>>,
    ) -> Result<String, String> {
        let deck = Drawing::from_json(text)?.to_deck(Some(paper));
        let slide = &deck.slides[0];
        let svg = deck_core::svg::render_step_still(&deck, slide, slide.last_step(), self);
        // The canvas is in points: said so, a picture's natural size is the drawing's.
        let (w, h) = (deck.width, deck.height);
        let svg =
            svg.replacen(&format!("width=\"{w}\" height=\"{h}\""), &format!("width=\"{w}pt\" height=\"{h}pt\""), 1);
        Ok(inline_pictures(&svg, read))
    }

    /// Draws the drawings of the document's folder that changed.
    fn draw(&self, paper: &Paper, session: &mut Session) {
        let files = &session.files;
        let mut seen = HashSet::new();
        for (path, loaded) in files.iter().filter(|(path, _)| is_drawing(path)) {
            seen.insert(path.clone());
            let Ok(text) = std::str::from_utf8(loaded.bytes.as_slice()) else { continue };
            let font = paper.layout.font.as_deref().unwrap_or_default();
            let key = typst::utils::hash128(&(text, &paper.math_preamble, font, paper.layout.size.to_bits()));
            if session.drawings.get(path).is_some_and(|(k, _)| *k == key) {
                continue;
            }
            let read = |name: &str| files.get(&format!("/{}", name.trim_start_matches('/'))).map(|l| l.bytes.to_vec());
            match self.drawing_svg(paper, text, read) {
                Ok(svg) => {
                    session.drawings.insert(path.clone(), (key, Bytes::new(svg.into_bytes())));
                }
                // A file that is no drawing has no picture: its figure says so.
                Err(_) => {
                    session.drawings.remove(path);
                }
            }
        }
        session.drawings.retain(|path, _| seen.contains(path));
    }

    /// Compiles the document. A block Typst refuses (a formula being
    /// typed, a figure whose file is missing) is shown as its source and
    /// reported, and the rest is typeset; an error that belongs to no
    /// block fails.
    fn compile_paper(&self, paper: &Paper, session: &mut Session) -> Result<Compiled, Error> {
        let (names, notations) = self.names(paper, session);
        if let Some(root) = &self.inner.root {
            session.refresh_files(root);
        }
        let mut binaries: Binaries = session
            .files
            .iter()
            .map(|(path, l)| (FileId::new(None, VirtualPath::new(path)), l.bytes.clone()))
            .collect();
        self.draw(paper, session);
        for (path, (_, svg)) in &session.drawings {
            binaries.insert(FileId::new(None, VirtualPath::new(drawing_picture(path))), svg.clone());
        }
        let mut failed: HashMap<u64, String> = HashMap::new();
        // The arguments the template does not take.
        let mut dropped: Vec<String> = vec![];
        loop {
            let built = build(paper, &names, notations, &failed, session.raw, &dropped);
            let source = match &mut session.source {
                Some(source) => {
                    source.replace(&built.text);
                    source.clone()
                }
                None => {
                    let source = Source::new(FileId::new(None, VirtualPath::new("/main.typ")), built.text.clone());
                    session.source = Some(source.clone());
                    source
                }
            };
            let world = Sandbox { shared: &self.inner, main: source.clone(), binaries: &binaries };
            let result = typst::compile::<PagedDocument>(&world).output;
            typst::comemo::evict(MEMO_AGE);
            let errors = match result {
                Ok(document) => {
                    let template_error = failed.remove(&TEMPLATE_FAILED);
                    let mut errors: Vec<BlockError> =
                        failed.into_iter().map(|(id, message)| BlockError { id, message }).collect();
                    errors.sort_by_key(|e| paper.blocks.iter().position(|b| b.id == e.id));
                    return Ok(Compiled { document, source, built, errors, template_error });
                }
                Err(errors) => errors,
            };
            // The blocks the errors are in: by the error's place, or the
            // place of what called the code it is in.
            let mut found = false;
            for e in &errors {
                let spans = std::iter::once(e.span).chain(e.trace.iter().map(|t| t.span));
                let block = spans
                    .filter(|s| s.id() == Some(source.id()))
                    .filter_map(|s| source.range(s))
                    .find_map(|r| built.blocks.iter().find(|b| b.src.start <= r.start && r.start < b.src.end));
                if let Some(block) = block {
                    found |= failed.insert(block.id, e.message.to_string()).is_none();
                }
            }
            if !found {
                // An argument the template's function does not take: the
                // template is called without it.
                let unexpected =
                    errors.iter().find_map(|e| e.message.strip_prefix("unexpected argument: ").map(str::to_string));
                if let Some(name) =
                    unexpected.filter(|n| TEMPLATE_ARGUMENTS.contains(&n.as_str()) && !dropped.contains(n))
                {
                    dropped.push(name);
                    continue;
                }
                // The template is set aside, and said to have failed.
                let templated = paper.layout.typst_template.as_deref().is_some_and(|t| !t.trim().is_empty());
                if templated && !failed.contains_key(&TEMPLATE_FAILED) {
                    failed.insert(TEMPLATE_FAILED, crate::describe(&errors));
                    continue;
                }
                return Err(Error::Typst(crate::describe(&errors)));
            }
        }
    }

    /// Typesets a document: its pages, drawn, and the geometry of its
    /// blocks. The engine remembers the last document typeset: after a
    /// small edit, only what the edit changed is computed again. A
    /// layout's `typst_template` wraps the document; when it does not
    /// compile, the layout's settings are used and `template_error` says
    /// why.
    pub fn typeset_paper(&self, paper: &Paper) -> Result<PaperPages, Error> {
        self.typeset_paper_since(paper, &[])
    }

    /// [`Self::typeset_paper`] for a caller that already has the pages
    /// whose fingerprints (`PaperPage::hash`) are in `known`: these come
    /// back without their drawing.
    pub fn typeset_paper_since(&self, paper: &Paper, known: &[String]) -> Result<PaperPages, Error> {
        self.typeset_paper_timed(paper, known).map(|(pages, _)| pages)
    }

    /// [`Engine::typeset_paper_since`] for an editor whose caret is at
    /// `caret`: the formula, the footnote or the `@name` around it is
    /// typeset as its source, so that it can be edited.
    pub fn typeset_paper_at(
        &self,
        paper: &Paper,
        known: &[String],
        caret: Option<TextPosition>,
    ) -> Result<PaperPages, Error> {
        self.inner.paper.lock().unwrap_or_else(|e| e.into_inner()).raw = caret;
        let pages = self.typeset_paper_timed(paper, known).map(|(pages, _)| pages);
        self.inner.paper.lock().unwrap_or_else(|e| e.into_inner()).raw = None;
        pages
    }

    /// Whether moving the caret from `from` to `to` changes what
    /// [`Engine::typeset_paper_at`] shows as source.
    pub fn caret_changes_pages(paper: &Paper, from: Option<TextPosition>, to: Option<TextPosition>) -> bool {
        let piece = |at: Option<TextPosition>| {
            let at = at?;
            let block = paper.blocks.iter().find(|b| b.id == at.block)?;
            block.runs()?;
            source_piece(&block.text(), at.offset).map(|range| (at.block, range))
        };
        piece(from) != piece(to)
    }

    fn typeset_paper_timed(&self, paper: &Paper, known: &[String]) -> Result<(PaperPages, Timings), Error> {
        let mut session = self.inner.paper.lock().unwrap_or_else(|e| e.into_inner());
        let mut timings = Timings::default();
        let start = std::time::Instant::now();
        let compiled = self.compile_paper(paper, &mut session)?;
        timings.compile = start.elapsed();

        let start = std::time::Instant::now();
        let blocks = geometry(&compiled.document, &compiled.source, &compiled.built);
        timings.geometry = start.elapsed();

        let start = std::time::Instant::now();
        let mut pages = Vec::with_capacity(compiled.document.pages.len());
        // A template sets its own page: its columns are not the layout's.
        let templated = paper.layout.typst_template.as_deref().is_some_and(|t| !t.trim().is_empty())
            && compiled.template_error.is_none();
        let columns = columns(&paper.layout);
        let mut shown = HashSet::new();
        for page in &compiled.document.pages {
            let fingerprint = typst::utils::hash128(&page.frame);
            let hash = format!("{fingerprint:032x}");
            shown.insert(fingerprint);
            let svg = if known.contains(&hash) {
                None
            } else {
                let svg = session.svgs.entry(fingerprint).or_insert_with(|| crate::svg_children(&typst_svg::svg(page)));
                Some(svg.clone())
            };
            pages.push(PaperPage {
                width: page.frame.width().to_pt(),
                height: page.frame.height().to_pt(),
                hash,
                columns: if templated { vec![[0.0, page.frame.width().to_pt() as f32]] } else { columns.clone() },
                svg,
            });
        }
        session.svgs.retain(|fingerprint, _| shown.contains(fingerprint));
        timings.svg = start.elapsed();
        Ok((PaperPages { pages, blocks, errors: compiled.errors, template_error: compiled.template_error }, timings))
    }

    /// The document as a PDF file's bytes.
    pub fn paper_pdf(&self, paper: &Paper) -> Result<Vec<u8>, Error> {
        let mut session = self.inner.paper.lock().unwrap_or_else(|e| e.into_inner());
        let compiled = self.compile_paper(paper, &mut session)?;
        if paper.layout.pdf_standard.trim().to_ascii_lowercase().starts_with("ua") {
            if paper.meta.title.trim().is_empty() {
                return Err(Error::Typst("an accessible PDF (PDF/UA) has a title: the document has none".into()));
            }
            // Pictures are described by the writer: say which is not.
            let undescribed = paper.blocks.iter().find_map(|b| match &b.kind {
                BlockKind::Figure { alt, caption, label, src, .. } if alt.trim().is_empty() => {
                    let caption: String = caption.iter().map(|r| r.text.as_str()).collect();
                    let named = [label.as_str(), caption.trim(), src.as_str()].into_iter().find(|t| !t.is_empty());
                    let named = named.unwrap_or("a figure").to_string();
                    Some(named)
                }
                _ => None,
            });
            if let Some(figure) = undescribed {
                return Err(Error::Typst(format!(
                    "an accessible PDF (PDF/UA) describes its pictures: {figure} has no alternative text (in the figure's panel)"
                )));
            }
        }
        let options = typst_pdf::PdfOptions {
            standards: pdf_standards(&paper.layout.pdf_standard)?,
            // When it was made (PDF/A wants it).
            timestamp: now().map(typst_pdf::Timestamp::new_utc),
            ..Default::default()
        };
        match typst_pdf::pdf(&compiled.document, &options) {
            Ok(pdf) => Ok(pdf),
            // Typst can fail on the tags of an accessible PDF where the
            // document itself is sound: unless an accessible PDF (PDF/UA)
            // was asked for, the PDF is written without its tags.
            Err(errors)
                if !paper.layout.pdf_standard.contains("ua") && crate::describe(&errors).contains("internal error") =>
            {
                let untagged = typst_pdf::PdfOptions { tagged: false, ..options };
                typst_pdf::pdf(&compiled.document, &untagged).map_err(|errors| Error::Typst(crate::describe(&errors)))
            }
            Err(errors) => Err(Error::Typst(crate::describe(&errors))),
        }
    }
}

/// The time now, in UTC.
fn now() -> Option<typst::foundations::Datetime> {
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    let (days, rest) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    // The civil date of a day count (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    let (hour, minute, second) = ((rest / 3600) as u8, (rest % 3600 / 60) as u8, (rest % 60) as u8);
    typst::foundations::Datetime::from_ymd_hms(year, month, day, hour, minute, second)
}

/// The PDF standards of a layout's `pdf_standard` (`a-2b`, `ua-1`…).
fn pdf_standards(name: &str) -> Result<typst_pdf::PdfStandards, Error> {
    let name = name.trim().to_ascii_lowercase();
    if name.is_empty() {
        return Ok(typst_pdf::PdfStandards::default());
    }
    use typst_pdf::PdfStandard as S;
    let standard = match name.as_str() {
        "a-1b" => S::A_1b,
        "a-1a" => S::A_1a,
        "a-2b" => S::A_2b,
        "a-2u" => S::A_2u,
        "a-2a" => S::A_2a,
        "a-3b" => S::A_3b,
        "a-3u" => S::A_3u,
        "a-3a" => S::A_3a,
        "a-4" => S::A_4,
        "a-4f" => S::A_4f,
        "a-4e" => S::A_4e,
        "ua-1" => S::Ua_1,
        _ => return Err(Error::Typst(format!("{name} is not a PDF standard Typst knows (a-2b, a-3b, ua-1…)"))),
    };
    typst_pdf::PdfStandards::new(&[standard]).map_err(|e| Error::Typst(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_core::paper::Layout;
    use deck_core::Paragraph;

    /// An accessible PDF (PDF/UA): the formulas carry their source as
    /// their alternative text, the document its title and keywords.
    #[test]
    fn an_accessible_pdf_reads_its_formulas_out() {
        let engine = Engine::new();
        let markdown = "# Intro\n\nSome $x^2$ text.\n\n$$ e = m c^2 $$ {#eq:e}\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nTable: T. {#tab:t}\n";
        let mut paper = deck_core::paper::markdown::from_markdown(markdown).unwrap();
        paper.meta.title = "Waves".into();
        paper.meta.keywords = vec!["sea".into()];
        let source = engine.paper_source(&paper);
        assert!(source.contains("keywords: (\"sea\", )") && !source.contains("alt: \"x^2\""));
        paper.layout.pdf_standard = "ua-1".into();
        let source = engine.paper_source(&paper);
        assert!(source.contains("#set math.equation(alt: \"x^2\");$"), "{source}");
        assert!(source.contains("#set math.equation(alt: \"e = m c^2\")"), "{source}");
        let pdf = engine.paper_pdf(&paper).unwrap_or_else(|e| panic!("{e}"));
        assert!(String::from_utf8_lossy(&pdf).contains("pdfuaid:part>1"));
        // A picture without a description is named.
        paper.push(BlockKind::Figure {
            src: "wave.png".into(),
            caption: vec![Run::plain("A wave.")],
            label: "fig:wave".into(),
            width: None,
            panels: vec![],
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        });
        assert!(engine.paper_pdf(&paper).unwrap_err().to_string().contains("fig:wave has no alternative text"));
        paper.meta.title.clear();
        assert!(engine.paper_pdf(&paper).unwrap_err().to_string().contains("has a title"));
    }

    /// The PDF conforms to the standard the layout names, or says why not.
    #[test]
    fn the_pdf_conforms_to_the_standard_of_the_layout() {
        let engine = Engine::new();
        let mut paper = Paper::sample(1);
        paper.meta.title = "Waves".into();
        let plain = engine.paper_pdf(&paper).unwrap();
        assert!(!String::from_utf8_lossy(&plain).contains("pdfaid:part"));
        for (standard, mark) in [("a-2b", "pdfaid:part>2"), ("a-3b", "pdfaid:part>3")] {
            paper.layout.pdf_standard = standard.into();
            let pdf = engine.paper_pdf(&paper).unwrap_or_else(|e| panic!("{standard}: {e}"));
            assert!(String::from_utf8_lossy(&pdf).contains(mark), "{standard}");
        }
        paper.layout.pdf_standard = "x-9".into();
        assert!(engine.paper_pdf(&paper).unwrap_err().to_string().contains("x-9"));
    }

    /// The text the typeset document shows, page after page.
    fn printed(engine: &Engine, paper: &Paper) -> String {
        fn collect(frame: &Frame, out: &mut String) {
            for (_, item) in frame.items() {
                match item {
                    FrameItem::Group(g) => collect(&g.frame, out),
                    FrameItem::Text(t) => out.push_str(&t.text),
                    _ => {}
                }
            }
            out.push(' ');
        }
        let mut session = engine.inner.paper.lock().unwrap();
        let compiled = engine.compile_paper(paper, &mut session).unwrap();
        let mut out = String::new();
        compiled.document.pages.iter().for_each(|p| collect(&p.frame, &mut out));
        out.replace('\u{a0}', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace(" ,", ",")
            .replace(" .", ".")
    }

    /// A folder for a test's document, emptied.
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("decker-paper-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["typst", "assets", "figures"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        dir
    }

    /// Checks that the lines of every block hold each of its characters
    /// once, in order, left to right.
    fn check_lines(pages: &PaperPages) {
        for b in &pages.blocks {
            let mut next = 0;
            for (i, l) in b.lines.iter().enumerate() {
                assert_eq!(l.start, next, "block {} line {i}", b.id);
                assert!(l.page < pages.pages.len() && l.height > 0.0 && !l.xs.is_empty());
                assert!(l.xs.windows(2).all(|w| w[0] <= w[1]), "block {}: {:?}", b.id, l.xs);
                next += l.len();
            }
            if !b.lines.is_empty() {
                assert_eq!(next, b.chars, "block {}", b.id);
                assert!((0..=b.chars).all(|o| b.caret(o).is_some()));
            }
        }
    }

    #[test]
    fn columns_of_a_table_are_aligned() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        let cell = |t: &str| vec![Run::plain(t)];
        let rows =
            vec![vec![cell("Name of the run"), cell("Depth"), cell("Speed")], vec![cell("a"), cell("b"), cell("c")]];
        let table = paper.push(BlockKind::Table {
            rows,
            header: true,
            align: vec![Align::Left, Align::Center, Align::Right],
            caption: vec![],
            label: String::new(),
            spans: vec![],
            widths: vec![],
            landscape: false,
            wide: false,
        });
        assert!(source(&paper).contains("table(columns: 3, align: (left, center, right,), "));
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        check_lines(&pages);
        // In the second row, each letter at the place of its column's alignment.
        let b = pages.block(table).unwrap();
        let x = |offset: usize| b.caret(offset).unwrap().x;
        let text = paper.blocks[0].text();
        let at = |s: &str| text.rfind(s).unwrap();
        let (a, bb, c) = (at("a"), at("b"), at("c"));
        let (left, depth_left, speed_end) = (x(at("Name")), x(at("Depth")), x(at("Speed") + 5));
        assert!((x(a) - left).abs() < 1.0, "left");
        assert!(x(bb) > depth_left + 5.0, "centred");
        assert!((x(c + 1) - speed_end).abs() < 1.0, "right");
    }

    #[test]
    fn merged_cells_span_rows_and_columns() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        let cell = |t: &str| vec![Run::plain(t)];
        let rows = vec![
            vec![cell("Run"), cell("Wide head"), cell("")],
            vec![cell("tall"), cell("b"), cell("c")],
            vec![cell(""), cell("e"), cell("f")],
        ];
        let span = |range: &str| deck_core::paper::Span::parse(range).unwrap();
        let table = paper.push(BlockKind::Table {
            rows,
            header: true,
            align: vec![],
            spans: vec![span("B1:C1"), span("A2:A3"), span("A1:A2")],
            caption: vec![],
            label: String::new(),
            widths: vec![0.2],
            landscape: false,
            wide: false,
        });
        let typst = source(&paper);
        assert!(typst.contains("table.cell(colspan: 2, rowspan: 1)[Wide head]"), "{typst}");
        assert!(typst.contains("table(columns: (20%, auto, auto,), "), "{typst}");
        assert!(typst.contains("table.cell(colspan: 1, rowspan: 2)[tall]"), "{typst}");
        // The span across the header is left out.
        assert!(!typst.contains("rowspan: 2)[Run]"), "{typst}");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        // The caret still reaches the cells after the merged ones.
        let b = pages.block(table).unwrap();
        let text = paper.blocks[0].text();
        assert!(b.caret(text.rfind('f').unwrap()).is_some());
    }

    #[test]
    fn tables_are_named_and_numbered_as_the_layout_says() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.layout.table_name = "Tab.".into();
        paper.layout.roman_tables = true;
        paper.layout.figure_name = "Fig.".into();
        paper.paragraph("See @tab:a and @tab:b.");
        for label in ["tab:a", "tab:b"] {
            paper.push(BlockKind::Table {
                rows: vec![vec![vec![Run::plain("x")]]],
                header: false,
                align: vec![],
                spans: vec![],
                widths: vec![],
                caption: vec![Run::plain("Runs.")],
                label: label.into(),
                landscape: false,
                wide: false,
            });
        }
        assert!(source(&paper).contains("set figure(supplement: \"Fig.\")"));
        let shown = printed(&engine, &paper);
        assert!(shown.contains("See Tab. I and Tab. II."), "{shown}");
        assert!(shown.contains("Tab. II: Runs."), "{shown}");
    }

    /// Figures and tables numbered within sections: 2.1 in section 2,
    /// A.1 in the first appendix, panels 2.1a.
    #[test]
    fn figures_and_tables_are_numbered_by_section() {
        let dir = folder("by-section");
        std::fs::write(
            dir.join("assets/tank.svg"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200\" height=\"100\"><rect width=\"200\" height=\"100\"/></svg>",
        )
        .unwrap();
        let engine = Engine::for_deck(&dir);
        let mut paper = Paper::default();
        paper.layout.heading_numbers = true;
        paper.layout.figures_by_section = true;
        let heading = |text: &str, appendix| BlockKind::Heading {
            level: 1,
            runs: vec![Run::plain(text)],
            numbered: true,
            label: String::new(),
            appendix,
        };
        let figure = |label: &str, panels: Vec<deck_core::paper::Panel>| BlockKind::Figure {
            src: if panels.is_empty() { "assets/tank.svg".into() } else { String::new() },
            caption: vec![Run::plain("Tank.")],
            label: label.into(),
            width: None,
            panels,
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        };
        let table = |label: &str| BlockKind::Table {
            rows: vec![vec![vec![Run::plain("x")]]],
            header: false,
            align: vec![],
            spans: vec![],
            widths: vec![],
            caption: vec![Run::plain("Runs.")],
            label: label.into(),
            landscape: false,
            wide: false,
        };
        paper.push(heading("One", false));
        paper.push(figure("fig:a", vec![]));
        paper.push(table("tab:a"));
        paper.push(heading("Two", false));
        let panel = deck_core::paper::Panel { src: "assets/tank.svg".into(), caption: vec![], label: "fig:p".into() };
        paper.push(figure("fig:b", vec![panel]));
        paper.push(table("tab:b"));
        paper.push(heading("Extra", true));
        paper.push(figure("fig:c", vec![]));
        paper.paragraph("See @fig:a, @tab:a, @fig:b, @fig:p, @tab:b and @fig:c.");
        let shown = printed(&engine, &paper);
        assert!(
            shown.contains("See Figure 1.1, Table 1.1, Figure 2.1, Figure 2.1a, Table 2.1 and Figure A.1."),
            "{shown}"
        );
        assert!(shown.contains("Table 2.1: Runs."), "{shown}");
        paper.layout.roman_tables = true;
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Table 2.I"), "{shown}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Level 1 headings as chapters: each starts a page, "Chapter 2" above
    /// its title, and references say so, in the text's language.
    #[test]
    fn chapters_start_pages() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.layout.heading_numbers = true;
        paper.layout.chapters = true;
        let heading = |level: u8, text: &str, label: &str| BlockKind::Heading {
            level,
            runs: vec![Run::plain(text)],
            numbered: true,
            label: label.into(),
            appendix: false,
        };
        paper.push(heading(1, "Waves", "sec:waves"));
        paper.paragraph("Short.");
        paper.push(heading(2, "Shallow", ""));
        paper.push(heading(1, "Tanks", ""));
        paper.paragraph("As in @sec:waves.");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.pages.len(), 2);
        let tanks = &pages.blocks[3];
        assert_eq!(tanks.lines[0].page, 1);
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Chapter 2"), "{shown}");
        assert!(shown.contains("1.1Shallow"), "{shown}");
        assert!(shown.contains("As in Chapter 1."), "{shown}");
        paper.meta.language = "fr".into();
        assert!(printed(&engine, &paper).contains("Chapitre 2"));
        // Two-sided: the second chapter starts on the next odd page, the
        // third (an even one) left blank.
        paper.layout.two_sided = true;
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.pages.len(), 3);
        assert_eq!(pages.blocks[3].lines[0].page, 2);
        // Without chapters, one page.
        paper.layout.chapters = false;
        assert_eq!(engine.typeset_paper(&paper).unwrap().pages.len(), 1);
    }

    /// Numbered lists numbered as the layout says: 1., then a., then i.
    #[test]
    fn lists_are_numbered_as_the_layout_says() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        let item = |level: u8, text: &str| BlockKind::ListItem {
            level,
            ordered: true,
            runs: vec![Run::plain(text)],
            start: None,
        };
        paper.push(item(0, "Waves"));
        paper.push(item(1, "Deep"));
        paper.push(item(1, "Shallow"));
        paper.layout.list_numbering = "1)a)i)".into();
        let shown = printed(&engine, &paper);
        assert!(shown.contains("1)") && shown.contains("b)") && !shown.contains("2)"), "{shown}");
        paper.layout.list_numbering = "1.".into();
        let shown = printed(&engine, &paper);
        assert!(shown.contains("2.") && !shown.contains("b"), "{shown}");
    }

    /// Text in brackets right after a superscript, in the text and in the
    /// affiliations, is text, not more of the call.
    #[test]
    fn brackets_after_a_superscript_are_text() {
        use deck_core::model::Script;
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.meta.authors =
            vec![deck_core::paper::Author { name: "Ada".into(), affiliations: vec![0, 1], ..Default::default() }];
        paper.meta.affiliations = vec!["(visiting) Institute".into(), "Lab".into()];
        paper.push(BlockKind::Paragraph(deck_core::model::Paragraph {
            runs: vec![
                Run::plain("Area m"),
                Run { text: "2".into(), script: Script::Super, ..Run::default() },
                Run::plain("(about) f(x)(y)."),
            ],
            ..Default::default()
        }));
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors, vec![]);
        let shown = printed(&engine, &paper);
        assert!(shown.contains("(visiting) Institute") && shown.contains("(about) f(x)(y)."), "{shown}");
    }

    /// Footnotes numbered as the layout says: *, †… or a, b.
    #[test]
    fn footnotes_are_numbered_as_the_layout_says() {
        let engine = Engine::new();
        let mut paper = deck_core::paper::markdown::from_markdown("Waves^[Deep.] and tanks^[Shallow.].\n").unwrap();
        paper.layout.footnote_numbering = "*".into();
        let shown = printed(&engine, &paper);
        assert!(shown.contains('†') && !shown.contains('2'), "{shown}");
        paper.layout.footnote_numbering = "a".into();
        let shown = printed(&engine, &paper);
        assert!(shown.contains('b') && !shown.contains('2'), "{shown}");
    }

    /// A title page: the title and the authors alone on the first page,
    /// unnumbered; the abstract and the text from page 1 on the next.
    #[test]
    fn the_title_has_a_page_of_its_own() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.meta.title = "Waves in a tank".into();
        paper.meta.authors = vec![deck_core::paper::Author { name: "Ada".into(), ..Default::default() }];
        paper.meta.abstract_text = "We measure.".into();
        paper.layout.page_numbers = true;
        paper.layout.title_page = true;
        paper.paragraph("Deep water.");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.pages.len(), 2);
        assert_eq!(pages.blocks[0].lines[0].page, 1);
        let shown = printed(&engine, &paper);
        let second = shown.find("We measure").unwrap();
        assert!(shown.find("Waves in a tank").unwrap() < second, "{shown}");
        // Numbered 1 from the page after the title's.
        assert!(!shown[..second].contains('1') && shown[second..].contains('1'), "{shown}");
        paper.layout.title_page = false;
        assert_eq!(engine.typeset_paper(&paper).unwrap().pages.len(), 1);
    }

    /// A front matter numbered i, ii… before the main matter, numbered
    /// from 1 on a page of its own.
    #[test]
    fn the_front_matter_is_numbered_in_roman_numerals() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.meta.title = "Waves".into();
        paper.layout.page_numbers = true;
        paper.layout.heading_numbers = true;
        paper.layout.roman_front_matter = true;
        let heading = |text: &str, numbered| BlockKind::Heading {
            level: 1,
            runs: vec![Run::plain(text)],
            numbered,
            label: String::new(),
            appendix: false,
        };
        paper.push(heading("Acknowledgements", false));
        paper.paragraph("Thanks.");
        paper.paragraph("Contents.");
        paper.push(heading("Introduction", true));
        paper.paragraph("Waves.");
        let source = engine.paper_source(&paper);
        assert!(source.contains("numbering: \"i\""), "{source}");
        assert!(
            source.contains("#set page(numbering: \"1\")\n#counter(page).update(1)\n#heading(level: 1)[Introduction]"),
            "{source}"
        );
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        assert_eq!(pages.pages.len(), 2);
        assert_eq!(pages.blocks[3].lines[0].page, 1);
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Contents.i 1Introduction"), "{shown}");
        // A heading listed in the contents is where it is, not there.
        let mut listed = Paper::default();
        listed.push(BlockKind::Raw { typst: "#outline()".into(), latex: String::new() });
        listed.push(deck_core::paper::page_break());
        listed.push(heading("Introduction", true));
        let pages = engine.typeset_paper(&listed).unwrap();
        assert_eq!(pages.blocks[2].lines[0].page, 1);
        // Without a numbered section, no main matter.
        paper.blocks.truncate(3);
        assert_eq!(engine.typeset_paper(&paper).unwrap().pages.len(), 1);
    }

    /// Terms marked in the text are listed at the index with their pages.
    #[test]
    fn quotations_are_block_quotes() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.paragraph("He wrote:");
        paper.push(BlockKind::Quote { runs: vec![Run::plain("The sea is wide.")] });
        let source = engine.paper_source(&paper);
        assert!(source.contains("#quote(block: true)["), "{source}");
        let shown = printed(&engine, &paper);
        assert!(shown.contains("He wrote:") && shown.contains("The sea is wide."), "{shown}");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors, vec![]);
        // The caret goes in it: the block has its place.
        let quote = paper.blocks[1].id;
        assert!(pages.block(quote).is_some());
    }

    #[test]
    fn tracked_changes_are_marked_in_their_author_s_colour() {
        use deck_core::model::Revision;
        let engine = Engine::new();
        let mut paper = Paper::default();
        let revision = |kind| Some(Revision { kind, author: "Ana".into(), date: String::new() });
        paper.push(BlockKind::Paragraph(deck_core::model::Paragraph {
            runs: vec![
                Run::plain("Deep "),
                Run { text: "cold ".into(), revision: revision(RevisionKind::Insertion), ..Run::default() },
                Run { text: "warm ".into(), bold: true, revision: revision(RevisionKind::Deletion), ..Run::default() },
                Run::plain("water."),
            ],
            ..Default::default()
        }));
        let source = engine.paper_source(&paper);
        let color = deck_core::paper::author_color("Ana");
        assert!(source.contains(&format!("#text(fill: rgb(\"{color}\"))[#underline[cold ]")), "{source}");
        assert!(source.contains(&format!("#text(fill: rgb(\"{color}\"))[#strike[")), "{source}");
        assert!(printed(&engine, &paper).starts_with("Deep cold warm water."));
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors, vec![]);
    }

    #[test]
    fn the_index_lists_the_terms_with_their_pages() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        let entry = |text: &str, term: &str| Run { text: text.into(), index: Some(term.into()), ..Run::default() };
        paper.push(BlockKind::Paragraph(deck_core::model::Paragraph {
            runs: vec![
                Run::plain("Of "),
                entry("internal waves", ""),
                Run::plain(" in "),
                entry("tanks", "Tanks, stratified"),
                Run::plain("."),
            ],
            ..Default::default()
        }));
        paper.push(deck_core::paper::page_break());
        paper.push(BlockKind::Paragraph(deck_core::model::Paragraph {
            runs: vec![Run::plain("More "), entry("waves", "internal waves"), Run::plain(" and "), entry("Bores", "")],
            ..Default::default()
        }));
        paper.push(BlockKind::Raw {
            typst: deck_core::paper::INDEX_TYPST.into(),
            latex: deck_core::paper::INDEX_LATEX.into(),
        });
        let source = engine.paper_source(&paper);
        assert!(source.contains("#metadata(\"internal waves\")<decker-index>internal waves"), "{source}");
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Of internal waves in tanks."), "{shown}");
        for part in ["Index", "B", "Bores, 2", "I", "internal waves, 1, 2", "T", "Tanks, stratified, 1"] {
            assert!(shown.contains(part), "`{part}` is missing in: {shown}");
        }
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        // Pages numbered i, ii… are so in the index.
        paper.layout.page_numbers = true;
        paper.layout.roman_front_matter = true;
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Bores, ii"), "{shown}");
    }

    /// A paragraph of a style is the call of its function; of a style
    /// not defined, a plain block.
    #[test]
    fn paragraphs_of_a_style_call_its_function() {
        let engine = Engine::new();
        let mut paper = Paper {
            math_preamble: "#let note(body) = block(stroke: 1pt, inset: 6pt)[*Note.* #body]".into(),
            ..Default::default()
        };
        paper.paragraph("Before.");
        paper.push(BlockKind::Styled { style: "note".into(), runs: vec![Run::plain("Mind the gap.")] });
        paper.push(BlockKind::Styled { style: "unknown".into(), runs: vec![Run::plain("Plain.")] });
        let source = engine.paper_source(&paper);
        assert!(source.contains("#note["), "{source}");
        assert!(source.contains("#block["), "{source}");
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Note. Mind the gap."), "{shown}");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors, vec![]);
        // The caret goes in it: its characters have their places.
        let note = pages.block(paper.blocks[1].id).unwrap();
        assert_eq!(note.chars, "Mind the gap.".len());
        assert!(note.lines.iter().all(|l| !l.xs.is_empty()));
    }

    /// Endnotes: numbered in the text, printed under *Notes* at the end,
    /// before the references.
    #[test]
    fn endnotes_are_printed_at_the_end() {
        let engine = Engine::new();
        let mut paper = deck_core::paper::markdown::from_markdown(
            "Deep water^[First note.] is far^[Second note.].\n\n# Last\n\nThe end.\n",
        )
        .unwrap();
        let shown = printed(&engine, &paper);
        assert!(!shown.contains("Notes"), "{shown}");
        paper.layout.endnotes = true;
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors, vec![]);
        let shown = printed(&engine, &paper);
        let (end, notes) = (shown.find("The end.").unwrap(), shown.find("Notes").unwrap());
        assert!(end < notes && notes < shown.find("First note.").unwrap(), "{shown}");
        assert!(shown.find("First note.").unwrap() < shown.find("Second note.").unwrap(), "{shown}");
        paper.meta.language = "de".into();
        assert!(printed(&engine, &paper).contains("Anmerkungen"));
    }

    /// A numbered list that starts at 4, then again at 10 further on.
    #[test]
    fn a_list_starts_at_its_number() {
        let engine = Engine::new();
        let paper = deck_core::paper::markdown::from_markdown("4. Four\n5. Five\n10. Ten\n1. Eleven\n").unwrap();
        let shown = printed(&engine, &paper);
        for number in ["4.", "5.", "10.", "11."] {
            assert!(shown.contains(number), "{number}: {shown}");
        }
        assert!(!shown.contains("1.Four") && !shown.contains("6."), "{shown}");
    }

    #[test]
    fn a_long_table_goes_on_over_the_pages() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        let cell = |t: String| vec![Run::plain(t)];
        let mut rows = vec![vec![cell("n".into()), cell("n squared".into())]];
        rows.extend((1..=120).map(|n| vec![cell(n.to_string()), cell((n * n).to_string())]));
        let table = paper.push(BlockKind::Table {
            rows,
            header: true,
            align: vec![],
            spans: vec![],
            widths: vec![],
            caption: vec![Run::plain("Squares.")],
            label: String::new(),
            landscape: false,
            wide: false,
        });
        assert!(engine.paper_source(&paper).contains(BREAKABLE));
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors, vec![]);
        assert!(pages.pages.len() >= 3, "{} pages", pages.pages.len());
        // Its last rows are on the last page, within it.
        let shown = printed(&engine, &paper);
        assert!(shown.contains("14400"), "{shown}");
        let geometry = pages.block(table).unwrap();
        let last = geometry.lines.last().unwrap();
        assert_eq!(last.page, pages.pages.len() - 1);
    }

    #[test]
    fn a_reference_to_a_page_prints_its_number() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.paragraph("See @tab:far, on @tab:far[page].");
        paper.push(deck_core::paper::page_break());
        let cell = |t: &str| vec![Run::plain(t)];
        paper.push(BlockKind::Table {
            rows: vec![vec![cell("a"), cell("b")]],
            header: true,
            align: vec![],
            spans: vec![],
            widths: vec![],
            caption: vec![Run::plain("Far.")],
            label: "tab:far".into(),
            landscape: false,
            wide: false,
        });
        let shown = printed(&engine, &paper);
        assert!(shown.contains("See Table 1, on page 2."), "{shown}");
        assert_eq!(engine.typeset_paper(&paper).unwrap().errors, vec![]);
    }

    /// In two columns, a wide table goes across both, at the top of the
    /// page; a narrow one stays in its column.
    #[test]
    fn a_wide_table_goes_across_the_columns() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.layout.columns = 2;
        paper.paragraph("Before.");
        let cell = |t: &str| vec![Run::plain(t)];
        let mut table = |wide: bool| {
            paper.push(BlockKind::Table {
                rows: vec![vec![cell("Depth"), cell("Speed")], vec![cell("2"), cell("0.44")]],
                header: true,
                align: vec![],
                spans: vec![],
                widths: vec![0.5, 0.5],
                caption: vec![Run::plain("Speeds.")],
                label: String::new(),
                landscape: false,
                wide,
            })
        };
        let wide = table(true);
        let narrow = table(false);
        paper.paragraph("After.");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors, vec![]);
        let width = |id| pages.block(id).unwrap().rects[0].width as f64;
        let text = paper.layout.text_width();
        assert!(width(wide) > 0.9 * text, "{} of {text}", width(wide));
        assert!(width(narrow) < 0.55 * text, "{} of {text}", width(narrow));
        // At the top of the page, above the paragraph before it.
        let top = |id| pages.block(id).unwrap().rects[0].y;
        assert!(top(wide) < top(paper.blocks[0].id));
    }

    #[test]
    fn a_wide_table_is_on_a_landscape_page() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.paragraph("Before.");
        let cell = |t: &str| vec![Run::plain(t)];
        let table = paper.push(BlockKind::Table {
            rows: vec![vec![cell("Depth"), cell("Speed")], vec![cell("2"), cell("0.44")]],
            header: true,
            align: vec![],
            spans: vec![],
            widths: vec![],
            caption: vec![Run::plain("Wide.")],
            label: "tab:wide".into(),
            landscape: true,
            wide: false,
        });
        paper.paragraph("After, see @tab:wide.");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors, vec![]);
        let sizes: Vec<bool> = pages.pages.iter().map(|p| p.width > p.height).collect();
        assert_eq!(sizes, [false, true, false]);
        // Its cells take the caret on that page.
        assert!(pages.block(table).is_some());
        assert!(printed(&engine, &paper).contains("see Table 1"));
    }

    #[test]
    fn passages_of_a_style_call_its_function() {
        let engine = Engine::new();
        let mut paper = Paper { math_preamble: "#let term(it) = [«#it»]".into(), ..Default::default() };
        let styled = |text: &str, style: &str| Run { text: text.into(), style: Some(style.into()), ..Run::default() };
        paper.push(BlockKind::Paragraph(deck_core::model::Paragraph {
            runs: vec![
                Run::plain("A "),
                styled("soliton", "term"),
                Run::plain(" and a "),
                styled("wave", "unknown"),
                Run::plain("."),
            ],
            ..Default::default()
        }));
        let source = engine.paper_source(&paper);
        assert!(source.contains("#term["), "{source}");
        let shown = printed(&engine, &paper);
        assert!(shown.contains("A «soliton» and a wave."), "{shown}");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors, vec![]);
        assert_eq!(pages.block(paper.blocks[0].id).unwrap().chars, "A soliton and a wave.".len());
    }

    #[test]
    fn theorems_share_a_counter_and_proofs_end_with_a_square() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.paragraph("By @thm:main and @lem:aux.");
        let theorem = |kind: &str, name: &str, text: &str, label: &str| BlockKind::Theorem {
            kind: kind.into(),
            name: name.into(),
            runs: if text.is_empty() { vec![] } else { vec![Run::plain(text)] },
            label: label.into(),
        };
        let main = paper.push(theorem("theorem", "Stokes", "Every $x$ is fine.", "thm:main"));
        let proof = paper.push(theorem("proof", "", "Obvious.", ""));
        paper.push(theorem("lemma", "", "Small \"quoted\" things.", "lem:aux"));
        let empty = paper.push(theorem("definition", "", "", ""));
        let shown = printed(&engine, &paper);
        assert!(shown.contains("By Theorem 1 and Lemma 2."), "{shown}");
        assert!(shown.contains("Theorem 1 (Stokes). Every"), "{shown}");
        assert!(shown.contains("Proof. Obvious."), "{shown}");
        assert!(shown.contains("Lemma 2. Small “quoted” things."), "{shown}");
        assert!(shown.contains("Definition 3."), "{shown}");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        check_lines(&pages);
        assert_eq!(pages.block(main).unwrap().chars, "Every $x$ is fine.".chars().count());
        assert_eq!(pages.block(proof).unwrap().chars, "Obvious.".len());
        let b = pages.block(empty).unwrap();
        assert!(b.chars == 0 && b.caret(0).is_some(), "{b:?}");
        // In French.
        paper.meta.language = "fr".into();
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Théorème 1 (Stokes)") && shown.contains("Démonstration."), "{shown}");
    }

    #[test]
    fn listings_are_numbered_with_their_captions_typed_on_the_page() {
        let engine = Engine::new();
        let mut paper = Paper::default();
        paper.paragraph("The solver is @lst:solver.");
        let code = |source: &str, language: &str, caption: &str, label: &str| BlockKind::Code {
            source: source.into(),
            language: language.into(),
            caption: if caption.is_empty() { vec![] } else { vec![Run::plain(caption)] },
            label: label.into(),
        };
        let solver = paper.push(code(
            "def solve(a, b):\n    return b / a  # \"quoted\" \\",
            "python",
            "The solver.",
            "lst:solver",
        ));
        let bare = paper.push(code("plain text\n\tindented", "", "", ""));
        let text = source(&paper);
        assert!(text.contains("raw(block: true, lang: \"python\", \"def solve(a, b):\\n"), "{text}");
        let shown = printed(&engine, &paper);
        assert!(shown.contains("The solver is Listing 1."), "{shown}");
        assert!(shown.contains("Listing 1: The solver."), "{shown}");
        assert!(shown.contains("plain text"), "{shown}");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        check_lines(&pages);
        let b = pages.block(solver).unwrap();
        assert_eq!(b.chars, "The solver.".len(), "{b:?}");
        assert!(b.lines[0].y > b.rects[0].y + 20.0, "the caption is under the code: {b:?}");
        let b = pages.block(bare).unwrap();
        assert!(b.chars == 0 && b.caret(0).is_some(), "{b:?}");
    }

    #[test]
    fn the_sample_is_typeset_with_its_geometry() {
        let paper = Paper::sample(4);
        let pages = Engine::new().typeset_paper(&paper).unwrap();
        assert!((2..=5).contains(&pages.pages.len()), "{} pages", pages.pages.len());
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        for page in &pages.pages {
            // A named paper (A4) is Typst's exact size, a hundredth of a point off the layout's.
            let close = |a: f64, b: f64| (a - b).abs() < 0.01;
            assert!(close(page.width, paper.layout.width) && close(page.height, paper.layout.height));
            let svg = page.svg.as_ref().unwrap();
            assert!(svg.contains("<path") && !svg.starts_with("<svg"), "the content of an svg element");
            assert_eq!(page.columns, [[70.87, 524.41]]);
        }
        // Every block, in order, with all its characters.
        assert_eq!(
            pages.blocks.iter().map(|b| b.id).collect::<Vec<_>>(),
            paper.blocks.iter().map(|b| b.id).collect::<Vec<_>>()
        );
        for (b, block) in pages.blocks.iter().zip(&paper.blocks) {
            assert_eq!(b.chars, block.text().chars().count());
            assert!(!b.lines.is_empty() && !b.rects.is_empty(), "block {}", b.id);
            assert_eq!(b.page, b.lines[0].page);
        }
        check_lines(&pages);
        assert!(pages.blocks.windows(2).all(|w| w[0].page <= w[1].page));
        assert_eq!(pages.blocks.last().unwrap().lines.last().unwrap().page, pages.pages.len() - 1);
        // The words of a paragraph follow one another on a line.
        let first = &pages.block(2).unwrap().lines[0];
        assert!(first.len() > 40 && first.xs[1] > first.xs[0] && first.xs[0] == 70.87, "{first:?}");
        // What the application sends to the interface.
        let json = serde_json::to_string(&pages).unwrap();
        assert_eq!(serde_json::from_str::<PaperPages>(&json).unwrap(), pages);
    }

    #[test]
    fn every_kind_of_block_is_written() {
        let mut paper = Paper::default();
        paper.meta.title = "A *title*".into();
        paper.math_preamble = "#let vb(x) = math.bold(x)".into();
        paper.push(BlockKind::Heading {
            level: 1,
            runs: vec![Run::plain("Method")],
            numbered: true,
            label: "sec:method".into(),
            appendix: false,
        });
        paper.push(BlockKind::Heading {
            level: 2,
            runs: vec![Run::plain("Thanks")],
            numbered: false,
            label: "sec:thanks".into(),
            appendix: false,
        });
        paper.push(BlockKind::Paragraph(Paragraph {
            runs: vec![
                Run::plain("1. Not a list, $vb(x)$ and "),
                Run { text: "bold".into(), bold: true, ..Default::default() },
                Run {
                    text: "it".into(),
                    italic: true,
                    size: Some(9.0),
                    color: Some(deck_core::Color::rgb(0xCC, 0, 0)),
                    ..Default::default()
                },
                Run { text: "x^2".into(), math: true, ..Default::default() },
                Run::plain(".end #hash, see @sec:method, @sec:thanks and @eq:one"),
            ],
            align: Align::Center,
            bullet: None,
        }));
        for (level, ordered, text) in [(0, false, "a"), (1, true, "b"), (1, true, "c"), (0, false, "d"), (0, true, "e")]
        {
            paper.push(BlockKind::ListItem { level, ordered, runs: vec![Run::plain(text)], start: None });
        }
        paper.equation("a = b", "eq:one");
        paper.push(BlockKind::Equation { source: "c = d".into(), numbered: false, label: "eq:two".into() });
        paper.push(BlockKind::Raw { typst: "#rect(width: 2cm, height: 1cm)".into(), latex: String::new() });
        let text = source(&paper);
        for expected in [
            "#set document(title: \"A *title*\", author: (), keywords: ())",
            "#let vb(x) = math.bold(x)\n",
            "[A \\*title\\*]",
            "#heading(level: 1)[Method] <sec:method>",
            // An unnumbered heading cannot be referred to: no label.
            "#heading(level: 2, numbering: none)[Thanks]\n",
            "#align(center)[1\\. Not a list, $vb(x)$ and #text(weight: \"bold\")[bold];",
            "[it];$x^2$.end \\#hash, see #box[#ref(label(\"sec:method\"))]<dkr-3-52>, \\@sec:thanks and #box[#ref(label(\"eq:one\"))]<dkr-3-81>]",
            "#list(\n[a\n#enum(\n[b],\n[c],\n)\n],\n[d],\n)\n#enum(\n[e],\n)\n",
            "$ a = b $ <eq:one>",
            "#[#set math.equation(numbering: none); $ c = d $]",
            "\n#rect(width: 2cm, height: 1cm)\n",
        ] {
            assert!(text.contains(expected), "{expected:?} is not in:\n{text}");
        }
        assert!(text.starts_with(&layout::setup(&Layout::default())));
        let engine = Engine::new();
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        check_lines(&pages);
        let shown = printed(&engine, &paper);
        assert!(shown.contains("1Method") && shown.contains("see Section 1, @sec:thanks and Equation 1"), "{shown}");
        assert!(shown.contains("(1)") && !shown.contains("(2)"), "one numbered equation: {shown}");
        // The raw block draws a rectangle: that is its box.
        let raw = pages.blocks.last().unwrap();
        assert!((raw.rects[0].width - 56.69).abs() < 0.1 && (raw.rects[0].height - 28.35).abs() < 0.1, "{raw:?}");
        // The characters of a formula stand along it; a reference stands
        // as one piece at its `@`.
        let p = pages.block(3).unwrap();
        let text = paper.blocks[2].text();
        let at = text.find("@sec:method").unwrap();
        let (a, b) = (p.caret(at).unwrap(), p.caret(at + 1).unwrap());
        assert!(b.x - a.x > 30.0, "Section 1 is wide: {a:?} {b:?}");
        assert_eq!(p.caret(at + 5).unwrap().x, b.x);
        let formula = text.find("vb(x)").unwrap();
        assert!(p.caret(formula + 3).unwrap().x > p.caret(formula - 2).unwrap().x);
    }

    #[test]
    fn references_resolve_and_unknown_names_are_text() {
        let mut paper = Paper::sample(1);
        paper.paragraph("See @eq:dispersion and @tab:speeds, not @nowhere nor me@example.org, @eq:dispersion.");
        let engine = Engine::new();
        let shown = printed(&engine, &paper);
        assert!(shown.contains("See Equation 1 and Table 1, not @nowhere nor me@example.org, Equation 1."), "{shown}");
        assert!(shown.contains("Table 1: Measured speeds."), "{shown}");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty());
        check_lines(&pages);
        // Another word, or the number alone.
        let id = paper.paragraph("In @tab:speeds[Tab.], row 2 of @tab:speeds[] and @eq:dispersion[Eq.].");
        let shown = printed(&engine, &paper);
        assert!(shown.contains("In Tab. 1, row 2 of 1 and Eq. 1."), "{shown}");
        paper.blocks.retain(|b| b.id != id);
        // A label two blocks have is the first one's; a citation without a
        // bibliography file is text.
        paper.equation("x = 1", "eq:dispersion");
        paper.bibliography = Some(deck_core::cite::Bibliography { file: "none.bib".into(), style: "ieee".into() });
        paper.paragraph("As @smith2020 says.");
        let shown = printed(&engine, &paper);
        assert!(shown.contains("As @smith2020 says.") && shown.contains("(2)"), "{shown}");
        assert!(engine.typeset_paper(&paper).unwrap().errors.is_empty());
    }

    #[test]
    fn citations_acronyms_and_the_bibliography() {
        let dir = folder("cite");
        std::fs::write(
            dir.join("typst/refs.bib"),
            "@article{smith2020, title={Waves}, author={Smith, Ann}, journal={J. Fluid}, year={2020}}\n@book{doe, title={Tanks}, author={Doe, Jo}, year={1999}}\n",
        )
        .unwrap();
        let set = deck_core::notations::NotationSet::from_toml(
            "[notations.speed]\nsymbol = 'c_0'\n[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n",
        )
        .unwrap();
        let engine = Engine::for_deck_with(&dir, Some(set.to_typst_files("en")));
        let mut paper = Paper {
            bibliography: Some(deck_core::cite::Bibliography { file: "refs.bib".into(), style: "ieee".into() }),
            notations: Some(Default::default()),
            ..Default::default()
        };
        paper.heading(1, "Intro");
        let id = paper.paragraph("With @cfd, as @smith2020 says of $speed$; @cfd again, @doe not.");
        assert_eq!(
            engine.paper_names(&paper),
            Names { bib_keys: vec!["smith2020".into(), "doe".into()], acronyms: vec!["cfd".into()] }
        );
        let text = engine.paper_source(&paper);
        assert!(text.contains("#import \"/notations.typ\": *"), "{text}");
        assert!(text.contains("With #cfd;, as #cite(label(\"smith2020\")); says"), "{text}");
        assert!(text.ends_with("#bibliography(\"/refs.bib\", style: \"ieee\")\n"), "{text}");
        let shown = printed(&engine, &paper);
        assert!(shown.contains("With computational fluid dynamics (CFD), as [1] says of"), "{shown}");
        assert!(shown.contains("; CFD again, [2] not."), "{shown}");
        // A locator: the page cited.
        let located = paper.paragraph("Page @smith2020[p. 12] and @cfd[x].");
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Page [1, p. 12] and CFD[x]."), "{shown}");
        paper.blocks.retain(|b| b.id != located);
        assert!(shown.contains("Bibliography") && shown.contains("Smith") && shown.contains("Tanks"), "{shown}");
        let pages = engine.typeset_paper(&paper).unwrap();
        check_lines(&pages);
        // The citation stands at its `@`, as wide as `[1]`.
        let b = pages.block(id).unwrap();
        let at = paper.blocks[1].text().find("@smith2020").unwrap();
        let width = b.caret(at + 1).unwrap().x - b.caret(at).unwrap().x;
        assert!((10.0..25.0).contains(&width), "{width}");
        // A journal's own CSL file of the `typst/` folder.
        std::fs::write(
            dir.join("typst/journal.csl"),
            r#"<?xml version="1.0" encoding="utf-8"?>
<style xmlns="http://purl.org/net/xbiblio/csl" class="in-text" version="1.0">
  <info><title>Journal</title><id>journal</id><updated>2020-01-01T00:00:00+00:00</updated><category citation-format="numeric"/></info>
  <citation><layout prefix="«" suffix="»"><text variable="citation-number"/></layout></citation>
  <bibliography><layout><text variable="title"/></layout></bibliography>
</style>
"#,
        )
        .unwrap();
        paper.bibliography.as_mut().unwrap().style = "journal.csl".into();
        let engine = Engine::for_deck_with(&dir, Some(set.to_typst_files("en")));
        assert!(engine.paper_source(&paper).contains("style: \"/journal.csl\")"));
        let shown = printed(&engine, &paper);
        assert!(shown.contains("as «1» says"), "{shown}");
        paper.bibliography.as_mut().unwrap().style = "ieee".into();
        // Nothing cited: no bibliography. No notation module: no import.
        paper.blocks.pop();
        assert!(!engine.paper_source(&paper).contains("#bibliography("));
        assert!(!Engine::new().paper_source(&paper).contains("#import"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn panels_of_a_figure_are_lettered() {
        let dir = folder("panels");
        std::fs::write(
            dir.join("assets/tank.svg"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200\" height=\"100\"><rect width=\"200\" height=\"100\"/></svg>",
        )
        .unwrap();
        std::fs::write(dir.join("figures/plot.typ"), "#rect(width: 3cm, height: 2cm)[drawn by Typst]\n").unwrap();
        let engine = Engine::for_deck(&dir);
        let mut paper = Paper::default();
        paper.paragraph("See @fig:calm, @fig:storm and @fig:both.");
        paper.push(BlockKind::Figure {
            src: "assets/tank.svg".into(),
            caption: vec![Run::plain("First.")],
            label: "fig:first".into(),
            width: None,
            panels: vec![],
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        });
        let panel = |src: &str, caption: &str, label: &str| deck_core::paper::Panel {
            src: src.into(),
            caption: vec![Run::plain(caption)],
            label: label.into(),
        };
        let id = paper.push(BlockKind::Figure {
            src: String::new(),
            caption: vec![Run::plain("Both.")],
            label: "fig:both".into(),
            width: Some(0.8),
            panels: vec![
                panel("assets/tank.svg", "Calm.", "fig:calm"),
                panel("figures/plot.typ", "Storm.", "fig:storm"),
                panel("assets/tank.svg", "", "fig:first"),
            ],
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        });
        let shown = printed(&engine, &paper);
        assert!(shown.contains("See Figure 2a, Figure 2b and Figure 2."), "{shown}");
        assert!(shown.contains("(a) Calm.") && shown.contains("(b) Storm.") && shown.contains("(c)"), "{shown}");
        assert!(shown.contains("Figure 2: Both.") && shown.contains("drawn by Typst"), "{shown}");
        // The captions of the panels are typed on the page.
        let pages = engine.typeset_paper(&paper).unwrap();
        let b = pages.block(id).unwrap();
        let block = paper.block(id).unwrap();
        let (start, len) = block.pieces()[2];
        assert_eq!(len, "Storm.".len());
        let (a, z) = (b.caret(start).unwrap(), b.caret(start + len).unwrap());
        assert!(z.x > a.x, "{a:?} {z:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn figures_from_files_with_captions_and_labels() {
        let dir = folder("figures");
        std::fs::write(
            dir.join("assets/tank.svg"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200\" height=\"100\"><rect width=\"200\" height=\"100\" fill=\"#336699\"/></svg>",
        )
        .unwrap();
        std::fs::write(dir.join("figures/plot.typ"), "#rect(width: 3cm, height: 2cm)[drawn by Typst]\n").unwrap();
        // A drawing 300 × 120 points: a shape and a formula.
        std::fs::write(
            dir.join("figures/setup.fig.json"),
            r#"{"version": 1, "width": 300, "height": 120, "elements": [
                {"type": "shape", "rect": {"x": 10, "y": 10, "w": 100, "h": 60}},
                {"type": "math", "rect": {"x": 150, "y": 20, "w": 100, "h": 40}, "source": "x^2"}]}"#,
        )
        .unwrap();
        std::fs::write(dir.join("figures/broken.fig.json"), "{}").unwrap();
        let engine = Engine::for_deck(&dir);
        let mut paper = Paper::default();
        let figure = |src: &str, caption: &str, label: &str, width| BlockKind::Figure {
            src: src.into(),
            caption: vec![Run::plain(caption)],
            label: label.into(),
            width,
            panels: vec![],
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        };
        paper.paragraph("See @fig:tank, @fig:plot and @fig:drawing.");
        let tank = paper.push(figure("assets/tank.svg", "The tank.", "fig:tank", Some(0.5)));
        let plot = paper.push(figure("figures/plot.typ", "A plot of $c$.", "fig:plot", None));
        let drawing = paper.push(figure("figures/setup.fig.json", "", "fig:drawing", None));
        let missing = paper.push(figure("assets/missing.png", "Lost.", "fig:lost", None));
        paper.paragraph("After, see @fig:lost.");
        let text = source(&paper);
        assert!(
            text.contains(
                "#figure(kind: image, [#block[#image(\"/assets/tank.svg\", width: 50%)] <dkb-2>], caption: [The tank.]) <fig:tank>"
            ),
            "{text}"
        );
        assert!(
            text.contains("[#block()[#include \"/figures/plot.typ\"] <dkb-3>], caption: [A plot of $c$.]) <fig:plot>"),
            "{text}"
        );
        let shown = printed(&engine, &paper);
        assert!(shown.contains("See Figure 1, Figure 2 and Figure 3."), "{shown}");
        assert!(shown.contains("Figure 1: The tank.") && shown.contains("drawn by Typst"), "{shown}");
        assert!(text.contains("[#block[#image(\"/figures/setup.fig.svg\")] <dkb-4>]) <fig:drawing>"), "{text}");
        // The missing picture is reported; the rest is typeset.
        assert!(shown.contains("After, see @fig:lost."), "{shown}");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.errors.len(), 1, "{:?}", pages.errors);
        assert_eq!(pages.errors[0].id, missing);
        assert!(pages.errors[0].message.contains("not found"), "{:?}", pages.errors);
        check_lines(&pages);
        // The picture is half the text wide; the box of the figure holds
        // it and its caption, the caret is in the caption.
        let b = pages.block(tank).unwrap();
        let text_width = 524.41 - 70.87;
        assert!((b.rects[0].width - text_width / 2.0).abs() < 1.0 && b.rects[0].height > 113.0 + 10.0, "{b:?}");
        assert!(b.lines[0].y > b.rects[0].y + 113.0 && b.chars == 9, "{b:?}");
        let b = pages.block(plot).unwrap();
        assert!(b.rects[0].height > 56.0, "{b:?}");
        // Without a caption, the caret is at the figure. The drawing has its own size.
        let b = pages.block(drawing).unwrap();
        assert!(b.chars == 0 && b.caret(0).is_some(), "{b:?}");
        assert!((b.rects[0].width - 300.0).abs() < 1.0 && (b.rects[0].height - 120.0).abs() < 1.0, "{b:?}");
        // Its picture stands alone, the formula typeset; it follows the file.
        let read = |_: &str| None;
        let drawn = std::fs::read_to_string(dir.join("figures/setup.fig.json")).unwrap();
        let svg = engine.drawing_svg(&paper, &drawn, read).unwrap();
        assert!(svg.contains("viewBox=\"0 0 300 120\"") && svg.contains("<path"), "{svg}");
        std::fs::write(dir.join("figures/setup.fig.json"), drawn.replace("\"height\": 120", "\"height\": 90")).unwrap();
        let again = engine.typeset_paper(&paper).unwrap();
        assert!((again.block(drawing).unwrap().rects[0].height - 90.0).abs() < 1.0);
        // A file that is no drawing is reported at its figure.
        let broken = paper.push(figure("figures/broken.fig.json", "", "", Some(0.5)));
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.iter().any(|e| e.id == broken), "{:?}", pages.errors);
        assert!(engine.drawing_svg(&paper, "{}", read).is_err());
        // The Typst project has the picture.
        let out = dir.join("project");
        let files = engine.export_paper_project(&paper, &out).unwrap();
        assert!(files.iter().any(|f| f == "figures/setup.fig.svg"), "{files:?}");
        assert!(std::fs::read_to_string(out.join("figures/setup.fig.svg")).unwrap().starts_with("<svg"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_block_that_does_not_compile_is_shown_as_its_source() {
        let mut paper = Paper::sample(1);
        let equation = paper.equation("sqrt(a + ", "eq:broken");
        let paragraph = paper.paragraph("An unknown $nosuchname + 1$ here, see @eq:broken and @eq:dispersion.");
        let raw = paper.push(BlockKind::Raw { typst: "#nosuchfunction()".into(), latex: String::new() });
        let engine = Engine::new();
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(
            pages.errors.iter().map(|e| e.id).collect::<Vec<_>>(),
            [equation, paragraph, raw],
            "{:?}",
            pages.errors
        );
        assert!(pages.errors[1].message.contains("unknown variable"), "{:?}", pages.errors);
        check_lines(&pages);
        let shown = printed(&engine, &paper);
        assert!(
            shown.contains("sqrt(a +") && shown.contains("An unknown $nosuchname + 1$ here, see @eq:broken"),
            "{shown}"
        );
        assert!(shown.contains("#nosuchfunction()") && shown.contains("Table 1: Measured speeds."), "{shown}");
        // Its text is still where the caret goes.
        let b = pages.block(paragraph).unwrap();
        assert!(b.caret(12).unwrap().x > b.caret(11).unwrap().x);
        // An error in no block fails.
        paper.math_preamble = "#let x = ".into();
        assert!(engine.typeset_paper(&paper).is_err());
    }

    #[test]
    fn character_styles_are_typeset_with_their_carets() {
        use deck_core::model::Script;
        let mut paper = Paper::default();
        let runs = vec![
            Run::plain("E = mc"),
            Run { text: "2".into(), script: Script::Super, ..Run::default() },
            Run::plain(", H"),
            Run { text: "2".into(), script: Script::Sub, ..Run::default() },
            Run::plain("O, "),
            Run { text: "under".into(), underline: true, bold: true, ..Run::default() },
            Run { text: " struck".into(), strike: true, ..Run::default() },
            Run { text: " Small Caps".into(), smallcaps: true, ..Run::default() },
            Run { text: " Marked".into(), highlight: true, ..Run::default() },
        ];
        paper.push(BlockKind::Paragraph(deck_core::model::Paragraph { runs, ..Default::default() }));
        let text = source(&paper);
        for expected in
            ["#super[", "#sub[", "#text(weight: \"bold\")[#underline[", "#strike[", "#smallcaps[", "#highlight["]
        {
            assert!(text.contains(expected), "{expected} in {text}");
        }
        let pages = Engine::new().typeset_paper(&paper).unwrap();
        check_lines(&pages);
        let b = &pages.blocks[0];
        // The superscript sits higher than the text around it.
        let (base, raised) = (b.caret(5).unwrap(), b.caret(6).unwrap());
        assert!(raised.x > base.x);
    }

    #[test]
    fn page_breaks_start_a_page_in_one_or_two_columns() {
        for columns in [1, 2] {
            let mut paper = Paper::default();
            paper.layout.columns = columns;
            paper.meta.title = "Title".into();
            paper.paragraph("Before.");
            paper.push(deck_core::paper::page_break());
            let after = paper.paragraph("After.");
            let pages = Engine::new().typeset_paper(&paper).unwrap();
            assert_eq!(pages.pages.len(), 2, "{columns} column(s)");
            assert_eq!(pages.blocks.iter().find(|b| b.id == after).unwrap().page, 1);
        }
    }

    #[test]
    fn a_click_finds_its_character_across_a_page_break() {
        let mut paper = Paper::default();
        let sentence = "Long waves feel the bottom first, and a tank of finite depth shows both regimes. ";
        let ids: Vec<u64> = (0..3).map(|_| paper.paragraph(&sentence.repeat(22))).collect();
        let empty = paper.paragraph("");
        let last = paper.paragraph("The end.");
        let pages = Engine::new().typeset_paper(&paper).unwrap();
        assert_eq!(pages.pages.len(), 2);
        check_lines(&pages);
        // The paragraph cut by the page break: its box is in two parts.
        let cut = pages.blocks.iter().find(|b| b.rects.len() == 2).expect("a paragraph on two pages");
        assert!(ids.contains(&cut.id) && cut.page == 0 && cut.rects[1].page == 1);
        assert!((cut.rects[1].y - 70.87).abs() < 3.0, "at the top of the second page: {cut:?}");
        let before = cut.lines.iter().rfind(|l| l.page == 0).unwrap();
        let after = cut.lines.iter().find(|l| l.page == 1).unwrap();
        assert_eq!(after.start, before.start + before.len());
        for line in [before, after] {
            for k in [0, 7, line.len() - 2] {
                let position = TextPosition { block: cut.id, offset: line.start + k };
                let caret = pages.caret(position).unwrap();
                assert_eq!((caret.page, caret.x, caret.y), (line.page, line.xs[k], line.y));
                let (x, y) = (f64::from(caret.x), f64::from(caret.y + caret.height / 2.0));
                assert_eq!(pages.hit(caret.page, x + 0.5, y), Some(position));
                // Past the middle of a character: after it.
                let next = f64::from(line.xs[k + 1]);
                assert_eq!(pages.hit(caret.page, next - 0.5, y).unwrap().offset, position.offset + 1);
            }
        }
        // Right of a line: its end, before the space the break ate; left
        // of it and in the margin: its start.
        let y = f64::from(before.y + 2.0);
        assert_eq!(pages.hit(0, 590.0, y), Some(TextPosition { block: cut.id, offset: after.start - 1 }));
        assert_eq!(pages.hit(0, 3.0, y), Some(TextPosition { block: cut.id, offset: before.start }));
        // Below the last line of a page: that line; above the first: it.
        assert_eq!(pages.hit(0, 3.0, 840.0), Some(TextPosition { block: cut.id, offset: before.start }));
        assert_eq!(pages.hit(1, 3.0, 1.0), Some(TextPosition { block: cut.id, offset: after.start }));
        // A paragraph without text has a line for the caret; the end of
        // the text is the end of the last block.
        let b = pages.block(empty).unwrap();
        assert_eq!((b.chars, b.lines.len(), b.lines[0].xs.len()), (0, 1, 1), "{b:?}");
        let caret = b.caret(0).unwrap();
        assert_eq!(caret.x, 70.87);
        assert_eq!(pages.hit(1, 200.0, f64::from(caret.y) + 3.0), Some(TextPosition { block: empty, offset: 0 }));
        assert_eq!(pages.hit(1, 400.0, 800.0), Some(TextPosition { block: last, offset: 8 }));
        assert_eq!(pages.hit(7, 1.0, 1.0), None);
        // Every caret position of every block is found again by a click.
        for b in &pages.blocks {
            for offset in 0..=b.chars {
                let caret = b.caret(offset).unwrap();
                let found = pages.hit(caret.page, f64::from(caret.x) + 0.01, f64::from(caret.y + caret.height / 2.0));
                let again = pages.caret(found.unwrap()).unwrap();
                assert_eq!(
                    (again.page, again.x, again.y),
                    (caret.page, caret.x, caret.y),
                    "block {} at {offset}",
                    b.id
                );
            }
        }
    }

    #[test]
    fn a_typst_template_is_applied_as_it_is() {
        let dir = folder("template");
        std::fs::write(
            dir.join("typst/journal.typ"),
            r#"#let template(title: none, authors: (), affiliations: (), abstract: none, keywords: (), date: none, body) = {
  set page(width: 400pt, height: 500pt, margin: 30pt)
  set heading(numbering: "I.")
  align(center, text(size: 18pt)[TPL #title])
  for a in authors [#a.name (#a.affiliations.map(str).join(",")) ]
  for (i, f) in affiliations.enumerate() [AFF#(i + 1) #f ]
  if abstract != none [ABS #abstract]
  [KW #keywords.join("; ")]
  body
}
"#,
        )
        .unwrap();
        let engine = Engine::for_deck_with(&dir, None);
        let mut paper = Paper::default();
        paper.meta.title = "Waves $x^2$".into();
        paper.meta.authors =
            vec![deck_core::paper::Author { name: "Ada".into(), affiliations: vec![0], ..Default::default() }];
        paper.meta.affiliations = vec!["Lab".into()];
        paper.meta.abstract_text = "Short.".into();
        paper.meta.keywords = vec!["a".into(), "b".into()];
        paper.layout.typst_template = Some("journal.typ".into());
        paper.heading(1, "Intro");
        paper.equation("E = m c^2", "eq:e");
        paper.paragraph("See @eq:e.");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.template_error, None);
        assert_eq!((pages.pages[0].width, pages.pages[0].height), (400.0, 500.0));
        let text = printed(&engine, &paper);
        for part in ["TPL Waves 𝑥2", "Ada (1)", "AFF1 Lab", "ABS Short.", "KW a; b", "I.Intro", "(1)", "See Equation 1"]
        {
            assert!(text.contains(part), "{part:?} in {text}");
        }
        // The text is still typed in: every character has its place.
        check_lines(&pages);
        // The Typst project carries the template.
        let files = engine.export_paper_project(&paper, &dir.join("out")).unwrap();
        assert!(files.contains(&"journal.typ".to_string()), "{files:?}");
        let main = std::fs::read_to_string(dir.join("out/main.typ")).unwrap();
        assert!(main.contains("#import \"/journal.typ\": template as decker-template"), "{main}");
        // A template without some of the arguments is called without them.
        std::fs::write(dir.join("typst/journal.typ"), "#let template(title: none, body) = { [TPL #title]; body }\n")
            .unwrap();
        let engine = Engine::for_deck_with(&dir, None);
        let pages = engine.typeset_paper(&paper).unwrap();
        assert_eq!(pages.template_error, None);
        assert!(printed(&engine, &paper).contains("TPL Waves"));
        // A template that does not compile is set aside, and said to be.
        std::fs::write(dir.join("typst/journal.typ"), "#let template(..args, body) = { undefined-thing; body }\n")
            .unwrap();
        let engine = Engine::for_deck_with(&dir, None);
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.template_error.as_deref().is_some_and(|e| e.contains("undefined")), "{:?}", pages.template_error);
        assert!(printed(&engine, &paper).contains("Intro"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_typst_project_compiles_without_decker() {
        let dir = folder("project");
        std::fs::write(dir.join("typst/refs.bib"), "@book{doe, title={Tanks}, author={Doe, Jo}, year={1999}}\n")
            .unwrap();
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("assets/tank.svg"), "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'/>")
            .unwrap();
        let set = deck_core::notations::NotationSet::from_toml("[notations.speed]\nsymbol = 'c_0'\n").unwrap();
        let engine = Engine::for_deck_with(&dir, Some(set.to_typst_files("en")));
        let mut paper = Paper {
            bibliography: Some(deck_core::cite::Bibliography { file: "refs.bib".into(), style: "ieee".into() }),
            notations: Some(Default::default()),
            ..Default::default()
        };
        paper.heading(1, "Intro");
        paper.push(BlockKind::Figure {
            src: "assets/tank.svg".into(),
            caption: vec![Run::plain("The tank.")],
            label: "fig:tank".into(),
            width: Some(0.5),
            panels: vec![],
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        });
        paper.equation("speed = 1", "eq:c");
        paper.paragraph("See @fig:tank and @eq:c, as @doe says.");
        let out = dir.join("out");
        let files = engine.export_paper_project(&paper, &out).unwrap();
        assert_eq!(files, ["assets/tank.svg", "main.typ", "notations.typ", "refs.bib"]);
        let main = std::fs::read_to_string(out.join("main.typ")).unwrap();
        assert!(!main.contains("dkb-") && !main.contains("dkr-") && !main.contains("#box["), "{main}");
        assert!(main.contains("See #ref(label(\"fig:tank\")); and #ref(label(\"eq:c\"));, as"), "{main}");
        assert!(
            main.contains("[#block[#image(\"/assets/tank.svg\", width: 50%)]], caption: [The tank.]) <fig:tank>"),
            "{main}"
        );
        // The project alone typesets: a world that has only its files.
        let read = |name: &str| std::fs::read(out.join(name)).unwrap();
        let alone =
            Engine::with_files(vec![("/notations.typ".into(), String::from_utf8(read("notations.typ")).unwrap())]);
        let binaries: Binaries = ["assets/tank.svg", "refs.bib"]
            .iter()
            .map(|f| (FileId::new(None, VirtualPath::new(format!("/{f}"))), Bytes::new(read(f))))
            .collect();
        let source = Source::new(FileId::new(None, VirtualPath::new("/main.typ")), main);
        let world = Sandbox { shared: &alone.inner, main: source, binaries: &binaries };
        let document =
            typst::compile::<PagedDocument>(&world).output.unwrap_or_else(|e| panic!("{}", crate::describe(&e)));
        assert_eq!(document.pages.len(), 1);
    }

    #[test]
    fn footnotes_and_the_source_around_the_caret() {
        assert_eq!(
            notes("a^[one [x] $]$] b $^[$ c^[two]"),
            [(false, "a"), (true, "^[one [x] $]$]"), (false, " b $^[$ c"), (true, "^[two]")]
        );
        assert_eq!(notes("no ^[end"), [(false, "no ^[end")]);
        let mut paper = Paper::default();
        paper.equation("a = b", "eq:one");
        let text = "Deep water^[See @eq:one and $k h$.] is $x^2$ far.";
        let id = paper.paragraph(text);
        let engine = Engine::new();
        assert!(engine
            .paper_source(&paper)
            .contains("Deep water#footnote[See #ref(label(\"eq:one\")); and $k h$.]; is $x^2$ far."));
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        check_lines(&pages);
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Deep water1 is") && shown.contains("1See Equation 1 and"), "{shown}");
        // The caret in the note, in the formula, at the end of the formula.
        let at = |offset| Some(TextPosition { block: id, offset });
        let note = text.find("See").unwrap();
        let formula = text.find("x^2").unwrap() + 1;
        let width = |caret| {
            let pages = engine.typeset_paper_at(&paper, &[], caret).unwrap();
            check_lines(&pages);
            let lines = &pages.block(id).unwrap().lines;
            lines.iter().map(|l| l.xs[l.xs.len() - 1] - l.xs[0]).sum::<f32>()
        };
        let plain = width(None);
        assert!(width(at(note)) > plain + 20.0, "the note is written in the line");
        let open = width(at(formula));
        assert!(open > plain + 5.0 && open < plain + 30.0, "the formula shows its dollars and its source");
        assert_eq!(width(at(formula + 3)), plain, "after its last dollar the formula is typeset");
        // Only a move into or out of such a piece asks for the pages again.
        let changes = |a, b| Engine::caret_changes_pages(&paper, a, b);
        assert!(!changes(at(2), at(5)) && !changes(at(note), at(note + 3)) && !changes(None, at(0)));
        assert!(changes(at(2), at(note)) && changes(at(note), at(formula)) && changes(at(formula), None));
        assert!(!changes(at(note), at(note + 6)), "the name inside the note is part of the note");
    }

    #[test]
    fn line_numbers_leave_the_lines_of_the_caret_as_they_are() {
        let mut paper = Paper::sample(2);
        let engine = Engine::new();
        let plain = engine.typeset_paper(&paper).unwrap();
        paper.layout.line_numbers = true;
        assert!(engine.paper_source(&paper).contains("set par.line(numbering: \"1\")"));
        let numbered = engine.typeset_paper(&paper).unwrap();
        assert!(numbered.errors.is_empty(), "{:?}", numbered.errors);
        check_lines(&numbered);
        // The same lines, at the same places: the numbers are in the margin.
        for block in &paper.blocks {
            let (a, b) = (plain.block(block.id), numbered.block(block.id));
            assert_eq!(a.map(|g| g.lines.len()), b.map(|g| g.lines.len()), "{}", block.id);
        }
        let shown = printed(&engine, &paper);
        assert!(shown.contains("37 38 39 ") && shown.contains("40 41 42 "), "numbered through the pages: {shown}");
    }

    #[test]
    fn links_are_typeset_and_shown_as_source_around_the_caret() {
        let mut paper = Paper::default();
        let text = "Read [the guide](https://example.org/guide) or www.example.com today.";
        let id = paper.paragraph(text);
        let engine = Engine::new();
        let source = engine.paper_source(&paper);
        assert!(source.contains("#link(\"https://example.org/guide\")[the guide];"), "{source}");
        assert!(source.contains("#link(\"https://www.example.com\")[www.example.com];"), "{source}");
        assert!(source.contains("#show link: set text(fill:"), "{source}");
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        check_lines(&pages);
        let shown = printed(&engine, &paper);
        assert!(shown.contains("Read the guide or www.example.com today."), "{shown}");
        let at = |offset| Some(TextPosition { block: id, offset });
        let inside = text.find("guide]").unwrap();
        let width = |caret| {
            let pages = engine.typeset_paper_at(&paper, &[], caret).unwrap();
            check_lines(&pages);
            let lines = &pages.block(id).unwrap().lines;
            lines.iter().map(|l| l.xs[l.xs.len() - 1] - l.xs[0]).sum::<f32>()
        };
        assert!(width(at(inside)) > width(None) + 20.0, "the link shows its address");
        let changes = |a, b| Engine::caret_changes_pages(&paper, a, b);
        assert!(changes(at(2), at(inside)) && !changes(at(inside), at(inside + 2)));
    }

    #[test]
    fn the_cells_of_a_table_take_the_caret() {
        use deck_core::model::Run;
        let cell = |t: &str| if t.is_empty() { vec![] } else { vec![Run::plain(t)] };
        let table = |caption: &str| BlockKind::Table {
            align: vec![],
            rows: vec![vec![cell("Depth (cm)"), cell("Speed")], vec![cell("2"), cell("")]],
            header: true,
            caption: cell(caption),
            label: String::new(),
            spans: vec![],
            widths: vec![],
            landscape: false,
            wide: false,
        };
        let mut paper = Paper::default();
        paper.paragraph("Before the table.");
        let t = paper.push(table("Speeds."));
        paper.paragraph("After the table.");
        let pages = Engine::new().typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        check_lines(&pages);
        let block = paper.blocks.iter().find(|b| b.id == t).unwrap();
        let geometry = pages.block(t).unwrap();
        assert_eq!(geometry.chars, block.text().chars().count());
        assert_eq!(geometry.pieces, vec![8, 19, 25, 27]);
        let caret = |offset: usize| geometry.caret(offset).unwrap();
        let (depth, speed, two, empty) = (caret(8), caret(19), caret(25), caret(27));
        // The cells of a row on a line, the columns under each other.
        assert!(depth.y == speed.y && speed.x > depth.x + 30.0, "{depth:?} {speed:?}");
        assert!(two.y > depth.y + 5.0 && two.x >= depth.x && two.x < caret(18).x, "{two:?}");
        assert!(
            empty.y == two.y && empty.x >= speed.x - 0.5 && empty.x <= caret(24).x,
            "an empty cell has its caret: {empty:?}"
        );
        // The end of a cell is not the start of the next one.
        assert!(caret(18).x > depth.x + 30.0 && caret(18).x < speed.x);
        let at = |x: f32, y: f32| pages.hit(0, f64::from(x), f64::from(y)).unwrap();
        let middle = |c: Caret| c.y + c.height / 2.0;
        // A click in the empty cell, and in the blank of a cell on the left of it.
        assert_eq!(at(empty.x + 10.0, middle(empty)), TextPosition { block: t, offset: 27 });
        assert_eq!(at(speed.x - 8.0, middle(two)), TextPosition { block: t, offset: 26 });
        assert_eq!(at(depth.x + 1.0, middle(depth)), TextPosition { block: t, offset: 8 });
        // Home and End stay in the cell; the arrows go down the column.
        let position = |offset: usize| TextPosition { block: t, offset };
        assert_eq!(pages.line_edge(position(10), true), Some(position(18)));
        assert_eq!(pages.line_edge(position(21), false), Some(position(19)));
        assert_eq!(pages.vertical(position(19), None, true, &|_| true), Some(position(27)));
        assert_eq!(pages.vertical(position(27), None, false, &|_| true), Some(position(21)));
        // Without a caption, its caret stands under the table.
        let mut paper = Paper::default();
        let t = paper.push(table(""));
        let pages = Engine::new().typeset_paper(&paper).unwrap();
        check_lines(&pages);
        let geometry = pages.block(t).unwrap();
        assert_eq!(geometry.pieces[0], 1);
        let (caption, first, last) =
            (geometry.caret(0).unwrap(), geometry.caret(1).unwrap(), geometry.caret(18).unwrap());
        assert!(caption.y > last.y + last.height - 1.0, "{caption:?} {last:?}");
        assert!(first.y < last.y);
        assert_eq!(
            pages.hit(0, f64::from(first.x + 2.0), f64::from(first.y + 3.0)),
            Some(TextPosition { block: t, offset: 1 })
        );
    }

    #[test]
    fn the_arrow_keys_move_by_lines() {
        let mut paper = Paper::default();
        let sentence = "Long waves feel the bottom first, and a tank of finite depth shows both regimes. ";
        let a = paper.paragraph(&sentence.repeat(4));
        let eq = paper.equation("a = b", "");
        let b = paper.paragraph("The end of it.");
        let pages = Engine::new().typeset_paper(&paper).unwrap();
        let text = |id: u64| id != eq;
        let at = |block, offset| TextPosition { block, offset };
        // Down a line keeps the horizontal place, within a character.
        let from = at(a, 20);
        let x = pages.caret(from).unwrap().x;
        let down = pages.vertical(from, None, true, &text).unwrap();
        let caret = pages.caret(down).unwrap();
        assert!(down.block == a && down.offset > 60 && (caret.x - x).abs() < 6.0, "{down:?} {caret:?}");
        assert_eq!(pages.vertical(down, Some(x), false, &text), Some(from));
        // From the last line of a paragraph, over the equation, to the next text.
        let last = at(a, sentence.len() * 4 - 3);
        let next = pages.vertical(last, Some(x), true, &text).unwrap();
        assert_eq!(next.block, b);
        assert_eq!(pages.vertical(next, Some(x), false, &text).unwrap().block, a);
        // Past the ends: the start and the end of the text.
        assert_eq!(pages.vertical(at(a, 5), None, false, &text), Some(at(a, 0)));
        assert_eq!(pages.vertical(at(b, 2), None, true, &text), Some(at(b, 14)));
        // Home and End: the edges of the line, End before the space that broke it.
        let home = pages.line_edge(down, false).unwrap();
        let end = pages.line_edge(down, true).unwrap();
        assert!(home.offset < down.offset && down.offset < end.offset);
        assert_eq!(pages.caret(home).unwrap().y, pages.caret(end).unwrap().y);
        assert_eq!(pages.line_edge(at(a, 3), false), Some(at(a, 0)));
        assert_eq!(pages.line_edge(at(b, 3), true), Some(at(b, 14)));
        let first_end = pages.line_edge(at(a, 3), true).unwrap();
        assert_eq!(paper.blocks[0].text().chars().nth(first_end.offset), Some(' '));
    }

    #[test]
    fn two_columns_and_a_click_in_each() {
        let mut paper = Paper::sample(3);
        paper.layout.columns = 2;
        let pages = Engine::new().typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        check_lines(&pages);
        let columns = &pages.pages[0].columns;
        assert_eq!(columns.len(), 2);
        // A line of the second column: a click on it, and one in the gap
        // left of it, stay in that column.
        let (block, line) = pages
            .blocks
            .iter()
            .flat_map(|b| b.lines.iter().map(move |l| (b, l)))
            .find(|(_, l)| l.page == 0 && l.xs[0] >= columns[1][0] - 0.5 && l.len() > 30)
            .expect("text in the second column");
        let y = f64::from(line.y + line.height / 2.0);
        let start = Some(TextPosition { block: block.id, offset: line.start });
        assert_eq!(pages.hit(0, f64::from(line.xs[0]) + 0.2, y), start);
        assert_eq!(pages.hit(0, f64::from(columns[1][0]) - 3.0, y), start);
        let left = pages.hit(0, f64::from(columns[0][0]) + 50.0, y).unwrap();
        assert!(pages.caret(left).unwrap().x < columns[0][1], "{left:?}");
    }

    /// The document of the layouts and the document of the blocks are one
    /// document: each built-in layout typesets the sample, on its page,
    /// with its running heads, its numbers and its columns.
    #[test]
    fn every_built_in_layout_typesets_the_sample() {
        let engine = Engine::new();
        for layout in deck_core::paper::presets() {
            let name = layout.name.clone();
            let mut paper = Paper { layout, ..Paper::sample(4) };
            paper.paragraph("See @eq:dispersion and @tab:speeds.");
            let pages = engine.typeset_paper(&paper).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(pages.errors.is_empty(), "{name}: {:?}", pages.errors);
            assert!(pages.pages.len() >= 2, "{name}: {} pages", pages.pages.len());
            for page in &pages.pages {
                let close = |a: f64, b: f64| (a - b).abs() < 0.01;
                assert!(close(page.width, paper.layout.width) && close(page.height, paper.layout.height), "{name}");
                assert_eq!(page.columns.len(), paper.layout.columns as usize, "{name}");
            }
            check_lines(&pages);
            let shown = printed(&engine, &paper);
            let last = pages.pages.len();
            match name.as_str() {
                "Technical report" => {
                    // The title and the section at the head of the pages after the first, the page of pages at the foot.
                    assert_eq!(shown.matches("Waves in a tank").count(), last, "{shown}");
                    assert!(
                        shown.contains(&format!("2 / {last}")) && shown.contains(&format!("{last} / {last}")),
                        "{shown}"
                    );
                }
                "JFM" => {
                    // Sections with a final dot, equations numbered within them, no page number at the foot.
                    assert!(shown.contains("1.Section 1") && shown.contains("1.1.Method"), "{shown}");
                    assert!(
                        shown.contains("(1.1)")
                            && shown.contains("(2.1)")
                            && shown.contains("See Equation (1.1) and Table 1."),
                        "{shown}"
                    );
                    assert_eq!(shown.matches("Waves in a tank").count(), last, "the title heads the pages: {shown}");
                }
                _ => {
                    assert!(shown.contains("1Section 1") && shown.contains("1.1Method"), "{name}: {shown}");
                    assert!(shown.contains("See Equation 1 and Table 1."), "{name}: {shown}");
                    assert_eq!(shown.matches("Waves in a tank").count(), 1, "{name}: no running head");
                }
            }
            assert!(engine.paper_pdf(&paper).unwrap().starts_with(b"%PDF-"), "{name}");
        }
        // The caption of a table is above it, or below when the layout says so.
        let mut paper = Paper::sample(1);
        let place = |paper: &Paper| {
            let shown = printed(&engine, paper);
            (shown.find("Table 1: Measured speeds.").unwrap(), shown.find("Depth (cm)").unwrap())
        };
        let (caption, table) = place(&paper);
        assert!(caption < table);
        paper.layout.table_caption_above = false;
        let (caption, table) = place(&paper);
        assert!(caption > table, "the layout puts the caption below");
    }

    /// The document of `examples/report`, from its Markdown: typeset with
    /// nothing to report, its references resolved, and typeset the same
    /// once written and read again.
    #[test]
    fn the_example_report_is_typeset_from_its_markdown() {
        let text = include_str!("../../../../examples/report/paper.md");
        let paper = deck_core::paper::markdown::from_markdown(text).unwrap();
        // With its folder: the drawing of the tank is a file there.
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/report");
        let engine = Engine::for_deck(&folder);
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        assert_eq!(pages.pages.len(), 2);
        assert_eq!(pages.blocks.len(), paper.blocks.len(), "every block has its place");
        check_lines(&pages);
        let shown = printed(&engine, &paper);
        for part in [
            "Waves in a tank",
            "Ada Lovelace",
            "May 2026",
            "Keywords: surface waves, dispersion",
            "1Introduction",
            "tied by Equation 1, discussed in Section 1.",
            "Table 1: Measured speeds.",
            "The speeds of Table 1 follow",
            "Acknowledgements",
        ] {
            assert!(shown.contains(part), "`{part}` is missing in: {shown}");
        }
        assert!(!shown.contains("4Acknowledgements"), "an unnumbered heading: {shown}");
        let again =
            deck_core::paper::markdown::from_markdown(&deck_core::paper::markdown::to_markdown(&paper)).unwrap();
        assert_eq!(engine.paper_source(&again), engine.paper_source(&paper));
    }

    /// From the section where the appendices start, the sections are
    /// lettered, a reference says Appendix, equations by section take
    /// the letter; the file keeps the mark.
    #[test]
    fn appendices_are_lettered() {
        let engine = Engine::new();
        let mut paper = Paper::sample(1);
        let heading = |text: &str, level, label: &str, appendix| BlockKind::Heading {
            level,
            runs: vec![Run::plain(text)],
            numbered: true,
            label: label.into(),
            appendix,
        };
        paper.push(heading("Derivation", 1, "sec:derivation", true));
        paper.push(heading("First step", 2, "", false));
        paper.push(BlockKind::Equation { source: "a = b".into(), numbered: true, label: "eq:step".into() });
        paper.push(heading("Data", 1, "sec:data", false));
        paper.paragraph("See @sec:derivation, @sec:data and @eq:step.");
        let shown = printed(&engine, &paper);
        for part in
            ["1Section 1", "ADerivation", "A.1First step", "BData", "See Appendix A, Appendix B and Equation 2."]
        {
            assert!(shown.contains(part), "`{part}` is missing in: {shown}");
        }
        let pages = engine.typeset_paper(&paper).unwrap();
        assert!(pages.errors.is_empty(), "{:?}", pages.errors);
        check_lines(&pages);

        paper.layout = deck_core::paper::presets().into_iter().find(|l| l.name == "JFM").unwrap();
        let shown = printed(&engine, &paper);
        for part in ["A.Derivation", "A.1.First step", "(A.1)", "B.Data", "and Equation (A.1)."] {
            assert!(shown.contains(part), "`{part}` is missing in: {shown}");
        }
        paper.meta.language = "fr".into();
        assert!(printed(&engine, &paper).contains("Annexe A"));

        let text = deck_core::paper::markdown::to_markdown(&paper);
        assert!(text.contains("# Derivation {#sec:derivation .appendix}"), "{text}");
        let again = deck_core::paper::markdown::from_markdown(&text).unwrap();
        assert_eq!(again.appendix_start(), paper.appendix_start());
        assert_eq!(engine.paper_source(&again), engine.paper_source(&paper));
    }

    #[test]
    fn the_pdf_of_a_document() {
        let paper = Paper::sample(2);
        let pdf = Engine::new().paper_pdf(&paper).unwrap();
        assert!(pdf.starts_with(b"%PDF-") && pdf.len() > 10_000, "{} bytes", pdf.len());
        assert!(Engine::new().paper_pdf(&Paper::default()).unwrap().starts_with(b"%PDF-"));
    }

    #[test]
    fn the_pages_of_a_pdf_are_drawn() {
        let engine = Engine::new();
        let paper = Paper::sample(3);
        let pages = engine.typeset_paper(&paper).unwrap();
        let drawn = engine.pdf_pages(engine.paper_pdf(&paper).unwrap()).unwrap();
        assert_eq!(drawn.len(), pages.pages.len());
        assert!(drawn.len() >= 2);
        for (page, original) in drawn.iter().zip(&pages.pages) {
            assert!((page.width - original.width).abs() < 0.5 && (page.height - original.height).abs() < 0.5);
            assert!(page.svg.len() > 1000 && !page.svg.starts_with("<svg"), "{}", &page.svg[..page.svg.len().min(200)]);
        }
        assert!(engine.pdf_pages(b"not a pdf".to_vec()).is_err());
    }

    #[test]
    fn only_the_pages_an_edit_changes_are_drawn_again() {
        let mut paper = Paper::sample(6);
        let engine = Engine::new();
        let before = engine.typeset_paper(&paper).unwrap();
        assert!(before.pages.len() >= 4 && before.pages.iter().all(|p| p.svg.is_some()));
        let known: Vec<String> = before.pages.iter().map(|p| p.hash.clone()).collect();
        let id = type_in_the_middle(&mut paper, 'x');
        let after = engine.typeset_paper_since(&paper, &known).unwrap();
        let page = after.block(id).unwrap().page;
        assert_eq!(after.pages.len(), before.pages.len());
        for (i, (a, b)) in after.pages.iter().zip(&before.pages).enumerate() {
            assert_eq!(a.hash == b.hash, i != page, "page {i}");
            assert_eq!(a.svg.is_some(), i == page, "page {i}");
        }
        assert_eq!(after.block(id).unwrap().chars, before.block(id).unwrap().chars + 1);
        // The same again: nothing to draw. Without `known`: everything.
        let known: Vec<String> = after.pages.iter().map(|p| p.hash.clone()).collect();
        assert!(engine.typeset_paper_since(&paper, &known).unwrap().pages.iter().all(|p| p.svg.is_none()));
        assert_eq!(engine.typeset_paper(&paper).unwrap().pages.iter().filter(|p| p.svg.is_some()).count(), known.len());
        // An engine that starts from the edited document draws the same.
        assert_eq!(Engine::new().typeset_paper(&paper).unwrap().blocks, after.blocks);
    }

    /// Changes one character of the paragraph in the middle of the document.
    fn type_in_the_middle(paper: &mut Paper, c: char) -> u64 {
        let paragraphs: Vec<usize> =
            (0..paper.blocks.len()).filter(|i| matches!(paper.blocks[*i].kind, BlockKind::Paragraph(_))).collect();
        let block = &mut paper.blocks[paragraphs[paragraphs.len() / 2]];
        if let BlockKind::Paragraph(p) = &mut block.kind {
            p.runs[0].text.insert(40, c);
        }
        block.id
    }

    /// Typesets `Paper::sample(sections)`, then again after each of a few
    /// keystrokes; prints the timings and returns the slowest retypeset.
    fn timings(sections: usize) -> std::time::Duration {
        let mut paper = Paper::sample(sections);
        let engine = Engine::new();
        let start = std::time::Instant::now();
        let (pages, t) = engine.typeset_paper_timed(&paper, &[]).unwrap();
        println!(
            "{sections} sections, {} pages, {} blocks: first typesetting {:?} (compile {:?}, geometry {:?}, svg {:?})",
            pages.pages.len(),
            pages.blocks.len(),
            start.elapsed(),
            t.compile,
            t.geometry,
            t.svg
        );
        let mut known: Vec<String> = pages.pages.iter().map(|p| p.hash.clone()).collect();
        let mut slowest = std::time::Duration::ZERO;
        for c in ['x', 'y', ' ', 'z', 'w'] {
            type_in_the_middle(&mut paper, c);
            let start = std::time::Instant::now();
            let (pages, t) = engine.typeset_paper_timed(&paper, &known).unwrap();
            let all = start.elapsed();
            let drawn = pages.pages.iter().filter(|p| p.svg.is_some()).count();
            println!(
                "  one character typed: {all:?} (compile {:?}, geometry {:?}, svg {:?} for {drawn} pages)",
                t.compile, t.geometry, t.svg
            );
            known = pages.pages.iter().map(|p| p.hash.clone()).collect();
            slowest = slowest.max(all);
        }
        slowest
    }

    #[test]
    fn typing_in_a_short_document_is_fast() {
        timings(4);
    }

    /// The main risk of the written documents: run with
    /// `cargo test --release -p deck-typst thirty_pages -- --ignored --nocapture`.
    #[test]
    #[ignore = "slow without optimizations"]
    fn typing_in_thirty_pages_is_fast() {
        let slowest = timings(45);
        if !cfg!(debug_assertions) {
            assert!(slowest < std::time::Duration::from_millis(150), "{slowest:?}");
        }
    }
}
