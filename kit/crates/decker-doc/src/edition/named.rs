//! What an edition must not carry of the parts it leaves out: the entries of the bibliography that only they cite, and
//! the notations and acronyms that only they use. Any of these in a file beside the pages would tell of them.

use std::collections::BTreeSet;

use decker_science::notations::formula_words;
use decker_science::NotationSet;
use decker_text::{InlineKind, Text};

use crate::block::BlockKind;
use crate::document::Document;
use crate::numbers::citations;

/// The words of a document or of some slides that may name a notation or an acronym, and the keys they cite.
#[derive(Debug, Clone, Default)]
pub struct Named {
    /// The words of the formulas and of the Typst code, and the keys of the acronyms.
    words: BTreeSet<String>,
    /// The keys of the entries cited.
    cited: BTreeSet<String>,
}

impl Named {
    /// What a document names, its title and its summary included.
    pub(super) fn in_document(document: &Document) -> Named {
        let mut named = Named::default();
        named.text(&document.meta.title);
        named.text(&document.meta.summary);
        for block in document.blocks() {
            match &block.kind {
                BlockKind::Equation(equation) => named.formula(&equation.source),
                BlockKind::Raw(raw) => named.code(&raw.typst),
                _ => {}
            }
            for part in block.kind.parts() {
                if let Some(text) = block.kind.text(&part) {
                    named.text(text);
                }
            }
        }
        named
    }

    /// What is named here and not in what is printed.
    #[must_use]
    pub fn but_for(mut self, printed: &Named) -> Named {
        self.words.retain(|word| !printed.words.contains(word));
        self.cited.retain(|key| !printed.cited.contains(key));
        self
    }

    /// The keys of the entries cited.
    pub fn cited(&self) -> &BTreeSet<String> {
        &self.cited
    }

    /// The notations without those named here. One that another symbol is made with stays.
    pub fn out_of(&self, set: &NotationSet) -> NotationSet {
        let mut left = self.words.clone();
        // What a symbol that stays is made with stays, and what that one is made with.
        let is_needed =
            |name: &String, left: &BTreeSet<String>| set.users(name).iter().any(|user| !left.contains(user));
        while let Some(needed) = left.iter().find(|name| is_needed(name, &left)).cloned() {
            left.remove(&needed);
        }
        let mut kept = set.clone();
        kept.notations.retain(|one| !left.contains(&one.name));
        kept.acronyms.retain(|one| !left.contains(&one.name));
        kept
    }

    /// Adds the words of Typst code: any of them may be the name of a notation, or `@key` a citation.
    pub fn code(&mut self, code: &str) {
        let is_apart = |sign: char| !(sign.is_alphanumeric() || matches!(sign, '.' | '-' | '_' | ':'));
        for word in code.split(is_apart).map(|word| word.trim_matches(['.', ':'])) {
            self.words.extend(word.split('.').chain([word]).map(String::from));
            self.cited.insert(word.to_string());
        }
        self.formula(code);
    }

    /// Adds the words of a formula.
    pub fn formula(&mut self, source: &str) {
        self.words.extend(formula_words(source).into_iter().map(|word| word.text));
    }

    /// Adds what a text names.
    pub fn text(&mut self, text: &Text) {
        let cited = citations(text).into_iter().flat_map(|citation| &citation.items);
        self.cited.extend(cited.map(|item| item.key.clone()));
        for inline in text.inlines() {
            match &inline.kind {
                InlineKind::Math(math) => self.formula(&math.source),
                InlineKind::Acronym(acronym) => {
                    self.words.insert(acronym.key.clone());
                }
                InlineKind::Note(note) => self.text(&note.content),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::edition::{Edition, Printed};

    #[test]
    fn a_notation_of_a_hidden_solution_is_left_out_unless_something_else_needs_it() {
        let set = NotationSet::from_toml(
            "[notations.speed]\nsymbol = 'u'\n[notations.answer]\nsymbol = 'A'\n[notations.part]\nsymbol = 'p'\n\
             [notations.whole]\nsymbol = '@{part}^2'\n[notations.spare]\nsymbol = 's'\n[notations.code]\nsymbol = 'c'\n\
             [acronyms.npsh]\nshort = 'NPSH'\nlong = 'net positive suction head'\n",
        )
        .expect("a set");
        let text = "Find $speed$ and $whole$.\n\n```{=typst}\n$code$\n```\n\n\
                    ::: {.solution}\n$speed = answer + part + code$, the @npsh.\n:::\n";
        let mut document = crate::format::read(text, &BTreeSet::from(["npsh".to_string()])).expect("a document");
        let names = |set: &NotationSet| set.notations.iter().map(|one| one.name.clone()).collect::<Vec<_>>();
        let printed = Printed::beside(&document, &set).notations().cloned().expect("a set");
        assert_eq!(names(&printed), ["speed", "part", "whole", "spare", "code"]);
        assert!(printed.acronyms.is_empty());
        document.meta.editions = vec![Edition { shows: vec!["solution".into()], ..Edition::default() }];
        assert_eq!(names(Printed::beside(&document, &set).notations().expect("a set")).len(), 6);
    }

    #[test]
    fn an_entry_that_only_a_solution_cites_is_left_out() {
        let text = "As [@a].\n\n::: {.solution}\nSee [@a; @b].\n:::\n";
        let document = crate::format::read(text, &BTreeSet::new()).expect("a document");
        assert_eq!(Printed::of(&document).entries_left_out().iter().collect::<Vec<_>>(), ["b"]);
    }
}
