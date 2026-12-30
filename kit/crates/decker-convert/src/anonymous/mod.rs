//! Exports that do not say who wrote them, for a blind review.
//!
//! The document asks for it in two ways, which the PDF knows too
//! (`docs/dev/architecture/pdf.md`):
//!
//! - **hide the authors** (`Metadata::hide_authors`): the pages do not name them;
//! - **an anonymous file** (`FileMetadata::anonymous`): the file says nothing of who made it. A
//!   Word file or a LaTeX folder has more places for that than a PDF: the signatures of comments
//!   and of tracked changes, the pictures as the camera or the drawing program left them, the
//!   paths and the notes kept in a bibliography.
//!
//! Each export starts from [`document`], a copy without what must not be told, so that no
//! exporter has to think of it at each place it writes a name; and gives the files it copies to
//! [`Cleaner::file`]. What cannot be cleaned is said, never passed over in silence.

mod film;
mod pictures;
mod svg;

use std::borrow::Cow;
use std::collections::BTreeSet;

use decker_doc::{
    BlockAttrs, BlockKind, Credit, Diagnostic, Document, FileMetadata, Message, Metadata, Operation, Place, Printed,
    Prints,
};
use decker_science::bib::BibSource;
use decker_text::{Inline, Text};
use decker_typeset::{typeset_picture, Engine, PdfRequest};

/// Who signs the comments and the tracked changes of an anonymous file: the word Word itself puts
/// when it is told to remove personal information.
const NOBODY: &str = "Author";

/// The document as the other formats may show it: with the numbers of the values, without its authors when they are
/// hidden, and signed by nobody when the file is anonymous. The document itself when it asks for none. Also with the
/// blocks that are printed as plain text made of paragraphs, and the language of a section on each of its blocks: every
/// export but that of a Typst project starts here.
pub(crate) fn document<'p>(printed: &'p Printed<'_, Document>) -> Cow<'p, Document> {
    let document = printed.with_names();
    let spoken = match printed.with_numbers() {
        Cow::Borrowed(document) => document.with_section_languages(),
        Cow::Owned(document) => Cow::Owned(document.with_section_languages().into_owned()),
    };
    let mut shown = match spoken {
        Cow::Borrowed(document) => document.with_plain_paragraphs(),
        Cow::Owned(document) => Cow::Owned(document.with_plain_paragraphs().into_owned()),
    };
    if document.meta.hide_authors {
        let meta = &mut shown.to_mut().meta;
        // Nor are the credits that say one of their names, which no page prints then.
        let own: Vec<bool> = meta.pictures.iter().map(|info| meta.names_author(&info.credit)).collect();
        let named = meta.pictures.iter_mut().zip(own).filter(|(_, own)| *own);
        named.for_each(|(info, _)| info.credit = Credit::default());
        meta.authors.clear();
        meta.affiliations.clear();
    }
    if document.meta.file.anonymous {
        let copy = shown.to_mut();
        // What was typed for the metadata of ordinary files is kept in the document, not told.
        copy.meta.file = FileMetadata { anonymous: true, ..FileMetadata::default() };
        // An ORCID is printed by no export, but the copy kept in a Word file would have it.
        copy.meta.authors.iter_mut().for_each(|author| author.orcid.clear());
        // One whose passage was deleted is left out of the file: the copy kept for the way back must
        // not hold what the co-author does not see.
        let shown = copy.commented();
        copy.comments.retain(|comment| shown.contains(&comment.id.0));
        for comment in &mut copy.comments {
            comment.replies.iter_mut().chain([&mut comment.note]).for_each(unsign);
        }
        // What waits for a choice is signed too, and is for the people who work on the document.
        copy.proposals.clear();
        copy.differences.clear();
        unsign_changes(copy);
    }
    shown
}

/// Takes the name and the date off a comment.
fn unsign(message: &mut Message) {
    message.author = NOBODY.to_string();
    message.date.clear();
}

