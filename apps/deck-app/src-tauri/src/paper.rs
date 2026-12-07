//! Written documents in the app: the open document, its typeset pages,
//! and the commands of its editor. A document is a folder with `paper.md`
//! (see `deck_core::paper`); the pages are typeset by Typst after every
//! edit, and their geometry places the caret.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use deck_core::paper::edit::{Found, Kind, Pos};
use deck_core::paper::{markdown, presets, Block, BlockKind, Layout, Meta, Paper, PAPER_FILE};
use deck_core::text::{StyleChange, StyleInfo};
use deck_core::{Paragraph, Run};
use deck_typst::paper::{BlockError, BlockGeometry, PaperPage, PaperPages, TextPosition};

use crate::state::{BibEntryInfo, BibInfo, BibType, NotationEdit, NotationEntry, NotationsData, NotationsInfo};
use deck_core::notations::NotationSet;

const UNDO_LIMIT: usize = 200;

type Shared<'a> = State<'a, Mutex<PaperState>>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Default)]
pub struct PaperState {
    paper: Option<Paper>,
    /// The name tracked changes are made under (the app's, as for comments).
    author: String,
    /// The document's file; in a working folder of the temporary
    /// directory until it is saved somewhere.
    file: PathBuf,
    /// The user chose where the document is.
    placed: bool,
    pub dirty: bool,
    engine: Option<deck_typst::Engine>,
    /// The pages as last typeset: what the caret moves on, and what the
    /// window has.
    pages: Option<PaperPages>,
    /// Why the document did not typeset, when it did not.
    error: String,
    /// Where the caret is, without a selection: the formula, the footnote
    /// or the `@name` around it is shown as its source.
    caret: Option<Pos>,
    undo: Vec<Paper>,
    redo: Vec<Paper>,
    last_edit: Option<String>,
    warnings: Vec<String>,
    /// What was last copied here: its plain text, as the clipboard has
    /// it, and its blocks. Pasting that text pastes the blocks.
    clip: Option<(String, Vec<BlockKind>)>,
    /// What the import that made the document reported, until the window
    /// has shown it.
    imported: Option<ImportReport>,
    /// The dictionary of the document's language and the user's words:
    /// kept from one document to the next.
    spelling: Spelling,
    /// A recovery copy of the document newer than its file, offered back
    /// until the user answers (no copy is written meanwhile).
    offered: Option<crate::recovery::Recovery>,
}

/// Spell checking: the dictionary of a language, loaded when a document
/// in that language is shown, with the words the user added
/// (`words.txt` of the app's settings folder) and those ignored until the
/// app closes. Dictionaries the user adds are in `dictionaries/` there.
#[derive(Default)]
pub struct Spelling {
    /// The app's settings folder; none in tests.
    config: Option<PathBuf>,
    /// The language the checker is for (loaded or not).
    language: Option<String>,
    checker: Option<deck_spell::Checker>,
    ignored: Vec<String>,
}

impl Spelling {
    fn words_file(&self) -> Option<PathBuf> {
        self.config.as_ref().map(|c| c.join("words.txt"))
    }

    fn dictionaries(&self) -> Option<PathBuf> {
        self.config.as_ref().map(|c| c.join("dictionaries"))
    }

    /// The checker of `language`, loaded the first time it is asked for.
    fn checker(&mut self, language: &str) -> Option<&deck_spell::Checker> {
        let language = if language.trim().is_empty() { "en" } else { language.trim() };
        if self.language.as_deref() != Some(language) {
            let dirs: Vec<PathBuf> = self.dictionaries().into_iter().collect();
            self.checker = deck_spell::Checker::load(language, &dirs);
            let words = self.words_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
            if let Some(checker) = self.checker.as_mut() {
                checker.add_words(words.lines());
                checker.add_words(self.ignored.iter().map(String::as_str));
            }
            self.language = Some(language.to_string());
        }
        self.checker.as_ref()
    }

    /// Adds a word to the user's words (`save`) or ignores it until the
    /// app closes.
    fn accept(&mut self, word: &str, save: bool) -> Result<(), String> {
        let word = word.trim();
        if word.is_empty() {
            return Ok(());
        }
        if save {
            let file = self.words_file().ok_or("there is no settings folder for the words")?;
            if let Some(dir) = file.parent() {
                std::fs::create_dir_all(dir).map_err(err)?;
            }
            let mut words = std::fs::read_to_string(&file).unwrap_or_default();
            if !words.lines().any(|w| w == word) {
                if !words.is_empty() && !words.ends_with('\n') {
                    words.push('\n');
                }
                words.push_str(word);
                words.push('\n');
                std::fs::write(&file, words).map_err(err)?;
            }
        } else {
            self.ignored.push(word.to_string());
        }
        if let Some(checker) = self.checker.as_mut() {
            checker.add_words([word]);
        }
        Ok(())
    }

    /// Copies a dictionary (its `.dic` file and the `.aff` beside it) into
    /// the user's dictionaries; the checker is loaded again.
    fn add_dictionary(&mut self, dic: &Path) -> Result<String, String> {
        let dic = if dic.extension().is_some_and(|e| e.eq_ignore_ascii_case("aff")) {
            dic.with_extension("dic")
        } else {
            dic.to_path_buf()
        };
        let aff = dic.with_extension("aff");
        if !dic.is_file() || !aff.is_file() {
            return Err("a dictionary is two files side by side, name.dic and name.aff: both are needed".into());
        }
        let text = |p: &Path| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(err);
        deck_spell::Checker::new(&text(&aff)?, &text(&dic)?, "")
            .map_err(|e| format!("this dictionary cannot be read: {e}"))?;
        let dir = self.dictionaries().ok_or("there is no settings folder for dictionaries")?;
        std::fs::create_dir_all(&dir).map_err(err)?;
        let name = dic.file_name().ok_or("no file name")?;
        std::fs::copy(&dic, dir.join(name)).map_err(err)?;
        std::fs::copy(&aff, dir.join(name).with_extension("aff")).map_err(err)?;
        self.language = None;
        Ok(dic.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default())
    }
}

/// What reading a LaTeX or Word document gave: where it was, the folder
/// of the document made of it, what it was, and what is to check.
#[derive(Debug, Clone, Serialize)]
pub struct ImportReport {
    pub source: String,
    /// `latex`, `word` or `markdown`.
    pub kind: &'static str,
    pub folder: String,
    pub warnings: Vec<String>,
}

/// A block of formatted text pasted from another program, read from the
/// clipboard's HTML by the window.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Pasted {
    Paragraph {
        runs: Vec<PastedRun>,
    },
    Heading {
        level: u8,
        runs: Vec<PastedRun>,
    },
    ListItem {
        #[serde(default)]
        level: u8,
        #[serde(default)]
        ordered: bool,
        runs: Vec<PastedRun>,
    },
    Table {
        rows: Vec<Vec<String>>,
        #[serde(default)]
        header: bool,
    },
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PastedRun {
    text: String,
    #[serde(default)]
    bold: bool,
    #[serde(default)]
    italic: bool,
    #[serde(default)]
    underline: bool,
    #[serde(default)]
    strike: bool,
    #[serde(default)]
    script: deck_core::model::Script,
    #[serde(default)]
    smallcaps: bool,
    #[serde(default)]
    highlight: bool,
}

impl Pasted {
    fn into_kind(self) -> BlockKind {
        let runs = |runs: Vec<PastedRun>| -> Vec<Run> {
            runs.into_iter()
                .filter(|r| !r.text.is_empty())
                .map(|r| Run {
                    bold: r.bold,
                    italic: r.italic,
                    underline: r.underline,
                    strike: r.strike,
                    script: r.script,
                    smallcaps: r.smallcaps,
                    highlight: r.highlight,
                    ..Run::plain(r.text)
                })
                .collect()
        };
        match self {
            Pasted::Paragraph { runs: r } => BlockKind::Paragraph(Paragraph { runs: runs(r), ..Default::default() }),
            Pasted::Heading { level, runs: r } => {
                // A heading's own weight is not a style of its text.
                let plain = runs(r).into_iter().map(|r| Run { bold: false, ..r }).collect();
                BlockKind::Heading {
                    level: level.clamp(1, 3),
                    runs: plain,
                    numbered: true,
                    label: String::new(),
                    appendix: false,
                }
            }
            Pasted::ListItem { level, ordered, runs: r } => {
                BlockKind::ListItem { level: level.min(5), ordered, runs: runs(r), start: None }
            }
            Pasted::Table { rows, header } => {
                let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let rows = rows
                    .into_iter()
                    .map(|row| {
                        let mut cells: Vec<Vec<Run>> = row.into_iter().map(|t| vec![Run::plain(t)]).collect();
                        cells.resize(columns, vec![Run::plain("")]);
                        cells
                    })
                    .collect();
                BlockKind::Table {
                    rows,
                    header,
                    align: vec![],
                    caption: vec![],
                    label: String::new(),
                    spans: vec![],
                    widths: vec![],
                    landscape: false,
                    wide: false,
                }
            }
        }
    }
}

/// What a copy puts on the clipboard.
#[derive(Debug, Clone, Serialize)]
pub struct Copied {
    text: String,
    html: String,
}

/// Text as the clipboard may give it back: line ends and the last line
/// break do not tell two texts apart.
fn clipboard_form(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n").trim_end_matches('\n').to_string()
}

/// What the window shows of a block besides its drawing.
#[derive(Debug, Clone, Serialize, Default)]
pub struct BlockInfo {
    id: u64,
    /// `heading`, `paragraph`, `list_item`, `theorem`, `equation`, `figure`, `table`, `code`, `raw`.
    kind: &'static str,
    /// The caret moves in its text on the page.
    text: bool,
    level: u8,
    ordered: bool,
    /// A numbered item's own number, when the list starts again there.
    start: Option<u32>,
    numbered: bool,
    /// The appendices start at this section.
    appendix: bool,
    label: String,
    /// The source of an equation, of raw Typst or of a listing.
    source: String,
    /// The language of a listing (`python`); empty for plain text.
    language: String,
    /// A theorem-like block's kind (`lemma`) and name (`Stokes`).
    theorem: String,
    /// The paragraph style of a styled paragraph (`note`).
    style: String,
    name: String,
    /// What the LaTeX export writes for raw markup.
    latex: String,
    /// A figure's file and width (a fraction of the text width, 0 for the layout's).
    src: String,
    width: f64,
    /// What a figure's picture shows, for those who cannot see it.
    alt: String,
    /// Points cut off a figure's picture (left, bottom, right, top); empty for none.
    crop: Vec<f64>,
    /// A figure or a table on a page of its own turned sideways.
    landscape: bool,
    /// A figure or a table across the columns of a two-column page.
    wide: bool,
    /// A figure's panels, side by side, when it has some.
    panels: Vec<PanelInfo>,
    /// A table's cells, whether its first row is a header, how its columns are aligned.
    rows: Vec<Vec<String>>,
    header: bool,
    align: Vec<deck_core::model::Align>,
    /// A table's merged cells.
    spans: Vec<deck_core::paper::Span>,
    /// The widths of a table's columns (fractions of the text's width, 0 for as wide as their text).
    widths: Vec<f32>,
    /// The caption of a figure or a table.
    caption: String,
    /// Where it is on the pages; `None` when unchanged since the last view.
    geometry: Option<BlockGeometry>,
}

/// A panel of a figure: its file, its caption, its label.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PanelInfo {
    src: String,
    caption: String,
    label: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutlineItem {
    id: u64,
    level: u8,
    text: String,
    page: usize,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct PaperView {
    open: bool,
    /// The document's name (its folder's), and where it is ("" until saved).
    name: String,
    path: String,
    dirty: bool,
    can_undo: bool,
    can_redo: bool,
    /// The pages; a page the window has comes without its drawing.
    pages: Vec<PaperPage>,
    blocks: Vec<BlockInfo>,
    errors: Vec<BlockError>,
    /// Why nothing could be typeset (the pages are the last good ones).
    error: String,
    outline: Vec<OutlineItem>,
    meta: Meta,
    layout: Layout,
    presets: Vec<String>,
    /// The document's Typst definitions, and the paragraph styles they define.
    definitions: String,
    paragraph_styles: Vec<String>,
    /// What `@` can refer to: the labels of the blocks, the keys of the bibliography.
    labels: Vec<String>,
    keys: Vec<String>,
    /// The bibliography's file and citation style, and the styles there are.
    bibliography: Option<deck_core::cite::Bibliography>,
    /// Typst's, then the CSL files of the folder's `typst/` (by title).
    styles: Vec<(String, String)>,
    words: usize,
    /// The tracked changes of the text (side by side, one).
    changes: usize,
    warnings: Vec<String>,
    /// The Typst files of `typst/` a template may be, and why the
    /// layout's template could not be applied.
    typst_files: Vec<String>,
    template_error: Option<String>,
    /// The words the dictionary does not know, and the dictionary of the
    /// document's language (`bundled`, or its file); `None` when there is
    /// none for that language.
    misspelled: Vec<Found>,
    dictionary: Option<String>,
    /// When the recovery copy offered was written (seconds since 1970).
    recovery: Option<u64>,
    /// The comments, each with where its passage is (`None`: its words
    /// changed).
    comments: Vec<CommentInfo>,
    /// Where the caret goes after an edit, and the other end of the
    /// selection when it keeps one.
    caret: Option<Pos>,
    anchor: Option<Pos>,
    /// The block to select after an edit (a new equation, a figure).
    select: Option<u64>,
}

/// A comment and where its passage is now.
#[derive(Debug, Clone, Serialize)]
pub struct CommentInfo {
    #[serde(flatten)]
    comment: deck_core::paper::Comment,
    place: Option<Found>,
}

/// After an edit: the caret, the other end of the selection, the block to select.
pub type After = (Option<Pos>, Option<Pos>, Option<u64>);

/// One edit of the document.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Op {
    /// Typing or pasting over the selection (`from` = `to` for none); an
    /// empty text deletes it.
    Type {
        from: Pos,
        to: Pos,
        text: String,
    },
    Enter {
        from: Pos,
        to: Pos,
    },
    /// A numbered list item's own number (the list starts again there),
    /// or none: it follows the item before.
    ListStart {
        block: u64,
        #[serde(default)]
        start: Option<u32>,
    },
    /// A figure or a table on a page of its own turned sideways, or not.
    Landscape {
        block: u64,
        on: bool,
    },
    /// A figure or a table across the columns of a two-column page, or not.
    Wide {
        block: u64,
        on: bool,
    },
    /// Ctrl+Enter: a page break, the selection replaced.
    PageBreak {
        from: Pos,
        to: Pos,
    },
    /// Tab in a cell of a table: to the next cell, or the one before.
    Cell {
        at: Pos,
        back: bool,
    },
    Backspace {
        at: Pos,
    },
    DeleteForward {
        at: Pos,
    },
    Kind {
        blocks: Vec<u64>,
        kind: Kind,
    },
    Indent {
        blocks: Vec<u64>,
        deeper: bool,
    },
    Style {
        from: Pos,
        to: Pos,
        change: StyleChange,
    },
    /// A new block after `after`: `paragraph`, `equation`, `table`, `code`, `raw`,
    /// or `figure` with the picture's `path`.
    Insert {
        after: Option<u64>,
        what: String,
        path: Option<String>,
    },
    Remove {
        block: u64,
    },
    Move {
        block: u64,
        up: bool,
    },
    /// The section heading `block` starts, with its subsections: before
    /// block `before` (`None`: at the end), or a step past its sibling
    /// section (`step`: −1 up, +1 down), or its headings a level up or
    /// down (`level`: −1, +1).
    Section {
        block: u64,
        #[serde(default)]
        before: Option<u64>,
        #[serde(default)]
        step: i8,
        #[serde(default)]
        level: i8,
    },
    /// Edits are recorded as tracked changes from now on, or not.
    Track {
        on: bool,
    },
    /// Accepts or rejects the tracked changes from `from` to `to` (a caret:
    /// the change at it), or all of them.
    Changes {
        #[serde(default)]
        from: Option<Pos>,
        #[serde(default)]
        to: Option<Pos>,
        accept: bool,
    },
    Label {
        block: u64,
        label: String,
    },
    Numbered {
        block: u64,
        on: bool,
    },
    /// The appendices start at this section, or there are none.
    Appendix {
        block: u64,
        on: bool,
    },
    /// A theorem's name (`Stokes`).
    TheoremName {
        block: u64,
        name: String,
    },
    /// The source of an equation, of raw markup (and its LaTeX) or of a
    /// listing (and its language).
    Source {
        block: u64,
        typst: String,
        latex: Option<String>,
        language: Option<String>,
    },
    Figure {
        block: u64,
        path: Option<String>,
        width: Option<f64>,
        #[serde(default)]
        alt: Option<String>,
        /// Points cut off the picture's left, bottom, right and top edges;
        /// empty for none.
        #[serde(default)]
        crop: Option<Vec<f64>>,
    },
    /// A panel of a figure: a picture added (`index` none, `path` given),
    /// or a panel's picture, caption or label changed, the panel moved or
    /// removed.
    Panel {
        block: u64,
        #[serde(default)]
        index: Option<usize>,
        #[serde(default)]
        path: Option<String>,
        #[serde(default)]
        caption: Option<String>,
        #[serde(default)]
        label: Option<String>,
        /// -1 to the left, 1 to the right.
        #[serde(default)]
        shift: i8,
        #[serde(default)]
        remove: bool,
    },
    Table {
        block: u64,
        rows: Vec<Vec<String>>,
        header: bool,
        /// How each column is aligned; unchanged when not given.
        #[serde(default)]
        align: Option<Vec<deck_core::model::Align>>,
        /// The width of each column; unchanged when not given.
        #[serde(default)]
        widths: Option<Vec<f32>>,
    },
    /// Merges the cells of a table (`span`), or splits the merge that
    /// holds its first cell (`split`).
    Merge {
        block: u64,
        span: deck_core::paper::Span,
        #[serde(default)]
        split: bool,
    },
    /// Inserts an empty row of a table at index `at` (a column, for
    /// `column`), or removes that row (`remove`).
    Line {
        block: u64,
        at: usize,
        #[serde(default)]
        column: bool,
        #[serde(default)]
        remove: bool,
    },
    Caption {
        block: u64,
        text: String,
    },
    Meta {
        meta: Meta,
    },
    Layout {
        layout: Layout,
    },
    /// The document's Typst definitions (its `#let`s): the functions of
    /// formulas, the paragraph styles.
    Definitions {
        typst: String,
    },
    /// Pastes over the selection (`from` = `to` for none), or after the
    /// block `after`. The text of the last copy made here pastes what was
    /// copied, as it was; else `blocks`, the formatted text read from the
    /// clipboard's HTML; else the text. `plain` pastes the text only.
    Paste {
        from: Pos,
        to: Pos,
        #[serde(default)]
        after: Option<u64>,
        text: String,
        #[serde(default)]
        blocks: Vec<Pasted>,
        #[serde(default)]
        plain: bool,
    },
    /// Replaces the occurrences of a text: the one at `only`, or all.
    Replace {
        query: String,
        with: String,
        #[serde(default)]
        case: bool,
        #[serde(default)]
        only: Option<Found>,
    },
    Preset {
        name: String,
    },
    /// A comment on the passage from `from` to `to` (in one block; the
    /// word at `from` when they are the same place). `date` is ISO 8601.
    Comment {
        from: Pos,
        to: Pos,
        text: String,
        #[serde(default)]
        author: String,
        #[serde(default)]
        date: String,
    },
    CommentEdit {
        index: usize,
        text: String,
    },
    CommentReply {
        index: usize,
        text: String,
        #[serde(default)]
        author: String,
        #[serde(default)]
        date: String,
    },
    CommentResolve {
        index: usize,
        resolved: bool,
    },
    CommentRemove {
        index: usize,
    },
}

