//! What the text names elsewhere, checked once the whole source is read: the labels
//! its cross-references point at, and the works its citations cite.
//!
//! LaTeX prints `??` for a reference to a label nothing has, and a typesetter that
//! meets one stops; so a reference the import cannot place is said here, at the line
//! of the source, and written as LaTeX would print it. A citation of a work that no
//! bibliography holds is said here too, and kept: the work may be added later.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::BlockKind;
use decker_text::{CharStyle, Inline, InlineKind, Reference, Text};

use super::Importer;

/// What LaTeX prints for a reference to a label nothing has.
const UNPLACED: &str = "??";

impl Importer<'_> {
    /// Makes the references to a label that names no block point at the label that
    /// stands for it (see `Importer::aliases`).
    pub(super) fn resolve_aliases(&mut self) {
        if self.aliases.is_empty() {
            return;
        }
        let aliases = &self.aliases;
        // A closure (`|reference| …`) is a function written in place; this one can read
        // `aliases` from around it.
        let mut rename = |reference: &Reference| {
            let label = aliases.get(&reference.label)?;
            Some(Inline::new(InlineKind::Reference(Reference { label: label.clone(), form: reference.form })))
        };
        for (_, kind) in &mut self.blocks {
            each_text(kind, &mut |text| *text = replaced(text, &mut rename));
        }
    }

    /// Writes the references to a label that no block has as `??`, and says each such
    /// label once, at its first reference.
    pub(super) fn unknown_references(&mut self) {
        let mut labels = BTreeSet::new();
        for (attrs, kind) in &self.blocks {
            labels.extend(attrs.label.clone());
            if let BlockKind::Figure(figure) = kind {
                labels.extend(figure.pictures.iter().filter_map(|picture| picture.label.clone()));
            }
        }
        let mut unknown = BTreeSet::new();
        let mut unplaced = |reference: &Reference| {
            if labels.contains(&reference.label) {
                return None;
            }
            unknown.insert(reference.label.clone());
            Some(Inline::run(UNPLACED, CharStyle::default()))
        };
        for (_, kind) in &mut self.blocks {
            each_text(kind, &mut |text| *text = replaced(text, &mut unplaced));
        }
        self.document.meta.summary = replaced(&self.document.meta.summary, &mut unplaced);
        for label in unknown {
            let span = self.references.get(&label).copied().unwrap_or_default();
            let message =
                format!("Nothing has the label \"{label}\" a reference points at: it is written \"{UNPLACED}\".");
            self.remark("latex.unknown-label", span, message);
        }
    }

    /// Says each work cited that none of the bibliographies holds, once, at its first
    /// citation. `made` are the files the import writes itself. Nothing is said when a
    /// bibliography file cannot be read: that file is said missing instead.
    pub(super) fn unknown_citations(&mut self, made: &[(String, String)]) {
        if self.citations.is_empty() {
            return;
        }
        let mut works = BTreeSet::new();
        for name in &self.document.meta.bibliography {
            let made = made.iter().find(|(file, _)| file == name).map(|(_, text)| text.clone());
            let Some(text) = made.or_else(|| (self.beside.file)(name)) else { return };
            works.extend(bib_keys(&text));
        }
        let missing: BTreeMap<String, decker_tex::Span> = self
            .citations
            .iter()
            .filter(|(key, _)| !works.contains(*key))
            .map(|(key, span)| (key.clone(), *span))
            .collect();
        if self.document.meta.bibliography.is_empty() {
            if let Some(span) = missing.values().min_by_key(|span| span.start) {
                let message = "The document cites works but names no bibliography: its citations show their keys.";
                self.remark("latex.no-bibliography", *span, message.to_string());
            }
            return;
        }
        for (key, span) in missing {
            let message = format!("The work \"{key}\" is cited but is in no bibliography of the document.");
            self.remark("latex.unknown-work", span, message);
        }
    }
}

/// Calls `change` on each text of a block.
fn each_text(kind: &mut BlockKind, change: &mut dyn FnMut(&mut Text)) {
    for part in kind.parts() {
        if let Some(text) = kind.text_mut(&part) {
            change(text);
        }
    }
}

/// A text whose cross-references `replace` gives something else for (`None` keeps a
/// reference as it is). The notes of the text are gone through too.
fn replaced(text: &Text, replace: &mut dyn FnMut(&Reference) -> Option<Inline>) -> Text {
    let mut inlines: Vec<Inline> = Vec::with_capacity(text.inlines().len());
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Reference(reference) => inlines.push(replace(reference).unwrap_or_else(|| inline.clone())),
            InlineKind::Note(note) => {
                let mut inline = inline.clone();
                if let InlineKind::Note(changed) = &mut inline.kind {
                    changed.content = replaced(&note.content, replace);
                }
                inlines.push(inline);
            }
            _ => inlines.push(inline.clone()),
        }
    }
    Text::from_inlines(inlines)
}

/// The keys of the entries of a `.bib` file: `@article{key, …}`. The entries that are
/// not works (`@string`, `@comment`, `@preamble`) are passed over.
pub(super) fn bib_keys(text: &str) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    // `split('@')` cuts the text before each `@`; the first piece is before any entry.
    for entry in text.split('@').skip(1) {
        let Some((kind, rest)) = entry.split_once(['{', '(']) else { continue };
        let kind = kind.trim().to_lowercase();
        if kind.is_empty() || !kind.chars().all(char::is_alphabetic) {
            continue;
        }
        if matches!(kind.as_str(), "string" | "comment" | "preamble") {
            continue;
        }
        let key = rest.split([',', '}', ')']).next().unwrap_or_default().trim();
        if !key.is_empty() {
            keys.insert(key.to_string());
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::bib_keys;

    #[test]
    fn the_keys_of_a_bib_file_are_those_of_its_works() {
        let text = "@string{jfm = {J. Fluid Mech.}}\n@Article{lamb:1932,\n title={x@y}}\n% a@note\n@book{ stokes , }";
        let keys: Vec<String> = bib_keys(text).into_iter().collect();
        assert_eq!(keys, ["lamb:1932", "stokes"]);
    }
}
