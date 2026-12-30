//! The checks of a document: what a careful reader would point out before it is sent.
//!
//! A check is a function that looks at the document and adds [`Diagnostic`]s to a list.
//! The checks are listed in [`CHECKS`]; [`check`] runs them all. To add one, write the
//! function and add it to the list (the recipe is in `docs/dev/recipes.md`).
//!
//! Checks only read. They are quick (one pass over the texts), so they are run again
//! after every change rather than kept up to date piece by piece.

mod answers;
mod editions;
mod exam;
mod unread;
mod values;

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::{label_fault, BlockId, BlockKind, Diagnostic, DifferenceOf, Document, Part, Place};
use decker_text::{kind_of_label, InlineKind, Text};

use crate::companions::Companions;
use crate::folder::Folder;
use crate::others::Others;

pub use editions::parts_left_out;

/// What a check may look at.
pub struct Checked<'a> {
    /// The document.
    pub document: &'a Document,
    /// The other chapters, when it is a chapter open alone.
    pub others: Others<'a>,
    /// Its notations and bibliography.
    pub companions: &'a Companions,
    /// Its folder, for the checks about files. `None` for a document that has none yet.
    pub folder: Option<&'a Folder>,
}

/// A check: reads, and adds what it finds to the list.
type Check = fn(&Checked<'_>, &mut Vec<Diagnostic>);

/// Every check, in the order their findings are listed.
const CHECKS: [Check; 18] = [
    differences,
    unknown_citations,
    unknown_references,
    editions::editions,
    answers::missing,
    answers::without_points,
    exam::agrees,
    labels_used_twice,
    unusable_labels,
    missing_pictures,
    unknown_blocks,
    unread::fields,
    unread::attributes,
    rules_for_nothing,
    values::missing,
    values::typed_as_words,
    values::unused,
    values::total_replaced,
];

/// Runs every check. The findings are in the order of the document within each check.
pub fn check(checked: &Checked<'_>) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    for one in CHECKS {
        one(checked, &mut found);
    }
    found
}

/// One element of a text that is not characters, with where it is.
pub(crate) struct Atom<'a> {
    /// The block.
    block: BlockId,
    /// The text of the block it stands in.
    part: Part,
    /// Its offset in that text.
    offset: usize,
    /// The element.
    pub(crate) kind: &'a InlineKind,
}

impl Atom<'_> {
    /// The place of the atom, for a diagnostic: the one place it takes in its text.
    pub(crate) fn place(&self) -> Place {
        Place::Text { block: self.block, part: self.part.clone(), start: self.offset, end: self.offset + 1 }
    }
}

/// Every atom of the document (formulas, citations, references…), those inside notes
/// included, in reading order.
pub(crate) fn atoms(document: &Document) -> Vec<Atom<'_>> {
    let mut found = Vec::new();
    for block in document.blocks() {
        for part in block.kind.parts() {
            if let Some(text) = block.kind.text(&part) {
                atoms_of(block.id, &part, text, &mut found);
            }
        }
    }
    found
}

/// The atoms of one text, and of the notes whose marks stand in it.
fn atoms_of<'a>(block: BlockId, part: &Part, text: &'a Text, found: &mut Vec<Atom<'a>>) {
    let mut offset = 0;
    for inline in text.inlines() {
        if !matches!(inline.kind, InlineKind::Run(_)) {
            found.push(Atom { block, part: part.clone(), offset, kind: &inline.kind });
        }
        // A note holds a text of its own, named by where its mark stands. The function
        // calls itself for it: a note in a note is found the same way.
        if let InlineKind::Note(note) = &inline.kind {
            let inner = Part::Note { of: Box::new(part.clone()), at: offset };
            atoms_of(block, &inner, &note.content, found);
        }
        offset += inline.len();
    }
}

