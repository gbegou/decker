//! The tools that find documents and read them, piece by piece.
//!
//! A document can be longer than what an assistant can hold. So `outline` gives the headings, each
//! with the id of its block, and `read` gives a section or a run of blocks, about [`ROOM`] letters
//! at most: an answer cut short says which id to go on from. The text is decker's Markdown, the form
//! it has in `document.md` and in which `edit_document` takes it back. A presentation is read by
//! `slides_read.rs`, which these tools call.

use std::collections::BTreeMap;
use std::path::Path;

use decker_doc::{Block, BlockId, BlockKind, Document, Part};
use decker_host::{OpenedKind, OpenedPlace};
use decker_session::{count, OpenDocument};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{slides_read, Effect, Tool};
use crate::access;
use crate::consent::Caller;
use crate::desk::{shown, Desk};
use crate::outcome::{refuse, Answer, Outcome};

/// How many letters an answer holds at most, about: a few pages of text. What is left is
/// asked for with `from`.
pub(super) const ROOM: usize = 16_000;

/// How many lines an outline or a list has at most.
pub(super) const LINES: usize = 120;

/// How deep in the folders given documents are looked for, and how many are listed.
const DEPTH: usize = 4;

/// The arguments of `list_documents`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Listing {}

/// The document a tool works on.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Opening {
    /// The path of a .dkw or .dks file, or of the folder of a document.
    document: String,
    /// A chapter kept in a file, to open alone: its file or label. The answer gives its path.
    #[serde(default)]
    chapter: Option<String>,
    /// For a document with work a crash left unsaved: `take` it or `drop` it, as the person
    /// chooses.
    #[serde(default)]
    recovery: Option<Recovery>,
}

/// What to do with the work a crash left.
#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Recovery {
    /// Go on from it.
    Take,
    /// Go on from the saved file.
    Drop,
}

/// The arguments of `outline`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Outlining {
    /// The path of the document or presentation.
    document: String,
    /// Where to go on: the id the last answer ended with.
    #[serde(default)]
    from: Option<u64>,
    /// For a presentation: whether to show it as it would be with the changes proposed.
    #[serde(default)]
    proposed: bool,
}

/// The arguments of `read`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Reading {
    /// The path of the document or presentation.
    document: String,
    /// The ids of what to read: blocks of a document; slides or elements of a presentation.
    #[serde(default)]
    ids: Vec<u64>,
    /// The id of a heading: reads its whole section.
    #[serde(default)]
    section: Option<u64>,
    /// The id of the block or slide to read from, to the end or until the answer is full.
    #[serde(default)]
    from: Option<u64>,
    /// For a presentation: whether to show it as it would be with the changes proposed.
    #[serde(default)]
    proposed: bool,
}

/// The arguments of `search`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Searching {
    /// The path of the document or presentation.
    document: String,
    /// The words to find, as they are written.
    words: String,
    /// Whether to match case.
    #[serde(default)]
    match_case: bool,
}

/// The tools of this file.
pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "list_documents",
            "List documents",
            Effect::Reads,
            "Lists the documents and presentations that are open, and those in the folders this server was given.",
            |desk, caller, _: Listing| list(desk, caller),
        ),
        Tool::new(
            "open_document",
            "Open document",
            Effect::Reads,
            "Opens a document or presentation and says what it is, how long, and whether it is shown in a window. The \
             other tools open what they need: use this one first when you know nothing of it, or to settle what a \
             crash left unsaved.",
            open,
        ),
        Tool::new(
            "outline",
            "Outline",
            Effect::Reads,
            "The headings of a document with their ids, or the slides of a presentation with their ids, titles, \
             sections and number of clicks.",
            |desk, caller, asked: Outlining| {
                let opened = desk.find(caller, &asked.document)?;
                if opened.kind == OpenedKind::Presentation {
                    return slides_read::outline(desk, opened.session, asked.from, asked.proposed);
                }
                Ok(Outcome::text(desk.read_document(opened.session, move |open| headings(open, asked.from))??))
            },
        ),
        Tool::new(
            "read",
            "Read",
            Effect::Reads,
            "Reads part of a document as Markdown, one block after the other, each with its [id]; or slides, as the \
             fields of each element, with its id. Give `ids`, a `section`, or `from`; with none, it reads from the \
             start. Long answers stop and say where to go on.",
            read,
        ),
        Tool::new(
            "search",
            "Search",
            Effect::Reads,
            "Finds words in the text of a document or a presentation (notes included). Gives the ids of the blocks \
             or elements that have them, with the words around.",
            |desk, caller, asked: Searching| {
                let opened = desk.find(caller, &asked.document)?;
                if asked.words.trim().is_empty() {
                    return Err(refuse("There are no words to find."));
                }
                if opened.kind == OpenedKind::Presentation {
                    return slides_read::search(desk, opened.session, asked.words, asked.match_case);
                }
                let found = desk.read_document(opened.session, move |open| found(open.document(), &asked))?;
                Ok(Outcome::text(found))
            },
        ),
    ]
}

