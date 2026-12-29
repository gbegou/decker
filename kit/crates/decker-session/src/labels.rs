//! The labels of a document as the list after `@` offers them, and blocks in a few words.
//!
//! A cross-reference names what it refers to by a label. A person who writes "see @fig" thinks
//! of the figure, of its number or of a word of its caption, so each is found by any of
//! them. What has no label is offered too, with the one it would get (`label_names.rs`), and
//! gets it when it is chosen (`OpenDocument`, `complete`).

use std::collections::HashMap;

use decker_doc::{folded, Block, BlockKind, Document, Part};
use decker_science::{complete::has_words, Candidate};

use crate::companions::Companions;
use crate::label_names::suggested;
use crate::others::Others;

/// Something of the document that can be referred to.
struct Referable {
    /// Its label, and what to show beside it: "Equation 2: E = m c^2".
    candidate: Candidate,
    /// The number it prints, "2" or "3.1"; empty when it has none yet.
    number: String,
    /// All its words, without accents and capitals: `detail` has only the first.
    words: String,
}

/// What can be referred to, among which the list after `@` chooses.
pub(crate) struct Referables {
    /// What has a label.
    labeled: Vec<Referable>,
    /// What has none, each with the one it would get.
    unlabeled: Vec<Referable>,
}

/// What fits the letters typed after `@`, best first.
pub(crate) struct Fitting {
    /// Found by its number or its label.
    pub(crate) by_name: Vec<Candidate>,
    /// Found by a word of its caption, its title or its formula only.
    pub(crate) by_words: Vec<Candidate>,
}

impl Referables {
    /// Those of a document, and what has a label in the chapters around one that is open alone.
    pub(crate) fn of(document: &Document, others: Others<'_>, companions: &Companions) -> Referables {
        let layout = decker_layout::resolve(&document.layout, &document.meta.language);
        let printed = others.numbers(document, &layout);
        let numbers_of: HashMap<&str, &str> =
            printed.labels.iter().map(|(label, target)| (label.as_str(), target.number.text.as_str())).collect();
        let one = |label: &str, number: &str, detail: String, words: &str| Referable {
            words: folded(&format!("{detail} {words}")),
            candidate: Candidate { insert: label.to_string(), label: label.to_string(), detail },
            number: number.to_string(),
        };
        let chapters = layout.headings.chapters;
        let names = suggested(document, others, companions);
        let (mut labeled, mut unlabeled) = (Vec::new(), Vec::new());
        for block in others.with(document).filter(|block| !block.is_struck()) {
            let number = printed.blocks.get(&block.id).map_or("", |number| number.text.as_str());
            if let Some(label) = &block.attrs.label {
                // Something that prints no number (a proof) is not offered: a reference to it
                // would be printed as missing.
                if printed.labels.contains_key(label) {
                    labeled.push(one(label, number, described(block, number, chapters), &words_of(block)));
                }
            } else if let Some(label) = names.get(&block.id) {
                unlabeled.push(one(label, number, described(block, number, chapters), &words_of(block)));
            }
            let BlockKind::Figure(figure) = &block.kind else { continue };
            for picture in &figure.pictures {
                let Some(label) = &picture.label else { continue };
                let Some(number) = numbers_of.get(label.as_str()) else { continue };
                let caption = picture.caption.to_plain();
                let words = first_words(&caption);
                let detail =
                    if words.is_empty() { described(block, number, chapters) } else { named("Figure", number, &words) };
                labeled.push(one(label, number, detail, &caption));
            }
        }
        Referables { labeled, unlabeled }
    }

    /// What has a label and fits what is typed, `limit` at most of each sort.
    pub(crate) fn labeled(&self, typed: &str, limit: usize) -> Fitting {
        fitting(&self.labeled, typed, limit)
    }

    /// What has no label and fits what is typed, by the one it would get.
    pub(crate) fn unlabeled(&self, typed: &str, limit: usize) -> Fitting {
        fitting(&self.unlabeled, typed, limit)
    }
}

/// How well something fits what is typed, the best first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    /// Its number is what is typed.
    Number,
    /// Its number or its label starts so.
    Start,
    /// Its label has it further on.
    Inside,
    /// A word of what it says starts so.
    Word,
}

/// How a thing fits `typed`, already without accents and capitals; `None` when it does not.
fn fit(one: &Referable, typed: &str) -> Option<Fit> {
    let label = folded(&one.candidate.label);
    if !typed.is_empty() && one.number.to_lowercase() == typed {
        Some(Fit::Number)
    } else if label.starts_with(typed) || one.number.to_lowercase().starts_with(typed) {
        Some(Fit::Start)
    } else if label.contains(typed) {
        Some(Fit::Inside)
    } else {
        // `fig:tray` is a figure that says "tray", whatever its label.
        let words = match typed.split_once(':') {
            Some((kind, words)) if label.split_once(':').is_some_and(|(own, _)| own == kind) => words,
            _ => typed,
        };
        has_words(&one.words, words).then_some(Fit::Word)
    }
}

/// Those that fit `typed`, best first, then in the order of their labels.
fn fitting(among: &[Referable], typed: &str, limit: usize) -> Fitting {
    let typed = folded(typed);
    let mut found: Vec<(Fit, &Referable)> = among.iter().filter_map(|one| Some((fit(one, &typed)?, one))).collect();
    found.sort_by_key(|(fit, one)| (*fit, folded(&one.candidate.label)));
    // `partition` makes two lists of one, by what the function says of each.
    let (by_words, by_name): (Vec<_>, Vec<_>) = found.into_iter().partition(|(fit, _)| *fit == Fit::Word);
    let first =
        |list: Vec<(Fit, &Referable)>| list.into_iter().take(limit).map(|(_, one)| one.candidate.clone()).collect();
    Fitting { by_name: first(by_name), by_words: first(by_words) }
}

