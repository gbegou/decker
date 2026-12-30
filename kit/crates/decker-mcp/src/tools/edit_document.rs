//! The tool that edits a document.
//!
//! The edits of one call are made one after the other on a draft
//! ([`decker_doc::edit::Draft`]), on the thread of the session, and become one step of undo:
//! an edit that cannot be made leaves the document as it was. The text of blocks comes in as
//! the Markdown the assistant reads them in, so that a figure, a table, a formula, a
//! citation or a label need no tool of their own.

use std::collections::BTreeSet;

use decker_doc::edit::Draft;
use decker_doc::format::{read_among, write_block};
use decker_doc::{
    Author, BlockAttrs, BlockId, BlockKind, Document, Edition, FileMetadata, FileMetadataEntry, Operation, PictureEntry,
};
use decker_host::OpenedKind;
use decker_session::OpenDocument;
use decker_text::markdown::{self, Names};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use super::edited::{step_name, Edited, Touched};
use super::look::no_block;
use super::{words, Effect, Tool};
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{refuse, Answer, Outcome};
use crate::schema;

/// The arguments of `edit_document`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Editing {
    /// The path of the document.
    document: String,
    /// A few words that say what this does, for the person's Edit menu: "Shorten the
    /// introduction".
    label: String,
    /// The edits, made in this order. All are made, or none.
    edits: Vec<Edit>,
    /// Whether to show the edits as changes the person accepts or rejects, instead of making
    /// them.
    #[serde(default)]
    propose: bool,
}

/// One edit.
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Edit {
    /// Adds blocks: paragraphs, headings, lists, figures, tables, formulas.
    Insert {
        /// The blocks, as Markdown with an empty line between them. `## Title {#sec:name}`;
        /// `$$ a = b $$ {#eq:name}` (Typst math); `![Caption](figures/a.png){#fig:name
        /// width=60%}`; a pipe table then `: Caption {#tab:name}`; `[@key]` cites, `@fig:name`
        /// refers.
        markdown: String,
        /// The id of the block they go after; 0 for the start of the document; left out for
        /// the end.
        #[serde(default)]
        after: Option<u64>,
    },
    /// Puts other content in the place of a block. Its label stays unless the new content has
    /// one.
    Replace {
        /// The id of the block.
        block: u64,
        /// The new content, as for `insert`; more than one block is fine.
        markdown: String,
    },
    /// Replaces words inside blocks: the best way to change a sentence or a formula.
    ReplaceText {
        /// The words as `read` shows them, Markdown included.
        find: String,
        /// What takes their place.
        with: String,
        /// The id of the block to look in; left out for the whole document.
        #[serde(default)]
        block: Option<u64>,
        /// Whether to replace every place. Without it the words must be in one place only.
        #[serde(default)]
        all: bool,
    },
    /// Removes blocks. A theorem or a quotation goes with the blocks inside it; a heading goes
    /// alone.
    Remove {
        /// The ids of the blocks.
        blocks: Vec<u64>,
    },
    /// Moves blocks, which stay in the order given.
    Move {
        /// The ids of the blocks.
        blocks: Vec<u64>,
        /// The id of the block they go after; 0 for the start; left out for the end.
        #[serde(default)]
        after: Option<u64>,
    },
    /// Keeps chapters in files of their own, or in the main one.
    KeepChapters {
        /// Whether in their own.
        in_files: bool,
        /// Their headings; none for all.
        #[serde(default)]
        blocks: Vec<u64>,
    },
    /// Changes the title block. What is left out stays.
    SetHead(Box<Head>),
    /// Changes the layout of the whole document.
    SetLayout {
        /// The name of the template; `list_references` with `layouts` lists them.
        #[serde(default)]
        base: Option<String>,
        /// The options to change, as nested fields, as `list_references` with `layout` shows
        /// them: `{"text": {"size": 11}}`.
        #[serde(default)]
        options: Map<String, Value>,
    },
    /// Says which editions blocks are in: a block with tags is only in the editions that show one of them.
    SetOnly {
        /// The ids of the blocks.
        blocks: Vec<u64>,
        /// The tags, such as `teacher`; none for a block that is in every edition.
        #[serde(default)]
        only: Vec<String>,
    },
}