/// Lists what is open and what could be.
fn list(desk: &Desk, caller: &Caller) -> Answer {
    let opened = desk.host().opened_places();
    let mut lines = Vec::new();
    for one in &opened {
        let place = if desk.is_shown() { "open in a window" } else { "open here" };
        lines.push(format!("{} ({}, {place})", shown(caller, &one.place), word(&one.kind)));
    }
    if desk.is_shown() {
        // What could be opened is listed by the server itself.
        return Ok(Outcome::text(lines.join("\n")));
    }
    let mut files = Vec::new();
    for root in &caller.roots {
        look_in(root, DEPTH, &mut files);
    }
    files.sort();
    files.dedup();
    files.retain(|file| !opened.iter().any(|one| one.place == *file));
    let more = files.len().saturating_sub(LINES);
    lines.extend(files.iter().take(LINES).map(|file| shown(caller, file)));
    if more > 0 {
        lines.push(format!("… and {more} more."));
    }
    if lines.is_empty() {
        let folders: Vec<String> = caller.roots.iter().map(|root| root.display().to_string()).collect();
        let hint = if folders.is_empty() {
            "This server was given no folder to look in: the person can start it with `--root FOLDER`, or give the \
             path of a document."
                .to_string()
        } else {
            format!("There is no document in {}. `create_document` makes one.", folders.join(", "))
        };
        lines.push(hint);
    }
    Ok(Outcome::text(lines.join("\n")))
}

/// The documents of a folder and of the folders in it, as full paths. Hidden folders and those
/// programs keep their parts in are not entered.
fn look_in(folder: &Path, depth: usize, found: &mut Vec<std::path::PathBuf>) {
    let Ok(folder) = decker_session::existing_path(folder) else { return };
    if folder.join(decker_session::DOCUMENT_FILE).is_file() || folder.join(decker_session::PRESENTATION_FILE).is_file()
    {
        found.push(folder);
        return;
    }
    let Ok(entries) = std::fs::read_dir(&folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // A link is not followed: it may lead out, or around in a circle.
        let Ok(kind) = entry.file_type() else { continue };
        if name.starts_with('.') || name == "node_modules" || name == "target" || kind.is_symlink() {
            continue;
        }
        if kind.is_dir() && depth > 0 {
            look_in(&path, depth - 1, found);
        } else if kind.is_file() && path.extension().is_some_and(|end| end == "dkw" || end == "dks") {
            found.push(path);
        }
    }
}

/// What a session holds, in a word.
fn word(kind: &OpenedKind) -> &'static str {
    match kind {
        OpenedKind::Presentation => "presentation",
        _ => "document",
    }
}

/// Opens a document and says what it is.
fn open(desk: &Desk, caller: &Caller, asked: Opening) -> Answer {
    let document = match &asked.chapter {
        Some(chapter) => desk.chapter(caller, &asked.document, chapter)?,
        None => asked.document,
    };
    let found = desk.open(caller, &document)?;
    let session = found.opened.session;
    if let Some(recovery) = asked.recovery {
        desk.recover(session, recovery == Recovery::Take);
    }
    let mut lines = vec![format!("{} — {}", shown(caller, &found.opened.place), word(&found.opened.kind))];
    lines.push(match (desk.is_shown(), access::is_inside(caller, &found.opened.place)) {
        (true, _) => "It is open in a window of decker: the person sees each edit as you make it.".to_string(),
        (false, _) => "It is open here, not in a window. Edits reach the file when you call `save`.".to_string(),
    });
    lines.push(if found.opened.kind == OpenedKind::Presentation {
        slides_read::summary(desk, session)?
    } else {
        desk.read_document(session, summary)?
    });
    if desk.is_undecided(session) {
        lines.push(
            "decker stopped last time with work that was not saved. Ask the person whether to keep it, then call \
             this tool again with `recovery`."
                .to_string(),
        );
    }
    Ok(Outcome::text(lines.join("\n")))
}

