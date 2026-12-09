//! The works a LaTeX source lists itself, in a `thebibliography` environment.
//!
//! Most sources name a `.bib` file and let BibTeX make the list. Some write the list
//! by hand, and papers sent to arXiv come with the list BibTeX made (a `.bbl` file)
//! but not the `.bib`. In both cases the list is `\bibitem{key} text` entries. decker
//! cites from `.bib` files only, so the entries are written into one: each work keeps
//! its key, and its text as a note, which is what is printed in the list of works.

use decker_doc::{BlockKind, Listing};
use decker_tex::{find_all, Node};
use decker_text::{Inline, InlineKind, Text};

use super::{trimmed, Importer};

/// The name of the bibliography file an import makes.
const WORKS_FILE: &str = "imported.bib";

impl Importer<'_> {
    /// Reads the `\bibitem`s found anywhere in `nodes`.
    pub(super) fn listed_works(&mut self, nodes: &[Node]) {
        let lists = find_all(nodes, &|node| node.is_environment("thebibliography"));
        for list in lists.iter().filter_map(|node| node.as_environment()) {
            // `split` cuts the list at each `\bibitem`; what is before the first is
            // not a work. `zip` gives each work the `\bibitem` that opens it.
            let texts = list.body.split(|node| node.is_command("bibitem")).skip(1);
            let items = list.body.iter().filter(|node| node.is_command("bibitem"));
            for (text, item) in texts.zip(items) {
                let key = item.as_command().and_then(|command| command.mandatory(0)).map(trimmed).unwrap_or_default();
                let text = self.text(text).to_plain();
                if !key.is_empty() && !self.works.iter().any(|(known, _)| *known == key) {
                    self.works.push((key, text));
                }
            }
        }
    }

    /// The bibliography file of the works the source lists itself: its name and its
    /// text. The document then names this file as its bibliography, and prints the
    /// list at its end. `None` when the source lists no work.
    pub(super) fn bibliography_file(&mut self) -> Option<(String, String)> {
        if self.works.is_empty() {
            return None;
        }
        let mut text = String::new();
        for (key, work) in &self.works {
            // Braces must pair in a `.bib` file, and `%` starts a comment for some
            // readers: the text is a note to print, they are not needed.
            let note: String = work.chars().filter(|character| !matches!(character, '{' | '}' | '%' | '\\')).collect();
            text.push_str(&format!("@misc{{{key},\n  note = {{{}}},\n}}\n\n", note.trim()));
        }
        self.document.meta.bibliography = vec![WORKS_FILE.to_string()];
        let listed = self.blocks.iter().any(|(_, kind)| matches!(kind, BlockKind::Listing(Listing::Bibliography)));
        if !listed {
            self.blocks.push((Default::default(), BlockKind::Listing(Listing::Bibliography)));
        }
        Some((WORKS_FILE.to_string(), text))
    }

    /// Makes the references to a label that names no block point at the label that
    /// stands for it (see `Importer::aliases`).
    pub(super) fn resolve_aliases(&mut self) {
        if self.aliases.is_empty() {
            return;
        }
        let aliases = &self.aliases;
        for (_, kind) in &mut self.blocks {
            for part in kind.parts() {
                let Some(text) = kind.text_mut(&part) else { continue };
                *text = renamed(text, &|label| aliases.get(label).cloned());
            }
        }
    }
}

/// A text with its cross-references renamed: `rename` gives the new label of one, or
/// `None` to keep it. The notes of the text are gone through too.
fn renamed(text: &Text, rename: &dyn Fn(&str) -> Option<String>) -> Text {
    let mut inlines: Vec<Inline> = text.inlines().to_vec();
    for inline in &mut inlines {
        match &mut inline.kind {
            InlineKind::Reference(reference) => {
                if let Some(label) = rename(&reference.label) {
                    reference.label = label;
                }
            }
            InlineKind::Note(note) => note.content = renamed(&note.content, rename),
            _ => {}
        }
    }
    Text::from_inlines(inlines)
}