/// Takes the names and the dates off the tracked changes.
fn unsign_changes(document: &mut Document) {
    document.meta.title = unsigned(&document.meta.title);
    document.meta.summary = unsigned(&document.meta.summary);
    let mut changes = Vec::new();
    for block in document.blocks() {
        if let Some(revision) = &block.attrs.revision {
            let revision =
                decker_text::Revision { change: revision.change, author: NOBODY.into(), date: String::new() };
            let attrs = BlockAttrs { revision: Some(revision), ..block.attrs.clone() };
            changes.push(Operation::SetAttrs { block: block.id, attrs });
        }
        let kind = unsigned_block(&block.kind);
        if kind != block.kind {
            changes.push(Operation::SetKind { block: block.id, kind });
        }
    }
    for change in changes {
        // The block was just found: changing it cannot fail.
        let _ = document.apply(change);
    }
}

/// A block whose texts have unsigned changes.
fn unsigned_block(kind: &BlockKind) -> BlockKind {
    let mut kind = kind.clone();
    for part in kind.parts() {
        if let Some(text) = kind.text_mut(&part) {
            *text = unsigned(text);
        }
    }
    kind
}

/// A text whose changes are signed by nobody.
fn unsigned(text: &Text) -> Text {
    let unsign = |mut inline: Inline| {
        if let Some(revision) = &mut inline.revision {
            revision.author = NOBODY.to_string();
            revision.date.clear();
        }
        inline
    };
    Text::from_inlines(text.inlines().iter().cloned().map(unsign).collect())
}

/// What takes out of the files copied beside an export what they say of who made them. It
/// leaves them alone when the file is not to be anonymous. The exporters of this crate use it
/// themselves; it is for what writes files elsewhere, such as slides saved as pictures.
#[derive(Default)]
pub struct Cleaner {
    /// Whether the export is anonymous.
    anonymous: bool,
    /// The entries of the bibliography that are not to be in it: only what is left out cites them.
    left_out: BTreeSet<String>,
    /// What writes the PDF drawings anew, made for the first of them.
    engine: Option<Engine>,
    /// The files that could not be cleaned.
    diagnostics: Vec<Diagnostic>,
}

impl Cleaner {
    /// A cleaner for files beside a document or a presentation with this title block that name no entry, such as
    /// pictures.
    #[must_use]
    pub fn new(meta: &Metadata) -> Cleaner {
        Cleaner { anonymous: meta.file.anonymous, ..Cleaner::default() }
    }

    /// A cleaner for what is printed, which also takes out of its bibliography what only the parts left out cite.
    #[must_use]
    pub fn of<T: Prints>(printed: &Printed<'_, T>) -> Cleaner {
        Cleaner { left_out: printed.entries_left_out().clone(), ..Cleaner::new(printed.with_names().title_block()) }
    }

    /// A file as it is to be exported. `name` tells its kind by its ending.
    pub fn file(&mut self, name: &str, content: Vec<u8>) -> Vec<u8> {
        let content = self.without_answers(name, content);
        if !self.anonymous {
            return content;
        }
        let kind = name.rsplit_once('.').map(|(_, ending)| ending.to_lowercase()).unwrap_or_default();
        let cleaned = match kind.as_str() {
            "bib" => Ok(public_entries(&String::from_utf8_lossy(&content)).into_bytes()),
            "jpg" | "jpeg" if content.starts_with(&[0xFF, 0xD8]) => Ok(decker_typeset::clean_photograph(&content)),
            "jpg" | "jpeg" => Err(String::from("it is not a JPEG picture")),
            "png" => pictures::png(&content),
            "gif" => pictures::gif(&content),
            "webp" => pictures::webp(&content),
            "svg" => svg::clean(&content),
            "mp4" | "m4v" | "mov" => film::clean(&content),
            "pdf" => self.pdf(content.clone()),
            // Text the person wrote: entries, styles, code.
            "yml" | "yaml" | "csl" | "typ" | "tex" | "sty" | "cls" | "bst" | "ttf" | "otf" | "txt" => return content,
            _ => Err(String::from("decker does not know what a file of this kind says")),
        };
        cleaned.unwrap_or_else(|why| {
            let place = Place::File { name: name.to_string(), line: None };
            let message = format!("The file {name} was exported as it is, and may name its author: {why}.");
            self.diagnostics.push(Diagnostic::warning("export.not-anonymous", place, message));
            content
        })
    }

