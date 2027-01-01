//! What a cross-reference prints: "Figure 2", "Eq. (1)", "figures 1 à 3", "Section 4 on page 12".
//!
//! The layout says it for each kind ([`ResolvedLayout::reference`]), a reference can ask for another form
//! ([`ReferenceForm`]). It is worked out here once, as [`Piece`]s: words, and the places where the number, the page or
//! the title of a thing goes. Each output prints the pieces in its own way: a field of Word, a command of LaTeX, a
//! reference that Typst counts.

use std::collections::HashMap;

use decker_layout::{Counted, Pattern, ReferenceLook, ReferenceStyle, ResolvedLayout};
use decker_text::{CharStyle, InlineKind, Reference, ReferenceForm, Run, Text};

use crate::in_sentence::InSentence;
use crate::numbers::Target;

/// A space that no line is cut at.
const NO_BREAK: char = '\u{a0}';

/// What is printed of a thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    /// Its number.
    Number,
    /// The page it is on.
    Page,
    /// Its title: of a section.
    Title,
}

/// A piece of what a reference prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Words that lead nowhere: " and ".
    Words(String),
    /// What is printed of one thing. A click on it, its words included, goes there.
    Place {
        /// The label of the thing, which may lead nowhere.
        label: String,
        /// The words before: `Equation (`, with the space that no line is cut at.
        before: String,
        /// What is printed.
        shown: Says,
        /// The words after: `)`.
        after: String,
    },
}

/// The thing a label stands for; `None` when nothing has it.
pub type TargetOf<'t> = dyn Fn(&str) -> Option<&'t Target> + 't;

/// One thing, with how it is to be said.
struct Item<'t> {
    /// Its label.
    label: &'t str,
    /// What it is; `None` for a label that leads nowhere.
    target: Option<&'t Target>,
    /// What is printed of it.
    form: ReferenceStyle,
    /// Whether its page is said after it.
    page: bool,
    /// The word before its number, and that before several; empty for a form without one.
    word: (String, Option<String>),
    /// Whether the word has a small letter inside a sentence.
    lowers: bool,
}

/// The form that a reference asks for, whatever the layout says; `None` when it leaves it to it.
fn asked(form: ReferenceForm) -> Option<ReferenceStyle> {
    match form {
        ReferenceForm::Auto | ReferenceForm::WithPage | ReferenceForm::Page => None,
        ReferenceForm::Full => Some(ReferenceStyle::Full),
        ReferenceForm::Short => Some(ReferenceStyle::Short),
        ReferenceForm::Number => Some(ReferenceStyle::Number),
        ReferenceForm::Parens => Some(ReferenceStyle::Parens),
        ReferenceForm::Title => Some(ReferenceStyle::Title),
    }
}

impl<'t> Item<'t> {
    /// What a label comes to in a reference of this form.
    fn of(label: &'t str, form: ReferenceForm, target_of: &TargetOf<'t>, layout: &ResolvedLayout) -> Item<'t> {
        let Some(target) = target_of(label) else {
            let word = (String::new(), None);
            return Item { label, target: None, form: ReferenceStyle::Number, page: false, word, lowers: false };
        };
        let number = &target.number;
        let look = layout.reference(&number.key);
        let is_heading = matches!(number.kind, Counted::Section | Counted::Chapter | Counted::Appendix);
        let form_of = asked(form).unwrap_or(look.form);
        let form_of = match form_of {
            // Only the title can be said of a heading without a number, and only a heading has one.
            _ if is_heading && number.text.is_empty() => ReferenceStyle::Title,
            ReferenceStyle::Title if !is_heading => ReferenceStyle::Full,
            other => other,
        };
        let page = form == ReferenceForm::WithPage || form == ReferenceForm::Auto && look.page;
        let lowers = look.lowers;
        let word = match form_of {
            ReferenceStyle::Full | ReferenceStyle::Short => word_of(target, look, form_of, layout),
            _ => (String::new(), None),
        };
        Item { label, target: Some(target), form: form_of, page, word, lowers }
    }

    /// Whether another follows it under one word: "Figures 1 and 2".
    fn goes_with(&self, next: &Item) -> bool {
        let several = self.word.1.is_some() || self.word.0.is_empty();
        let counted = self.target.is_some() && next.target.is_some() && self.form != ReferenceStyle::Title;
        counted && several && !self.page && !next.page && self.form == next.form && self.word == next.word
    }

    /// The brackets around its number.
    fn brackets(&self) -> (&'static str, &'static str) {
        let is_equation = self.target.is_some_and(|target| target.number.kind == Counted::Equation);
        match self.form {
            ReferenceStyle::Parens => ("(", ")"),
            ReferenceStyle::Full | ReferenceStyle::Short if is_equation => ("(", ")"),
            _ => ("", ""),
        }
    }

    /// The piece that prints it after these words.
    fn piece(&self, before: &str) -> Piece {
        let (open, close) = self.brackets();
        let shown = if self.form == ReferenceStyle::Title { Says::Title } else { Says::Number };
        Piece::Place {
            label: self.label.to_string(),
            before: format!("{before}{open}"),
            shown,
            after: close.to_string(),
        }
    }
}

