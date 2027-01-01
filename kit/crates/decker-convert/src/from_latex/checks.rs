//! What the text names elsewhere, checked once the whole source is read: the labels
//! its cross-references point at, and the entries its citations cite.
//!
//! LaTeX prints `??` for a reference to a label nothing has, and a typesetter that
//! meets one stops; so a reference the import cannot place is said here, at the line
//! of the source, and written as LaTeX would print it. A citation of an entry that no
//! bibliography holds is said here too, and kept: the entry may be added later.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::{label_fault, usable_label, BlockKind};
use decker_text::{CharStyle, Inline, InlineKind, Reference, Text};

use super::{Importer, Span};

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
        let mut rename = |reference: &Reference| renamed(reference, |label| aliases.get(label));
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
            let (known, lost): (Vec<&str>, Vec<&str>) =
                reference.labels().map(String::as_str).partition(|label| labels.contains(*label));
            if lost.is_empty() {
                return None;
            }
            unknown.extend(lost.into_iter().map(String::from));
            // Of several things, those that are there are still named.
            let Some((first, more)) = known.split_first() else {
                return Some(Inline::run(UNPLACED, CharStyle::default()));
            };
            let more = more.iter().map(|label| (*label).to_string()).collect();
            let kept = Reference { label: (*first).to_string(), more, form: reference.form };
            Some(Inline::new(InlineKind::Reference(kept)))
        };
        for (_, kind) in &mut self.blocks {
            each_text(kind, &mut |text| *text = replaced(text, &mut unplaced));
        }
        self.document.meta.summary = replaced(&self.document.meta.summary, &mut unplaced);
        for label in unknown {
            let span = self.references.get(&label).copied().unwrap_or_default();
            let message =
                format!("The label \"{label}\" does not exist: cross-references to it are written \"{UNPLACED}\".");
            self.report("latex.unknown-label", span, message);
        }
    }

    /// Changes the labels that have a character decker does not take, with the
    /// cross-references to them, and says each: LaTeX takes any (`\label{fig: a, b}`).
    pub(super) fn usable_labels(&mut self) {
        let mut labels: Vec<&mut String> = Vec::new();
        for (attrs, kind) in &mut self.blocks {
            labels.extend(attrs.label.as_mut());
            if let BlockKind::Figure(figure) = kind {
                labels.extend(figure.pictures.iter_mut().filter_map(|picture| picture.label.as_mut()));
            }
        }
        let mut taken: BTreeSet<String> = labels.iter().map(|label| (**label).clone()).collect();
        let mut changed: BTreeMap<String, String> = BTreeMap::new();
        for label in labels.into_iter().filter(|label| label_fault(label).is_some()) {
            let new = changed.entry(label.clone()).or_insert_with(|| {
                // `a/b` and `a-b` were two labels, and stay two.
                let plain = Some(usable_label(label)).filter(|new| !new.is_empty()).unwrap_or_else(|| "label".into());
                let numbered = (2..).map(|number| format!("{plain}-{number}"));
                let mut tried = std::iter::once(plain.clone()).chain(numbered);
                tried.find(|new| taken.insert(new.clone())).unwrap_or(plain)
            });
            label.clone_from(new);
        }
        if changed.is_empty() {
            return;
        }
        let mut follow = |reference: &Reference| renamed(reference, |label| changed.get(label));
        for (_, kind) in &mut self.blocks {
            each_text(kind, &mut |text| *text = replaced(text, &mut follow));
        }
        self.document.meta.summary = replaced(&self.document.meta.summary, &mut follow);
        for (old, new) in changed {
            let start = self.source.find(&format!("{{{old}")).unwrap_or_default();
            let message = format!(
                "The label \"{old}\" was changed to \"{new}\", with its cross-references: \
                 a label has letters, digits and : . _ - only."
            );
            self.report("latex.label-changed", Span::new(start, start), message);
        }
    }

    /// Says each entry cited that none of the bibliographies holds, once, at its first
    /// citation. `made` are the files the import writes itself. Nothing is said when a
    /// bibliography file cannot be read: that file is said missing instead.
    pub(super) fn unknown_citations(&mut self, made: &[(String, String)]) {
        if self.citations.is_empty() {
            return;
        }
        let mut entries = BTreeSet::new();
        for name in &self.document.meta.bibliography {
            let made = made.iter().find(|(file, _)| file == name).map(|(_, text)| text.clone());
            let Some(text) = made.or_else(|| (self.beside.file)(name)) else { return };
            entries.extend(bib_keys(&text));
        }
        let missing: BTreeMap<String, decker_tex::Span> = self
            .citations
            .iter()
            .filter(|(key, _)| !entries.contains(*key))
            .map(|(key, span)| (key.clone(), *span))
            .collect();
        if self.document.meta.bibliography.is_empty() {
            if let Some(span) = missing.values().min_by_key(|span| span.start) {
                let message = "The document has citations but no bibliography: citations show their keys.";
                self.report("latex.no-bibliography", *span, message.to_string());
            }
            return;
        }
        for (key, span) in missing {
            let message = format!("The cited entry \"{key}\" is not in the bibliography.");
            self.report("latex.unknown-entry", span, message);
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

/// A reference whose labels are given their new names; `None` when none has one.
fn renamed<'n>(reference: &Reference, names: impl Fn(&str) -> Option<&'n String>) -> Option<Inline> {
    let mut reference = reference.clone();
    let mut is_changed = false;
    for label in reference.labels_mut() {
        if let Some(new) = names(label) {
            label.clone_from(new);
            is_changed = true;
        }
    }
    is_changed.then(|| Inline::new(InlineKind::Reference(reference)))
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
/// not entries (`@string`, `@comment`, `@preamble`) are passed over.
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
    fn the_keys_of_a_bib_file_are_those_of_its_entries() {
        let text = "@string{jfm = {J. Fluid Mech.}}\n@Article{lamb:1932,\n title={x@y}}\n% a@note\n@book{ stokes , }";
        let keys: Vec<String> = bib_keys(text).into_iter().collect();
        assert_eq!(keys, ["lamb:1932", "stokes"]);
    }
}