/// What a co-author changed otherwise than we did, and nobody chose yet: the document has ours meanwhile.
fn differences(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    for one in &checked.document.differences {
        let what = match one.of {
            DifferenceOf::Entry => format!("the entry \"{}\"", one.name),
            DifferenceOf::Notation => format!("the notation \"{}\"", one.name),
            DifferenceOf::File => format!("the file {}", one.name),
            DifferenceOf::Title => format!("the field \"{}\" of the title block", one.name),
            DifferenceOf::Picture => format!("the caption or the credit of {}", one.name),
        };
        let message = format!("You and {} both changed {what}. Yours is used.", one.author);
        found.push(
            Diagnostic::warning("difference.waits", Place::Document, message)
                .with_hint("Choose which to keep in Review ▸ Changes and comments."),
        );
    }
}

/// The keys of the entries of the bibliography.
fn entries<'a>(checked: &Checked<'a>) -> BTreeSet<&'a str> {
    let files = checked.companions.bibliography.iter();
    files.flat_map(|bibliography| bibliography.keys.iter().map(String::as_str)).collect()
}

/// A citation of an entry that is in none of the bibliography files.
fn unknown_citations(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let entries = entries(checked);
    let named = !checked.document.meta.bibliography.is_empty();
    for atom in atoms(checked.document) {
        let InlineKind::Citation(citation) = atom.kind else { continue };
        for item in citation.items.iter().filter(|item| !entries.contains(item.key.as_str())) {
            // Several names in one pair of brackets are read as entries, whatever they are.
            if let Some(kind) = kind_of_label(&item.key) {
                let message = format!("\"{}\" is the label of {}, not an entry.", item.key, with_article(kind));
                let hint = "Write each reference in its own brackets: [@fig:a] and [@fig:b].";
                found.push(Diagnostic::error("citation.label", atom.place(), message).with_hint(hint));
                continue;
            }
            let message = format!("The entry \"{}\" is not in the bibliography.", item.key);
            let hint = if named {
                "Add the entry to a bibliography file, or correct the citation key."
            } else {
                "The document has no bibliography file. Add one in the Document panel."
            };
            found.push(Diagnostic::error("citation.unknown", atom.place(), message).with_hint(hint));
        }
    }
}

/// A cross-reference to a label nothing has.
fn unknown_references(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let (labels, entries) = (checked.others.labels_with(checked.document), entries(checked));
    for atom in atoms(checked.document) {
        let InlineKind::Reference(reference) = atom.kind else { continue };
        if !labels.contains(&reference.label) {
            // The key of an entry that looks like a label, in a file written by hand.
            if entries.contains(reference.label.as_str()) {
                let key = &reference.label;
                let message =
                    format!("\"{key}\" is read as a cross-reference, but it's an entry in your bibliography.");
                let hint =
                    format!("To cite it, insert the citation again, or write [[@{key}]]{{.cite}} in the source.");
                found.push(Diagnostic::error("reference.entry", atom.place(), message).with_hint(hint));
                continue;
            }
            let kind = kind_of_label(&reference.label).unwrap_or("figure, section, table or equation");
            let message = format!("No {kind} has the label \"{}\".", reference.label);
            let hint = "Give the label to what you mean, in its Properties, or correct the reference.";
            found.push(Diagnostic::error("reference.unknown", atom.place(), message).with_hint(hint));
        }
    }
}

/// "a figure", "an equation".
fn with_article(kind: &str) -> String {
    let article = if kind.starts_with('e') { "an" } else { "a" };
    format!("{article} {kind}")
}

/// A label that two blocks have: references to it reach the first only.
fn labels_used_twice(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let elsewhere = checked.others.labels();
    let mut first: BTreeMap<&str, BlockId> = BTreeMap::new();
    // A block that a tracked change removes may leave its label to the one that replaces it.
    for block in checked.document.blocks().iter().filter(|block| !block.is_struck()) {
        // The label of the block, then those of the pictures of a figure.
        let mut labels: Vec<&str> = block.attrs.label.as_deref().into_iter().collect();
        if let BlockKind::Figure(figure) = &block.kind {
            labels.extend(figure.pictures.iter().filter_map(|picture| picture.label.as_deref()));
        }
        for label in labels {
            // `insert` gives back what was there: `Some` means the label was seen before.
            if first.insert(label, block.id).is_some() || elsewhere.contains(label) {
                let message = format!("The label \"{label}\" is used more than once.");
                found.push(
                    Diagnostic::warning("label.twice", Place::Block(block.id), message)
                        .with_hint("Cross-references point to the first block with this label."),
                );
            }
        }
    }
}