/// The word before the number of a thing in a sentence that has this layout, and the word before several.
fn word_of(
    target: &Target,
    look: ReferenceLook,
    form: ReferenceStyle,
    layout: &ResolvedLayout,
) -> (String, Option<String>) {
    // Numbers of headings may bring a word of their own ("Exercise 2"), which is said in every language.
    let has_own = layout.headings.numbering.as_ref().and_then(Pattern::word).is_some();
    if has_own && matches!(target.number.kind, Counted::Section | Counted::Chapter) {
        return (target.number.word.clone(), None);
    }
    if form == ReferenceStyle::Short {
        (look.short, look.short_plural)
    } else {
        (look.word, look.plural)
    }
}

/// Whether one number follows another: `2.1` and `2.2`, `2a` and `2b`, `IV` and `V`.
fn follows(one: &Target, next: &Target) -> bool {
    let (one, next) = (&one.number, &next.number);
    // What is before the last figure or letter is the same, and that counts one more.
    let cut = |text: &str| {
        let digits = text.chars().rev().take_while(char::is_ascii_digit).count();
        // All these are one byte long.
        let taken = if digits == 0 { usize::from(text.ends_with(|c: char| c.is_ascii_lowercase())) } else { digits };
        let (before, last) = text.split_at(text.len() - taken);
        let value = last.parse::<u32>().ok().or_else(|| last.chars().next().map(u32::from));
        (before.to_string(), value)
    };
    let ((before, last), (next_before, next_last)) = (cut(&one.text), cut(&next.text));
    if let (Some(last), Some(next_last)) = (last, next_last) {
        return before == next_before && next_last == last + 1;
    }
    one.kind == next.kind && next.count == one.count + 1 && !before.contains('.') && !next_before.contains('.')
}

/// What a reference prints in a sentence whose words are those of `layout`. `starts` says that the sentence starts
/// with it.
pub(crate) fn pieces<'t>(
    reference: &'t Reference,
    target_of: &TargetOf<'t>,
    layout: &ResolvedLayout,
    starts: bool,
) -> Vec<Piece> {
    if reference.form == ReferenceForm::Page {
        let page = |label: &String| vec![page_of(label)];
        return joined(reference.labels().map(page).collect(), layout);
    }
    let items: Vec<Item> = reference.labels().map(|label| Item::of(label, reference.form, target_of, layout)).collect();
    let mut said: Vec<Vec<Piece>> = Vec::new();
    let mut rest = items.as_slice();
    while let Some(first) = rest.first() {
        let count = 1 + rest.windows(2).take_while(|pair| pair[0].goes_with(&pair[1])).count();
        let (group, after) = rest.split_at(count);
        rest = after;
        let word = if count > 1 { first.word.1.as_ref().unwrap_or(&first.word.0) } else { &first.word.0 };
        let is_lower = first.lowers && !(starts && said.is_empty());
        let word = if is_lower { word.to_lowercase() } else { word.clone() };
        let joint = if layout.references.no_break { NO_BREAK } else { ' ' };
        let before = if word.is_empty() { word } else { format!("{word}{joint}") };
        said.push(numbered(group, &before, layout));
    }
    joined(said, layout)
}