/// What a document is, in a few lines.
fn summary(open: &OpenDocument) -> String {
    let document = open.document();
    let counts = count(document);
    let review = decker_doc::review(document);
    let mut lines = vec![
        format!("Title: {}", document.meta.title.to_plain()),
        format!(
            "Language {}, layout \"{}\", {} blocks, {} words.",
            document.meta.language,
            document.layout.base,
            document.blocks().len(),
            counts.words
        ),
    ];
    let (changes, comments) =
        (review.changes.len() + review.layouts.len() + review.differences.len(), review.comments.len());
    if changes + comments > 0 {
        lines.push(format!("To review: {changes} change(s) that wait, {comments} comment(s): `read_review`."));
    }
    if let Some(file) = open.chapter_alone() {
        lines.push(format!(
            "This is one chapter, {file}. The title block, the layout and the other chapters are changed in the \
             whole document."
        ));
    }
    if document.meta.track_changes {
        lines.push("Changes are tracked: every edit shows as a change to accept.".to_string());
    }
    if open.is_modified() {
        lines.push("It has changes that are not saved.".to_string());
    }
    lines.join("\n")
}

/// The headings of a document, from one of them on.
fn headings(open: &OpenDocument, from: Option<u64>) -> Result<String, String> {
    let document = open.document();
    let start = rank(document, from)?;
    let mut lines = Vec::new();
    let first = document.blocks().first().filter(|block| !matches!(block.kind, BlockKind::Heading(_)));
    if let (0, Some(first)) = (start, first) {
        lines.push(format!("[{}] (before the first heading)", first.id.0));
    }
    let files: BTreeMap<BlockId, &str> =
        document.chapter_files().iter().map(|one| (document.blocks()[one.blocks.start].id, one.file)).collect();
    for block in &document.blocks()[start..] {
        let BlockKind::Heading(heading) = &block.kind else { continue };
        if lines.len() == LINES {
            lines.push(format!("… goes on from {}", block.id.0));
            break;
        }
        let words = decker_session::count_section(document, block.id).words;
        let indent = "  ".repeat(usize::from(heading.level.saturating_sub(1)));
        let label = block.attrs.label.as_ref().map(|label| format!(" {{#{label}}}")).unwrap_or_default();
        let file = files.get(&block.id).map(|file| format!(" in {file}")).unwrap_or_default();
        lines.push(format!("{indent}[{}] {}{label} ({words} words){file}", block.id.0, heading.text.to_words_kept()));
    }
    if lines.is_empty() {
        lines.push("The document is empty: `edit_document` with an `insert` starts it.".to_string());
    }
    Ok(lines.join("\n"))
}

/// The rank of the block of an id; 0 without one.
fn rank(document: &Document, id: Option<u64>) -> Result<usize, String> {
    let Some(id) = id else { return Ok(0) };
    document.index_of(BlockId(id)).ok_or_else(|| no_block(id))
}

/// What is said of an id that is not a block's.
pub(super) fn no_block(id: u64) -> String {
    format!("There is no block {id}. Ids change when the document is opened again: `outline` or `read` shows them.")
}

/// Reads part of a document or a presentation.
fn read(desk: &Desk, caller: &Caller, asked: Reading) -> Answer {
    let opened: OpenedPlace = desk.find(caller, &asked.document)?;
    if opened.kind == OpenedKind::Presentation {
        if asked.section.is_some() {
            return Err(refuse("`section` is for documents. Give the ids of slides, which `outline` lists."));
        }
        return slides_read::read(desk, opened.session, asked.ids, asked.from, asked.proposed);
    }
    Ok(Outcome::text(desk.read_document(opened.session, move |open| read_blocks(open.document(), &asked))??))
}

