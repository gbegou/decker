//! Examples of captions and references as a document prints them, in its language: what the panels show beside the
//! options, so that a person sees what each does to the kind it is about.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use decker_layout::{CaptionHas, Counted, Kind, NameStyle, Pattern, ResolvedLayout};
use decker_text::{CharStyle, Inline, InlineKind, Reference, ReferenceForm, Text};
use serde::Serialize;
use ts_rs::TS;

use crate::numbers::{Number, Target};
use crate::reference::in_words;
use crate::{BlockId, BlockKind, Document, InSentence};

/// The page that an example names, when it is about no thing of the document.
const PAGE: &str = "12";

/// A kind with a caption, a numbered title or references, and how the layout prints them.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct KindSample {
    /// The name of its options in the layout: `figure`, `lemma`.
    pub key: String,
    /// What the document calls it: *Figure*, *Lemme*.
    pub name: String,
    /// The options it has.
    pub has: CaptionHas,
    /// What its caption starts with: *Figure 1*. Empty when nothing is printed there.
    pub head: String,
    /// What follows, before the words, with its spaces. A line break is one letter, `\n`.
    pub separator: String,
    /// Words in the place of those of a caption; empty for a kind that has none.
    pub words: String,
    /// How the start is printed.
    pub style: NameStyle,
    /// A reference to one inside a sentence, *figure 1*; empty for a kind that no reference leads to.
    pub reference: String,
    /// A reference to three that follow each other: *figures 1 à 3*.
    pub references: String,
}

/// A form of one reference, and what it prints there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct FormSample {
    /// The form.
    pub form: ReferenceForm,
    /// What the reference prints in it.
    pub printed: String,
}

/// The number of this rank in an example of a kind, as the layout counts.
fn example(kind: &Kind, count: usize, layout: &ResolvedLayout) -> Target {
    let letter = char::from(b'a' + u8::try_from(count - 1).unwrap_or_default());
    let text = match kind.counted {
        Counted::Panel => format!("1{letter}"),
        Counted::Appendix => letter.to_uppercase().to_string(),
        Counted::Table if layout.numbering.roman_tables => "I".repeat(count),
        _ => count.to_string(),
    };
    // In a book they are counted in each chapter: the example is in the second, where that shows.
    let by_section = match kind.counted {
        Counted::Equation => layout.numbering.equations_by_section,
        Counted::Figure | Counted::Panel | Counted::Table | Counted::Code | Counted::Theorem => {
            layout.numbering.figures_by_section
        }
        _ => false,
    };
    let text = if by_section { format!("2.{text}") } else { text };
    let own = layout.headings.numbering.as_ref().and_then(Pattern::word);
    let word = match kind.counted {
        Counted::Section | Counted::Chapter => own.map_or_else(|| layout.name_of(&kind.key), String::from),
        _ => layout.name_of(&kind.key),
    };
    let number = Number {
        kind: kind.counted,
        over: text.clone(),
        listed: text.clone(),
        text,
        count,
        word,
        key: kind.key.clone(),
        apart: false,
    };
    Target { block: BlockId(0), panel: None, number, title: layout.words.captions.sample.clone() }
}

/// What a reference prints inside a sentence. `page` gives the page of a label.
fn said(
    reference: Reference,
    labels: &HashMap<String, Target>,
    language: &str,
    layout: &ResolvedLayout,
    page: &dyn Fn(&str) -> String,
) -> String {
    let before = Inline::run("x ", CharStyle::default());
    let at = before.len();
    let text = Text::from_inlines(vec![before, Inline::new(InlineKind::Reference(reference))]);
    let found = InSentence::of(&text, language, &|label| labels.get(label), layout);
    in_words(found.pieces(at), labels, page)
}