/// A label with a character that cannot be in one: the file was made elsewhere, since the
/// window refuses it. The pages show it, but an export may not keep it.
fn unusable_labels(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    for label in checked.document.labels() {
        let (Some(fault), Some((block, _))) = (label_fault(&label), checked.document.labeled(&label)) else { continue };
        let message = format!("The label \"{label}\" has {fault}.");
        found.push(
            Diagnostic::warning("label.unusable", Place::Block(block), message)
                .with_hint("Exports may change it. Change the label in Properties: its cross-references follow."),
        );
    }
}

/// A picture whose file is not in the folder.
fn missing_pictures(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let Some(folder) = checked.folder else { return };
    for block in checked.document.blocks() {
        let BlockKind::Figure(figure) = &block.kind else { continue };
        for picture in figure.pictures.iter().filter(|picture| !picture.source.is_empty()) {
            // A drawing is a folder: the file that holds it is looked for inside.
            let file =
                if picture.is_drawing() { decker_doc::drawing_file(&picture.source) } else { picture.source.clone() };
            if !folder.path().join(&file).is_file() {
                let message = format!("The picture {} is not in the document's folder.", picture.source);
                found.push(Diagnostic::error("picture.missing", Place::Block(block.id), message));
            }
        }
    }
}

/// A `:::` block of a kind decker does not know, `::: {.toc}`: its text is printed, and nothing else.
fn unknown_blocks(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let mut said = BTreeSet::new();
    for block in checked.document.blocks() {
        let BlockKind::Theorem(theorem) = &block.kind else { continue };
        // Each kind once, where it is first used.
        if !theorem.is_plain() || !said.insert(&theorem.kind) {
            continue;
        }
        let kind = &theorem.kind;
        let message =
            format!("decker doesn't know the block `::: {{.{kind}}}` and prints what is in it as plain text.");
        let hint = match kind.as_str() {
            "toc" | "table-of-contents" | "tableofcontents" => "For a table of contents, write `.contents`.",
            _ => &format!("Check how it is spelled. For a theorem of your own kind, write `.theorem kind=\"{kind}\"`."),
        };
        found.push(Diagnostic::warning("block.unknown", Place::Block(block.id), message).with_hint(hint));
    }
}