fn kind_name(kind: &BlockKind) -> &'static str {
    match kind {
        BlockKind::Heading { .. } => "heading",
        BlockKind::Paragraph(_) => "paragraph",
        BlockKind::ListItem { .. } => "list_item",
        BlockKind::Equation { .. } => "equation",
        BlockKind::Figure { .. } => "figure",
        BlockKind::Table { .. } => "table",
        BlockKind::Code { .. } => "code",
        BlockKind::Theorem { .. } => "theorem",
        BlockKind::Quote { .. } => "quote",
        BlockKind::Styled { .. } => "styled",
        BlockKind::Raw { .. } => "raw",
    }
}

fn is_text(kind: &BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Heading { .. }
            | BlockKind::Paragraph(_)
            | BlockKind::ListItem { .. }
            | BlockKind::Theorem { .. }
            | BlockKind::Quote { .. }
            | BlockKind::Styled { .. }
    )
}

fn runs_text(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

fn info(block: &Block) -> BlockInfo {
    let mut out = BlockInfo {
        id: block.id,
        kind: kind_name(&block.kind),
        text: is_text(&block.kind),
        label: block.label().to_string(),
        landscape: block.landscape(),
        wide: block.wide(),
        ..Default::default()
    };
    match &block.kind {
        BlockKind::Heading { level, numbered, appendix, .. } => {
            (out.level, out.numbered, out.appendix) = (*level, *numbered, *appendix)
        }
        BlockKind::ListItem { level, ordered, start, .. } => {
            (out.level, out.ordered, out.start) = (*level, *ordered, *start)
        }
        BlockKind::Paragraph(_) | BlockKind::Quote { .. } => {}
        BlockKind::Styled { style, .. } => out.style = style.clone(),
        BlockKind::Theorem { kind, name, .. } => (out.theorem, out.name) = (kind.clone(), name.clone()),
        BlockKind::Equation { source, numbered, .. } => (out.source, out.numbered) = (source.clone(), *numbered),
        BlockKind::Figure { src, caption, width, panels, alt, crop, .. } => {
            (out.src, out.caption, out.width) = (src.clone(), runs_text(caption), width.unwrap_or(0.0));
            out.alt = alt.clone();
            out.crop = crop.map(Vec::from).unwrap_or_default();
            out.panels = panels
                .iter()
                .map(|p| PanelInfo { src: p.src.clone(), caption: runs_text(&p.caption), label: p.label.clone() })
                .collect();
        }
        BlockKind::Table { rows, header, align, spans, widths, caption, .. } => {
            (out.align, out.spans, out.widths) = (align.clone(), spans.clone(), widths.clone());
            out.rows = rows.iter().map(|r| r.iter().map(|c| runs_text(c)).collect()).collect();
            (out.header, out.caption) = (*header, runs_text(caption));
        }
        BlockKind::Code { source, language, caption, .. } => {
            (out.source, out.language, out.caption) = (source.clone(), language.clone(), runs_text(caption))
        }
        BlockKind::Raw { typst, latex } => (out.source, out.latex) = (typst.clone(), latex.clone()),
    }
    out
}

/// A name for a file copied into the document's folder that no file there has.
fn free_name(dir: &Path, name: &str) -> String {
    let path = Path::new(name);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "figure".into());
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let stem: String =
        stem.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    (0..)
        .map(|n| if n == 0 { format!("{stem}{ext}") } else { format!("{stem}-{n}{ext}") })
        .find(|n| !dir.join(n).exists())
        .unwrap_or_default()
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn word_bounds(text: &str, offset: usize) -> (usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';
    let at = offset.min(chars.len());
    // On a word: the word; else the one character under the caret.
    let on = chars.get(at).copied().or_else(|| at.checked_sub(1).and_then(|i| chars.get(i).copied()));
    let Some(on) = on else { return (0, 0) };
    let class = |c: char| {
        if word(c) {
            0
        } else if c.is_whitespace() {
            1
        } else {
            2
        }
    };
    let (mut a, mut b) = (at.min(chars.len().saturating_sub(1)), at.min(chars.len().saturating_sub(1)));
    let k = class(if at < chars.len() { on } else { chars[chars.len() - 1] });
    while a > 0 && class(chars[a - 1]) == k {
        a -= 1;
    }
    while b < chars.len() && class(chars[b]) == k {
        b += 1;
    }
    (a, b)
}

impl PaperState {
    pub fn copy(&mut self, from: Option<Pos>, to: Option<Pos>, block: Option<u64>) -> Result<Copied, String> {
        let paper = self.paper.as_ref().ok_or("no document is open")?;
        let blocks = match (block, from, to) {
            (Some(id), ..) => paper.block(id).map(|b| vec![b.kind.clone()]).unwrap_or_default(),
            (None, Some(from), Some(to)) => paper.fragment(from, to),
            _ => vec![],
        };
        if blocks.is_empty() {
            return Err("nothing is selected".into());
        }
        let copied = Copied {
            text: deck_core::paper::clip::fragment_text(&blocks),
            html: deck_core::paper::clip::fragment_html(&blocks),
        };
        self.clip = Some((copied.text.clone(), blocks));
        Ok(copied)
    }

    /// The word count of the document, and of a selection when there is one.
    pub fn count(&self, from: Option<Pos>, to: Option<Pos>) -> Result<WordCount, String> {
        let paper = self.paper.as_ref().ok_or("no document is open")?;
        let selection = match (from, to) {
            (Some(from), Some(to)) if from != to => {
                let blocks = paper.fragment(from, to);
                let part = Paper {
                    blocks: blocks.into_iter().enumerate().map(|(i, kind)| Block { id: i as u64, kind }).collect(),
                    ..Paper::default()
                };
                let c = part.count();
                let mut tally = c.text;
                tally += c.captions_and_tables;
                tally += c.footnotes;
                Some(tally)
            }
            _ => None,
        };
        Ok(WordCount { count: paper.count(), selection })
    }

    fn dir(&self) -> PathBuf {
        self.file.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    fn paper(&mut self) -> Result<&mut Paper, String> {
        self.paper.as_mut().ok_or_else(|| "no document is open".to_string())
    }

    /// The engine of the document's folder, with its notation module.
    fn reload_engine(&mut self) {
        let dir = self.dir();
        let notations = self.paper.as_ref().and_then(|p| match deck_convert::paper_latex::read_notations(p, &dir) {
            Ok(found) => found.map(|(set, language)| set.to_typst_files(&language)),
            Err(e) => {
                self.warnings.push(format!("notations: {e}"));
                None
            }
        });
        self.engine = Some(deck_typst::Engine::for_deck_with(&dir, notations));
    }

    fn load(&mut self, paper: Paper, file: PathBuf, placed: bool) {
        let spelling = std::mem::take(&mut self.spelling);
        *self = PaperState { paper: Some(paper), file, placed, spelling, ..Default::default() };
        self.reload_engine();
    }

    /// The app's settings folder, where recovery copies are kept.
    fn config(&self) -> Option<&Path> {
        self.spelling.config.as_deref()
    }

    /// Keeps a recovery copy of the document while it has changes not
    /// saved; deletes it when it has none.
    pub fn autosave(&mut self) -> Result<(), String> {
        let (Some(config), Some(paper)) = (self.config(), self.paper.as_ref()) else { return Ok(()) };
        if self.offered.is_some() {
            return Ok(());
        }
        if self.dirty {
            let text = markdown::to_markdown(paper);
            crate::recovery::write(config, &self.file, self.placed, &paper.meta.title, &text).map_err(err)?;
        } else {
            crate::recovery::remove(config, &self.file);
        }
        Ok(())
    }

    /// Takes the recovery copy offered in place of the document as it was
    /// read (an undo goes back to that).
    pub fn restore(&mut self) -> Result<(), String> {
        let offered = self.offered.take().ok_or("no recovery copy is offered")?;
        let config = self.config().ok_or("no settings folder")?.to_path_buf();
        let (_, text) = crate::recovery::read(&config, &offered.key).ok_or("the recovery copy is gone")?;
        let recovered = markdown::from_markdown(&text).map_err(|e| format!("the recovery copy: {e}"))?;
        self.checkpoint("restore", false);
        self.paper = Some(recovered);
        self.last_edit = None;
        self.reload_engine();
        Ok(())
    }

    /// Declines the recovery copy offered: it is deleted.
    pub fn discard_recovery(&mut self) {
        if let (Some(offered), Some(config)) = (self.offered.take(), self.config()) {
            crate::recovery::forget(config, &offered.key);
        }
    }

    /// The recovery copies of documents other than the one open.
    pub fn recoveries(&self) -> Vec<crate::recovery::Recovery> {
        let Some(config) = self.config() else { return vec![] };
        let open = self.paper.is_some().then(|| crate::recovery::key(&self.file));
        crate::recovery::list(config).into_iter().filter(|r| Some(&r.key) != open.as_ref()).collect()
    }

    /// Opens the document of a recovery copy with the copy's text: in its
    /// folder when that is still there, else in a new working folder.
    pub fn recover(&mut self, key: &str) -> Result<(), String> {
        let config = self.config().ok_or("no settings folder")?.to_path_buf();
        let (recovery, text) = crate::recovery::read(&config, key).ok_or("the recovery copy is gone")?;
        let paper = markdown::from_markdown(&text).map_err(|e| format!("the recovery copy: {e}"))?;
        let file = PathBuf::from(&recovery.file);
        if file.parent().is_some_and(Path::is_dir) {
            self.load(paper, file, recovery.placed);
        } else {
            self.new_document()?;
            self.paper = Some(paper);
            self.reload_engine();
            crate::recovery::forget(&config, key);
        }
        self.dirty = true;
        self.autosave()
    }

    /// Deletes a recovery copy without opening it.
    pub fn forget_recovery(&self, key: &str) {
        if let Some(config) = self.config() {
            crate::recovery::forget(config, key);
        }
    }

    /// A new document in a working folder, with a title and a first paragraph.
    pub fn new_document(&mut self) -> Result<(), String> {
        let nanos =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("decker-paper-{}-{nanos}", std::process::id())).join("Untitled");
        std::fs::create_dir_all(&dir).map_err(err)?;
        let mut paper = Paper::default();
        paper.meta.title = "Untitled".into();
        paper.heading(1, "Introduction");
        paper.paragraph("");
        self.load(paper, dir.join(PAPER_FILE), false);
        Ok(())
    }

    /// Opens a document: its folder, or its Markdown file.
    pub fn open(&mut self, path: &Path) -> Result<(), String> {
        let file = if path.is_dir() { path.join(PAPER_FILE) } else { path.to_path_buf() };
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let paper = markdown::from_markdown(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        self.load(paper, file, true);
        self.offer_recovery();
        Ok(())
    }

    /// Changes lost when decker stopped: offered back when their copy is
    /// newer than the file.
    fn offer_recovery(&mut self) {
        let Some(config) = self.config() else { return };
        if !self.placed || self.paper.is_none() || self.dirty {
            return;
        }
        match crate::recovery::find(config, &self.file) {
            Some(r) if r.time >= crate::recovery::modified(&self.file) => self.offered = Some(r),
            Some(r) => crate::recovery::forget(config, &r.key),
            None => {}
        }
    }

    /// Saves the document, to a new folder when `to` is given (the files
    /// of the folder it was in go with it).
    pub fn save(&mut self, to: Option<&Path>) -> Result<String, String> {
        let before = self.file.clone();
        if let Some(to) = to {
            let old = self.dir();
            let file = if to.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) {
                to.to_path_buf()
            } else {
                to.join(PAPER_FILE)
            };
            let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
            if dir != old {
                std::fs::create_dir_all(&dir).map_err(err)?;
                for entry in std::fs::read_dir(&old).into_iter().flatten().flatten() {
                    let target = dir.join(entry.file_name());
                    let copied = if entry.path().is_dir() {
                        copy_dir(&entry.path(), &target)
                    } else if entry.path() == self.file {
                        Ok(())
                    } else {
                        std::fs::copy(entry.path(), target).map(|_| ())
                    };
                    copied.map_err(|e| format!("{}: {e}", entry.path().display()))?;
                }
            }
            self.file = file;
            self.placed = true;
            self.reload_engine();
        } else if !self.placed {
            return Err("the document has no place yet: Save as".into());
        }
        let text = markdown::to_markdown(self.paper.as_ref().ok_or("no document is open")?);
        std::fs::write(&self.file, text).map_err(|e| format!("{}: {e}", self.file.display()))?;
        self.dirty = false;
        self.last_edit = None;
        // Saved: no copy to recover, and none of the text as it was read.
        self.offered = None;
        if let Some(config) = self.config() {
            crate::recovery::remove(config, &before);
            crate::recovery::remove(config, &self.file);
        }
        Ok(self.file.display().to_string())
    }

    /// Closes the document, its changes discarded: so is its recovery copy.
    pub fn close(&mut self) {
        if let (Some(config), true) = (self.config(), self.paper.is_some()) {
            crate::recovery::remove(config, &self.file);
        }
        let spelling = std::mem::take(&mut self.spelling);
        *self = PaperState { spelling, ..PaperState::default() };
    }

    fn checkpoint(&mut self, kind: &str, merge: bool) {
        self.dirty = true;
        let Some(paper) = self.paper.as_ref() else { return };
        if merge && self.last_edit.as_deref() == Some(kind) {
            return;
        }
        self.undo.push(paper.clone());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.last_edit = Some(kind.to_string());
    }

    pub fn undo(&mut self, redo: bool) -> Result<(), String> {
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let snap = from.pop().ok_or(if redo { "nothing to redo" } else { "nothing to undo" })?;
        let current = self.paper.replace(snap).ok_or("no document is open")?;
        let reload = current.notations != self.paper.as_ref().and_then(|p| p.notations.clone());
        to.push(current);
        self.dirty = true;
        self.last_edit = None;
        if reload {
            self.reload_engine();
        }
        Ok(())
    }

    /// Copies a picture into the folder's `assets/`; its path in the folder.
    fn adopt(&self, path: &str) -> Result<String, String> {
        let source = Path::new(path);
        let dir = self.dir();
        // A file of the folder already: as it is.
        if let Ok(inside) = source.strip_prefix(&dir) {
            return Ok(inside.to_string_lossy().replace('\\', "/"));
        }
        let assets = dir.join("assets");
        std::fs::create_dir_all(&assets).map_err(err)?;
        let name =
            free_name(&assets, &source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        std::fs::copy(source, assets.join(&name)).map_err(|e| format!("{path}: {e}"))?;
        Ok(format!("assets/{name}"))
    }

    /// A new, empty drawing in the document's `figures/` folder; its path
    /// in the folder.
    fn new_drawing(&self) -> Result<String, String> {
        let figures = self.dir().join("figures");
        std::fs::create_dir_all(&figures).map_err(err)?;
        let name = (1..)
            .map(|n| format!("drawing-{n}{}", deck_core::paper::drawing::DRAWING_EXTENSION))
            .find(|name| !figures.join(name).exists())
            .unwrap_or_default();
        let drawing = deck_core::paper::drawing::Drawing::default();
        std::fs::write(figures.join(&name), drawing.to_json()).map_err(err)?;
        Ok(format!("figures/{name}"))
    }

    /// The drawing a figure shows, as a deck of one slide to edit: its
    /// file, the deck and the document's folder.
    pub fn drawing(&self, block: u64) -> Result<(PathBuf, deck_core::Deck, PathBuf), String> {
        let paper = self.paper.as_ref().ok_or("no document is open")?;
        let src = match paper.block(block).map(|b| &b.kind) {
            Some(BlockKind::Figure { src, .. }) if deck_core::paper::drawing::is_drawing(src) => src,
            _ => return Err("this figure is not a drawing".into()),
        };
        let relative = Path::new(src);
        if !relative.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
            return Err("the drawing is not in the document's folder".into());
        }
        let file = self.dir().join(relative);
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let drawing = deck_core::paper::drawing::Drawing::from_json(&text).map_err(|e| format!("{src}: {e}"))?;
        let mut deck = drawing.to_deck(Some(paper));
        deck.title = relative.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Ok((file, deck, self.dir()))
    }

    /// Applies an edit; returns the caret, the selection's other end and
    /// the block to select.
    pub fn apply(&mut self, op: Op) -> Result<After, String> {
        self.paper()?;
        let typing = matches!(&op, Op::Type { from, to, text } if from == to && !text.contains('\n') && text.chars().count() == 1);
        let label = match &op {
            Op::Type { from, .. } if typing => format!("type-{}", from.block),
            Op::Backspace { at } | Op::DeleteForward { at } => format!("erase-{}", at.block),
            Op::Source { block, .. } => format!("source-{block}"),
            Op::Caption { block, .. } => format!("caption-{block}"),
            Op::Label { block, .. } => format!("label-{block}"),
            Op::Table { block, .. } | Op::Merge { block, .. } | Op::Line { block, .. } => format!("table-{block}"),
            Op::Figure { block, path: None, .. } => format!("width-{block}"),
            Op::Panel { block, index: Some(k), caption: Some(_), .. } => format!("panel-{block}-{k}"),
            Op::Meta { .. } => "meta".to_string(),
            Op::Layout { .. } => "layout".to_string(),
            Op::Definitions { .. } => "definitions".to_string(),
            _ => String::new(),
        };
        // A word typed is one step to undo: a space starts another.
        let merge = !label.is_empty() && !matches!(&op, Op::Type { text, .. } if text == " ");
        // Files are copied before the document changes.
        let adopted = match &op {
            Op::Insert { what, .. } if what == "drawing" => Some(self.new_drawing()?),
            Op::Insert { path: Some(path), .. }
            | Op::Figure { path: Some(path), .. }
            | Op::Panel { path: Some(path), .. } => Some(self.adopt(path)?),
            _ => None,
        };
        if let Op::Cell { at, back } = &op {
            // To a cell that is there: the caret moves, nothing is edited.
            let mut probe = self.paper()?.clone();
            let to = probe.next_cell(*at, *back);
            if probe.blocks.len() == self.paper()?.blocks.len()
                && probe.len_of(at.block) == self.paper()?.len_of(at.block)
            {
                return Ok((Some(to), None, None));
            }
        }
        self.checkpoint(&label, merge);
        if label.is_empty() {
            self.last_edit = None;
        }
        let clip = self.clip.clone();
        let author = self.author.clone();
        let paper = self.paper()?;
        // Edits are tracked changes: deleted text stays, struck.
        let track = paper.meta.track_changes;
        let places: Vec<Option<Found>> = paper.comments.iter().map(|c| paper.comment_place(c)).collect();
        let mut out = (None, None, None);
        match op {
            Op::Type { from, to, text }
                if track && paper.tracked_piece(from).is_some() && paper.tracked_piece(to).is_some() =>
            {
                // Typed over a selection: after the deleted text, as Word does.
                let (start, end) = if from == to { (from, from) } else { paper.delete_tracked(from, to, &author) };
                out.0 = Some(if text.is_empty() { start } else { paper.insert_tracked(end, &text, &author) });
            }
            Op::Type { from, to, text } => {
                let at = if from == to { from } else { paper.delete_range(from, to) };
                out.0 = Some(paper.insert_text(at, &text));
            }
            Op::Enter { from, to } => {
                let at = if from == to { from } else { paper.delete_range(from, to) };
                out.0 = Some(paper.split_block(at));
            }
            Op::ListStart { block, start: number } => {
                match paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind) {
                    Some(BlockKind::ListItem { ordered: true, start, .. }) => *start = number.filter(|n| *n > 0),
                    _ => return Err("only an item of a numbered list starts at a number".into()),
                }
                out.2 = Some(block);
            }
            Op::Landscape { block, on } => {
                match paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind) {
                    Some(BlockKind::Figure { landscape, .. } | BlockKind::Table { landscape, .. }) => *landscape = on,
                    _ => return Err("only a figure or a table is turned sideways".into()),
                }
                out.2 = Some(block);
            }
            Op::Wide { block, on } => {
                match paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind) {
                    Some(BlockKind::Figure { wide, .. } | BlockKind::Table { wide, .. }) => *wide = on,
                    _ => return Err("only a figure or a table goes across the columns".into()),
                }
                out.2 = Some(block);
            }
            Op::PageBreak { from, to } => {
                let at = if from == to { from } else { paper.delete_range(from, to) };
                out.0 = Some(paper.insert_page_break(at));
            }
            Op::Cell { at, back } => out.0 = Some(paper.next_cell(at, back)),
            // Within a text, a character is struck; joining blocks is not tracked.
            Op::Backspace { at } if track && paper.tracked_piece(at).is_some_and(|(start, _)| start < at.offset) => {
                out.0 = Some(paper.delete_tracked(Pos::new(at.block, at.offset - 1), at, &author).0);
            }
            Op::Backspace { at } => {
                // At the start of a caption there is nothing to join: the caret stays.
                let caption = paper
                    .block(at.block)
                    .is_some_and(|b| matches!(b.kind, BlockKind::Figure { .. } | BlockKind::Table { .. }));
                out.0 = Some(if caption && at.offset == 0 { at } else { paper.backspace(at) });
            }
            Op::DeleteForward { at } if track && paper.tracked_piece(at).is_some_and(|(_, end)| at.offset < end) => {
                let (_, end) = paper.delete_tracked(at, Pos::new(at.block, at.offset + 1), &author);
                out.0 = Some(end);
            }
            Op::DeleteForward { at } => out.0 = Some(paper.delete_forward(at)),
            Op::Kind { blocks, kind } => {
                for id in &blocks {
                    paper.set_kind(*id, kind.clone());
                }
                if kind == Kind::Equation {
                    out.2 = blocks.first().copied();
                }
            }
            Op::Indent { blocks, deeper } => blocks.iter().for_each(|id| paper.indent(*id, deeper)),
            Op::Style { mut from, mut to, change } => {
                // At a caret in an index entry, its term changes (or goes).
                if from == to && change.index.is_some() {
                    if let Some((a, b)) = paper.index_entry_at(from) {
                        (from, to) = (a, b);
                    }
                }
                paper.style(from, to, &change);
                let (a, b) = paper.ordered(from, to);
                (out.0, out.1) = (Some(b), Some(a));
            }
            Op::Insert { after, what, .. } => {
                let kind = match what.as_str() {
                    "paragraph" => BlockKind::Paragraph(Paragraph::plain("")),
                    "equation" => BlockKind::Equation { source: String::new(), numbered: true, label: String::new() },
                    "raw" => BlockKind::Raw { typst: String::new(), latex: String::new() },
                    "code" => BlockKind::Code {
                        source: String::new(),
                        language: String::new(),
                        caption: vec![],
                        label: String::new(),
                    },
                    // The lists of the notations: the same block for every writer.
                    "nomenclature" => BlockKind::Raw {
                        typst: deck_core::paper::NOMENCLATURE_TYPST.into(),
                        latex: deck_core::paper::NOMENCLATURE_LATEX.into(),
                    },
                    // Tables of contents: `#outline` on the page.
                    "contents" => deck_core::paper::Contents::Sections.block(None, &paper.meta.language),
                    "figures-list" => deck_core::paper::Contents::Figures.block(None, &paper.meta.language),
                    "tables-list" => deck_core::paper::Contents::Tables.block(None, &paper.meta.language),
                    "index" => BlockKind::Raw {
                        typst: deck_core::paper::INDEX_TYPST.into(),
                        latex: deck_core::paper::INDEX_LATEX.into(),
                    },
                    "acronyms" => BlockKind::Raw {
                        typst: deck_core::paper::ACRONYMS_TYPST.into(),
                        latex: deck_core::paper::ACRONYMS_LATEX.into(),
                    },
                    "table" => {
                        let cell = |t: &str| vec![Run::plain(t)];
                        BlockKind::Table {
                            align: vec![],
                            rows: vec![vec![cell("A"), cell("B")], vec![cell(""), cell("")]],
                            header: true,
                            caption: vec![],
                            label: String::new(),
                            spans: vec![],
                            widths: vec![],
                            landscape: false,
                            wide: false,
                        }
                    }
                    "figure" | "drawing" => BlockKind::Figure {
                        src: adopted.clone().ok_or("a figure needs a file")?,
                        caption: vec![],
                        label: String::new(),
                        width: None,
                        panels: vec![],
                        alt: String::new(),
                        landscape: false,
                        wide: false,
                        crop: None,
                    },
                    other => return Err(format!("unknown block: {other}")),
                };
                // An empty paragraph the caret is in gives its place.
                let replace = after.filter(|a| {
                    paper.block(*a).is_some_and(|b| is_text(&b.kind) && b.text().is_empty()) && what != "paragraph"
                });
                let id = paper.insert_block(after, kind);
                if let Some(empty) = replace {
                    if paper.blocks.iter().filter(|b| is_text(&b.kind)).count() > 1 {
                        paper.remove_block(empty);
                    }
                }
                if what == "paragraph" {
                    out.0 = Some(Pos::new(id, 0));
                } else {
                    out.2 = Some(id);
                }
            }
            Op::Remove { block } => out.0 = paper.remove_block(block),
            Op::Move { block, up } => {
                paper.move_block(block, up);
                out.2 = Some(block);
            }
            Op::Section { block, before, step, level } => {
                let moved = if level != 0 {
                    paper.shift_section(block, level)
                } else if step != 0 {
                    paper.step_section(block, step < 0)
                } else {
                    paper.move_section(block, before)
                };
                if !moved {
                    return Err(if level != 0 {
                        "headings go from level 1 to 6".into()
                    } else {
                        "the section cannot go there".into()
                    });
                }
                out.0 = Some(Pos::new(block, 0));
            }
            Op::Track { on } => paper.meta.track_changes = on,
            Op::Changes { from, to, accept } => {
                let range = from.map(|a| (a, to.unwrap_or(a)));
                if paper.resolve_changes(range, accept) == 0 {
                    return Err("there is no tracked change there".into());
                }
                out.0 = from;
            }
            Op::Label { block, label } => {
                if !paper.set_label(block, &label) {
                    return Err(format!("another block is labelled {label}"));
                }
                out.2 = Some(block);
            }
            Op::Numbered { block, on } => {
                paper.set_numbered(block, on);
                out.2 = Some(block);
            }
            Op::Appendix { block, on } => {
                paper.set_appendix(block, on);
                out.2 = Some(block);
            }
            Op::TheoremName { block, name } => {
                if let Some(BlockKind::Theorem { name: n, .. }) =
                    paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind)
                {
                    *n = name.trim().to_string();
                }
            }
            Op::Source { block, typst, latex, language } => {
                match paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind) {
                    Some(BlockKind::Equation { source, .. }) => *source = typst,
                    Some(BlockKind::Code { source, language: l, .. }) => {
                        *source = typst;
                        if let Some(language) = language {
                            // One word: it names the fence of the Markdown file.
                            *l = language.split_whitespace().next().unwrap_or("").trim_matches('`').to_string();
                        }
                    }
                    Some(BlockKind::Raw { typst: t, latex: l }) => {
                        *t = typst;
                        if let Some(latex) = latex {
                            *l = latex;
                        }
                    }
                    _ => return Err("not an equation".into()),
                }
                out.2 = Some(block);
            }
            Op::Figure { block, width, alt, crop, .. } => {
                if let Some(BlockKind::Figure { src, width: w, alt: a, crop: c, .. }) =
                    paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind)
                {
                    if let Some(path) = adopted {
                        *src = path;
                    }
                    if let Some(width) = width {
                        *w = (width > 0.0).then_some(width.clamp(0.05, 1.0));
                    }
                    if let Some(alt) = alt {
                        *a = alt.trim().to_string();
                    }
                    if let Some(crop) = crop {
                        let crop = crop.iter().map(|v| v.max(0.0)).collect::<Vec<_>>();
                        *c = <[f64; 4]>::try_from(crop).ok().filter(|c| c.iter().any(|v| *v > 0.0));
                    }
                }
                out.2 = Some(block);
            }
            Op::Panel { block, index, caption, label, shift, remove, .. } => {
                match index {
                    None => {
                        let src = adopted.ok_or("a panel needs a picture")?;
                        if !paper.add_panel(block, &src) {
                            return Err("not a figure".into());
                        }
                    }
                    Some(k) if remove => {
                        paper.remove_panel(block, k);
                    }
                    Some(k) => {
                        let Some(BlockKind::Figure { panels, .. }) = paper.block(block).map(|b| &b.kind) else {
                            return Err("not a figure".into());
                        };
                        if k >= panels.len() {
                            return Err("no such panel".into());
                        }
                        if let Some(label) = label {
                            if !paper.set_panel_label(block, k, &label) {
                                return Err(format!("another block is labelled {label}"));
                            }
                        }
                        if let Some(BlockKind::Figure { panels, .. }) =
                            paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind)
                        {
                            if let Some(src) = adopted {
                                panels[k].src = src;
                            }
                            if let Some(text) = caption {
                                if runs_text(&panels[k].caption) != text {
                                    panels[k].caption = if text.is_empty() { vec![] } else { vec![Run::plain(text)] };
                                }
                            }
                        }
                        if shift != 0 {
                            paper.move_panel(block, k, shift < 0);
                        }
                    }
                }
                out.2 = Some(block);
            }
            Op::Table { block, rows, header, align, widths } => {
                if let Some(BlockKind::Table { rows: r, header: h, align: a, spans, widths: w, .. }) =
                    paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind)
                {
                    // A cell whose text stays keeps its styles.
                    let old = std::mem::take(r);
                    let cell = |i: usize, j: usize, text: String| match old.get(i).and_then(|row| row.get(j)) {
                        Some(cell) if runs_text(cell) == text => cell.clone(),
                        _ => vec![Run::plain(text)],
                    };
                    *r = rows
                        .into_iter()
                        .enumerate()
                        .map(|(i, row)| row.into_iter().enumerate().map(|(j, text)| cell(i, j, text)).collect())
                        .collect();
                    *h = header;
                    if let Some(mut align) = align {
                        // Left is the default.
                        while align.last() == Some(&deck_core::model::Align::Left) {
                            align.pop();
                        }
                        *a = align;
                    }
                    let columns = r.iter().map(Vec::len).max().unwrap_or(0);
                    a.truncate(columns);
                    *w = deck_core::paper::tidy_widths(widths.as_ref().unwrap_or(w), columns);
                    // Merges stay in the table, made smaller if it is.
                    *spans = deck_core::paper::fit_spans(spans, r.len(), columns);
                }
                out.2 = Some(block);
            }
            Op::Merge { block, span, split } => {
                let Some(BlockKind::Table { rows, spans, .. }) =
                    paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind)
                else {
                    return Err("no such table".into());
                };
                let done = if split {
                    deck_core::paper::split_cells(spans, span.row, span.column)
                } else {
                    deck_core::paper::merge_cells(rows, spans, span)
                };
                if !done {
                    return Err(if split { "no merged cells there" } else { "these cells cannot be merged" }.into());
                }
                out.2 = Some(block);
            }
            Op::Line { block, at, column, remove } => {
                let Some(BlockKind::Table { rows, spans, align, widths, .. }) =
                    paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind)
                else {
                    return Err("no such table".into());
                };
                if remove {
                    if !deck_core::paper::remove_line(rows, spans, at, column) {
                        return Err("a table keeps one row and one column".into());
                    }
                    if column && at < align.len() {
                        align.remove(at);
                    }
                    if column && at < widths.len() {
                        widths.remove(at);
                    }
                } else {
                    deck_core::paper::insert_line(rows, spans, at, column);
                    if column && at < align.len() {
                        align.insert(at, deck_core::model::Align::Left);
                    }
                    if column && at < widths.len() {
                        widths.insert(at, 0.0);
                    }
                }
                out.2 = Some(block);
            }
            Op::Caption { block, text } => {
                if let Some(
                    BlockKind::Figure { caption, .. }
                    | BlockKind::Table { caption, .. }
                    | BlockKind::Code { caption, .. },
                ) = paper.blocks.iter_mut().find(|b| b.id == block).map(|b| &mut b.kind)
                {
                    *caption = if text.is_empty() { vec![] } else { vec![Run::plain(text)] };
                }
                out.2 = Some(block);
            }
            Op::Meta { meta } => paper.meta = meta,
            Op::Layout { layout } => paper.layout = layout,
            Op::Definitions { typst } => paper.math_preamble = typst,
            Op::Paste { from, to, after, text, blocks, plain } => {
                let own = clip.filter(|(copied, _)| !plain && clipboard_form(copied) == clipboard_form(&text));
                let mut pasted: Vec<BlockKind> = match own {
                    Some((_, blocks)) => blocks,
                    None if plain => vec![],
                    None => blocks.into_iter().map(Pasted::into_kind).collect(),
                };
                // Next to a selected block, text is paragraphs of its own.
                let at = match after {
                    Some(block) => {
                        if pasted.is_empty() {
                            pasted = clipboard_form(&text)
                                .split('\n')
                                .map(|line| BlockKind::Paragraph(Paragraph::plain(line)))
                                .collect();
                        }
                        // In a new block after it, which takes what is pasted.
                        let id = paper.insert_block(Some(block), BlockKind::Paragraph(Paragraph::plain("")));
                        Pos::new(id, 0)
                    }
                    None if from == to => from,
                    None if track && paper.tracked_piece(from).is_some() => paper.delete_tracked(from, to, &author).1,
                    None => paper.delete_range(from, to),
                };
                let text_kind = |kind: &BlockKind| {
                    matches!(kind, BlockKind::Paragraph(_) | BlockKind::Heading { .. } | BlockKind::ListItem { .. })
                };
                // A lone equation, figure or table is selected once pasted.
                let lone = pasted.len() == 1 && !text_kind(&pasted[0]);
                let end = if pasted.is_empty() {
                    paper.insert_text(at, &clipboard_form(&text))
                } else {
                    paper.insert_fragment(at, pasted)
                };
                if track && after.is_none() && paper.tracked_piece(at).is_some() {
                    paper.mark_inserted(at, end, &author);
                }
                let before = paper.index_of(end.block).and_then(|i| i.checked_sub(1)).map(|i| paper.blocks[i].id);
                if paper.block(end.block).is_some_and(|b| !text_kind(&b.kind)) {
                    out.2 = Some(end.block);
                } else if let (true, Some(block)) = (lone, before) {
                    out.2 = Some(block);
                } else {
                    out.0 = Some(end);
                }
            }
            Op::Replace { query, with, case, only } => {
                paper.replace(&query, &with, case, only);
            }
            Op::Preset { name } => {
                paper.layout =
                    presets().into_iter().find(|l| l.name == name).ok_or(format!("no layout named {name}"))?;
            }
            Op::Comment { from, to, text, author, date } => {
                let (mut from, mut to) =
                    if from.block == to.block && from.offset > to.offset { (to, from) } else { (from, to) };
                let block_text = paper.block(from.block).map(Block::text).ok_or("no such block")?;
                if to.block != from.block {
                    to = Pos { block: from.block, offset: block_text.chars().count() };
                }
                if from.offset == to.offset {
                    let (a, b) = word_bounds(&block_text, from.offset);
                    (from.offset, to.offset) = (a, b);
                }
                let place = Found { block: from.block, start: from.offset, end: to.offset };
                let (quote, occurrence) = paper.anchor(place).ok_or("select the words to comment on")?;
                paper.comments.push(deck_core::paper::Comment {
                    quote,
                    occurrence,
                    text,
                    author,
                    date,
                    ..Default::default()
                });
            }
            Op::CommentEdit { index, text } => {
                paper.comments.get_mut(index).ok_or("no such comment")?.text = text;
            }
            Op::CommentReply { index, text, author, date } => {
                let reply = deck_core::paper::Reply { text, author, date };
                paper.comments.get_mut(index).ok_or("no such comment")?.replies.push(reply);
            }
            Op::CommentResolve { index, resolved } => {
                paper.comments.get_mut(index).ok_or("no such comment")?.resolved = resolved;
            }
            Op::CommentRemove { index } => {
                if index >= paper.comments.len() {
                    return Err("no such comment".into());
                }
                paper.comments.remove(index);
            }
        }
        // The comments follow their passages: the same words in the same
        // block, nearest to where they were.
        if paper.comments.len() >= places.len() {
            for (i, before) in places.iter().enumerate() {
                let Some(before) = before else { continue };
                let found = paper.find(&paper.comments[i].quote, true);
                let nearest = found
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.block == before.block)
                    .min_by_key(|(_, f)| f.start.abs_diff(before.start))
                    .map(|(n, _)| n);
                if let Some(n) = nearest {
                    paper.comments[i].occurrence = n;
                }
            }
        }
        if paper.blocks.is_empty() {
            out.0 = Some(paper.start());
        }
        Ok(out)
    }

    /// Typesets the document and describes it. `fresh`: the window has
    /// nothing (no page, no geometry).
    pub fn view(&mut self, known: &[String], fresh: bool) -> PaperView {
        let Some(paper) = self.paper.as_ref() else { return PaperView::default() };
        let Some(engine) = self.engine.as_ref() else { return PaperView::default() };
        let previous = if fresh { None } else { self.pages.take() };
        let known = if fresh { &[] } else { known };
        let caret = self.caret.map(|c| TextPosition { block: c.block, offset: c.offset });
        let (typeset, error) = match engine.typeset_paper_at(paper, known, caret) {
            Ok(pages) => (pages, String::new()),
            Err(e) => (previous.clone().or_else(|| self.pages.clone()).unwrap_or_default(), e.to_string()),
        };
        self.error = error;
        let names = engine.paper_names(paper);
        let blocks = paper
            .blocks
            .iter()
            .map(|b| {
                let geometry =
                    typeset.block(b.id).filter(|g| previous.as_ref().and_then(|p| p.block(b.id)) != Some(*g));
                BlockInfo { geometry: geometry.cloned(), ..info(b) }
            })
            .collect();
        let outline = paper
            .outline()
            .into_iter()
            .map(|(id, level, text)| OutlineItem {
                id,
                level,
                text,
                page: typeset.block(id).map(|g| g.page).unwrap_or(0),
            })
            .collect();
        // The words of the text, as the word count tells them.
        let words = paper.count().text.words;
        let dir = self.dir();
        let language = paper.meta.language.clone();
        let checker = self.spelling.checker(&language);
        let misspelled = checker.map(|c| c.misspelled(paper)).unwrap_or_default();
        let dictionary = checker.map(|c| c.source.clone());
        let view = PaperView {
            open: true,
            name: dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            path: if self.placed { self.file.display().to_string() } else { String::new() },
            dirty: self.dirty,
            recovery: self.offered.as_ref().map(|r| r.time),
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            pages: typeset.pages.clone(),
            blocks,
            errors: typeset.errors.clone(),
            error: self.error.clone(),
            outline,
            meta: paper.meta.clone(),
            layout: paper.layout.clone(),
            presets: presets().into_iter().map(|l| l.name).collect(),
            definitions: paper.math_preamble.clone(),
            paragraph_styles: paper.paragraph_styles(),
            labels: paper.labels().into_iter().map(str::to_string).collect(),
            keys: names.bib_keys,
            bibliography: paper.bibliography.clone(),
            styles: self.citation_styles(),
            words,
            changes: paper.changes().len(),
            warnings: self.warnings.clone(),
            typst_files: self.typst_files(),
            template_error: typeset.template_error.clone(),
            misspelled,
            dictionary,
            comments: paper
                .comments
                .iter()
                .map(|c| CommentInfo { comment: c.clone(), place: paper.comment_place(c) })
                .collect(),
            ..Default::default()
        };
        self.pages = Some(typeset);
        view
    }

    /// The window's caret moved (`None`: there is a selection, or no
    /// caret); whether the pages change with it.
    pub fn set_caret(&mut self, caret: Option<Pos>) -> bool {
        let position = |c: Option<Pos>| c.map(|c| TextPosition { block: c.block, offset: c.offset });
        let changes = self
            .paper
            .as_ref()
            .is_some_and(|p| deck_typst::Engine::caret_changes_pages(p, position(self.caret), position(caret)));
        self.caret = caret;
        changes
    }

    /// Where a caret move leads: `left`, `right`, `up`, `down`, `home`,
    /// `end`, `word_left`, `word_right`, `start`, `finish`.
    pub fn moved(&self, from: Pos, how: &str, x: Option<f32>) -> Option<Pos> {
        let paper = self.paper.as_ref()?;
        // The caret moves through the running text; from a caption it was
        // put in, it also moves in that caption and out of it.
        let text_ids: Vec<u64> =
            paper.blocks.iter().filter(|b| is_text(&b.kind) || b.id == from.block).map(|b| b.id).collect();
        let at = text_ids.iter().position(|id| *id == from.block)?;
        let len = paper.len_of(from.block);
        let offset = from.offset.min(len);
        let previous = || at.checked_sub(1).map(|i| Pos::new(text_ids[i], paper.len_of(text_ids[i])));
        let next = || text_ids.get(at + 1).map(|id| Pos::new(*id, 0));
        let allowed = |id: u64| text_ids.contains(&id);
        let on_page = |p: TextPosition| Pos::new(p.block, p.offset);
        let position = TextPosition { block: from.block, offset };
        // The cells merged into another are not on the page: passed over.
        let block = paper.block(from.block)?;
        let hidden = |k: usize| match (&block.kind, block.cell_at(k)) {
            (BlockKind::Table { spans, .. }, Some((r, c))) => spans.iter().any(|s| s.covers(r, c)),
            _ => false,
        };
        match how {
            "left" | "right" if offset > 0 || how == "right" => {
                let mut k = offset;
                loop {
                    match how {
                        "left" if k > 0 => k -= 1,
                        "right" if k < len => k += 1,
                        "left" => return previous(),
                        _ => return next(),
                    }
                    if !hidden(k) {
                        return Some(Pos::new(from.block, k));
                    }
                }
            }
            "left" => previous(),
            "up" | "down" => self.pages.as_ref()?.vertical(position, x, how == "down", &allowed).map(on_page),
            "home" | "end" => self.pages.as_ref()?.line_edge(position, how == "end").map(on_page),
            "word_left" | "word_right" => {
                let chars: Vec<char> = paper.block(from.block)?.text().chars().collect();
                let word = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';
                let mut k = offset;
                if how == "word_left" {
                    if k == 0 {
                        return previous();
                    }
                    while k > 0 && !word(chars[k - 1]) {
                        k -= 1;
                    }
                    while k > 0 && word(chars[k - 1]) {
                        k -= 1;
                    }
                } else {
                    if k == chars.len() {
                        return next();
                    }
                    while k < chars.len() && word(chars[k]) {
                        k += 1;
                    }
                    while k < chars.len() && !word(chars[k]) {
                        k += 1;
                    }
                }
                Some(Pos::new(from.block, k))
            }
            "start" => text_ids.first().map(|id| Pos::new(*id, 0)),
            "finish" => text_ids.last().map(|id| Pos::new(*id, paper.len_of(*id))),
            _ => None,
        }
    }

    // ----- the bibliography -----

    /// The document's bibliography file (in its `typst/` folder), when it
    /// is a BibTeX one.
    fn bib_path(&self) -> Result<PathBuf, String> {
        let paper = self.paper.as_ref().ok_or("no document is open")?;
        let bib = paper.bibliography.as_ref().ok_or("no bibliography yet")?;
        if !bib.file.to_lowercase().ends_with(".bib") {
            return Err(format!("{} is not a BibTeX file: the editor reads .bib files", bib.file));
        }
        Ok(self.dir().join("typst").join(&bib.file))
    }

    fn read_bib(&self) -> Result<deck_core::bib::BibFile, String> {
        let path = self.bib_path()?;
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(deck_core::bib::BibFile::parse(&text))
    }

    /// Writes the bibliography file at once: it is a file of its own, as
    /// in a reference manager.
    fn write_bib(&mut self, bib: &deck_core::bib::BibFile) -> Result<(), String> {
        let path = self.bib_path()?;
        std::fs::write(&path, bib.write()).map_err(|e| format!("{}: {e}", path.display()))?;
        self.reload_engine();
        Ok(())
    }

    /// Every text of the document that can cite: the blocks' runs and the abstract.
    fn cited(&self, keys: &[String]) -> Vec<String> {
        let Some(paper) = self.paper.as_ref() else { return vec![] };
        let known = |k: &str| keys.iter().any(|x| x == k);
        let mut texts: Vec<String> = paper.blocks.iter().filter(|b| b.runs().is_some()).map(Block::text).collect();
        texts.push(paper.meta.abstract_text.clone());
        let mut found: Vec<String> = texts
            .iter()
            .flat_map(|t| deck_core::cite::citations(t, &known).into_iter().map(|(_, _, key)| key.to_string()))
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// `@old` in the document's texts becomes `@new`: a renamed citation
    /// key or acronym.
    fn rename_at(&mut self, old: &str, new: &str) -> Result<(), String> {
        if !self.cited(&[old.to_string()]).iter().any(|k| k == old) {
            return Ok(());
        }
        self.checkpoint("", false);
        let paper = self.paper()?;
        let fix = |text: &mut String| {
            let found: Vec<(usize, usize)> =
                deck_core::cite::citations(text, &|k| k == old).into_iter().map(|(a, b, _)| (a, b)).collect();
            for (start, end) in found.into_iter().rev() {
                text.replace_range(start..end, &format!("@{new}"));
            }
        };
        fix(&mut paper.meta.abstract_text);
        for block in &mut paper.blocks {
            let runs = match &mut block.kind {
                BlockKind::Heading { runs, .. } | BlockKind::ListItem { runs, .. } => runs,
                BlockKind::Paragraph(p) => &mut p.runs,
                BlockKind::Figure { caption, .. } => caption,
                BlockKind::Table { rows, caption, .. } => {
                    rows.iter_mut().flatten().flatten().for_each(|r| fix(&mut r.text));
                    caption
                }
                _ => continue,
            };
            runs.iter_mut().for_each(|r| fix(&mut r.text));
        }
        Ok(())
    }

    /// The bibliography, for its editor.
    pub fn bib_info(&self) -> BibInfo {
        let types = deck_core::bib::TYPES
            .iter()
            .map(|(k, r, o)| BibType {
                kind: k.to_string(),
                required: r.iter().map(|s| s.to_string()).collect(),
                optional: o.iter().map(|s| s.to_string()).collect(),
            })
            .collect();
        let file = self.paper.as_ref().and_then(|p| p.bibliography.as_ref()).map(|b| b.file.clone());
        let Ok(bib) = self.read_bib() else {
            return BibInfo { file, saved: true, editable: false, entries: vec![], types };
        };
        let keys: Vec<String> = bib.entries().map(|e| e.key.clone()).collect();
        let cited = self.cited(&keys);
        let problems = bib.problems();
        let entries = bib
            .entries()
            .map(|e| BibEntryInfo {
                entry: e.clone(),
                author: e.first_author(),
                problems: problems.iter().filter(|(k, _)| *k == e.key).map(|(_, m)| m.clone()).collect(),
                cited: cited.contains(&e.key),
            })
            .collect();
        BibInfo { file, saved: true, editable: true, entries, types }
    }

    /// An empty bibliography for the document, `typst/references.bib`.
    pub fn new_bibliography(&mut self) -> Result<(), String> {
        let dir = self.dir().join("typst");
        std::fs::create_dir_all(&dir).map_err(err)?;
        let name = "references.bib";
        if !dir.join(name).exists() {
            std::fs::write(dir.join(name), "").map_err(err)?;
        }
        self.checkpoint("", false);
        let paper = self.paper()?;
        let style = paper.bibliography.as_ref().map(|b| b.style.clone()).unwrap_or_else(|| "ieee".into());
        paper.bibliography = Some(deck_core::cite::Bibliography { file: name.into(), style });
        self.reload_engine();
        Ok(())
    }

    /// Copies a bibliography (`.bib`, or Hayagriva `.yml`) into the
    /// folder's `typst/` and cites from it; returns how many entries it has.
    pub fn import_bibliography(&mut self, path: &Path) -> Result<usize, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let keys = deck_core::cite::bib_keys(&text);
        if keys.is_empty() {
            return Err(format!("no entry found in {}", path.display()));
        }
        let dir = self.dir().join("typst");
        std::fs::create_dir_all(&dir).map_err(err)?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("not a file")?;
        if path.parent() != Some(dir.as_path()) {
            std::fs::write(dir.join(&name), &text).map_err(err)?;
        }
        self.checkpoint("", false);
        let paper = self.paper()?;
        let style = paper.bibliography.as_ref().map(|b| b.style.clone()).unwrap_or_else(|| "ieee".into());
        paper.bibliography = Some(deck_core::cite::Bibliography { file: name, style });
        self.reload_engine();
        Ok(keys.len())
    }

    /// The citation styles there are: Typst's, then the CSL files of the
    /// folder's `typst/`, called by their title.
    pub fn citation_styles(&self) -> Vec<(String, String)> {
        let mut styles: Vec<(String, String)> =
            deck_core::cite::STYLES.iter().map(|(id, label)| (id.to_string(), label.to_string())).collect();
        let mut files: Vec<(String, String)> = std::fs::read_dir(self.dir().join("typst"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| deck_core::cite::is_csl_file(n))
            .map(|name| {
                let title = std::fs::read_to_string(self.dir().join("typst").join(&name))
                    .ok()
                    .and_then(|xml| deck_core::cite::csl_title(&xml));
                let label = title.map_or_else(|| name.clone(), |t| format!("{t} ({name})"));
                (name, label)
            })
            .collect();
        files.sort();
        styles.extend(files);
        styles
    }

    /// Takes the layout of a file: a LaTeX document or class, a Typst
    /// template, a Word document or template. Returns notes on what was not
    /// read.
    pub fn layout_from(&mut self, path: &Path) -> Result<Vec<String>, String> {
        let (layout, notes) = deck_convert::layout_file::layout_from_file(path)?;
        self.checkpoint("", false);
        self.paper()?.layout = layout;
        self.reload_engine();
        Ok(notes)
    }

    /// Copies a CSL style (a journal's, from the Zotero style repository)
    /// into the folder's `typst/` and cites with it. Returns its title.
    pub fn add_citation_style(&mut self, path: &Path) -> Result<String, String> {
        let xml = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if !xml.contains("<style") || !xml.contains("purl.org/net/xbiblio/csl") {
            return Err(format!("{} is not a CSL style (a .csl file of citationstyles.org)", path.display()));
        }
        if xml.contains("<link") && xml.contains("rel=\"independent-parent\"") && !xml.contains("<citation") {
            return Err(format!(
                "{} is a dependent style: it only names its parent; take the parent style's .csl file",
                path.display()
            ));
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("not a file")?;
        let name = if deck_core::cite::is_csl_file(&name) { name } else { format!("{name}.csl") };
        let dir = self.dir().join("typst");
        std::fs::create_dir_all(&dir).map_err(err)?;
        if path.parent() != Some(dir.as_path()) {
            std::fs::write(dir.join(&name), &xml).map_err(err)?;
        }
        self.checkpoint("", false);
        self.paper()?.bibliography.as_mut().ok_or("no bibliography yet")?.style = name.clone();
        self.reload_engine();
        Ok(deck_core::cite::csl_title(&xml).unwrap_or(name))
    }

    /// The Typst files of the folder's `typst/` that may be templates.
    pub fn typst_files(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir().join("typst"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".typ") && n != deck_core::notations::NOTATIONS_MODULE)
            .collect();
        names.sort();
        names
    }

    /// Copies a Typst template into the folder's `typst/`, with the other
    /// Typst files beside it (which it may import), and applies it: the
    /// document is typeset by its `template` function. Returns the number
    /// of files copied.
    pub fn add_template(&mut self, path: &Path) -> Result<usize, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if !text.contains("template") {
            return Err(format!(
                "{} defines no `template` function: decker calls `template.with(title: …, authors: …)` (see Layouts in the manual)",
                path.display()
            ));
        }
        let dir = self.dir().join("typst");
        std::fs::create_dir_all(&dir).map_err(err)?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("not a file")?;
        let mut copied = 0;
        if path.parent() != Some(dir.as_path()) {
            std::fs::write(dir.join(&name), &text).map_err(err)?;
            copied += 1;
            let siblings = path.parent().and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten();
            for entry in siblings {
                let other = entry.path();
                let typst = other.extension().is_some_and(|e| e == "typ");
                let target = dir.join(entry.file_name());
                if typst && other != path && !target.exists() {
                    std::fs::copy(&other, &target).map_err(err)?;
                    copied += 1;
                }
            }
        }
        self.checkpoint("", false);
        self.paper()?.layout.typst_template = Some(name);
        self.reload_engine();
        Ok(copied)
    }

    /// The citation style (see `deck_core::cite::STYLES`), or no bibliography for `None`.
    pub fn set_citation_style(&mut self, style: Option<String>) -> Result<(), String> {
        self.checkpoint("", false);
        let paper = self.paper()?;
        match style {
            Some(style) => paper.bibliography.as_mut().ok_or("no bibliography yet")?.style = style,
            None => paper.bibliography = None,
        }
        Ok(())
    }

    /// Adds an entry, or replaces entry `old`. A changed key is changed in
    /// the text too (`@old` becomes `@new`).
    pub fn bib_put(&mut self, old: Option<String>, entry: deck_core::bib::Entry) -> Result<(), String> {
        let mut bib = self.read_bib()?;
        let new_key = entry.key.trim().to_string();
        bib.put(old.as_deref(), entry)?;
        if let Some(old) = old.filter(|o| *o != new_key) {
            self.rename_at(&old, &new_key)?;
        }
        self.write_bib(&bib)
    }

    pub fn bib_remove(&mut self, key: &str) -> Result<(), String> {
        let mut bib = self.read_bib()?;
        if !bib.remove(key) {
            return Err(format!("no entry {key}"));
        }
        self.write_bib(&bib)
    }

    /// Adds the entries of BibTeX text; returns their keys.
    pub fn bib_merge(&mut self, text: &str) -> Result<Vec<String>, String> {
        let mut bib = self.read_bib()?;
        let added = bib.merge(text);
        if added.is_empty() {
            return Err("no BibTeX entry found in that text".into());
        }
        self.write_bib(&bib)?;
        Ok(added)
    }

    // ----- the notations -----

    /// The notation file of the document's folder, all of it.
    fn notation_set(&self) -> Option<NotationSet> {
        NotationSet::load(&self.dir()).ok().flatten()
    }

    /// Writes the notation file at once (a file of its own, as the
    /// bibliography), and has the document use it.
    fn write_notations(&mut self, set: &NotationSet) -> Result<(), String> {
        let path = self.dir().join(deck_core::notations::NOTATIONS_FILE);
        std::fs::write(&path, set.to_toml()).map_err(|e| format!("{}: {e}", path.display()))?;
        if self.paper()?.notations.is_none() {
            self.checkpoint("", false);
            self.paper()?.notations = Some(Default::default());
        }
        self.reload_engine();
        Ok(())
    }

    /// The notations the document uses, for the panel.
    pub fn notations_info(&self) -> NotationsInfo {
        let Some(paper) = self.paper.as_ref() else { return NotationsInfo::default() };
        let (Some(usage), Some(all)) = (paper.notations.clone(), self.notation_set()) else {
            return NotationsInfo::default();
        };
        let used = all.subset(&usage.tags);
        let default = all.default_language().to_string();
        let wanted = if usage.language.is_empty() { paper.meta.language.clone() } else { usage.language.clone() };
        let language = if all.languages.contains(&wanted) { wanted } else { default.clone() };
        let text = |t: &deck_core::notations::Translated| {
            t.resolve(&language, &default).map(|r| r.typst.clone()).unwrap_or_default()
        };
        let mut entries: Vec<NotationEntry> = used
            .notations
            .iter()
            .map(|n| NotationEntry {
                name: n.name.clone(),
                kind: "notation",
                text: n.symbol.typst.clone(),
                description: text(&n.description),
                arguments: n.arguments,
            })
            .collect();
        entries.extend(used.acronyms.iter().map(|a| NotationEntry {
            name: a.name.clone(),
            kind: if a.abbreviation { "abbreviation" } else { "acronym" },
            text: text(&a.short),
            description: text(&a.long),
            arguments: 0,
        }));
        NotationsInfo {
            present: true,
            languages: all.languages.clone(),
            language,
            tags: all.tags(),
            used_tags: usage.tags,
            entries,
        }
    }

    /// Every notation, style, acronym and group, for the notation manager,
    /// with the acronyms the text uses.
    pub fn notations_data(&self) -> NotationsData {
        let set = self.paper.as_ref().and_then(|p| p.notations.as_ref()).and_then(|_| self.notation_set());
        let names = set.as_ref().map(|s| s.acronym_names()).unwrap_or_default();
        NotationsData { used: self.cited(&names), set }
    }

    /// Notations for the document: the file of its folder when there is
    /// one, else an empty one, to fill in the manager.
    pub fn new_notations(&mut self) -> Result<(), String> {
        let set = self.notation_set().unwrap_or_default();
        self.write_notations(&set)
    }

    /// Copies a notation file (`.toml`) as the document's; returns how
    /// many entries it has.
    pub fn import_notations(&mut self, path: &Path) -> Result<usize, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let set = NotationSet::from_toml(&text).map_err(err)?;
        self.write_notations(&set)?;
        Ok(set.notations.len() + set.acronyms.len())
    }

    /// The language and the tags of the notations the document uses; no
    /// notations at all for `remove` (the file stays).
    pub fn set_notation_use(
        &mut self,
        language: Option<String>,
        tags: Option<Vec<String>>,
        remove: bool,
    ) -> Result<(), String> {
        self.checkpoint("", false);
        let paper = self.paper()?;
        if remove {
            paper.notations = None;
        } else {
            let usage = paper.notations.get_or_insert_with(Default::default);
            if let Some(l) = language {
                usage.language = l;
            }
            if let Some(t) = tags {
                usage.tags = t;
            }
        }
        self.reload_engine();
        Ok(())
    }

    /// One edit of the notations: applied when it leaves them valid.
    pub fn edit_notations(&mut self, edit: NotationEdit) -> Result<(), String> {
        let mut set = self.notation_set().ok_or("no notations yet")?;
        let mut renamed: Option<(String, String)> = None;
        match edit {
            NotationEdit::Put { old, entry } => {
                if let (Some(old), deck_core::notations::Entry::Acronym(a)) = (&old, &entry) {
                    if *old != a.name {
                        renamed = Some((old.clone(), a.name.clone()));
                    }
                }
                set.put(old.as_deref(), entry)?
            }
            NotationEdit::Remove { name } => set.remove(&name)?,
            NotationEdit::PutGroup { old, group } => set.put_group(old.as_deref(), group)?,
            NotationEdit::RemoveGroup { key } => set.remove_group(&key)?,
            NotationEdit::Languages { languages } => set.set_languages(languages)?,
        }
        if let Some((old, new)) = renamed {
            self.rename_at(&old, &new)?;
        }
        self.write_notations(&set)
    }

    /// The notations written as a file elsewhere, by its extension: the
    /// notation file (`.toml`), or what the document uses of them in its
    /// language as LaTeX (`.tex`, for `target`) or Typst (`.typ`).
    pub fn export_notations(&self, path: &Path, target: deck_core::notations::LatexTarget) -> Result<(), String> {
        let paper = self.paper.as_ref().ok_or("no document is open")?;
        let set = self.notation_set().ok_or("no notations yet")?;
        let (used, language) =
            deck_convert::paper_latex::read_notations(paper, &self.dir())?.ok_or("no notations yet")?;
        let write =
            |path: &Path, text: String| std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()));
        match path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() {
            Some("tex") | Some("sty") => write(path, used.to_latex(&language, target, "")?),
            Some("typ") => {
                let mut files = used.to_typst_files(&language).into_iter();
                let (_, main) = files.next().ok_or("nothing to write")?;
                write(path, main)?;
                files.try_for_each(|(name, text)| write(&path.with_file_name(name), text))
            }
            _ => write(path, set.to_toml()),
        }
    }

    /// Imports the commands, nomenclature entries and acronyms of a LaTeX
    /// file into the document's notations (created if it has none).
    pub fn import_latex_notations(
        &mut self,
        path: &Path,
        options: &deck_convert::latex_notations::ImportOptions,
    ) -> Result<deck_convert::latex_notations::ImportResult, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut set = self.notation_set().unwrap_or_default();
        let mut result = deck_convert::latex_notations::import_latex(&text, &mut set, options)?;
        if result.imported.is_empty() {
            return Ok(result);
        }
        self.write_notations(&set)?;
        deck_convert::latex_notations::review_typst(&set, &mut result, &|source| self.preview_math(source).is_ok());
        Ok(result)
    }

    /// A formula typeset with the document's notations, as SVG: the
    /// manager's preview of a symbol.
    pub fn preview_math(&self, source: &str) -> Result<String, String> {
        let paper = self.paper.as_ref().ok_or("no document is open")?;
        let engine = self.engine.as_ref().ok_or("no document is open")?;
        let mut preamble = String::new();
        if paper.notations.is_some() && self.notation_set().is_some() {
            preamble.push_str(&format!("#import \"/{}\": *\n", deck_core::notations::NOTATIONS_MODULE));
        }
        preamble.push_str(&paper.math_preamble);
        let img = engine.render_math(&preamble, source, 22.0, deck_core::Color::BLACK).map_err(err)?;
        Ok(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{}</svg>"#,
            img.content,
            w = img.width,
            h = img.height
        ))
    }

    /// Writes the document as `kind`: `pdf` (a file), `latex` or `typst`
    /// (a folder each), `markdown` (a file, on its own). Returns warnings.
    pub fn export(&self, kind: &str, out: &Path) -> Result<Vec<String>, String> {
        let paper = self.paper.as_ref().ok_or("no document is open")?;
        let engine = self.engine.as_ref().ok_or("no document is open")?;
        match kind {
            "pdf" => {
                std::fs::write(out, engine.paper_pdf(paper).map_err(err)?).map_err(err)?;
                Ok(vec![])
            }
            // A clean copy: the text as it would be with every tracked change accepted.
            "pdf-accepted" => {
                let mut clean = paper.clone();
                clean.resolve_changes(None, true);
                std::fs::write(out, engine.paper_pdf(&clean).map_err(err)?).map_err(err)?;
                Ok(vec![])
            }
            "latex" => Ok(deck_convert::paper_latex::export_latex(paper, &self.dir(), out)?.warnings),
            "docx" => Ok(deck_convert::paper_docx::export_docx(paper, &self.dir(), out)?.warnings),
            "pandoc" => Ok(deck_convert::paper_pandoc::export_pandoc(paper, &self.dir(), out)?.warnings),
            "typst" => {
                engine.export_paper_project(paper, out).map_err(err)?;
                Ok(vec![])
            }
            "markdown" => {
                std::fs::write(out, markdown::to_markdown(paper)).map_err(err)?;
                Ok(vec![])
            }
            other => Err(format!("unknown format: {other}")),
        }
    }
}

