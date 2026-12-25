//! What a text marks beside its words: entries of the index, tracked changes of the
//! `changes` package, the highlighter of `soul`, acronyms and their definitions.

use std::collections::BTreeMap;

use decker_science::notations::{
    valid_name, Acronym as Defined, Entry, NotationSource, Rendered, Translated, NOTATIONS_FILE,
};
use decker_tex::{Command, Node};
use decker_text::{Acronym, AcronymForm, Change, CharStyle, Color, IndexMark, Inline, InlineKind, Revision};

use super::floats::key_values;
use super::macros::{group, read_acronyms, ReadAcronym};
use super::{reader, trimmed, Importer};

/// The signatures of the commands of this file, for the reader (see `SIGNATURES` in `mod.rs`).
pub(super) const SIGNATURES: [(&str, &str); 19] = [
    ("index", "m"),
    ("added", "om"),
    ("deleted", "om"),
    ("replaced", "omm"),
    ("hl", "m"),
    ("definechangesauthor", "om"),
    ("newacronym", "ommm"),
    ("DeclareAcronym", "mm"),
    ("acrodef", "mom"),
    ("gls", "som"),
    ("Gls", "som"),
    ("glspl", "som"),
    ("Glspl", "som"),
    ("acrshort", "som"),
    ("acrlong", "som"),
    ("ac", "sm"),
    ("acp", "sm"),
    ("acs", "sm"),
    ("acl", "sm"),
];

/// The color behind words that `\hl` marks: the yellow of `soul`.
const HIGHLIGHT: Color = Color { red: 255, green: 255, blue: 0 };

impl Importer<'_> {
    /// Reads a command of this file inside a text and adds what it means to `out`. Says
    /// whether it was one.
    pub(super) fn marked(&mut self, command: &Command, style: &CharStyle, out: &mut Vec<Inline>) -> bool {
        let argument = |rank: usize| command.mandatory(rank).unwrap_or_default();
        match command.name.as_str() {
            "index" => {
                let entry = index_entry(&trimmed(argument(0)));
                if !entry.is_empty() {
                    out.push(Inline::new(InlineKind::IndexMark(IndexMark { entry })));
                }
            }
            "hl" => {
                let marked = CharStyle { highlight: Some(HIGHLIGHT.into()), ..style.clone() };
                self.inlines(argument(0), &marked, out);
            }
            "added" => self.changed(command, argument(0), Change::Inserted, style, out),
            "deleted" => self.changed(command, argument(0), Change::Deleted, style, out),
            "replaced" => {
                // The new words come first in the command, and last on the page.
                self.changed(command, argument(1), Change::Deleted, style, out);
                self.changed(command, argument(0), Change::Inserted, style, out);
            }
            name => {
                let key = trimmed(argument(0));
                let Some(form) = acronym_form(name).filter(|_| self.acronyms.contains(&key)) else { return false };
                out.push(Inline::new(InlineKind::Acronym(Acronym { key, form })));
            }
        }
        true
    }

    /// Words inserted or deleted, by the author the command names (`\added[id=AB]{…}`).
    fn changed(&mut self, command: &Command, words: &[Node], change: Change, style: &CharStyle, out: &mut Vec<Inline>) {
        let options = command.optional_text(0).unwrap_or_default();
        let author = option(&options, "id").unwrap_or_default();
        let author = self.reviewers.get(&author).cloned().unwrap_or(author);
        let mut inside = Vec::new();
        self.inlines(words, style, &mut inside);
        for mut inline in inside {
            inline.revision = Some(Revision { change, author: author.clone(), date: String::new() });
            out.push(inline);
        }
    }

    /// The acronyms the source defines and its symbols, as a notation file; `None` when it has none.
    /// Their names are kept, for the texts that use them: call it before reading the body.
    pub(super) fn notation_file(&mut self, tree: &decker_tex::Document) -> Option<(String, String)> {
        let mut file = NotationSource::parse("");
        for found in defined(self.source) {
            let mut plain = |latex: &str| {
                let nodes = reader().read(latex).nodes;
                Translated::single("en", Rendered::both(self.text(&nodes).to_plain()))
            };
            let (short, long) = (plain(&found.short), plain(&found.long));
            let entry = Entry::Acronym(Defined { name: found.name.clone(), short, long, ..Defined::default() });
            // One the notations refuse (a name twice) is left out; its uses are then said.
            if valid_name(&found.name) && file.put(None, entry).is_ok() {
                self.acronyms.insert(found.name);
            }
        }
        self.symbols.write(tree, &mut file);
        (!file.text().trim().is_empty()).then(|| (NOTATIONS_FILE.to_string(), file.text().to_string()))
    }
}

/// The people `\definechangesauthor[name={Ana Ruiz}]{AR}` names, by their short name.
pub(super) fn reviewers(tree: &decker_tex::Document) -> BTreeMap<String, String> {
    let found = decker_tex::find_all(&tree.preamble, &|node| node.is_command("definechangesauthor"));
    let of = |command: &Command| {
        let options = key_values(command.optional(0)?);
        let name = options.into_iter().find(|(key, _)| key == "name").map(|(_, name)| name)?;
        Some((trimmed(command.mandatory(0)?), name))
    };
    found.into_iter().filter_map(Node::as_command).filter_map(of).filter(|(_, name)| !name.is_empty()).collect()
}

/// The form an acronym command prints; `None` for another command. The packages
/// `glossaries` (`\gls`), `acro` and `acronym` (`\ac`) are read.
fn acronym_form(name: &str) -> Option<AcronymForm> {
    match name {
        "gls" | "Gls" | "ac" => Some(AcronymForm::Auto),
        "glspl" | "Glspl" | "acp" => Some(AcronymForm::Plural),
        "acrshort" | "acs" => Some(AcronymForm::Short),
        "acrlong" | "acl" => Some(AcronymForm::Long),
        _ => None,
    }
}