/// A block of raw Typst that only sets rules, which end with it: it does nothing.
fn rules_for_nothing(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    for block in checked.document.blocks() {
        let BlockKind::Raw(raw) = &block.kind else { continue };
        if raw.from_here || !decker_typeset::only_sets(&raw.typst) {
            continue;
        }
        let message = "This raw Typst changes nothing: its rules end with the block.";
        let hint = "To apply them to everything that follows, check “From here on” in the block's properties, or \
                    write `{=typst .from-here}` in the source.";
        found.push(Diagnostic::warning("raw.nothing", Place::Block(block.id), message).with_hint(hint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// The codes of what the checks find in a document given as its text, with the
    /// files of its folder.
    fn codes(text: &str, files: &[(&str, &str)]) -> Vec<&'static str> {
        let place = tempfile::tempdir().expect("a folder to write in");
        for (name, content) in files {
            std::fs::write(place.path().join(name), content).expect("the file is written");
        }
        let folder = Folder::at(place.path());
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let mut companions = Companions::of(&folder);
        companions.read_bibliography(&folder, &document.meta.bibliography);
        let checked =
            Checked { document: &document, others: Others::default(), companions: &companions, folder: Some(&folder) };
        check(&checked).into_iter().map(|one| one.code).collect()
    }

    #[test]
    fn a_sound_document_has_nothing_to_report() {
        let text = "+++\nbibliography = [\"r.bib\"]\n+++\n\n# Waves {#sec:waves}\n\nSee @sec:waves and @knuth.\n";
        assert_eq!(codes(text, &[("r.bib", "@book{knuth, title = {T}}")]), [] as [&str; 0]);
    }

    #[test]
    fn an_entry_that_is_not_in_the_bibliography_is_reported_where_it_is_cited() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let folder = Folder::at(place.path());
        let document = decker_doc::format::read("As shown [@lost].\n", &BTreeSet::new()).expect("a document");
        let companions = Companions::of(&folder);
        let found =
            check(&Checked { document: &document, others: Others::default(), companions: &companions, folder: None });
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "citation.unknown");
        let block = document.blocks()[0].id;
        assert_eq!(found[0].place, Place::Text { block, part: Part::Body, start: 9, end: 10 });
    }

    #[test]
    fn a_block_of_an_unknown_kind_is_reported_and_kept_as_written() {
        let text = "::: {.toc}\nHere.\n:::\n\n::: {.lemma}\nThere.\n:::\n\n\
                    ::: {.theorem kind=\"postulate\"}\nSo.\n:::\n\n::: {.toc}\nAgain.\n:::\n";
        assert_eq!(codes(text, &[]), ["block.unknown"]);
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        assert!(decker_doc::format::write(&document).expect("written").contains("::: {.toc}\nHere.\n:::"));
    }

    #[test]
    fn an_entry_read_as_a_reference_is_said_to_be_one() {
        let files = [("r.bib", "@book{eq:0, title = {T}}")];
        let codes = |cited: &str| codes(&format!("+++\nbibliography = [\"r.bib\"]\n+++\n\nSee {cited}.\n"), &files);
        assert_eq!(codes("[@eq:0]"), ["reference.entry"]);
        assert_eq!(codes("[[@eq:0]]{.cite} and [@eq:0]{.cite}"), [] as [&str; 0]);
        assert_eq!(codes("[@eq:1]"), ["reference.unknown"]);
    }

    #[test]
    fn a_field_that_no_header_has_is_said() {
        let text = "+++\n[layout.running.header]\nleft = \"{chapter} {autor}\"\n+++\n\nText.\n";
        assert_eq!(codes(text, &[]), ["field.unknown"]);
        assert!(codes(&text.replace("autor", "authors"), &[]).is_empty());
    }

    #[test]
    fn raw_typst_whose_rules_reach_nothing_is_said() {
        let only = "```{=typst}\n#set text(size: 7pt)\n```\n\nText.\n";
        assert_eq!(codes(only, &[]), ["raw.nothing"]);
        assert!(codes(&only.replace("{=typst}", "{=typst .from-here}"), &[]).is_empty());
        assert!(codes(&only.replace("7pt)", "7pt)\nSmall."), &[]).is_empty());
    }

    #[test]
    fn a_citation_inside_a_note_is_checked_too() {
        assert_eq!(codes("Water.^[See @lost.]\n", &[]), ["citation.unknown"]);
    }

    #[test]
    fn a_label_used_twice_is_reported() {
        assert_eq!(codes("# One {#sec:a}\n\n# Two {#sec:a}\n", &[]), ["label.twice"]);
    }

    #[test]
    fn a_label_an_export_could_not_keep_is_reported() {
        assert_eq!(codes("# One {#s/a}\n\n# Two {#sec:b}\n", &[]), ["label.unusable"]);
    }

    #[test]
    fn a_reference_to_a_label_that_is_gone_is_reported() {
        let text = "See @sec:b, [@eq:c] and [@fig:a; @fig:b].\n";
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let companions = Companions::default();
        let found =
            check(&Checked { document: &document, others: Others::default(), companions: &companions, folder: None });
        let said: Vec<&str> = found.iter().map(|one| one.message.as_str()).collect();
        assert_eq!(
            said,
            [
                "\"fig:a\" is the label of a figure, not an entry.",
                "\"fig:b\" is the label of a figure, not an entry.",
                "No section has the label \"sec:b\".",
                "No equation has the label \"eq:c\".",
            ]
        );
    }

    #[test]
    fn a_picture_that_is_not_in_the_folder_is_reported() {
        let text = "![A tank.](tank.png){#fig:tank}\n";
        assert_eq!(codes(text, &[]), ["picture.missing"]);
        assert_eq!(codes(text, &[("tank.png", "")]), [] as [&str; 0]);
    }
}