/// The document as LaTeX typesets it.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LatexPreview {
    /// The program that ran (`pdflatex`…); `None` when none is installed.
    pub program: Option<String>,
    pub pages: Vec<deck_typst::PdfPage>,
    /// What stopped LaTeX, as its log tells it.
    pub errors: Vec<String>,
    /// What the export could not carry, then what LaTeX left unresolved.
    pub warnings: Vec<String>,
    pub seconds: f64,
    /// The folder of the project that was compiled.
    pub folder: String,
}

impl PaperState {
    /// Writes the document as a LaTeX project in a folder of its own among
    /// the temporary files, kept from one preview to the next (what LaTeX
    /// leaves there shortens the next run); returns it with the warnings
    /// of the export.
    pub fn latex_project(&self) -> Result<(PathBuf, Vec<String>), String> {
        use std::hash::{Hash, Hasher};
        let paper = self.paper.as_ref().ok_or("no document is open")?;
        let dir = self.dir();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        dir.hash(&mut hasher);
        let out = std::env::temp_dir().join("decker-latex-preview").join(format!("{:016x}", hasher.finish()));
        let export = deck_convert::paper_latex::export_latex(paper, &dir, &out)?;
        Ok((out, export.warnings))
    }
}

/// Typesets an exported project with the LaTeX of the computer and draws
/// the pages of its PDF.
pub fn latex_preview(folder: &Path, mut warnings: Vec<String>) -> Result<LatexPreview, String> {
    use deck_convert::{latex_run, paper_latex::MAIN_FILE};
    let tex = std::fs::read_to_string(folder.join(MAIN_FILE)).map_err(err)?;
    let shown = folder.to_string_lossy().into_owned();
    let Some(program) = latex_run::program_for(&tex) else {
        return Ok(LatexPreview { warnings, folder: shown, ..Default::default() });
    };
    let run = latex_run::compile(folder, MAIN_FILE, program)?;
    let pages = match &run.pdf {
        Some(pdf) => deck_typst::Engine::new().pdf_pages(std::fs::read(pdf).map_err(err)?).map_err(err)?,
        None => vec![],
    };
    warnings.extend(run.warnings);
    Ok(LatexPreview {
        program: Some(run.program),
        pages,
        errors: run.errors,
        warnings,
        seconds: run.seconds,
        folder: shown,
    })
}