/// The pieces of things under one word, with ranges for three that follow each other, or more.
fn numbered(group: &[Item], before: &str, layout: &ResolvedLayout) -> Vec<Piece> {
    let mut said: Vec<Vec<Piece>> = Vec::new();
    let mut at = 0;
    while at < group.len() {
        let before = if at == 0 { before } else { "" };
        let targets: Vec<&Target> = group[at..].iter().filter_map(|item| item.target).collect();
        let count = 1 + targets.windows(2).take_while(|pair| follows(pair[0], pair[1])).count();
        let mut one = vec![group[at].piece(before)];
        if count > 2 {
            one.push(Piece::Words(layout.words.sentence.range.clone()));
            one.push(group[at + count - 1].piece(""));
            at += count;
        } else {
            at += 1;
        }
        said.push(one);
    }
    let mut out = joined(said, layout);
    if let [only] = group {
        if only.page {
            // The number of the page stays with the words before it.
            out.push(Piece::Words(format!("{}{NO_BREAK}", layout.words.sentence.on_page.trim_end())));
            out.push(page_of(only.label));
        }
    }
    out
}

/// The page of a thing.
fn page_of(label: &str) -> Piece {
    Piece::Place { label: label.to_string(), before: String::new(), shown: Says::Page, after: String::new() }
}

/// A list as the language writes one: "1, 2 and 4".
fn joined(said: Vec<Vec<Piece>>, layout: &ResolvedLayout) -> Vec<Piece> {
    let count = said.len();
    let mut out = Vec::new();
    for (rank, pieces) in said.into_iter().enumerate() {
        if rank > 0 {
            let last = rank + 1 == count;
            out.push(Piece::Words(if last { format!(" {} ", layout.words.and) } else { String::from(", ") }));
        }
        out.extend(pieces);
    }
    out
}

/// What the pieces print, as plain words. `page` gives the page of a label.
pub fn in_words(pieces: &[Piece], labels: &HashMap<String, Target>, page: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    for piece in pieces {
        match piece {
            Piece::Words(words) => out.push_str(words),
            Piece::Place { label, before, shown, after } => {
                out.push_str(before);
                out.push_str(&match (labels.get(label), shown) {
                    (_, Says::Page) => page(label),
                    (Some(target), Says::Number) => target.number.text.clone(),
                    (Some(target), Says::Title) => target.title.clone(),
                    (None, _) => format!("[{label}?]"),
                });
                out.push_str(after);
            }
        }
    }
    out
}