/// The title block.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Head {
    /// The title, as Markdown.
    #[serde(default)]
    title: Option<String>,
    /// All the authors, in order.
    #[serde(default)]
    authors: Option<Vec<Writer>>,
    /// The institutions the authors name.
    #[serde(default)]
    affiliations: Option<Vec<String>>,
    /// The abstract, as Markdown.
    #[serde(default, rename = "abstract")]
    summary: Option<String>,
    /// The keywords.
    #[serde(default)]
    keywords: Option<Vec<String>>,
    /// The date, as it is printed.
    #[serde(default)]
    date: Option<String>,
    /// The language, as a code: `en`, `fr`, `en-GB`.
    #[serde(default)]
    language: Option<String>,
    /// Whether every edit from now on, the person's too, shows as a change to accept.
    #[serde(default)]
    track_changes: Option<bool>,
    /// Whether printed numbers wait for the person to update them (F9).
    #[serde(default)]
    numbers_on_demand: Option<bool>,
    /// Whether the pages leave the authors out.
    #[serde(default)]
    hide_authors: Option<bool>,
    /// Its editions, the whole list, the one used by itself first: each has an id, and the tags it shows. A block
    /// with `only="teacher"` is in the editions that show `teacher`; a solution has the tag `solution`.
    #[serde(default)]
    editions: Option<Vec<Edition>>,
    /// The captions and the credits of its pictures, printed or not: the whole list. A figure prints
    /// the credit with `{credit="under"}` after its picture, and a block `::: {.credits}` lists them all.
    #[serde(default)]
    pictures: Option<Vec<PictureEntry>>,
    /// The metadata of its PDFs, whole: what is left out is as the title block.
    #[serde(default)]
    file: Option<FileMetadataEntry>,
}

/// An author.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Writer {
    /// The name.
    name: String,
    /// The ranks, from 1, of the author's institutions.
    #[serde(default)]
    affiliations: Vec<usize>,
    /// The e-mail address.
    #[serde(default)]
    email: String,
    /// The ORCID identifier.
    #[serde(default)]
    orcid: String,
    /// Whether this is the author to write to.
    #[serde(default)]
    corresponding: bool,
}

/// The tool.
pub(super) fn tool() -> Tool {
    Tool::new(
        "edit_document",
        "Edit document",
        Effect::Changes,
        "Changes a document: adds, replaces, moves and removes blocks (text, figures, tables, formulas), changes words, \
         the title block, the layout. One call is one step the person can undo. Answers with the ids of what changed.",
        edit,
    )
    .answering::<Edited>()
    // The metadata of the files, in the list of the edits above.
    .describing("/properties/edits/items/oneOf/6/properties/file", schema::file())
}

/// Makes the edits of a call.
fn edit(desk: &Desk, caller: &Caller, asked: Editing) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    if opened.kind == OpenedKind::Presentation {
        return Err(refuse("This is a presentation: use `edit_presentation`."));
    }
    if asked.edits.is_empty() {
        return Err(refuse("There is no edit in `edits`."));
    }
    let propose = asked.propose || caller.propose;
    let (step, author) = (step_name(caller, &asked.label), caller.name.clone());
    let edited = desk.change_document(opened.session, move |open| {
        let draft = drafted(open, asked.edits)?;
        let before = open.document().clone();
        let proposed = propose || before.meta.track_changes;
        let done = open.take_draft(&step, draft, &author, propose).map_err(|error| error.to_string())?;
        let edited = Edited { step, proposed, ..compared(&before, open.document()) };
        Ok((done.is_some().then_some(edited), done))
    })?;
    let Some(edited) = edited else {
        return Ok(Outcome::data(&Edited {
            next: "Nothing changed: the document was so already.".into(),
            ..Edited::default()
        }));
    };
    Ok(Outcome::data(&edited.finished(desk, &opened)?))
}

/// The draft with every edit made on it, or why one could not be.
fn drafted(open: &OpenDocument, edits: Vec<Edit>) -> Result<Draft, String> {
    let mut drafting = Drafting { open, draft: Draft::of(open.document()), acronyms: open.companions().acronyms() };
    for (rank, edit) in edits.into_iter().enumerate() {
        drafting.make(edit).map_err(|why| format!("Edit {} cannot be made, so none was: {why}", rank + 1))?;
    }
    Ok(drafting.draft)
}