/// The entry `\index` writes: `tide!spring@\emph{spring}|see{moon}` is the entry "spring"
/// under "tide". What orders it (before `@`) and how its page is printed (after `|`) are
/// left out.
fn index_entry(source: &str) -> Vec<String> {
    let entry = source.split('|').next().unwrap_or_default();
    let levels = entry.split('!').map(|level| level.rsplit('@').next().unwrap_or_default().trim().to_string());
    levels.filter(|level| !level.is_empty()).collect()
}

/// The value of an option in a list, `short = DNS, long = {direct numerical simulation}`.
fn option(options: &str, name: &str) -> Option<String> {
    // The list is cut at the commas that are not inside braces.
    let mut depth = 0_i32;
    let parts = options.split(|character: char| {
        depth += i32::from(character == '{') - i32::from(character == '}');
        character == ',' && depth == 0
    });
    for part in parts {
        if let Some((key, value)) = part.split_once('=') {
            if key.trim() == name {
                let value = value.trim();
                let bare = value.strip_prefix('{').and_then(|value| value.strip_suffix('}'));
                return Some(bare.unwrap_or(value).to_string());
            }
        }
    }
    None
}

/// The acronyms a source defines: `\newacronym` (glossaries), `\DeclareAcronym` (acro),
/// `\acrodef{key}[SHORT]{long}` (acronym).
fn defined(source: &str) -> Vec<ReadAcronym> {
    let mut found = read_acronyms(source);
    for (at, _) in source.match_indices("\\DeclareAcronym") {
        // The text itself and not the nodes: the braces say where an option ends.
        let Some((name, next)) = next_group(source, at) else { continue };
        let Some((options, _)) = next_group(source, next) else { continue };
        if let (Some(short), Some(long)) = (option(&options, "short"), option(&options, "long")) {
            found.push(ReadAcronym { name: name.trim().to_string(), short, long });
        }
    }
    let tree = reader().read(source);
    let wanted = |node: &Node| node.is_command("acrodef");
    for command in decker_tex::find_all(&tree.nodes, &wanted).into_iter().filter_map(Node::as_command) {
        let name = trimmed(command.mandatory(0).unwrap_or_default());
        let short = command.optional_text(0).unwrap_or_else(|| name.clone());
        found.push(ReadAcronym { name, short, long: trimmed(command.mandatory(1).unwrap_or_default()) });
    }
    found
}

/// The next group between braces from a place of a text, and the place after it.
fn next_group(source: &str, from: usize) -> Option<(String, usize)> {
    let open = source[from..].find('{')? + from;
    group(source, open)
}

#[cfg(test)]
mod tests {
    use super::super::read;
    use super::*;

    /// The document of a body, as decker writes it.
    fn written(preamble: &str, body: &str) -> (String, Vec<(String, String)>, usize) {
        let source =
            format!("\\documentclass{{article}}\n{preamble}\n\\begin{{document}}\n{body}\n\\end{{document}}\n");
        let imported = read(&source, "a.tex");
        let text = decker_doc::format::write(&imported.document).expect("written");
        (text, imported.made, imported.diagnostics.len())
    }

    #[test]
    fn index_entries_are_marks() {
        assert_eq!(index_entry("tide!spring@\\emph{spring}|see{moon}"), ["tide", "\\emph{spring}"]);
        let (text, _, problems) = written("", "The tide\\index{tide!spring} rises.");
        assert!(text.contains("tide!spring") || text.contains("spring"), "{text}");
        assert_eq!(problems, 0);
    }

    #[test]
    fn tracked_changes_keep_who_made_them() {
        let source = "\\documentclass{article}\n\\begin{document}\nThe \\replaced[id=AB]{moon}{sun} \\added{often} \
                      \\hl{pulls}.\n\\end{document}\n";
        let imported = read(source, "a.tex");
        let block = &imported.document.blocks()[0];
        let text = block.kind.text(&decker_doc::Part::Body).expect("a text");
        let changes: Vec<(Change, &str)> = text
            .inlines()
            .iter()
            .filter_map(|inline| inline.revision.as_ref().map(|one| (one.change, one.author.as_str())))
            .collect();
        assert_eq!(changes, [(Change::Deleted, "AB"), (Change::Inserted, "AB"), (Change::Inserted, "")]);
        assert!(text.inlines().iter().any(|one| one.as_run().is_some_and(|run| run.style.highlight.is_some())));
        assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
    }

    #[test]
    fn acronyms_are_defined_in_the_notations_and_used_by_their_name() {
        let preamble = "\\newacronym{dns}{DNS}{direct numerical simulation}\n\
                        \\DeclareAcronym{les}{short = LES, long = {large-eddy simulation, or not}}\n";
        let (text, made, problems) = written(preamble, "A \\gls{dns}, two \\glspl{dns} and an \\ac{les}.");
        assert!(text.contains("@dns") && text.contains("@les"), "{text}");
        let (name, file) = &made[0];
        assert_eq!(name, NOTATIONS_FILE);
        assert!(file.contains("[acronyms.dns]") && file.contains("large-eddy simulation, or not"), "{file}");
        assert_eq!(problems, 0, "{text}");
        // One that nothing defines is said, and its name kept.
        let (text, made, problems) = written("", "A \\gls{dns}.");
        assert!(text.contains("A dns.") && made.is_empty() && problems == 1, "{text}");
    }
}