/// The blocks asked for, as Markdown.
fn read_blocks(document: &Document, asked: &Reading) -> Result<String, String> {
    let blocks: Vec<&Block> = if !asked.ids.is_empty() {
        let one = |id: &u64| document.block(BlockId(*id)).ok_or_else(|| no_block(*id));
        asked.ids.iter().map(one).collect::<Result<_, _>>()?
    } else if let Some(section) = asked.section {
        section_of(document, section)?
    } else {
        document.blocks()[rank(document, asked.from)?..].iter().collect()
    };
    let mut out = String::new();
    if asked.ids.is_empty() && asked.section.is_none() && asked.from.is_none() {
        out.push_str(&head(document));
    }
    for block in blocks {
        let text = block_text(block);
        if !out.is_empty() && out.len() + text.len() > ROOM {
            out.push_str(&format!("… goes on: `read` with `from` {}.", block.id.0));
            return Ok(out);
        }
        out.push_str(&text);
        out.push_str("\n\n");
    }
    Ok(out.trim_end().to_string())
}

/// The title block of a document, as far as it is filled in.
fn head(document: &Document) -> String {
    let meta = &document.meta;
    let authors: Vec<&str> = meta.authors.iter().map(|author| author.name.as_str()).collect();
    let lines = [
        ("Title", decker_text::markdown::write_on_one_line(&meta.title)),
        ("Authors", authors.join(", ")),
        ("Date", meta.date.clone()),
        ("Keywords", meta.keywords.join(", ")),
        ("Abstract", decker_text::markdown::write_on_one_line(&meta.summary)),
    ];
    let filled = lines.iter().filter(|(_, value)| !value.is_empty());
    let mut out: String = filled.map(|(name, value)| format!("{name}: {value}\n")).collect();
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// A heading and what follows it up to the next heading of its level or above.
fn section_of(document: &Document, id: u64) -> Result<Vec<&Block>, String> {
    let start = rank(document, Some(id))?;
    let blocks = &document.blocks()[start..];
    let BlockKind::Heading(first) = &blocks[0].kind else {
        return Err(format!("Block {id} is not a heading. `outline` lists the headings."));
    };
    let ends = |block: &&Block| matches!(&block.kind, BlockKind::Heading(next) if next.level <= first.level);
    let end = blocks[1..].iter().position(|block| ends(&block)).map_or(blocks.len(), |at| at + 1);
    Ok(blocks[..end].iter().collect())
}

/// A block as an assistant reads it: its id, what is special about it, its Markdown.
pub(super) fn block_text(block: &Block) -> String {
    let mut about = block.id.0.to_string();
    match block.attrs.depth() {
        0 => {}
        1 => about.push_str(", inside the block before"),
        depth => about.push_str(&format!(", inside {depth} blocks")),
    }
    if let Some(revision) = &block.attrs.revision {
        let what = match revision.change {
            decker_text::Change::Inserted => "added",
            decker_text::Change::Deleted => "removed",
        };
        about.push_str(&format!(", {what} by {}, not accepted yet", revision.author));
    }
    let text = decker_doc::format::write_block(block);
    // An empty paragraph is written so that the file keeps it.
    format!("[{about}] {}", if text.trim() == "[]{}" { "(an empty paragraph)" } else { &text })
}

/// The places where words are, with the words around.
fn found(document: &Document, asked: &Searching) -> String {
    let query =
        decker_doc::edit::Query { words: asked.words.clone(), match_case: asked.match_case, whole_words: false };
    let places = document.find(&query);
    let mut lines: Vec<String> = Vec::new();
    for place in places.iter().take(LINES) {
        let Some(text) = document.text(place.block, &place.part) else { continue };
        let part = match &place.part {
            Part::Body => String::new(),
            Part::Caption => " caption".to_string(),
            Part::Cell { row, column } => format!(" row {} column {}", row + 1, column + 1),
            other => format!(" {other:?}"),
        };
        lines.push(format!("[{}]{part}: {}", place.block.0, around(&text.to_plain(), place.start, place.end)));
    }
    if lines.is_empty() {
        return format!("\"{}\" is nowhere in the text. Formulas and citations are not searched.", asked.words);
    }
    if places.len() > LINES {
        lines.push(format!("… {} places in all.", places.len()));
    }
    lines.join("\n")
}

/// The words around a place of a text, cut at some distance.
pub(super) fn around(text: &str, start: usize, end: usize) -> String {
    const NEAR: usize = 50;
    let letters: Vec<char> = text.chars().collect();
    let (from, to) = (start.saturating_sub(NEAR).min(letters.len()), (end + NEAR).min(letters.len()));
    let cut: String = letters[from..to].iter().collect();
    format!("{}{}{}", if from > 0 { "…" } else { "" }, cut.trim(), if to < letters.len() { "…" } else { "" })
}
