//! What pandoc-crossref is told of the captions and the words of the references, in the header of the file.
//!
//! It has one word for each kind, and templates for what is around it. What it has nothing for, the side of a caption,
//! its size, the look of its name, is said to be left out.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use decker_doc::{BlockKind, Diagnostic, Document, Place};
use decker_layout::{resolve, CaptionLook, Counted, ReferenceLook, ReferenceStyle, ResolvedLayout};

use super::header::quoted;

/// The kinds pandoc-crossref has captions for: how their keys start in the header, for the title and for the template.
const CAPTIONED: [(Counted, &str, &str); 3] = [
    (Counted::Figure, "figureTitle", "figureTemplate"),
    (Counted::Table, "tableTitle", "tableTemplate"),
    (Counted::Code, "listingTitle", "listingTemplate"),
];

/// The kinds it has references to, with the key of the word before their number.
const REFERRED: [(Counted, &str); 5] = [
    (Counted::Figure, "figPrefix"),
    (Counted::Table, "tblPrefix"),
    (Counted::Code, "lstPrefix"),
    (Counted::Equation, "eqnPrefix"),
    (Counted::Section, "secPrefix"),
];

/// The word that pandoc-crossref puts before the number of a kind: that of the middle of a sentence, since it does not
/// know where one starts. A reference that needs another has it written.
pub(super) fn prefix(look: &ReferenceLook) -> String {
    let word = if look.form == ReferenceStyle::Short { &look.short } else { &look.word };
    if look.lowers {
        word.to_lowercase()
    } else {
        word.clone()
    }
}

/// The lines of the header for pandoc-crossref; empty for a document that has nothing it numbers.
pub(super) fn lines(document: &Document) -> String {
    let layout = resolve(&document.layout, &document.meta.language);
    let used = used(document);
    let mut out = String::new();
    let mut line = |key: &str, value: &str| {
        let _ = writeln!(out, "{key}: {}", quoted(value));
    };
    let captioned: Vec<_> = CAPTIONED.iter().filter(|(counted, ..)| used.contains(counted.key())).collect();
    for (counted, title, template) in &captioned {
        let look = layout.caption(counted.key());
        line(title, &look.word);
        if look.word.is_empty() || !look.number {
            line(template, &format!("{}$$t$$", if look.number { "$$i$$$$titleDelim$$ " } else { "" }));
        } else if sign(&look) != sign(&layout.caption(captioned[0].0.key())) {
            line(template, &format!("$$%title%$$ $$i$${} $$t$$", sign(&look)).replace("%title%", title));
        }
    }
    if let Some((counted, ..)) = captioned.first() {
        // It puts a space after the sign.
        line("titleDelim", &sign(&layout.caption(counted.key())));
    }
    for (counted, key) in REFERRED.iter().filter(|(counted, _)| used.contains(counted.key())) {
        line(key, &prefix(&layout.reference(counted.key())));
        if *counted == Counted::Equation {
            line("eqnPrefixTemplate", "$$p$$\u{a0}($$i$$)");
        }
    }
    for (listing, key, words) in [
        (decker_doc::Listing::Figures, "lofTitle", &layout.words.figures),
        (decker_doc::Listing::Tables, "lotTitle", &layout.words.tables),
        (decker_doc::Listing::Codes, "lolTitle", &layout.words.listings),
    ] {
        if document.blocks().iter().any(|block| matches!(&block.kind, BlockKind::Listing(own) if *own == listing)) {
            line(key, words);
        }
    }
    if !out.is_empty() && layout.references.links {
        out.push_str("linkReferences: true\n");
    }
    out
}

/// What pandoc-crossref is not told of the captions; `None` when there is nothing.
pub(super) fn left_out(document: &Document) -> Option<Diagnostic> {
    let layout = resolve(&document.layout, &document.meta.language);
    let usual = ResolvedLayout::clone(&resolve(&decker_layout::Layout::default(), &document.meta.language));
    let used = used(document);
    let is_lost = |counted: &Counted| {
        let (look, usual) = (layout.caption(counted.key()), usual.caption(counted.key()));
        let told =
            CaptionLook { word: look.word.clone(), number: look.number, separator: look.separator.clone(), ..usual };
        told != look
    };
    let message = "Pandoc decides where a caption goes, its size and its style. What the layout sets for \
                   these is not in the file.";
    CAPTIONED
        .iter()
        .any(|(counted, ..)| used.contains(counted.key()) && is_lost(counted))
        .then(|| Diagnostic::note("pandoc.captions", Place::Document, message))
}

/// What is between the number and the words of a caption, without the space after it.
fn sign(look: &CaptionLook) -> String {
    look.separator.trim_end().to_string()
}

/// The kinds that the document has, by their keys.
fn used(document: &Document) -> BTreeSet<&'static str> {
    let key = |kind: &BlockKind| {
        Some(match kind {
            BlockKind::Figure(_) => Counted::Figure,
            BlockKind::Table(_) => Counted::Table,
            BlockKind::Code(_) => Counted::Code,
            BlockKind::Equation(_) => Counted::Equation,
            BlockKind::Heading(_) => Counted::Section,
            _ => return None,
        })
    };
    // Only what has a label or a caption is numbered by pandoc-crossref.
    let blocks = document.blocks().iter().filter(|block| {
        let caption = block.kind.text(&decker_doc::Part::Caption);
        block.attrs.label.is_some() || caption.is_some_and(|caption| !caption.is_empty())
    });
    blocks.filter_map(|block| key(&block.kind)).map(Counted::key).collect()
}
