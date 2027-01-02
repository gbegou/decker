//! A chapter typeset from the command line, without laying out the others again.
//!
//! The numbers of a chapter come from the text of the others, but its first page is known only once all before
//! it is laid out. `decker typeset` writes the pages of the chapters in `chapters/.places`, with the edition and the values
//! it was asked for, and a print of each file they were made from. While no other file has changed, the pages are right
//! for this edition, and the chapter is typeset alone (`alone.rs`): a chapter of a thesis then takes the time of a chapter.

use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::path::Path;

use decker_doc::{BlockKind, Document};
use decker_layout::Choice;
use decker_text::{InlineKind, ReferenceForm, Text};

use super::{BuiltPdf, OpenDocument};
use crate::pdf_choices::PdfChoices;
use crate::places::{Built, OnPages, Places};

/// The most files and bytes looked at: beyond, the document is typeset whole.
const MOST: (usize, u64) = (3000, 300_000_000);

/// In the folder of the document and in that of the chapters, where decker writes its exports too, only these files
/// are read: the texts a document is made from.
const TEXTS: [&str; 9] = ["md", "toml", "typ", "bib", "csl", "yaml", "yml", "csv", "json"];

/// Which decker is running: its version, with the size and the date of the program. Another one may lay pages out in
/// another way, or have mended a fault in how it counts them, and two builds can have the same version: the pages an
/// older one left are not trusted.
fn this_decker() -> String {
    let program = std::env::current_exe().and_then(std::fs::metadata);
    let of_file = program.ok().map(|file| {
        let made = file.modified().ok().and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
        format!(" {} {}", file.len(), made.unwrap_or_default().as_secs())
    });
    format!("{}{}", env!("CARGO_PKG_VERSION"), of_file.unwrap_or_default())
}

/// Each file a document can be made from, with a print of what it holds, and the decker it was made with
/// ([`this_decker`]). `None` when there are too many.
fn prints(folder: &Path) -> Option<BTreeMap<String, String>> {
    let mut found = BTreeMap::from([(String::from("decker"), this_decker())]);
    let mut bytes = 0;
    let mut folders = vec![folder.to_path_buf()];
    while let Some(inside) = folders.pop() {
        let of_texts = inside == folder || inside == folder.join("chapters");
        for entry in std::fs::read_dir(&inside).ok()? {
            let entry = entry.ok()?;
            let (path, kind) = (entry.path(), entry.file_type().ok()?);
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if kind.is_dir() {
                folders.push(path);
                continue;
            }
            let ending = path.extension().map(|ending| ending.to_string_lossy().to_lowercase()).unwrap_or_default();
            if of_texts && !TEXTS.contains(&ending.as_str()) {
                continue;
            }
            let content = std::fs::read(&path).ok()?;
            bytes += content.len() as u64;
            if found.len() > MOST.0 || bytes > MOST.1 {
                return None;
            }
            let mut print = DefaultHasher::new();
            content.hash(&mut print);
            let name = path.strip_prefix(folder).ok()?.to_string_lossy().replace('\\', "/");
            found.insert(name, format!("{:016x}", print.finish()));
        }
    }
    Some(found)
}

/// Whether a chapter can be laid out without the others. Not one with a list, which is made from the whole document,
/// nor with Typst written by hand, which can ask anything of the other chapters.
fn stands_alone(chapter: &Document) -> bool {
    let of_the_whole = |kind: &BlockKind| match kind {
        BlockKind::Listing(_) => true,
        BlockKind::Raw(raw) => !raw.typst.is_empty(),
        _ => false,
    };
    !chapter.blocks().iter().any(|block| of_the_whole(&block.kind))
        && decker_layout::resolve(&chapter.layout, &chapter.meta.language).typst_template.is_empty()
}

/// Whether a chapter names pages: "see page 97", or the count of all in its running heads.
fn names_pages(chapter: &Document) -> bool {
    fn in_text(text: &Text, by_itself: bool) -> bool {
        text.inlines().iter().any(|inline| match &inline.kind {
            InlineKind::Reference(reference) => match reference.form {
                ReferenceForm::Page | ReferenceForm::WithPage => true,
                ReferenceForm::Auto => by_itself,
                _ => false,
            },
            InlineKind::Note(note) => in_text(&note.content, by_itself),
            _ => false,
        })
    }
    let texts = chapter.blocks().iter().flat_map(|block| {
        let parts = block.kind.parts();
        parts.into_iter().filter_map(|part| block.kind.text(&part))
    });
    // A layout can ask for the page after every reference, or after those to one kind.
    let references = &chapter.layout.references;
    let pages = references.kinds.values().map(|kind| kind.page).chain([references.page]);
    let by_itself = pages.into_iter().any(|page| page == Choice::Yes);
    texts.into_iter().any(|text| in_text(text, by_itself)) || format!("{:?}", chapter.layout).contains("{pages}")
}

impl OpenDocument {
    /// Keeps on which pages the chapters are in a PDF just made, and what this file was made from, once the document
    /// was [refreshed](OpenDocument::refresh).
    pub fn keep_build(&self, pdf: &BuiltPdf, choices: &PdfChoices) {
        if self.alone.is_some() {
            return;
        }
        let (Some(compiled), Some(geometry)) = (self.view.compiled(), self.view.geometry()) else { return };
        let Some(window) = Places::of(&self.document, compiled, geometry) else { return };
        let built = pdf.places.clone().filter(|_| choices.hide_authors.is_none()).map(|places| {
            let made_from = prints(self.folder.path()).unwrap_or_default();
            let (edition, values) = self.built_as(choices);
            Built { edition, values, made_from, places }
        });
        OnPages { window, built: built.into_iter().collect() }.keep(&self.folder);
    }

    /// How a file is known in [`Built`]: by its edition, and by the file of its values.
    fn built_as(&self, choices: &PdfChoices) -> (String, String) {
        let copied = choices.copied();
        let first = self.document.meta.editions.first().map(|edition| edition.id.as_str());
        let edition = copied.edition.filter(|id| !id.is_empty()).or(first).unwrap_or_default();
        (edition.to_string(), copied.values.unwrap_or_default().to_string())
    }

    /// The chapter kept in `file`, open alone, when its pages are then those it has in the whole document: a
    /// [`OpenDocument::keep_build`] was for the same edition and the same values, and nothing but the chapter changed
    /// since. `None` otherwise, and for a PDF of a standard, which may be refused for a part of a document.
    pub fn chapter_as_built(&self, file: &str, choices: &PdfChoices) -> Option<OpenDocument> {
        let standard = choices.standard.as_deref().unwrap_or(&self.document.layout.output.pdf_standard);
        let wanted = self.built_as(choices);
        let is_wanted = |built: &Built| (&built.edition, &built.values) == (&wanted.0, &wanted.1);
        let built = OnPages::read(&self.folder)?.built.into_iter().find(is_wanted)?;
        if !built.places.has(file)
            || !standard.is_empty()
            || choices.hide_authors.is_some()
            || built.made_from.is_empty()
        {
            return None;
        }
        let mut now = prints(self.folder.path())?;
        let mut before = built.made_from;
        let same = before.remove(file) == now.remove(file);
        if before != now {
            return None;
        }
        let (mut alone, _) = OpenDocument::open(&self.folder.path().join(file), &self.author).ok()?;
        alone.go_on_from(built.places);
        // Longer or shorter than it was, it moves the pages of the others.
        (stands_alone(&alone.document) && (same || !names_pages(&alone.document))).then_some(alone)
    }
}
