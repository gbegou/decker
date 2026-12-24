//! The entries a LaTeX source lists itself, in a `thebibliography` environment.
//!
//! Most sources name a `.bib` file and let BibTeX make the list. Some write the list
//! by hand, and papers sent to arXiv come with the list BibTeX made (a `.bbl` file)
//! but not the `.bib`. In both cases the list is `\bibitem{key} text` entries. decker
//! cites from `.bib` files only, so the entries are written into one: each entry keeps
//! its key, and its text as a note, which is what is printed in the list of entries.

use decker_doc::{BlockKind, Listing};
use decker_tex::{find_all, Node};
use decker_text::{InlineKind, Text};

use super::{trimmed, Importer};

/// The name of the bibliography file an import makes.
const WORKS_FILE: &str = "imported.bib";

/// The name of the citation style an import makes when every entry is a text.
const STYLE_FILE: &str = "imported.csl";

/// That style: numbers, and the text of each entry (see the comment in the file).
const STYLE: &str = include_str!("listed-entries.csl");

impl Importer<'_> {
    /// Reads the `\bibitem`s found anywhere in `nodes`.
    pub(super) fn listed_entries(&mut self, nodes: &[Node]) {
        let lists = find_all(nodes, &|node| node.is_environment("thebibliography"));
        for list in lists.iter().filter_map(|node| node.as_environment()) {
            // `split` cuts the list at each `\bibitem`; what is before the first is
            // not an entry. `zip` gives each entry the `\bibitem` that opens it.
            let texts = list.body.split(|node| node.is_command("bibitem")).skip(1);
            let items = list.body.iter().filter(|node| node.is_command("bibitem"));
            for (text, item) in texts.zip(items) {
                let key = item.as_command().and_then(|command| command.mandatory(0)).map(trimmed).unwrap_or_default();
                let text = entry_text(&self.text(text));
                if !key.is_empty() && !self.listed.iter().any(|(known, _)| *known == key) {
                    self.listed.push((key, text));
                }
            }
        }
    }

    /// The files of the entries the source lists itself, each with its name and its
    /// text: the bibliography, which the document then names and prints at its end,
    /// and, when every entry is only a text, the citation style that prints them (the
    /// usual styles print the fields of an entry, and a note is none of them). Nothing
    /// when the source lists no work.
    pub(super) fn bibliography_files(&mut self) -> Vec<(String, String)> {
        if self.listed.is_empty() && self.entries.is_empty() {
            return Vec::new();
        }
        // The entries biblatex wrote have their fields; the entries listed as text are
        // notes, for the keys the entries do not have.
        let mut text: String = self.entries.iter().map(|(_, entry)| entry.as_str()).collect();
        let listed = |key: &String| self.entries.iter().any(|(known, _)| known == key);
        for (key, entry) in self.listed.iter().filter(|(key, _)| !listed(key)) {
            text.push_str(&format!("@misc{{{key},\n  note = {{{}}},\n}}\n\n", bib_note(entry)));
        }
        self.document.meta.bibliography = vec![WORKS_FILE.to_string()];
        let listed = self.blocks.iter().any(|(_, kind)| matches!(kind, BlockKind::Listing(Listing::Bibliography)));
        if !listed {
            self.blocks.push((Default::default(), BlockKind::Listing(Listing::Bibliography)));
        }
        let mut files = vec![(WORKS_FILE.to_string(), text)];
        if self.entries.is_empty() {
            self.document.layout.citations.style = STYLE_FILE.to_string();
            files.push((STYLE_FILE.to_string(), STYLE.to_string()));
        }
        files
    }
}

/// The text of an entry in plain characters: a formula in it (`$L_q$`) is written as
/// its Typst math, a note left out.
fn entry_text(text: &Text) -> String {
    let mut plain = String::new();
    for inline in text.inlines() {
        match &inline.kind {
            InlineKind::Run(run) => plain.push_str(&run.text),
            InlineKind::Math(math) => plain.push_str(&math.source),
            InlineKind::LineBreak => plain.push(' '),
            _ => {}
        }
    }
    plain
}

/// The text of an entry as the note of a `.bib` entry. Braces must pair in a `.bib`
/// file, and a lone `$` opens a formula that never ends for the reader of Typst, which
/// then refuses the whole file: the text is a note to print, they are left out. `&`,
/// `#`, `_` and `%` mean something to that reader too, and are written after a
/// backslash, which makes them the characters themselves.
fn bib_note(entry: &str) -> String {
    let mut note = String::new();
    for character in entry.trim().chars() {
        match character {
            '{' | '}' | '\\' | '$' => {}
            '&' | '#' | '_' | '%' => {
                note.push('\\');
                note.push(character);
            }
            _ => note.push(character),
        }
    }
    note
}