fn emit(app: &AppHandle) {
    let _ = app.emit("paper-changed", ());
}

#[tauri::command]
pub fn paper_new(app: AppHandle, state: Shared) -> Result<PaperView, String> {
    let mut s = state.lock().map_err(err)?;
    s.new_document()?;
    emit(&app);
    Ok(s.view(&[], true))
}

#[tauri::command]
pub fn paper_open(app: AppHandle, state: Shared, path: String) -> Result<PaperView, String> {
    let mut s = state.lock().map_err(err)?;
    s.open(Path::new(&path))?;
    emit(&app);
    Ok(s.view(&[], true))
}

impl PaperState {
    /// Reads the LaTeX document (`.tex`) or the Word document (`.docx`)
    /// `source` into a new document folder, and opens it. What was not
    /// carried, or is to check, is kept for the window to show.
    pub fn import(&mut self, source: &Path, folder: &Path) -> Result<(), String> {
        let kind = import_kind(source);
        let warnings = match kind {
            "word" => deck_convert::paper_from_docx::import_document(source, folder)?.warnings,
            "markdown" => deck_convert::paper_from_pandoc::import_document(source, folder)?.warnings,
            "typst" => deck_convert::paper_from_typst::import_document(source, folder)?.warnings,
            _ => deck_convert::paper_from_latex::import_document(source, folder)?.warnings,
        };
        self.open(folder)?;
        self.imported = Some(ImportReport {
            source: source.to_string_lossy().into_owned(),
            kind,
            folder: folder.to_string_lossy().into_owned(),
            warnings,
        });
        Ok(())
    }
}