/// A text in `language` with some of its references as the words they print, in its notes too: those for which `away`
/// is true, whose targets are not where the text goes. `None` when it has none.
pub fn references_in_words(
    text: &Text,
    language: &str,
    labels: &HashMap<String, Target>,
    layout: &ResolvedLayout,
    away: &dyn Fn(&Reference) -> bool,
) -> Option<Text> {
    let said = InSentence::of(text, language, &|label| labels.get(label), layout);
    let (mut inlines, mut changed, mut at) = (Vec::new(), false, 0);
    for inline in text.inlines() {
        let mut new = inline.clone();
        match &mut new.kind {
            InlineKind::Reference(reference) if away(reference) => {
                changed = true;
                let words = in_words(said.pieces(at), labels, |_| String::from("?"));
                new.kind = InlineKind::Run(Run { text: words, style: CharStyle::default() });
            }
            InlineKind::Run(run) => run.text = said.letters(&run.text, at, "").into_owned(),
            InlineKind::Note(note) => {
                if let Some(content) = references_in_words(&note.content, language, labels, layout, away) {
                    changed = true;
                    note.content = content;
                }
            }
            _ => {}
        }
        at += inline.len();
        inlines.push(new);
    }
    changed.then(|| Text::from_inlines(inlines))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const BLOCKS: &str = "# Théorie {#sec:a}\n\n$$ x $$ {#eq:a}\n\n$$ y $$ {#eq:b}\n\n![A.](a.png){#fig:a}\n\n\
        ![B.](a.png){#fig:b}\n\n![C.](a.png){#fig:c}\n\n![D.](a.png){#fig:d}\n\n\
        ::: {.lemma #th:a}\nX.\n:::\n\n# Préface {#sec:p .unnumbered}\n";

    /// What a reference written in this way prints, inside a sentence.
    fn printed(markup: &str, options: &str, language: &str) -> String {
        let source = format!("+++\nlanguage = \"{language}\"\n{options}\n+++\n\n{BLOCKS}\nx {markup}\n");
        let document = crate::format::read(&source, &BTreeSet::new()).expect("a document");
        let layout = decker_layout::resolve(&document.layout, language);
        let numbers = crate::numbers(&document, &layout);
        let last = document.blocks().last().expect("the sentence");
        let text = last.kind.text(&crate::Part::Body).expect("a text");
        let found = crate::InSentence::of(text, language, &|label| numbers.labels.get(label), &layout);
        in_words(found.pieces(2), &numbers.labels, |_| String::from("7")).replace(NO_BREAK, "_")
    }

    #[test]
    fn each_form_says_what_it_is_called_after() {
        let said = |markup: &str| printed(markup, "", "en");
        assert_eq!(said("@fig:a"), "Figure_1");
        assert_eq!(said("[@eq:a]{.short}"), "Eq._(1)");
        assert_eq!(said("[@eq:a]{.parens}"), "(1)");
        assert_eq!(said("-@eq:a"), "1");
        assert_eq!(said("[@sec:a]{.title}"), "Théorie");
        assert_eq!(said("[@fig:a]{.title}"), "Figure_1");
        assert_eq!(said("[@fig:a]{.page}"), "7");
        assert_eq!(said("[@fig:a]{.with-page}"), "Figure_1 on page_7");
        // A heading without a number has only its title.
        assert_eq!(said("@sec:p"), "Préface");
        assert_eq!(said("@fig:none"), "[fig:none?]");
    }

    #[test]
    fn several_things_are_a_list_or_a_range() {
        assert_eq!(printed("[@fig:a; @fig:b]", "", "en"), "Figures_1 and 2");
        assert_eq!(printed("[@fig:a; @fig:b; @fig:c]", "", "en"), "Figures_1–3");
        assert_eq!(printed("[@fig:a; @fig:b; @fig:c]", "", "fr"), "figures_1_à_3");
        assert_eq!(printed("[@fig:a; @fig:b; @fig:d; @eq:a]", "", "en"), "Figures_1, 2 and 4 and Equation_(1)");
        assert_eq!(printed("[@eq:a; @eq:b]{.short}", "", "en"), "Eqs._(1) and (2)");
        assert_eq!(printed("[-@fig:a; -@fig:b]", "", "en"), "1 and 2");
        assert_eq!(printed("[@fig:a; @fig:b]{.with-page}", "", "en"), "Figure_1 on page_7 and Figure_2 on page_7");
        // A word of one's own is repeated, unless the layout gives its plural.
        let own = "[layout.captions.kinds.figure]\nname = \"Plate\"";
        assert_eq!(printed("[@fig:a; @fig:b]", own, "en"), "Plate_1 and Plate_2");
    }

    #[test]
    fn the_layout_says_the_form_of_each_kind() {
        let options = "[layout.references]\nform = \"short\"\npage = \"yes\"\n\n[layout.references.kinds.equation]\n\
            form = \"parens\"\npage = \"no\"\n\n[layout.references.kinds.section]\nform = \"title\"";
        assert_eq!(printed("@fig:a", options, "fr"), "fig._1 à la page_7");
        assert_eq!(printed("@eq:a", options, "fr"), "(1)");
        assert_eq!(printed("@sec:a", options, "fr"), "Théorie à la page_7");
        // A reference that asks for a form has that one alone.
        assert_eq!(printed("[@fig:a]{.word}", options, "fr"), "figure_1");
        let capitals = "[layout.references]\ncapitals = \"always\"\nno_break = false";
        assert_eq!(printed("@th:a", capitals, "fr"), "Lemme 1");
        let small = "[layout.references]\ncapitals = \"sentence-start\"";
        assert_eq!(printed("@fig:a", small, "en"), "figure_1");
    }
}
