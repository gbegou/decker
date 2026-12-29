//! Cross-references with the words and the numbers of the pages.
//!
//! `\autoref` writes a word and a number, but the words of `hyperref` are its own: "section 2", "Equation 3". The
//! preamble gives it those of decker ("Section 2", "Equation (3)"), for what the text refers to. A target whose word
//! LaTeX cannot tell, a section inside an appendix, has it written beside its number.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use decker_doc::{numbers, BlockKind, Counted, Document, Target};
use decker_layout::ResolvedLayout;
use decker_text::{Reference, ReferenceForm};

use super::blocks::{environment_name, HEADINGS};
use super::escape;

/// What the references of a document print.
pub(super) struct Names {
    /// What each label stands for.
    labels: HashMap<String, Named>,
    /// The word given to each counter of LaTeX that a reference named so far.
    words: BTreeMap<String, String>,
    /// Whether the class prints "Appendix" in the number of one.
    says_appendix: bool,
}

/// What a label stands for, as LaTeX sees it.
struct Named {
    /// The name `hyperref` knows its counter by; `None` when that would not give the word.
    counter: Option<String>,
    /// The word before its number.
    word: String,
    /// It is in an appendix.
    in_appendix: bool,
}

impl Names {
    /// The names of a document.
    pub(super) fn of(document: &Document, layout: &ResolvedLayout) -> Names {
        let named = |target: &Target| {
            let number = &target.number;
            let block = &document.block(target.block)?.kind;
            let in_appendix = number.kind == Counted::Appendix;
            let counter = match (number.kind, block) {
                (Counted::Equation, _) => String::from("equation"),
                (Counted::Figure, _) => String::from("figure"),
                (Counted::Panel, _) => String::from("subfigure"),
                (Counted::Table, _) => String::from("table"),
                (Counted::Code, _) => String::from("lstlisting"),
                (_, BlockKind::Theorem(theorem)) => {
                    environment_name(&theorem.kind, &layout.latex_class.journal().latex.defines)
                }
                (Counted::Appendix, BlockKind::Heading(heading)) if heading.level <= 1 => String::from("appendix"),
                (Counted::Appendix, _) => String::new(),
                (_, BlockKind::Heading(heading)) => {
                    // Without chapters, the first level is the section.
                    let rank = usize::from(heading.level.max(1)) - usize::from(layout.headings.chapters);
                    (*HEADINGS.get(rank)?).to_string()
                }
                _ => return None,
            };
            // A heading without a number is not referred to by one.
            let known = !number.text.is_empty();
            let counter = Some(counter).filter(|counter| !counter.is_empty());
            known.then(|| Named { counter, word: number.word.clone(), in_appendix })
        };
        let labels = numbers(document, layout)
            .labels
            .iter()
            .filter_map(|(label, target)| Some((label.clone(), named(target)?)))
            .collect();
        let says_appendix = layout.latex_class.journal().latex.says_appendix;
        Names { labels, words: BTreeMap::new(), says_appendix }
    }

    /// The command of a reference. `\autoref` writes the word and the number: "Figure 2".
    pub(super) fn command(&mut self, reference: &Reference) -> String {
        let label = &reference.label;
        let command = match reference.form {
            ReferenceForm::Full => "autoref",
            ReferenceForm::Number => "ref",
            ReferenceForm::Parens => "eqref",
            ReferenceForm::Page => "pageref",
        };
        if let (ReferenceForm::Full, Some(named)) = (reference.form, self.labels.get(label)) {
            let given = named
                .counter
                .as_ref()
                .map(|counter| self.words.entry(counter.clone()).or_insert_with(|| named.word.clone()) == &named.word);
            if given != Some(true) {
                let word = if named.in_appendix && self.says_appendix {
                    String::new()
                } else {
                    format!("{}~", escape(&named.word))
                };
                return format!("\\hyperref[{label}]{{{word}\\ref*{{{label}}}}}");
            }
        }
        format!("\\{command}{{{label}}}")
    }

    /// The lines of the preamble that give `\autoref` its words; empty when nothing needs them.
    pub(super) fn lines(&self) -> String {
        if self.words.is_empty() {
            return String::new();
        }
        let mut out = String::from("% The words of \\autoref.\n");
        let mut names = String::new();
        for (counter, word) in &self.words {
            let word = escape(word);
            // What these take after their name is what `\autoref` puts after it: a space, and the number.
            let taken = match counter.as_str() {
                "equation" => Some(format!("\\def\\bracketedequation~#1\\null{{{word}~(#1)\\null}}\n")),
                "appendix" if self.says_appendix => Some(String::from("\\def\\bareappendix~{}\n")),
                _ => None,
            };
            let _ = match taken {
                Some(line) => {
                    out.push_str(&line);
                    let own = if counter == "equation" { "bracketedequation" } else { "bareappendix" };
                    write!(names, "\\let\\{counter}autorefname\\{own}")
                }
                None => write!(names, "\\def\\{counter}autorefname{{{word}}}"),
            };
        }
        // `babel` and `hyperref` give theirs where the document begins.
        let _ = writeln!(out, "\\AtBeginDocument{{{names}}}");
        out
    }
}