/// Whether a file is a Word document, by its extension.
pub fn is_word(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("docx"))
}

/// What a file to import is, by its extension: `word`, `markdown` (pandoc's), `typst` or `latex`.
pub fn import_kind(path: &Path) -> &'static str {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match extension.as_str() {
        "docx" => "word",
        "md" | "markdown" | "mdown" | "mkd" | "txt" => "markdown",
        "typ" => "typst",
        _ => "latex",
    }
}

#[tauri::command]
pub fn paper_import(app: AppHandle, state: Shared, source: String, folder: String) -> Result<PaperView, String> {
    let mut s = state.lock().map_err(err)?;
    s.import(Path::new(&source), Path::new(&folder))?;
    emit(&app);
    Ok(s.view(&[], true))
}

/// The report of the import that made the document, once.
#[tauri::command]
pub fn paper_import_report(state: Shared) -> Result<Option<ImportReport>, String> {
    Ok(state.lock().map_err(err)?.imported.take())
}

#[tauri::command]
pub fn paper_save(state: Shared, path: Option<String>) -> Result<String, String> {
    state.lock().map_err(err)?.save(path.as_deref().map(Path::new))
}

/// Opens a link of the document in the browser (or the mail program):
/// web, mail and DOI addresses only, never a file or a program.
#[tauri::command]
pub fn paper_open_link(url: String) -> Result<(), String> {
    let url = url.trim();
    let target = match url.strip_prefix("doi:") {
        Some(doi) => format!("https://doi.org/{doi}"),
        None => deck_core::paper::link_target(url),
    };
    let lower = target.to_ascii_lowercase();
    let allowed = ["https://", "http://", "mailto:"].iter().any(|s| lower.starts_with(s));
    if !allowed || !deck_core::paper::is_url(&target) || target.chars().any(|c| c.is_control() || c == '"') {
        return Err(format!("{url}: only web and mail addresses are opened"));
    }
    // The system's own opener, given the address as one argument (no shell).
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(&target).spawn().map(|_| ()).map_err(|e| format!("{target}: {e}"))
}

/// Keeps a recovery copy of the document's changes not saved.
#[tauri::command]
pub fn paper_autosave(state: Shared) -> Result<(), String> {
    state.lock().map_err(err)?.autosave()
}

/// Takes the recovery copy offered (`restore`), or deletes it.
#[tauri::command]
pub fn paper_restore(app: AppHandle, state: Shared, restore: bool) -> Result<PaperView, String> {
    let mut s = state.lock().map_err(err)?;
    if restore {
        s.restore()?;
    } else {
        s.discard_recovery();
    }
    emit(&app);
    Ok(s.view(&[], true))
}

/// The recovery copies of documents lost when decker stopped.
#[tauri::command]
pub fn paper_recoveries(state: Shared) -> Result<Vec<crate::recovery::Recovery>, String> {
    Ok(state.lock().map_err(err)?.recoveries())
}

/// Opens the document of a recovery copy (`open`), or deletes the copy.
#[tauri::command]
pub fn paper_recover(app: AppHandle, state: Shared, key: String, open: bool) -> Result<Option<PaperView>, String> {
    let mut s = state.lock().map_err(err)?;
    if !open {
        s.forget_recovery(&key);
        return Ok(None);
    }
    s.recover(&key)?;
    emit(&app);
    Ok(Some(s.view(&[], true)))
}