/// What differs between two states of a document, by the ids of the blocks.
fn compared(before: &Document, after: &Document) -> Edited {
    let touched = |block: &decker_doc::Block| Touched { id: block.id.0, what: words::start_of(&write_block(block)) };
    let mut edited = Edited::default();
    for block in after.blocks() {
        match before.block(block.id) {
            None => edited.added.push(touched(block)),
            Some(old) if old != block => edited.changed.push(touched(block)),
            Some(_) => {}
        }
    }
    let gone = before.blocks().iter().filter(|block| after.block(block.id).is_none());
    edited.removed = gone.map(|block| block.id.0).collect();
    edited
}

/// A draft with what is needed to read Markdown into it.
struct Drafting<'a> {
    /// The document the draft is of.
    open: &'a OpenDocument,
    /// What the edits are made on; the document changes only when all of them are right.
    draft: Draft,
    /// The names of the acronyms, which tell `@dns` the acronym from `@dns` the entry.
    acronyms: BTreeSet<String>,
}

impl Drafting<'_> {
    /// Makes one edit.
    fn make(&mut self, edit: Edit) -> Result<(), String> {
        match edit {
            Edit::Insert { markdown, after } => {
                let blocks = self.read(&markdown)?;
                let at = self.place_after(after)?;
                let blank = self.blank();
                self.insert(at, blocks)?;
                // A new document is one empty paragraph, there for the person to type in.
                blank.map_or(Ok(()), |block| self.apply(Operation::RemoveBlock { block }))
            }
            Edit::Replace { block, markdown } => self.replace(block, &markdown),
            Edit::ReplaceText { find, with, block, all } => self.replace_text(&find, &with, block, all),
            Edit::Remove { blocks } => self.remove(&blocks),
            Edit::Move { blocks, after } => self.shift(&blocks, after),
            Edit::SetOnly { blocks, only } => blocks.iter().try_for_each(|id| {
                let mut attrs = self.draft.document().blocks()[self.rank(*id)?].attrs.clone();
                attrs.set_only(decker_doc::tags_in(&only));
                self.apply(Operation::SetAttrs { block: BlockId(*id), attrs })
            }),
            Edit::KeepChapters { in_files, blocks } => {
                let headings: Vec<BlockId> = blocks.into_iter().map(BlockId).collect();
                let made = self.open.keep_chapters(self.draft.document(), &headings, in_files);
                made.map_err(|error| error.to_string())?.into_iter().try_for_each(|one| self.apply(one))
            }
            Edit::SetHead(head) => self.set_head(*head),
            Edit::SetLayout { base, options } => self.set_layout(base.as_deref(), options),
        }
    }

    /// Makes one operation on the draft.
    fn apply(&mut self, operation: Operation) -> Result<(), String> {
        self.draft.apply(operation).map_err(|error| error.to_string())
    }

    /// The rank of a block.
    fn rank(&self, id: u64) -> Result<usize, String> {
        self.draft.document().index_of(BlockId(id)).ok_or_else(|| no_block(id))
    }

    /// The one empty paragraph of a document that holds nothing else.
    fn blank(&self) -> Option<BlockId> {
        let [only] = self.draft.document().blocks() else { return None };
        matches!(&only.kind, BlockKind::Paragraph(text) if text.text.is_empty()).then_some(only.id)
    }

    /// Reads Markdown as blocks.
    fn read(&self, markdown: &str) -> Result<Vec<(BlockAttrs, BlockKind)>, String> {
        let read = read_among(markdown, &self.acronyms, &self.draft.document().labels());
        let read = read.map_err(|error| error.to_string())?;
        if read.blocks().is_empty() {
            return Err("the Markdown holds no block".to_string());
        }
        Ok(read.blocks().iter().map(|block| (block.attrs.clone(), block.kind.clone())).collect())
    }

    /// The rank of what comes after a block: past the blocks inside it. 0 for the start, the
    /// end without a block.
    fn place_after(&self, after: Option<u64>) -> Result<usize, String> {
        match after {
            None => Ok(self.draft.document().blocks().len()),
            Some(0) => Ok(0),
            Some(id) => self.draft.document().group(BlockId(id)).map(|group| group.end).ok_or_else(|| no_block(id)),
        }
    }

    /// Inserts blocks at a rank. In the middle of a theorem or a list item they belong to it,
    /// as what follows does.
    fn insert(&mut self, at: usize, blocks: Vec<(BlockAttrs, BlockKind)>) -> Result<(), String> {
        let depth = self.draft.document().blocks().get(at).map_or(0, |next| next.attrs.depth());
        for (offset, (attrs, kind)) in blocks.into_iter().enumerate() {
            let own = attrs.depth();
            let attrs = attrs.at_depth(own.saturating_add(depth));
            let block = self.draft.new_block(attrs, kind);
            self.apply(Operation::InsertBlock { index: at + offset, block })?;
        }
        Ok(())
    }

    /// Puts other content in the place of a block, which keeps its id.
    fn replace(&mut self, id: u64, markdown: &str) -> Result<(), String> {
        let at = self.rank(id)?;
        let mut blocks = self.read(markdown)?;
        let rest = blocks.split_off(1);
        let old = self.draft.document().blocks()[at].attrs.clone();
        for (attrs, kind) in blocks {
            // Its tags are not lost by an answer that does not say them: it would be in every edition.
            let attrs = if attrs.only.is_empty() { attrs.with_tags_of(&old) } else { attrs };
            let attrs = BlockAttrs {
                label: attrs.label.or_else(|| old.label.clone()),
                continues: old.continues,
                deeper: old.deeper,
                revision: old.revision.clone(),
                ..attrs
            };
            self.apply(Operation::SetKind { block: BlockId(id), kind })?;
            if attrs != old {
                self.apply(Operation::SetAttrs { block: BlockId(id), attrs })?;
            }
        }
        self.insert(at + 1, rest)
    }

    /// Replaces words in the Markdown of blocks.
    fn replace_text(&mut self, find: &str, with: &str, block: Option<u64>, all: bool) -> Result<(), String> {
        let blocks = self.draft.document().blocks();
        let looked = match block {
            Some(id) => vec![&blocks[self.rank(id)?]],
            None => blocks.iter().collect(),
        };
        let mut changes = Vec::new();
        for block in looked {
            let text = write_block(block);
            let places = words::places(&text, find);
            if !places.is_empty() {
                changes.push((block.id.0, words::replaced(&text, &places, with), places.len()));
            }
        }
        let count: usize = changes.iter().map(|(_, _, places)| places).sum();
        if count == 0 {
            return Err(format!("the words \"{find}\" are not there; copy them as `read` shows them"));
        }
        if count > 1 && !all {
            let ids: Vec<String> = changes.iter().map(|(id, _, _)| id.to_string()).collect();
            return Err(format!(
                "the words \"{find}\" are in {count} places (blocks {}); give more words, the `block`, or `all`",
                ids.join(", ")
            ));
        }
        for (id, text, _) in changes {
            if text.trim().is_empty() {
                self.remove(&[id])?;
            } else {
                self.replace(id, &text)?;
            }
        }
        Ok(())
    }

    /// Removes blocks, each with what is inside it.
    fn remove(&mut self, ids: &[u64]) -> Result<(), String> {
        for id in ids {
            self.rank(*id)?;
        }
        for id in self.with_inside(ids) {
            self.apply(Operation::RemoveBlock { block: id })?;
        }
        Ok(())
    }

    /// Blocks and those inside them, each once, in the order given.
    fn with_inside(&self, ids: &[u64]) -> Vec<BlockId> {
        let document = self.draft.document();
        let mut all: Vec<BlockId> = Vec::new();
        for id in ids {
            let group = document.group(BlockId(*id)).unwrap_or_default();
            for block in &document.blocks()[group] {
                if !all.contains(&block.id) {
                    all.push(block.id);
                }
            }
        }
        all
    }

    /// Moves blocks after another.
    fn shift(&mut self, ids: &[u64], after: Option<u64>) -> Result<(), String> {
        for id in ids {
            self.rank(*id)?;
        }
        let moving = self.with_inside(ids);
        let place = self.place_after(after)?;
        // The last block before the place that stays where it is.
        let before = &self.draft.document().blocks()[..place];
        let mut anchor = before.iter().rev().map(|block| block.id).find(|id| !moving.contains(id));
        if after.is_some_and(|after| moving.contains(&BlockId(after))) {
            return Err("the blocks cannot go after one of themselves".to_string());
        }
        for block in moving {
            let from = self.rank(block.0)?;
            // The rank once the block is taken out of its place.
            let to = match anchor {
                None => 0,
                Some(anchor) => {
                    let anchor = self.rank(anchor.0)?;
                    if from < anchor {
                        anchor
                    } else {
                        anchor + 1
                    }
                }
            };
            self.apply(Operation::MoveBlock { block, to })?;
            anchor = Some(block);
        }
        Ok(())
    }

    /// Changes the title block.
    fn set_head(&mut self, head: Head) -> Result<(), String> {
        let names = Names { labels: self.draft.document().labels(), acronyms: self.acronyms.clone() };
        let mut meta = self.draft.document().meta.clone();
        if let Some(title) = head.title {
            meta.title = markdown::read(title.trim(), &names);
        }
        if let Some(summary) = head.summary {
            meta.summary = markdown::read(summary.trim(), &names);
        }
        if let Some(authors) = head.authors {
            let old = std::mem::take(&mut meta.authors);
            let own = |name: &str| old.iter().find(|one| one.name == name).cloned().unwrap_or_default();
            meta.authors = authors.into_iter().map(|writer| author(own(&writer.name), writer)).collect();
        }
        if let Some(pictures) = head.pictures {
            meta.pictures =
                pictures.into_iter().map(|entry| entry.read(&names)).filter(|info| !info.is_empty()).collect();
        }
        meta.affiliations = head.affiliations.unwrap_or(meta.affiliations);
        meta.keywords = head.keywords.unwrap_or(meta.keywords);
        meta.date = head.date.unwrap_or(meta.date);
        meta.language = head.language.unwrap_or(meta.language);
        meta.track_changes = head.track_changes.unwrap_or(meta.track_changes);
        meta.numbers_on_demand = head.numbers_on_demand.unwrap_or(meta.numbers_on_demand);
        meta.hide_authors = head.hide_authors.unwrap_or(meta.hide_authors);
        meta.editions = head.editions.unwrap_or(meta.editions);
        meta.file = head.file.map_or(meta.file, FileMetadata::from);
        self.apply(Operation::SetMetadata { meta: Box::new(meta) })
    }

    /// Changes the layout: another base, some of its options.
    fn set_layout(&mut self, base: Option<&str>, options: Map<String, Value>) -> Result<(), String> {
        let layout = match base {
            Some(name) => decker_layout::newest_base(name).cloned().ok_or_else(|| {
                let names: Vec<&str> = decker_layout::offered().map(|base| base.base.as_str()).collect();
                format!("there is no layout \"{name}\"; there are {}", names.join(", "))
            })?,
            None => self.draft.document().layout.clone(),
        };
        let mut fields = serde_json::to_value(&layout).map_err(|error| error.to_string())?;
        merge(&mut fields, options, "")?;
        let layout = serde_json::from_value(fields).map_err(|error| format!("the layout cannot take this: {error}"))?;
        self.apply(Operation::SetLayout { layout: Box::new(layout) })
    }
}

/// Puts options over those of a layout. A name that is not one of its options is refused: a
/// layout is read without a word about what it does not know.
fn merge(fields: &mut Value, options: Map<String, Value>, inside: &str) -> Result<(), String> {
    for (name, value) in options {
        let path = format!("{inside}{name}");
        let Some(place) = fields.get_mut(&name) else {
            return Err(format!("the layout has no option `{path}`; `list_references` with `layout` shows them"));
        };
        match value {
            Value::Object(options) if place.is_object() => merge(place, options, &format!("{path}."))?,
            value => *place = value,
        }
    }
    Ok(())
}

/// An author as the document keeps one: institutions counted from 0. `old` is who had that name before, and may have
/// more than an assistant sees.
fn author(old: Author, writer: Writer) -> Author {
    Author {
        name: writer.name,
        affiliations: writer.affiliations.iter().map(|rank| rank.saturating_sub(1)).collect(),
        email: writer.email,
        orcid: writer.orcid,
        corresponding: writer.corresponding,
        ..old
    }
}