/// An example of a kind.
fn sample(kind: &Kind, layout: &ResolvedLayout, language: &str) -> KindSample {
    let has = kind.has();
    let labels: HashMap<String, Target> =
        (1..=3).map(|count| (count.to_string(), example(kind, count, layout))).collect();
    let refer = |count: usize| {
        let more = (2..=count).map(|count| count.to_string()).collect();
        said(
            Reference { label: String::from("1"), more, form: ReferenceForm::Auto },
            &labels,
            language,
            layout,
            &|_| String::from(PAGE),
        )
    };
    let look = layout.caption(&kind.key);
    let number = match kind.counted {
        Counted::Equation => format!("({})", labels["1"].number.text),
        Counted::Panel => String::from("(a)"),
        // What no reference leads to has no number.
        _ if !has.reference => String::new(),
        _ => labels["1"].number.text.clone(),
    };
    let head = if has.label { look.name(&number) } else { String::new() };
    let separator = if look.line_break { String::from("\n") } else { look.separator };
    KindSample {
        key: kind.key.clone(),
        name: layout.name_of(&kind.key),
        has,
        separator: if head.is_empty() || !has.text { String::new() } else { separator },
        head,
        words: if has.text { layout.words.captions.sample.clone() } else { String::new() },
        style: look.style,
        reference: if has.reference { refer(1) } else { String::new() },
        references: if has.reference { refer(3) } else { String::new() },
    }
}

impl Document {
    /// An example of every kind that has options: those decker knows, then those the author made up for this
    /// document.
    pub fn kind_samples(&self, layout: &ResolvedLayout) -> Vec<KindSample> {
        let mut kinds = Kind::all();
        let known: BTreeSet<String> = kinds.iter().map(|kind| kind.key.clone()).collect();
        let own: BTreeSet<&str> = self
            .blocks()
            .iter()
            .filter_map(|block| match &block.kind {
                BlockKind::Theorem(theorem) if !theorem.undeclared => Some(theorem.kind.as_str()),
                _ => None,
            })
            .filter(|kind| !known.contains(*kind))
            .collect();
        kinds.extend(own.into_iter().map(Kind::of));
        kinds.iter().map(|kind| sample(kind, layout, &self.meta.language)).collect()
    }
}