/// A block in a few words, to name it for a person: "Figure: A wave tank seen from…".
pub fn describe_block(block: &Block) -> String {
    described(block, "", false)
}

/// A block in a few words, with its number: "Figure 2: A wave tank seen from…". With `chapters`, a
/// heading of level 1 is called what its page and a reference to it call it.
fn described(block: &Block, number: &str, chapters: bool) -> String {
    let kind = match &block.kind {
        // The appendices have letters.
        BlockKind::Heading(heading) if chapters && heading.level == 1 => {
            if number.starts_with(char::is_alphabetic) {
                "Appendix"
            } else {
                "Chapter"
            }
        }
        BlockKind::Heading(_) => "Section",
        BlockKind::Figure(_) => "Figure",
        BlockKind::Table(_) => "Table",
        BlockKind::Equation(_) => "Equation",
        BlockKind::Code(_) => "Listing",
        BlockKind::Theorem(theorem) => &capitalized(&theorem.kind),
        BlockKind::Paragraph(_) => "Paragraph",
        BlockKind::ListItem(_) => "List item",
        BlockKind::Quote(_) => "Quotation",
        _ => "Block",
    };
    named(kind, number, &first_words(&words_of(block)))
}

/// What a block says: an equation is told apart by its formula; anything else by its caption, or its
/// text when it has no caption.
fn words_of(block: &Block) -> String {
    match &block.kind {
        BlockKind::Equation(equation) => equation.source.clone(),
        BlockKind::Theorem(theorem) if !theorem.name.is_empty() => theorem.name.clone(),
        kind => {
            let text = kind.text(&Part::Caption).or_else(|| kind.text(&Part::Body));
            text.map(decker_text::Text::to_plain).unwrap_or_default()
        }
    }
}

/// A thing by its kind, its number and its words, those that it has: "Figure 2: A tank".
fn named(kind: &str, number: &str, words: &str) -> String {
    let start = if number.is_empty() { kind.to_string() } else { format!("{kind} {number}") };
    if words.is_empty() {
        start
    } else {
        format!("{start}: {words}")
    }
}

/// A word with a capital: "Lemma". The kinds of theorems are kept in lower case.
fn capitalized(word: &str) -> String {
    let mut letters = word.chars();
    let first: String = letters.next().map(|letter| letter.to_uppercase().collect()).unwrap_or_default();
    first + letters.as_str()
}

/// The start of a text, cut at a few words, with "…" when something was cut.
fn first_words(text: &str) -> String {
    /// How many characters are shown at most.
    const MOST: usize = 48;
    // A formula or a citation is one odd character in the plain text: shown as "[…]".
    let text = text.trim().replace(decker_text::ATOM, "[…]");
    let text = text.as_str();
    if text.chars().count() <= MOST {
        return text.to_string();
    }
    let start: String = text.chars().take(MOST).collect();
    // Cut at the last space, so as not to end in the middle of a word.
    let cut = start.rfind(' ').unwrap_or(start.len());
    format!("{}…", start[..cut].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// What has a label and fits what is typed: by name, then by words.
    fn found(typed: &str) -> (Vec<String>, Vec<String>) {
        let text = "# Waves {#sec:waves}\n\n$$ a $$ {#eq:first}\n\n$$ E = m c^2 $$ {#eq:energy}\n\n\
                    ::: {#fig:two .subfigures}\n![A wave.](a.png){#fig:two-a}\n![](b.png){#fig:two-b}\n\nThe été tank.\n:::\n\n\
                    ::: {#thm:r .remark}\nX.\n:::\n\n::: {#thm:l .lemma name=\"Stokes\"}\nX.\n:::\n";
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let fitting = Referables::of(&document, Others::default(), &Companions::default()).labeled(typed, 10);
        let details =
            |list: Vec<Candidate>| list.into_iter().map(|one| format!("{} {}", one.label, one.detail)).collect();
        (details(fitting.by_name), details(fitting.by_words))
    }

    #[test]
    fn long_texts_are_cut_at_a_word() {
        let cut = first_words("The quick brown fox jumps over the lazy dog and runs far away");
        assert_eq!(cut, "The quick brown fox jumps over the lazy dog and…");
    }

    #[test]
    fn a_thing_is_found_by_its_number_its_label_or_its_words() {
        assert_eq!(found("2").0, ["eq:energy Equation 2: E = m c^2"]);
        assert_eq!(found("ener").0, ["eq:energy Equation 2: E = m c^2"]);
        assert_eq!(found("ete").1[0], "fig:two Figure 1: The été tank.");
        assert_eq!(found("1b").0, ["fig:two-b Figure 1b: The été tank."]);
        assert_eq!(found("stokes").1, ["thm:l Lemma 1: Stokes"]);
    }

    #[test]
    fn a_figure_is_found_by_the_words_of_its_caption_after_its_kind_or_not() {
        for typed in ["tank", "fig:tank", "tank ete", "fig:ete-tank"] {
            assert_eq!(
                found(typed).1,
                ["fig:two Figure 1: The été tank.", "fig:two-b Figure 1b: The été tank."],
                "{typed}"
            );
        }
        assert!(found("tab:tank").1.is_empty() && found("tank wave").1.is_empty());
    }

    #[test]
    fn a_remark_is_not_offered_because_it_prints_no_number() {
        assert!(!found("").0.iter().any(|one| one.starts_with("thm:r")));
    }
}