#[tauri::command]
pub fn paper_close(state: Shared) -> Result<(), String> {
    state.lock().map_err(err)?.close();
    Ok(())
}

#[tauri::command]
pub fn paper_view(state: Shared, known: Vec<String>, fresh: bool) -> Result<PaperView, String> {
    Ok(state.lock().map_err(err)?.view(&known, fresh))
}

#[tauri::command]
pub fn paper_edit(state: Shared, op: Op, known: Vec<String>) -> Result<PaperView, String> {
    let mut s = state.lock().map_err(err)?;
    let (caret, anchor, select) = s.apply(op)?;
    s.caret = caret.filter(|_| anchor.is_none());
    let mut view = s.view(&known, false);
    (view.caret, view.anchor, view.select) = (caret, anchor, select);
    Ok(view)
}

#[tauri::command]
pub fn paper_undo(state: Shared, redo: bool, known: Vec<String>) -> Result<PaperView, String> {
    let mut s = state.lock().map_err(err)?;
    s.undo(redo)?;
    s.caret = None;
    Ok(s.view(&known, false))
}

#[tauri::command]
pub fn paper_move(state: Shared, from: Pos, how: String, x: Option<f32>) -> Result<Option<Pos>, String> {
    Ok(state.lock().map_err(err)?.moved(from, &how, x))
}

/// Tells where the caret is; true when the pages are to be asked again
/// (it entered or left a formula, a footnote or a name).
#[tauri::command]
pub fn paper_caret(state: Shared, caret: Option<Pos>) -> Result<bool, String> {
    Ok(state.lock().map_err(err)?.set_caret(caret))
}

/// Where a click on a page puts the caret.
#[tauri::command]
pub fn paper_hit(state: Shared, page: usize, x: f64, y: f64) -> Result<Option<Pos>, String> {
    let s = state.lock().map_err(err)?;
    Ok(s.pages.as_ref().and_then(|p| p.hit(page, x, y)).map(|p| Pos::new(p.block, p.offset)))
}

/// The word at a place: what a double click selects.
#[tauri::command]
pub fn paper_word(state: Shared, at: Pos) -> Result<(usize, usize), String> {
    let s = state.lock().map_err(err)?;
    let text = s.paper.as_ref().and_then(|p| p.block(at.block)).map(Block::text).unwrap_or_default();
    Ok(word_bounds(&text, at.offset))
}

#[tauri::command]
pub fn paper_style_info(state: Shared, from: Pos, to: Pos) -> Result<StyleInfo, String> {
    let s = state.lock().map_err(err)?;
    Ok(s.paper.as_ref().map(|p| p.style_info(from, to)).unwrap_or_default())
}

/// Opens the drawing of a figure in the slide editor; returns its file.
#[tauri::command]
pub fn paper_edit_drawing(
    app: AppHandle,
    state: Shared,
    decks: State<Mutex<crate::state::AppState>>,
    block: u64,
) -> Result<String, String> {
    let (file, deck, dir) = state.lock().map_err(err)?.drawing(block)?;
    decks.lock().map_err(err)?.open_drawing(deck, dir, file.clone())?;
    let _ = app.emit("view-changed", ());
    let _ = app.emit("deck-changed", ());
    Ok(file.display().to_string())
}

/// Leaves the drawing for the document, saving it or not.
#[tauri::command]
pub fn paper_close_drawing(
    app: AppHandle,
    decks: State<Mutex<crate::state::AppState>>,
    save: bool,
) -> Result<(), String> {
    decks.lock().map_err(err)?.close_drawing(save)?;
    let _ = app.emit("view-changed", ());
    let _ = app.emit("deck-changed", ());
    Ok(())
}

/// The file of the drawing being edited in the slide editor, if one is.
#[tauri::command]
pub fn paper_drawing(decks: State<Mutex<crate::state::AppState>>) -> Result<Option<String>, String> {
    Ok(decks.lock().map_err(err)?.drawing.as_ref().map(|f| f.display().to_string()))
}

/// Copies the selection, or a selected block: remembered with what it is
/// (styles, headings, equations, figures, tables) for pasting here, and
/// returned as text and HTML for the clipboard.
/// The word count of the document, and of the selection (its text, captions
/// and footnotes together).
#[derive(Debug, Serialize)]
pub struct WordCount {
    count: deck_core::paper::count::Count,
    selection: Option<deck_core::paper::count::Tally>,
}

#[tauri::command]
pub fn paper_count(state: Shared, from: Option<Pos>, to: Option<Pos>) -> Result<WordCount, String> {
    state.lock().map_err(err)?.count(from, to)
}

#[tauri::command]
pub fn paper_copy(state: Shared, from: Option<Pos>, to: Option<Pos>, block: Option<u64>) -> Result<Copied, String> {
    state.lock().map_err(err)?.copy(from, to, block)
}

impl PaperState {
    /// The app's settings folder, where the user's words and dictionaries are.
    pub fn set_config_dir(&mut self, dir: PathBuf) {
        self.spelling.config = Some(dir);
        self.spelling.language = None;
        // A document opened at startup, before the folder was known.
        self.offer_recovery();
    }

    /// The word at `found` and what the dictionary would put in its place.
    pub fn suggestions(&mut self, found: Found) -> Result<(String, Vec<String>), String> {
        let paper = self.paper.as_ref().ok_or("no document is open")?;
        let block = paper.block(found.block).ok_or("no such block")?;
        let word: String = block.text().chars().skip(found.start).take(found.end.saturating_sub(found.start)).collect();
        let language = paper.meta.language.clone();
        let suggestions = self.spelling.checker(&language).map(|c| c.suggest(&word, 6)).unwrap_or_default();
        Ok((word, suggestions))
    }
}

/// What the dictionary would put in place of the misspelled word at
/// `found`: the word, then the suggestions.
#[tauri::command]
pub fn paper_spelling_suggest(state: Shared, found: Found) -> Result<(String, Vec<String>), String> {
    state.lock().map_err(err)?.suggestions(found)
}

/// A word is right: added to the user's words (`save`), or ignored until
/// the app closes.
#[tauri::command]
pub fn paper_spelling_accept(state: Shared, word: String, save: bool) -> Result<(), String> {
    state.lock().map_err(err)?.spelling.accept(&word, save)
}

/// Adds a Hunspell dictionary (a `.dic` file with its `.aff` beside it) to
/// the user's: returns its name.
#[tauri::command]
pub fn paper_add_dictionary(state: Shared, path: String) -> Result<String, String> {
    state.lock().map_err(err)?.spelling.add_dictionary(Path::new(&path))
}

/// Where a text occurs in the document.
#[tauri::command]
pub fn paper_find(state: Shared, query: String, case: Option<bool>) -> Result<Vec<Found>, String> {
    let s = state.lock().map_err(err)?;
    Ok(s.paper.as_ref().map(|p| p.find(&query, case.unwrap_or(false))).unwrap_or_default())
}

/// The name the user's tracked changes are made under.
#[tauri::command]
pub fn paper_set_author(state: Shared, name: String) -> Result<(), String> {
    state.lock().map_err(err)?.author = name.trim().to_string();
    Ok(())
}

/// The tracked change after the caret (before it, `back`): its start and end.
#[tauri::command]
pub fn paper_next_change(state: Shared, at: Pos, back: bool) -> Result<Option<(Pos, Pos)>, String> {
    let s = state.lock().map_err(err)?;
    Ok(s.paper.as_ref().and_then(|p| p.next_change(at, back)))
}

/// The text between two places, for the clipboard.
#[tauri::command]
pub fn paper_text(state: Shared, from: Pos, to: Pos) -> Result<String, String> {
    let s = state.lock().map_err(err)?;
    Ok(s.paper.as_ref().map(|p| p.text_between(from, to)).unwrap_or_default())
}

#[tauri::command]
pub fn paper_export(state: Shared, kind: String, path: String) -> Result<Vec<String>, String> {
    state.lock().map_err(err)?.export(&kind, Path::new(&path))
}

/// (Off the main thread: LaTeX takes seconds, and the window stays alive.)
#[tauri::command(async)]
pub fn paper_latex_preview(state: Shared) -> Result<LatexPreview, String> {
    // The document is only held while its project is written.
    let (folder, warnings) = state.lock().map_err(err)?.latex_project()?;
    latex_preview(&folder, warnings)
}

#[tauri::command]
pub fn paper_notations_info(state: Shared) -> Result<NotationsInfo, String> {
    Ok(state.lock().map_err(err)?.notations_info())
}

#[tauri::command]
pub fn paper_notations_data(state: Shared) -> Result<NotationsData, String> {
    Ok(state.lock().map_err(err)?.notations_data())
}

#[tauri::command]
pub fn paper_new_notations(state: Shared) -> Result<(), String> {
    state.lock().map_err(err)?.new_notations()
}

#[tauri::command]
pub fn paper_import_notations(state: Shared, path: String) -> Result<usize, String> {
    state.lock().map_err(err)?.import_notations(Path::new(&path))
}

#[tauri::command]
pub fn paper_notation_use(
    state: Shared,
    language: Option<String>,
    tags: Option<Vec<String>>,
    remove: Option<bool>,
) -> Result<(), String> {
    state.lock().map_err(err)?.set_notation_use(language, tags, remove.unwrap_or(false))
}

#[tauri::command]
pub fn paper_edit_notations(state: Shared, edit: NotationEdit) -> Result<(), String> {
    state.lock().map_err(err)?.edit_notations(edit)
}

#[tauri::command]
pub fn paper_export_notations(
    state: Shared,
    path: String,
    target: Option<deck_core::notations::LatexTarget>,
) -> Result<(), String> {
    state.lock().map_err(err)?.export_notations(Path::new(&path), target.unwrap_or_default())
}

#[tauri::command]
pub fn paper_import_latex_notations(
    state: Shared,
    path: String,
    options: deck_convert::latex_notations::ImportOptions,
) -> Result<deck_convert::latex_notations::ImportResult, String> {
    state.lock().map_err(err)?.import_latex_notations(Path::new(&path), &options)
}

#[tauri::command]
pub fn paper_preview_math(state: Shared, source: String) -> Result<String, String> {
    state.lock().map_err(err)?.preview_math(&source)
}

#[tauri::command]
pub fn paper_bib_info(state: Shared) -> Result<BibInfo, String> {
    Ok(state.lock().map_err(err)?.bib_info())
}

#[tauri::command]
pub fn paper_new_bibliography(state: Shared) -> Result<(), String> {
    state.lock().map_err(err)?.new_bibliography()
}

#[tauri::command]
pub fn paper_import_bibliography(state: Shared, path: String) -> Result<usize, String> {
    state.lock().map_err(err)?.import_bibliography(Path::new(&path))
}

#[tauri::command]
pub fn paper_layout_from(app: AppHandle, state: Shared, path: String) -> Result<Vec<String>, String> {
    let notes = state.lock().map_err(err)?.layout_from(Path::new(&path))?;
    emit(&app);
    Ok(notes)
}

#[tauri::command]
pub fn paper_add_citation_style(state: Shared, path: String) -> Result<String, String> {
    state.lock().map_err(err)?.add_citation_style(Path::new(&path))
}

#[tauri::command]
pub fn paper_add_template(app: AppHandle, state: Shared, path: String) -> Result<usize, String> {
    let copied = state.lock().map_err(err)?.add_template(Path::new(&path))?;
    emit(&app);
    Ok(copied)
}

#[tauri::command]
pub fn paper_citation_style(state: Shared, style: Option<String>) -> Result<(), String> {
    state.lock().map_err(err)?.set_citation_style(style)
}

#[tauri::command]
pub fn paper_bib_put(state: Shared, old: Option<String>, entry: deck_core::bib::Entry) -> Result<(), String> {
    state.lock().map_err(err)?.bib_put(old, entry)
}

#[tauri::command]
pub fn paper_bib_remove(state: Shared, key: String) -> Result<(), String> {
    state.lock().map_err(err)?.bib_remove(&key)
}