/// What a reference prints in each form that suits what it leads to, in a text of this language. The form it has now
/// is always there. `page` gives the page of a label, as it is printed.
pub fn form_samples(
    reference: &Reference,
    labels: &HashMap<String, Target>,
    language: &str,
    layout: &ResolvedLayout,
    page: &dyn Fn(&str) -> String,
) -> Vec<FormSample> {
    let kind = labels.get(&reference.label).map(|target| target.number.kind);
    let is_heading = matches!(kind, Some(Counted::Section | Counted::Chapter | Counted::Appendix));
    let mut seen: BTreeMap<String, ReferenceForm> = BTreeMap::new();
    let mut out = Vec::new();
    for (form, _) in ReferenceForm::ALL {
        let suits = match form {
            ReferenceForm::Parens => kind == Some(Counted::Equation),
            ReferenceForm::Title => is_heading,
            _ => true,
        };
        let printed = said(Reference { form, ..reference.clone() }, labels, language, layout, page);
        // A word may have no short form, a heading without a number has its title only: one line says it.
        // The page is another thing than the number, also when section 1 is on page 1.
        let is_page = form == ReferenceForm::Page;
        let is_new = form == ReferenceForm::Auto || is_page || seen.insert(printed.clone(), form).is_none();
        if form == reference.form || suits && is_new {
            out.push(FormSample { form, printed });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(options: &str, blocks: &str) -> (Document, ResolvedLayout) {
        let document = crate::format::read(&format!("+++\n{options}\n+++\n\n{blocks}"), &BTreeSet::new());
        let document = document.expect("a document");
        let layout = decker_layout::resolve(&document.layout, &document.meta.language);
        (document, layout)
    }

    /// The caption and the references of each kind, as a person reads them.
    fn samples(options: &str, blocks: &str) -> BTreeMap<String, String> {
        let (document, layout) = document(options, blocks);
        let said = |one: KindSample| {
            let line = format!("{}{}{}|{}|{}", one.head, one.separator, one.words, one.reference, one.references);
            (one.key, line.replace('\u{a0}', " "))
        };
        document.kind_samples(&layout).into_iter().map(said).collect()
    }

    #[test]
    fn each_kind_has_an_example_in_the_language_of_the_document() {
        let english = samples("", "");
        assert_eq!(english.len(), Kind::all().len());
        assert_eq!(english["figure"], "Figure 1. The tank|Figure 1|Figures 1–3");
        assert_eq!(english["equation"], "(1)|Equation (1)|Equations (1)–(3)");
        assert_eq!(english["panel"], "(a) The tank|Figure 1a|Figures 1a–1c");
        assert_eq!(english["section"], "|Section 1|Sections 1–3");
        assert_eq!(english["proof"], "Proof. The tank||");
        let french = samples("language = \"fr\"", "");
        assert_eq!(french["figure"], "Figure 1 – La cuve|figure 1|figures 1 à 3");
        assert_eq!(french["lemma"], "Lemme 1. La cuve|lemme 1|lemmes 1 à 3");
    }

    #[test]
    fn the_options_show_in_the_examples() {
        let options = "[layout.captions.kinds.table]\nseparator = \"line-break\"\nlabel = \"short\"\n\
                       [layout.references]\npage = \"yes\"\n[layout.references.kinds.section]\nform = \"title\"";
        let found = samples(options, "");
        assert_eq!(
            found["table"],
            "Table 1\nThe tank|Table 1 on page 12|Table 1 on page 12, Table 2 on page 12 and Table 3 on page 12"
        );
        assert!(found["section"].starts_with("|The tank on page 12"), "{}", found["section"]);
    }

    #[test]
    fn the_examples_of_a_book_are_counted_by_chapter_as_its_pages_are() {
        let book = samples("[layout]\nbase = \"Book\"", "");
        assert_eq!(book["figure"].split('|').next(), Some("Figure 2.1. The tank"));
        assert_eq!(book["figure"].split('|').nth(1), Some("Figure 2.1"));
        assert_eq!(book["panel"].split('|').nth(1), Some("Figure 2.1a"));
        assert_eq!(book["lemma"].split('|').nth(1), Some("Lemma 2.1"));
        assert_eq!(book["equation"].split('|').next(), Some("(2.1)"));
        assert!(book["chapter"].starts_with("|Chapter 1|"), "{}", book["chapter"]);
    }

    #[test]
    fn a_kind_of_the_authors_own_has_an_example() {
        let found = samples("", "::: {.theorem kind=\"postulate\"}\nTrue.\n:::\n");
        assert_eq!(found["postulate"], "Postulate 1. The tank|Postulate 1|Postulate 1, Postulate 2 and Postulate 3");
    }

    #[test]
    fn a_reference_shows_the_forms_that_suit_it() {
        let text = "# Tides {#sec:a}\n\n$$ x $$ {#eq:a}\n\n$$ y $$ {#eq:b}\n\n$$ z $$ {#eq:c}\n\n::: {.lemma #lem:a}\nA.\n:::\n";
        let (document, layout) = document("language = \"fr\"", text);
        let labels = crate::numbers(&document, &layout).labels;
        let forms = |label: &str, more: &[&str], form: ReferenceForm| {
            let more = more.iter().map(ToString::to_string).collect();
            let found =
                form_samples(&Reference { label: label.to_string(), more, form }, &labels, "fr", &layout, &|_| {
                    String::from("3")
                });
            found.into_iter().map(|one| one.printed.replace('\u{a0}', " ")).collect::<Vec<_>>().join("|")
        };
        assert_eq!(
            forms("sec:a", &[], ReferenceForm::Auto),
            "section 1|section 1|sect. 1|1|Tides|3|section 1 à la page 3"
        );
        // The third equation is on page 3: its number and its page are two lines.
        let third = forms("eq:c", &[], ReferenceForm::Auto);
        assert_eq!(third.split('|').filter(|one| *one == "3").count(), 2, "{third}");
        assert_eq!(forms("eq:a", &["eq:b"], ReferenceForm::Auto).split('|').next(), Some("équations (1) et (2)"));
        assert!(forms("eq:a", &[], ReferenceForm::Auto).contains("|(1)|"));
        // With brackets that were asked for.
        assert_eq!(forms("lem:a", &[], ReferenceForm::Parens), "lemme 1|lemme 1|lem. 1|1|(1)|3|lemme 1 à la page 3");
    }
}