    /// The text of a bibliography as it is to be exported.
    pub(crate) fn bibliography(&self, name: &str, text: String) -> String {
        let text = String::from_utf8_lossy(&self.without_answers(name, text.into_bytes())).into_owned();
        if self.anonymous && name.to_lowercase().ends_with(".bib") {
            return public_entries(&text);
        }
        text
    }

    /// A bibliography without the entries that only the parts left out cite; any other file as it is. An entry that
    /// another one of the file takes fields from stays.
    fn without_answers(&self, name: &str, content: Vec<u8>) -> Vec<u8> {
        let name = name.to_lowercase();
        if self.left_out.is_empty() {
            return content;
        }
        if name.ends_with(".yml") || name.ends_with(".yaml") {
            return without_keys(&String::from_utf8_lossy(&content), &self.left_out).into_bytes();
        }
        if !name.ends_with(".bib") {
            return content;
        }
        let mut source = BibSource::parse(&String::from_utf8_lossy(&content));
        let kept = source.entries().filter(|entry| !self.left_out.contains(&entry.key));
        let named =
            kept.flat_map(|entry| ["crossref", "xref", "xdata"].into_iter().filter_map(|field| entry.get(field)));
        let needed: BTreeSet<String> = named.flat_map(|keys| keys.split(',')).map(|key| key.trim().into()).collect();
        let mut has_changed = false;
        for key in self.left_out.iter().filter(|key| !needed.contains(*key)) {
            while source.remove(key) {
                has_changed = true;
            }
        }
        if has_changed {
            source.text().into_bytes()
        } else {
            content
        }
    }

    /// The drawing of a PDF in a new PDF, which says nothing of itself.
    fn pdf(&mut self, content: Vec<u8>) -> Result<Vec<u8>, String> {
        let page = typeset_picture(self.engine.get_or_insert_with(Engine::new), "pdf", content)?;
        picture_as_pdf(&page, true)
    }

    /// What is to be told of the export: that it is anonymous, since the choice was made in the
    /// document and perhaps long ago, and what could not be cleaned.
    #[must_use]
    pub fn finish(self) -> Vec<Diagnostic> {
        if !self.anonymous {
            return Vec::new();
        }
        let message = format!(
            "The document asks for anonymous files: the title, the authors and the date were left out of the \
             metadata, and comments and tracked changes are signed \"{NOBODY}\"."
        );
        let mut said = vec![Diagnostic::note("export.anonymous", Place::Document, message)];
        said.extend(self.diagnostics);
        said
    }
}

/// A picture typeset alone, as a PDF; when `anonymous`, its photographs are cleaned.
pub(crate) fn picture_as_pdf(page: &decker_typeset::Compiled, anonymous: bool) -> Result<Vec<u8>, String> {
    let nothing = decker_doc::WrittenMetadata {
        anonymous,
        date: decker_doc::FileDate::None,
        ..decker_doc::WrittenMetadata::default()
    };
    let request = PdfRequest { metadata: anonymous.then_some(&nothing), ..PdfRequest::default() };
    page.pdf_as(&request).map_err(|error| error.to_string())
}

/// A YAML bibliography without these entries, which start at the first column and go on to the next that does.
fn without_keys(text: &str, keys: &BTreeSet<String>) -> String {
    let mut is_left_out = false;
    let kept = text.split_inclusive('\n').filter(|line| {
        if line.starts_with(|first: char| !first.is_whitespace() && first != '#') {
            let key = line.split_once(':').map_or("", |(key, _)| key.trim().trim_matches(['"', '\'']));
            is_left_out = keys.contains(key);
        }
        !is_left_out
    });
    kept.collect()
}

/// A bibliography without what a person or a program keeps in it for themselves.
pub(crate) fn public_entries(text: &str) -> String {
    decker_science::bib::BibSource::parse(text).public()
}