#[tauri::command]
pub fn paper_bib_merge(state: Shared, text: String) -> Result<Vec<String>, String> {
    state.lock().map_err(err)?.bib_merge(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawing_is_made_edited_as_a_deck_and_saved() {
        use crate::state::AppState;
        use deck_core::paper::drawing::Drawing;
        let mut s = state();
        let p = first_text(&s);
        let (_, _, select) = s.apply(Op::Insert { after: Some(p), what: "drawing".into(), path: None }).unwrap();
        let block = select.unwrap();
        let view = s.view(&[], true);
        let info = view.blocks.iter().find(|b| b.id == block).unwrap();
        assert_eq!((info.kind, info.src.as_str()), ("figure", "figures/drawing-1.fig.json"));
        assert!(view.errors.is_empty(), "an empty drawing is drawn: {:?}", view.errors);
        // A second one takes the next name.
        s.apply(Op::Insert { after: Some(block), what: "drawing".into(), path: None }).unwrap();
        assert!(s.dir().join("figures/drawing-2.fig.json").is_file());
        // As a deck: one slide, the canvas, the document's folder for its pictures.
        let (file, deck, dir) = s.drawing(block).unwrap();
        assert_eq!((deck.slides.len(), deck.width, deck.height), (1, 360.0, 200.0));
        assert_eq!((file.clone(), dir.clone()), (s.dir().join("figures/drawing-1.fig.json"), s.dir()));
        assert!(s.drawing(p).is_err(), "a paragraph is no drawing");
        // The slide editor takes it in place of the presentation, which is kept.
        let mut decks = AppState::default();
        let mut talk = deck_core::Deck::new("Talk");
        talk.slides.push(Default::default());
        decks.load(talk, PathBuf::from("/somewhere/talk.deck"));
        decks.open_drawing(deck, dir, file.clone()).unwrap();
        assert_eq!(decks.dir, s.dir());
        let shape =
            deck_core::Shape { rect: deck_core::Rect { x: 10.0, y: 10.0, w: 50.0, h: 30.0 }, ..Default::default() };
        decks.deck.as_mut().unwrap().slides[0].elements.push(deck_core::Element::Shape(shape));
        decks.set_canvas(360.0, 100.0).unwrap();
        assert!(decks.set_canvas(f64::NAN, 100.0).is_err());
        decks.dirty = true;
        // Leaving it saves the file; the presentation is back.
        decks.close_drawing(true).unwrap();
        let saved = Drawing::from_json(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!((saved.elements.len(), saved.height), (1, 100.0));
        assert_eq!(decks.deck.as_ref().unwrap().title, "Talk");
        assert!(decks.drawing.is_none() && !decks.dirty && decks.dir == std::path::Path::new("/somewhere/talk.deck"));
        assert!(decks.set_canvas(100.0, 100.0).is_err(), "a presentation keeps its size");
        // The page follows the file.
        let view = s.view(&[], true);
        let rect = view.blocks.iter().find(|b| b.id == block).unwrap().geometry.as_ref().unwrap().rects[0];
        assert!((rect.height - 100.0).abs() < 1.0, "{rect:?}");
        // A presentation with unsaved changes is not put aside.
        decks.dirty = true;
        let (file, deck, dir) = s.drawing(block).unwrap();
        assert!(decks.open_drawing(deck, dir, file).unwrap_err().contains("not saved"));
    }

    #[test]
    fn words_are_counted_in_the_document_and_the_selection() {
        let mut s = state();
        let p = first_text(&s);
        let at = Pos::new(p, 0);
        s.apply(Op::Type { from: at, to: at, text: "Four words $x$ here.^[A note.] ".into() }).unwrap();
        let all = s.count(None, None).unwrap();
        assert!(all.selection.is_none());
        assert_eq!(all.count.footnotes.words, 2);
        assert_eq!(s.view(&[], false).words, all.count.text.words);
        let some = s.count(Some(Pos::new(p, 0)), Some(Pos::new(p, 10))).unwrap();
        assert_eq!(some.selection.unwrap().words, 2, "Four words");
    }

    #[test]
    fn tracked_changes_are_made_reviewed_and_undone() {
        let mut s = state();
        s.author = "Ana".into();
        let p = first_text(&s);
        let at = |offset| Pos::new(p, offset);
        s.apply(Op::Type { from: at(0), to: at(0), text: "Deep warm water.".into() }).unwrap();
        s.apply(Op::Track { on: true }).unwrap();
        // "warm" typed over: struck, "cold" after it.
        let (caret, ..) = s.apply(Op::Type { from: at(5), to: at(9), text: "cold".into() }).unwrap();
        assert_eq!(caret, Some(at(13)));
        // Backspace in what was typed takes it away; in older text, strikes it.
        let (caret, ..) = s.apply(Op::Backspace { at: at(13) }).unwrap();
        assert_eq!(caret, Some(at(12)));
        let (caret, ..) = s.apply(Op::Backspace { at: at(3) }).unwrap();
        assert_eq!(caret, Some(at(2)));
        let (caret, ..) = s.apply(Op::DeleteForward { at: at(12) }).unwrap();
        assert_eq!(caret, Some(at(13)));
        let text = |s: &PaperState| s.paper.as_ref().unwrap().block(p).unwrap().text();
        assert_eq!(text(&s), "Deep warmcol water.");
        let view = s.view(&[], false);
        assert_eq!(view.changes, 2);
        let next = s.paper.as_ref().unwrap().next_change(at(0), false).unwrap();
        assert_eq!(next, (at(2), at(3)));
        // A clean PDF leaves the document's changes as they are.
        let pdf = std::env::temp_dir().join(format!("decker-accepted-{}.pdf", std::process::id()));
        s.export("pdf-accepted", &pdf).unwrap();
        assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
        let _ = std::fs::remove_file(&pdf);
        assert_eq!(s.view(&[], false).changes, 2);
        // All accepted: the text as edited.
        s.apply(Op::Changes { from: None, to: None, accept: true }).unwrap();
        assert_eq!(text(&s), "Dep colwater.");
        s.undo(false).unwrap();
        // Or the change at the caret rejected.
        s.apply(Op::Changes { from: Some(at(10)), to: None, accept: false }).unwrap();
        assert_eq!(text(&s), "Deep warm water.");
        assert_eq!(s.view(&[], false).changes, 2);
        assert!(s.paper.as_ref().unwrap().meta.track_changes);
        assert!(s.apply(Op::Changes { from: Some(at(1)), to: None, accept: false }).is_err());
    }

    #[test]
    fn index_entries_are_marked_changed_and_removed_at_the_caret() {
        let mut s = state();
        let p = first_text(&s);
        let at = Pos::new(p, 0);
        s.apply(Op::Type { from: at, to: at, text: "Of internal waves.".into() }).unwrap();
        let index = |term: Option<&str>| StyleChange { index: Some(term.map(String::from)), ..Default::default() };
        let entries = |s: &PaperState| {
            let runs = s.paper.as_ref().unwrap().block(p).unwrap().runs().unwrap().to_vec();
            runs.into_iter().filter_map(|r| r.index.map(|i| (r.text, i))).collect::<Vec<_>>()
        };
        s.apply(Op::Style { from: Pos::new(p, 3), to: Pos::new(p, 17), change: index(Some("")) }).unwrap();
        assert_eq!(entries(&s), [("internal waves".to_string(), String::new())]);
        // At the caret, without selecting it, the term changes.
        let caret = Pos::new(p, 8);
        s.apply(Op::Style { from: caret, to: caret, change: index(Some("Waves, internal")) }).unwrap();
        assert_eq!(entries(&s), [("internal waves".to_string(), "Waves, internal".to_string())]);
        // `null` from the toolbar: no longer an entry.
        let change: StyleChange = serde_json::from_str(r#"{"index": null}"#).unwrap();
        s.apply(Op::Style { from: caret, to: caret, change }).unwrap();
        assert!(entries(&s).is_empty());
        assert_eq!(s.paper.as_ref().unwrap().block(p).unwrap().runs().unwrap().len(), 1);
    }

    #[test]
    fn copy_and_paste_keep_what_is_copied() {
        let mut s = state();
        let p = first_text(&s);
        let at = Pos::new(p, 0);
        s.apply(Op::Type { from: at, to: at, text: "Some bold words".into() }).unwrap();
        let change = StyleChange { bold: Some(true), ..Default::default() };
        s.apply(Op::Style { from: Pos::new(p, 5), to: Pos::new(p, 9), change }).unwrap();
        let texts = |s: &PaperState| s.paper.as_ref().unwrap().blocks.iter().map(Block::text).collect::<Vec<_>>();
        let before = texts(&s).len();
        // Copied text carries its style, to this document and to others.
        let copied = s.copy(Some(Pos::new(p, 5)), Some(Pos::new(p, 15)), None).unwrap();
        assert_eq!((copied.text.as_str(), copied.html.as_str()), ("bold words", "<p><b>bold</b> words</p>"));
        let end = Pos::new(p, 15);
        let paste = |text: &str, at: Pos, plain: bool| Op::Paste {
            from: at,
            to: at,
            after: None,
            text: text.into(),
            blocks: vec![],
            plain,
        };
        // The clipboard gives the text back with its own line ends.
        let (caret, ..) = s.apply(paste("bold words\r\n", end, false)).unwrap();
        assert_eq!(caret, Some(Pos::new(p, 25)));
        let runs = s.paper.as_ref().unwrap().block(p).unwrap().runs().unwrap().to_vec();
        assert_eq!(runs.iter().filter(|r| r.bold).map(|r| r.text.as_str()).collect::<Vec<_>>(), ["bold", "bold"]);
        // As plain text, without it.
        s.apply(paste("bold words", Pos::new(p, 25), true)).unwrap();
        let runs = s.paper.as_ref().unwrap().block(p).unwrap().runs().unwrap().to_vec();
        assert_eq!(runs.iter().filter(|r| r.bold).count(), 2);
        // Another text on the clipboard is typed in, lines as paragraphs.
        s.apply(paste("one\ntwo", Pos::new(p, 0), false)).unwrap();
        assert_eq!(texts(&s).len(), before + 1);
        // Formatted text from another program: headings, lists and tables.
        let run = |text: &str, bold: bool| PastedRun { text: text.into(), bold, ..PastedRun::default() };
        let blocks = vec![
            Pasted::Heading { level: 5, runs: vec![run("Title", true)] },
            Pasted::ListItem { level: 1, ordered: true, runs: vec![run("item", false)] },
            Pasted::Table { rows: vec![vec!["a".into(), "b".into()], vec!["c".into()]], header: true },
            Pasted::Paragraph { runs: vec![run("end", true)] },
        ];
        let last = s.paper.as_ref().unwrap().blocks.last().unwrap().id;
        let n = s.paper.as_ref().unwrap().len_of(last);
        // In an empty paragraph, so that the heading stays one.
        let (empty, ..) = s.apply(Op::Enter { from: Pos::new(last, n), to: Pos::new(last, n) }).unwrap();
        let empty = empty.unwrap();
        let op = Op::Paste { from: empty, to: empty, after: None, text: "ignored".into(), blocks, plain: false };
        let (caret, ..) = s.apply(op).unwrap();
        let paper = s.paper.as_ref().unwrap();
        let kinds: Vec<&BlockKind> = paper.blocks.iter().rev().take(4).rev().map(|b| &b.kind).collect();
        assert!(matches!(kinds[0], BlockKind::Heading { level: 3, runs, .. } if !runs[0].bold), "{kinds:?}");
        assert!(matches!(kinds[1], BlockKind::ListItem { level: 1, ordered: true, .. }), "{kinds:?}");
        assert!(matches!(kinds[2], BlockKind::Table { rows, header: true, .. } if rows[1].len() == 2), "{kinds:?}");
        assert!(matches!(kinds[3], BlockKind::Paragraph(q) if q.text() == "end" && q.runs[0].bold), "{kinds:?}");
        assert_eq!(caret.map(|c| c.offset), Some(3));
        // A selected block is copied whole and pasted after another.
        let table = paper.blocks.iter().find(|b| matches!(b.kind, BlockKind::Table { .. })).unwrap().id;
        let copied = s.copy(None, None, Some(table)).unwrap();
        assert_eq!(copied.text, "a\tb\nc\t");
        let count = texts(&s).len();
        let op =
            Op::Paste { from: at, to: at, after: Some(table), text: copied.text.clone(), blocks: vec![], plain: false };
        let (_, _, select) = s.apply(op).unwrap();
        let paper = s.paper.as_ref().unwrap();
        assert_eq!(paper.blocks.len(), count + 1);
        let i = paper.index_of(table).unwrap();
        assert!(matches!(paper.blocks[i + 1].kind, BlockKind::Table { .. }));
        assert_eq!(select, Some(paper.blocks[i + 1].id));
        s.undo(false).unwrap();
        assert_eq!(texts(&s).len(), count);
        assert!(s.copy(None, None, None).is_err());
    }

    #[test]
    fn notations_made_used_and_renamed() {
        let mut s = state();
        let p = first_text(&s);
        assert!(!s.notations_info().present && s.notations_data().set.is_none());
        s.new_notations().unwrap();
        assert!(s.notations_info().present);
        let set = NotationSet::from_toml(
            "[notations.speed]\nsymbol = 'c_0'\n[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n",
        )
        .unwrap();
        let file = s.dir().join("other.toml");
        std::fs::write(&file, set.to_toml()).unwrap();
        assert_eq!(s.import_notations(&file).unwrap(), 2);
        let at = Pos::new(p, 0);
        s.apply(Op::Type { from: at, to: at, text: "With @cfd at $speed$.".into() }).unwrap();
        let view = s.view(&[], true);
        assert!(view.errors.is_empty(), "{:?}", view.errors);
        assert_eq!(s.notations_data().used, ["cfd"]);
        assert!(s.preview_math("speed^2").unwrap().starts_with("<svg") && s.preview_math("nothing_known").is_err());
        // A renamed acronym is renamed in the text.
        let mut acronym = set.acronyms[0].clone();
        acronym.name = "dns".into();
        s.edit_notations(NotationEdit::Put {
            old: Some("cfd".into()),
            entry: deck_core::notations::Entry::Acronym(acronym),
        })
        .unwrap();
        assert_eq!(s.paper.as_ref().unwrap().block(p).unwrap().text(), "With @dns at $speed$.");
        assert!(s.view(&[], true).errors.is_empty());
        let names: Vec<String> = s.notations_info().entries.into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["speed", "dns"]);
        // Without the notations the formula no longer typesets.
        s.set_notation_use(None, None, true).unwrap();
        assert_eq!(s.view(&[], true).errors.len(), 1);
    }

    #[test]
    fn a_bibliography_made_cited_and_renamed() {
        let mut s = state();
        let p = first_text(&s);
        assert!(!s.bib_info().editable);
        s.new_bibliography().unwrap();
        let added = s
            .bib_merge("@article{smith2020, title={Waves}, author={Smith, Ann}, journal={J. Fluid}, year={2020}}")
            .unwrap();
        assert_eq!(added, ["smith2020"]);
        let at = Pos::new(p, 0);
        s.apply(Op::Type { from: at, to: at, text: "As @smith2020 says.".into() }).unwrap();
        let view = s.view(&[], true);
        assert_eq!((view.keys.clone(), view.errors.len()), (vec!["smith2020".to_string()], 0));
        assert_eq!(view.bibliography.as_ref().map(|b| b.file.as_str()), Some("references.bib"));
        let info = s.bib_info();
        assert!(info.editable && info.entries[0].cited && info.entries[0].author == "Smith");
        // A renamed key is renamed in the text.
        let mut entry = info.entries[0].entry.clone();
        entry.key = "smith".into();
        s.bib_put(Some("smith2020".into()), entry).unwrap();
        assert_eq!(s.paper.as_ref().unwrap().block(p).unwrap().text(), "As @smith says.");
        assert_eq!(s.view(&[], true).keys, ["smith"]);
        s.set_citation_style(Some("apa".into())).unwrap();
        assert_eq!(s.paper.as_ref().unwrap().bibliography.as_ref().unwrap().style, "apa");
        // A journal's CSL style, copied into `typst/` and offered by its title.
        let csl = s.dir().join("journal-of-waves.csl");
        std::fs::write(
            &csl,
            "<?xml version=\"1.0\"?><style xmlns=\"http://purl.org/net/xbiblio/csl\" class=\"in-text\" version=\"1.0\"><info><title>Journal of Waves</title><id>w</id><updated>2020-01-01T00:00:00+00:00</updated></info><citation><layout><text variable=\"citation-number\"/></layout></citation><bibliography><layout><text variable=\"title\"/></layout></bibliography></style>",
        )
        .unwrap();
        assert_eq!(s.add_citation_style(&csl).unwrap(), "Journal of Waves");
        assert_eq!(s.paper.as_ref().unwrap().bibliography.as_ref().unwrap().style, "journal-of-waves.csl");
        let view = s.view(&[], true);
        assert!(view
            .styles
            .contains(&("journal-of-waves.csl".into(), "Journal of Waves (journal-of-waves.csl)".into())));
        assert_eq!(view.errors.len(), 0, "{:?}", view.errors);
        let other = s.dir().join("notes.txt");
        std::fs::write(&other, "not a style").unwrap();
        assert!(s.add_citation_style(&other).is_err());
        s.bib_remove("smith").unwrap();
        assert!(s.view(&[], true).keys.is_empty());
    }

    fn state() -> PaperState {
        let mut s = PaperState::default();
        s.new_document().unwrap();
        s
    }

    fn first_text(s: &PaperState) -> u64 {
        s.paper.as_ref().unwrap().blocks.iter().find(|b| matches!(b.kind, BlockKind::Paragraph(_))).unwrap().id
    }

    #[test]
    fn sections_are_moved_and_shifted_and_undone() {
        let mut s = state();
        let headings = |s: &PaperState| -> Vec<(u8, String)> {
            s.paper
                .as_ref()
                .unwrap()
                .blocks
                .iter()
                .filter_map(|b| match &b.kind {
                    BlockKind::Heading { level, .. } => Some((*level, b.text())),
                    _ => None,
                })
                .collect()
        };
        let paper = s.paper.as_mut().unwrap();
        paper.heading(1, "Method");
        paper.paragraph("How.");
        let before = headings(&s);
        assert!(before.len() >= 2, "{before:?}");
        let ids: Vec<u64> = s
            .paper
            .as_ref()
            .unwrap()
            .blocks
            .iter()
            .filter(|b| matches!(b.kind, BlockKind::Heading { .. }))
            .map(|b| b.id)
            .collect();
        let last = *ids.last().unwrap();
        s.apply(Op::Section { block: last, before: Some(ids[0]), step: 0, level: 0 }).unwrap();
        assert_eq!(headings(&s)[0], *before.last().unwrap());
        s.undo(false).unwrap();
        assert_eq!(headings(&s), before);
        s.apply(Op::Section { block: ids[0], before: None, step: 1, level: 0 }).unwrap();
        assert_eq!(headings(&s)[1], before[0]);
        s.undo(false).unwrap();
        let level = before[0].0;
        s.apply(Op::Section { block: ids[0], before: None, step: 0, level: 1 }).unwrap();
        assert_eq!(headings(&s)[0].0, level + 1);
        assert!(s.apply(Op::Section { block: ids[0], before: Some(ids[0]), step: 0, level: 0 }).is_err());
    }

    #[test]
    fn typing_and_moving_in_the_cells_of_a_table() {
        let mut s = state();
        let p = first_text(&s);
        let (_, _, table) = s.apply(Op::Insert { after: Some(p), what: "table".into(), path: None }).unwrap();
        let table = table.unwrap();
        s.dirty = false;
        let text = |s: &PaperState| s.paper.as_ref().unwrap().block(table).unwrap().text();
        let cells = text(&s).chars().filter(|c| *c == '\t' || *c == '\n').count();
        let first = s.paper.as_ref().unwrap().block(table).unwrap().cell_piece(0, 0).unwrap();
        let at = Pos::new(table, first.0 + first.1);
        // Tab to a cell that is there moves the caret: nothing to save, nothing to undo.
        let undo = s.undo.len();
        let (next, ..) = s.apply(Op::Cell { at, back: false }).unwrap();
        let next = next.unwrap();
        assert!(next.offset > at.offset && !s.dirty && s.undo.len() == undo);
        let (back, ..) = s.apply(Op::Cell { at: next, back: true }).unwrap();
        assert_eq!(back, Some(at));
        // Typing goes in the cell; the view gives the rows.
        let (after, ..) = s.apply(Op::Type { from: next, to: next, text: "x".into() }).unwrap();
        assert_eq!(after, Some(Pos::new(table, next.offset + 1)));
        assert!(s.dirty);
        let view = s.view(&[], true);
        let info = view.blocks.iter().find(|b| b.id == table).unwrap();
        assert!(info.rows[0][1].ends_with('x'), "{:?}", info.rows);
        let geometry = info.geometry.as_ref().unwrap();
        assert_eq!(geometry.pieces.len(), cells);
        assert_eq!(geometry.chars, text(&s).chars().count());
        // Tab after the last cell makes a row, which undo takes back.
        let end = Pos::new(table, geometry.chars);
        let undo = s.undo.len();
        s.apply(Op::Cell { at: end, back: false }).unwrap();
        assert_eq!(s.undo.len(), undo + 1);
        assert!(text(&s).chars().count() > end.offset);
        s.undo(false).unwrap();
        assert_eq!(text(&s).chars().count(), end.offset);
        // The panel's cells keep the styles of those whose text stays.
        s.apply(Op::Style {
            from: Pos::new(table, next.offset),
            to: Pos::new(table, next.offset + 1),
            change: StyleChange { bold: Some(true), ..Default::default() },
        })
        .unwrap();
        let mut rows = s.view(&[], true).blocks.iter().find(|b| b.id == table).unwrap().rows.clone();
        rows[0][0] = "changed".into();
        s.apply(Op::Table { block: table, rows, header: true, align: None, widths: Some(vec![0.0, 0.4]) }).unwrap();
        let BlockKind::Table { rows, .. } = &s.paper.as_ref().unwrap().block(table).unwrap().kind else { panic!() };
        assert!(rows[0][0][0].text == "changed" && rows[0][1].iter().any(|r| r.bold && r.text == "x"), "{rows:?}");

        // Two cells merged: one piece of text, a span; undo takes it back.
        let span = deck_core::paper::Span { row: 0, column: 0, rows: 1, columns: 2 };
        s.apply(Op::Merge { block: table, span, split: false }).unwrap();
        let info = s.view(&[], true).blocks.into_iter().find(|b| b.id == table).unwrap();
        assert_eq!(info.spans, [span]);
        assert!(info.rows[0][0].starts_with("changed") && info.rows[0][1].is_empty(), "{:?}", info.rows);
        // A column inserted before the merge moves it; removed, it comes back.
        s.apply(Op::Line { block: table, at: 0, column: true, remove: false }).unwrap();
        let info = s.view(&[], true).blocks.into_iter().find(|b| b.id == table).unwrap();
        assert_eq!((info.spans[0].column, info.rows[0].len()), (1, 3));
        assert_eq!(info.widths, [0.0, 0.0, 0.4]);
        s.apply(Op::Line { block: table, at: 0, column: true, remove: true }).unwrap();
        assert!(s.apply(Op::Line { block: table, at: 9, column: false, remove: true }).is_err());
        // The caret passes over the hidden cell.
        let block = s.paper.as_ref().unwrap().block(table).unwrap();
        let (start, len) = block.cell_piece(0, 0).unwrap();
        let (below, _) = block.cell_piece(1, 0).unwrap();
        assert_eq!(s.moved(Pos::new(table, start + len), "right", None), Some(Pos::new(table, below)));
        assert_eq!(s.moved(Pos::new(table, below), "left", None), Some(Pos::new(table, start + len)));
        assert!(s.apply(Op::Merge { block: table, span, split: true }).is_ok());
        assert!(s.apply(Op::Merge { block: table, span, split: true }).is_err());
        s.undo(false).unwrap();
        s.undo(false).unwrap();
        let info = s.view(&[], true).blocks.into_iter().find(|b| b.id == table).unwrap();
        assert!(info.spans.is_empty() && !info.rows[0][1].is_empty(), "{:?}", info.rows);
    }

    #[test]
    fn a_latex_document_is_imported_and_typeset() {
        let dir = std::env::temp_dir().join(format!("decker-paper-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let tex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/latex-article/article.tex");
        let mut s = PaperState::default();
        s.import(&tex, &dir).unwrap();
        let report = s.imported.take().unwrap();
        assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
        assert_eq!(report.folder, dir.to_string_lossy());
        let view = s.view(&[], true);
        assert!(view.open && !view.dirty && view.errors.is_empty(), "{:?}", view.errors);
        assert_eq!(view.pages.len(), 2);
        assert_eq!(view.meta.title, "Waves in a stratified fluid: an example");
        let kinds: Vec<&str> = view.blocks.iter().map(|b| b.kind).collect();
        for kind in ["heading", "paragraph", "equation", "list_item", "figure", "table"] {
            assert!(kinds.contains(&kind), "{kind}: {kinds:?}");
        }
        // The notations made of its commands are the document's.
        let names: Vec<String> = s.notations_info().entries.iter().map(|n| n.name.clone()).collect();
        assert_eq!(names, ["Fr", "bu", "pd"]);
        // The folder holds a document now: it is not written over.
        assert!(s.import(&tex, &dir).unwrap_err().contains("already holds a document"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_typst_template_is_added_and_applied() {
        let base = std::env::temp_dir().join(format!("decker-paper-template-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("tpl")).unwrap();
        std::fs::write(base.join("tpl/journal.typ"), "#import \"style.typ\": tint\n#let template(title: none, body) = { set page(width: 300pt, height: 400pt); text(fill: tint)[#title]; body }\n").unwrap();
        std::fs::write(base.join("tpl/style.typ"), "#let tint = blue\n").unwrap();
        let report = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/report");
        let mut s = PaperState::default();
        s.open(&report).unwrap();
        s.save(Some(&base.join("doc"))).unwrap();
        assert_eq!(s.add_template(&base.join("tpl/journal.typ")).unwrap(), 2);
        let view = s.view(&[], true);
        assert_eq!(view.typst_files, ["journal.typ", "style.typ"]);
        assert_eq!(view.template_error, None);
        assert_eq!((view.pages[0].width, view.pages[0].height), (300.0, 400.0));
        // Undone, the layout's settings are back.
        s.undo(false).unwrap();
        assert!(s.view(&[], true).pages[0].width > 500.0);
        assert!(s.add_template(&base.join("tpl/style.typ")).unwrap_err().contains("no `template` function"));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn only_web_and_mail_addresses_are_opened() {
        for refused in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "C:\\Windows\\calc.exe",
            "calc",
            "ftp://x.org/f",
            "https://x.org/\"a",
        ] {
            assert!(paper_open_link(refused.into()).is_err(), "{refused}");
        }
    }

    #[test]
    fn lost_changes_are_offered_back() {
        let base = std::env::temp_dir().join(format!("decker-paper-recovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (config, doc) = (base.join("config"), base.join("doc"));
        let text = |s: &PaperState| markdown::to_markdown(s.paper.as_ref().unwrap());
        let mut s = PaperState::default();
        s.set_config_dir(config.clone());
        s.new_document().unwrap();
        s.save(Some(&doc)).unwrap();
        s.checkpoint("type", false);
        s.paper.as_mut().unwrap().paragraph("Lost words.");
        s.autosave().unwrap();
        assert_eq!(crate::recovery::list(&config).len(), 1);
        // decker stopped: the document opened again offers them back.
        let mut t = PaperState::default();
        t.set_config_dir(config.clone());
        t.open(&doc).unwrap();
        assert!(t.offered.is_some() && !text(&t).contains("Lost words."));
        t.restore().unwrap();
        assert!(t.dirty && text(&t).contains("Lost words."));
        t.undo(false).unwrap();
        assert!(!text(&t).contains("Lost words."), "an undo goes back to the file");
        t.undo(true).unwrap();
        t.save(None).unwrap();
        assert!(crate::recovery::list(&config).is_empty(), "saved: no copy");
        // Declined, the copy goes.
        t.checkpoint("type", false);
        t.autosave().unwrap();
        let mut u = PaperState::default();
        u.set_config_dir(config.clone());
        u.open(&doc).unwrap();
        u.discard_recovery();
        assert!(crate::recovery::list(&config).is_empty());
        // A document never saved: recovered from the list.
        let mut v = PaperState::default();
        v.set_config_dir(config.clone());
        v.new_document().unwrap();
        v.checkpoint("type", false);
        v.paper.as_mut().unwrap().paragraph("A draft.");
        v.autosave().unwrap();
        let mut w = PaperState::default();
        w.set_config_dir(config.clone());
        let list = w.recoveries();
        assert_eq!((list.len(), list[0].placed, list[0].title.as_str()), (1, false, "Untitled"));
        w.recover(&list[0].key).unwrap();
        assert!(w.dirty && !w.placed && text(&w).contains("A draft."));
        assert!(w.recoveries().is_empty(), "the open document's copy is not offered");
        w.close();
        assert!(crate::recovery::list(&config).is_empty(), "closed without saving: discarded");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn comments_follow_their_passages() {
        let base = std::env::temp_dir().join(format!("decker-paper-comments-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join(PAPER_FILE), "# Waves\n\nWaves in a tank.\n").unwrap();
        let mut s = PaperState::default();
        s.open(&base).unwrap();
        let para = s.paper.as_ref().unwrap().blocks[1].id;
        let at = |offset| Pos { block: para, offset };
        // On the word at the caret, when nothing is selected.
        s.apply(Op::Comment {
            from: at(12),
            to: at(12),
            text: "Which tank?".into(),
            author: "Ada".into(),
            date: "2026-12-06T09:00:00Z".into(),
        })
        .unwrap();
        let comments = s.view(&[], true).comments;
        assert_eq!(
            (comments[0].comment.quote.as_str(), comments[0].place),
            ("tank", Some(Found { block: para, start: 11, end: 15 }))
        );
        // Text typed before it, the same word included: it stays on its own.
        s.apply(Op::Type { from: at(0), to: at(0), text: "A tank. ".into() }).unwrap();
        let comments = s.view(&[], true).comments;
        assert_eq!(comments[0].place, Some(Found { block: para, start: 19, end: 23 }));
        assert_eq!(comments[0].comment.occurrence, 1);
        s.apply(Op::CommentReply {
            index: 0,
            text: "The big one.".into(),
            author: "Joseph".into(),
            date: String::new(),
        })
        .unwrap();
        s.apply(Op::CommentEdit { index: 0, text: "Which tank, here?".into() }).unwrap();
        s.apply(Op::CommentResolve { index: 0, resolved: true }).unwrap();
        let c = &s.paper.as_ref().unwrap().comments[0];
        assert_eq!((c.text.as_str(), c.replies.len(), c.resolved), ("Which tank, here?", 1, true));
        s.save(None).unwrap();
        let saved = std::fs::read_to_string(base.join(PAPER_FILE)).unwrap();
        assert!(
            saved.contains("[[comments]]") && saved.contains("quote = \"tank\"") && saved.contains("resolved = true"),
            "{saved}"
        );
        s.apply(Op::CommentRemove { index: 0 }).unwrap();
        assert!(s.view(&[], true).comments.is_empty());
        s.undo(false).unwrap();
        assert_eq!(s.view(&[], true).comments.len(), 1);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn misspelled_words_are_found_and_accepted() {
        let base = std::env::temp_dir().join(format!("decker-paper-spelling-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("doc")).unwrap();
        std::fs::write(
            base.join("doc").join(PAPER_FILE),
            "# Waves\n\nWaves in a tnak and a flume, $omega$ and @eq:x.\n",
        )
        .unwrap();
        let mut s = PaperState::default();
        s.set_config_dir(base.join("config"));
        s.open(&base.join("doc")).unwrap();
        let view = s.view(&[], true);
        assert!(view.dictionary.is_some());
        assert_eq!(view.misspelled.len(), 1, "{:?}", view.misspelled);
        let found = view.misspelled[0];
        let (word, suggestions) = s.suggestions(found).unwrap();
        assert_eq!(word, "tnak");
        assert!(suggestions.iter().any(|w| w == "tank"), "{suggestions:?}");
        // Added to the user's words, it is right in every document, and stays so.
        s.spelling.accept("tnak", true).unwrap();
        assert!(s.view(&[], true).misspelled.is_empty());
        assert_eq!(std::fs::read_to_string(base.join("config/words.txt")).unwrap(), "tnak\n");
        let mut again = PaperState::default();
        again.set_config_dir(base.join("config"));
        again.open(&base.join("doc")).unwrap();
        assert!(again.view(&[], true).misspelled.is_empty());
        // A language without a dictionary is not checked.
        again.paper.as_mut().unwrap().meta.language = "xx".into();
        let view = again.view(&[], true);
        assert_eq!((view.dictionary, view.misspelled.len()), (None, 0));
        // A dictionary of one's own: two files side by side.
        std::fs::write(base.join("xx.aff"), "SET UTF-8\n").unwrap();
        assert!(again.spelling.add_dictionary(&base.join("xx.dic")).is_err());
        std::fs::write(base.join("xx.dic"), "1\nWaves\n").unwrap();
        assert_eq!(again.spelling.add_dictionary(&base.join("xx.dic")).unwrap(), "xx");
        let view = again.view(&[], true);
        assert!(view.dictionary.unwrap().ends_with("xx.dic"));
        assert!(!view.misspelled.is_empty());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_word_document_is_imported_and_typeset() {
        let base = std::env::temp_dir().join(format!("decker-paper-word-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // The example report, through decker's Word export.
        let report = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/report");
        let paper = markdown::from_markdown(&std::fs::read_to_string(report.join(PAPER_FILE)).unwrap()).unwrap();
        let docx = base.join("report.docx");
        deck_convert::paper_docx::export_docx(&paper, &report, &docx).unwrap();
        let mut s = PaperState::default();
        let folder = base.join("report");
        s.import(&docx, &folder).unwrap();
        let imported = s.imported.take().unwrap();
        assert_eq!(imported.kind, "word");
        let view = s.view(&[], true);
        assert!(view.open && view.errors.is_empty(), "{:?}", view.errors);
        assert_eq!(view.meta.title, paper.meta.title);
        let kinds: Vec<&str> = view.blocks.iter().map(|b| b.kind).collect();
        for kind in ["heading", "paragraph", "equation"] {
            assert!(kinds.contains(&kind), "{kind}: {kinds:?}");
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn the_preview_with_latex_draws_the_pages() {
        let mut s = PaperState::default();
        s.open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/report")).unwrap();
        let (folder, warnings) = s.latex_project().unwrap();
        assert!(folder.join("main.tex").is_file() && folder.starts_with(std::env::temp_dir()));
        // The same folder the next time: what LaTeX left there is used again.
        assert_eq!(s.latex_project().unwrap().0, folder);
        let preview = latex_preview(&folder, warnings).unwrap();
        assert_eq!(preview.folder, folder.to_string_lossy());
        if !deck_convert::latex_run::found("pdflatex") {
            eprintln!("pdflatex is not installed: the preview is not checked further");
            return;
        }
        assert_eq!(preview.program.as_deref(), Some("pdflatex"));
        assert!(preview.errors.is_empty(), "{:?}", preview.errors);
        assert!(!preview.pages.is_empty() && preview.pages[0].svg.len() > 1000);
        assert!((preview.pages[0].width - 595.0).abs() < 20.0, "{}", preview.pages[0].width);
        if deck_convert::latex_run::found("bibtex") {
            assert!(preview.warnings.iter().all(|w| !w.contains("undefined")), "{:?}", preview.warnings);
        }
    }

    #[test]
    fn typing_undo_and_the_view() {
        let mut s = state();
        let view = s.view(&[], true);
        assert!(view.open && view.pages.len() == 1 && view.pages[0].svg.is_some() && !view.dirty);
        assert!(view.blocks.iter().all(|b| b.geometry.is_some()));
        let p = first_text(&s);
        let mut at = Pos::new(p, 0);
        for c in "Hello world".chars() {
            at = s.apply(Op::Type { from: at, to: at, text: c.to_string() }).unwrap().0.unwrap();
        }
        let hashes: Vec<String> = view.pages.iter().map(|p| p.hash.clone()).collect();
        let view = s.view(&hashes, false);
        assert!(view.dirty && view.can_undo && view.words == 3 && view.pages[0].svg.is_some());
        // Only the paragraph moved: the heading comes without its geometry.
        let changed: Vec<&str> = view.blocks.iter().filter(|b| b.geometry.is_some()).map(|b| b.kind).collect();
        assert_eq!(changed, ["paragraph"]);
        // The same pages again: no drawing sent.
        let hashes: Vec<String> = view.pages.iter().map(|p| p.hash.clone()).collect();
        assert!(s.view(&hashes, false).pages[0].svg.is_none());
        // Undo takes the last word, then the first.
        s.undo(false).unwrap();
        assert_eq!(s.paper.as_ref().unwrap().block(p).unwrap().text(), "Hello");
        s.undo(false).unwrap();
        assert_eq!(s.paper.as_ref().unwrap().block(p).unwrap().text(), "");
        s.undo(true).unwrap();
        assert_eq!(s.paper.as_ref().unwrap().block(p).unwrap().text(), "Hello");
    }

    #[test]
    fn the_formula_around_the_caret_shows_its_source() {
        let mut s = state();
        let p = first_text(&s);
        let at = Pos::new(p, 0);
        s.apply(Op::Type { from: at, to: at, text: "With $x^2$ here^[A note.].".into() }).unwrap();
        let width = |s: &mut PaperState| {
            let view = s.view(&[], true);
            let g = view.blocks.iter().find(|b| b.id == p).unwrap().geometry.clone().unwrap();
            g.lines.iter().map(|l| l.xs[l.xs.len() - 1] - l.xs[0]).sum::<f32>()
        };
        let plain = width(&mut s);
        assert!(!s.set_caret(Some(Pos::new(p, 3))), "in plain text nothing changes");
        assert!(s.set_caret(Some(Pos::new(p, 7))), "into the formula");
        assert!(width(&mut s) > plain + 5.0);
        assert!(!s.set_caret(Some(Pos::new(p, 8))), "within it");
        assert!(s.set_caret(Some(Pos::new(p, 20))), "from the formula into the note");
        assert!(width(&mut s) > plain + 15.0);
        assert!(s.set_caret(None));
        assert_eq!(width(&mut s), plain);
    }

    #[test]
    fn moving_the_caret() {
        let mut s = state();
        let p = first_text(&s);
        let at = Pos::new(p, 0);
        s.apply(Op::Type { from: at, to: at, text: "One two.\nThree".into() }).unwrap();
        s.view(&[], true);
        let heading = s.paper.as_ref().unwrap().blocks[0].id;
        assert_eq!(s.moved(Pos::new(p, 0), "left", None), Some(Pos::new(heading, 12)));
        assert_eq!(s.moved(Pos::new(p, 0), "word_right", None), Some(Pos::new(p, 4)));
        assert_eq!(s.moved(Pos::new(p, 8), "word_left", None), Some(Pos::new(p, 4)));
        assert_eq!(s.moved(Pos::new(p, 3), "end", None), Some(Pos::new(p, 8)));
        assert_eq!(s.moved(Pos::new(p, 3), "up", None).map(|p| p.block), Some(heading));
        let last = s.moved(Pos::new(p, 3), "finish", None).unwrap();
        assert_eq!((last.offset, s.moved(Pos::new(p, 3), "down", None).map(|p| p.block)), (5, Some(last.block)));
        assert_eq!(s.moved(last, "right", None), None);
        assert_eq!(word_bounds("One two.", 5), (4, 7));
        assert_eq!(word_bounds("One two.", 8), (7, 8));
    }

    #[test]
    fn saving_moves_the_folder_and_exports_write_files() {
        let mut s = state();
        let p = first_text(&s);
        let picture = s.dir().join("picture.svg");
        std::fs::write(&picture, "<svg xmlns='http://www.w3.org/2000/svg' width='10' height='10'/>").unwrap();
        let outside = std::env::temp_dir().join(format!("decker-paper-test-{}.svg", std::process::id()));
        std::fs::copy(&picture, &outside).unwrap();
        let (_, _, figure) = s
            .apply(Op::Insert { after: Some(p), what: "figure".into(), path: Some(outside.display().to_string()) })
            .unwrap();
        let view = s.view(&[], true);
        let block = view.blocks.iter().find(|b| Some(b.id) == figure).unwrap();
        assert!(block.src.starts_with("assets/decker-paper-test-") && view.errors.is_empty(), "{:?}", view.errors);
        assert!(!view.blocks.iter().any(|b| b.id == p), "the empty paragraph gave its place");
        assert!(s.save(None).is_err(), "no place yet");
        let target = std::env::temp_dir().join(format!("decker-paper-saved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        s.save(Some(&target)).unwrap();
        assert!(target.join(PAPER_FILE).exists() && target.join(&block.src).exists() && !s.dirty);
        assert!(s.view(&[], true).errors.is_empty(), "the figure is found in the new folder");
        let pdf = target.join("out.pdf");
        s.export("pdf", &pdf).unwrap();
        assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
        let docx = target.join("out.docx");
        s.export("docx", &docx).unwrap();
        assert!(std::fs::read(&docx).unwrap().starts_with(b"PK"));
        s.export("latex", &target.join("latex")).unwrap();
        assert!(target.join("latex/main.tex").exists());
        // Opening the folder again gives the same document.
        let kinds =
            |s: &PaperState| s.paper.as_ref().unwrap().blocks.iter().map(|b| b.kind.clone()).collect::<Vec<_>>();
        let saved = kinds(&s);
        s.open(&target).unwrap();
        assert_eq!(kinds(&s), saved);
        let _ = std::fs::remove_dir_all(&target);
        let _ = std::fs::remove_file(&outside);
    }
}
