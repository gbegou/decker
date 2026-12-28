//! The label decker would give to what has none: `kind:words`, without accents and without small words
//! ("the", "of"), two words at most, since it is read again and again in the text.
//!
//! Nothing is written in the document for it. It shows in gray in the field of the label,
//! and in the list after `@`; the block gets it when a cross-reference to it is made.
//!
//! | | Its words come from | |
//! |---|---|---|
//! | a section, a figure, a table, a listing, a theorem | the title, the caption, the name | `fig:wave-tank` |
//! | an equation whose left side is a notation | the name of the notation | `eq:energy` |
//! | an equation whose left side is one symbol | the symbol | `eq:E` |
//! | a figure without a caption | the name of its picture | `fig:map` |
//! | anything else | the label of the section it is in, or its title | `eq:method`, `eq:method-2` |
//!
//! A number alone would make a bad name: `eq:1` stays when the equation becomes the fourth. One is
//! added only when the name is taken.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use decker_doc::{slug, words_of_label, BlockId, BlockKind, Document, Figure, Part};
use decker_text::Text;

use crate::companions::Companions;
use crate::others::Others;

/// The words that tell nothing of a thing, in the languages decker is most used in, without accents.
const SMALL: [&str; 84] = [
    // English
    "a", "an", "the", "this", "its", "and", "or", "of", "in", "on", "at", "to", "for", "from", "by", "with", "as", "is",
    "are", "between", "against", // French
    "le", "la", "les", "l", "un", "une", "des", "du", "de", "d", "et", "ou", "dans", "sur", "par", "pour", "avec",
    "en", "au", "aux", "est", "entre", "selon", // German
    "der", "die", "das", "den", "dem", "ein", "eine", "einer", "und", "oder", "von", "vom", "im", "auf", "mit", "fur",
    "zu", "zur", "zum", "bei", "ist", // Spanish, Italian, Portuguese
    "el", "los", "las", "una", "y", "o", "del", "con", "por", "para", "il", "lo", "gli", "di", "da", "della", "e",
    "per", "os",
];

/// The words of a label in a document without sections, for what has no words of its own.
const NO_SECTION: &str = "main";

/// The labels decker would give, by block: for each block that prints a number and has no
/// label. The same each time they are asked for in the same document. None is one that `others`,
/// the chapters around one that is open alone, have.
pub(crate) fn suggested(document: &Document, others: Others<'_>, companions: &Companions) -> BTreeMap<BlockId, String> {
    let mut taken = names_taken(document, companions);
    taken.extend(others.labels());
    let mut section = String::from(NO_SECTION);
    let mut found = BTreeMap::new();
    for block in document.blocks() {
        if let (None, Some((prefix, words))) = (&block.attrs.label, prefix_and_words(&block.kind)) {
            let words = match &block.kind {
                BlockKind::Equation(equation) => of_formula(&equation.source, companions, &document.meta.language),
                BlockKind::Figure(figure) if words.trim().is_empty() => short(&name_of_picture(figure)),
                _ => short(&words),
            };
            let label = free_label(prefix, if words.is_empty() { &section } else { &words }, &taken);
            taken.insert(label.clone());
            found.insert(block.id, label);
        }
        if let BlockKind::Heading(heading) = &block.kind {
            // The words of the label of the section, when it has one: the person chose them.
            let own = block.attrs.label.as_deref().map(|label| label.split_once(':').map_or(label, |(_, words)| words));
            let words = own.map_or_else(|| short(&heading.text.to_plain()), str::to_string);
            section = if words.is_empty() { NO_SECTION.to_string() } else { words };
        }
    }
    found
}

/// The first two words of a text that say something, as they are written in a label: `wave-tank` for "The wave tank of
/// Brest". The first words as they are when all are small.
fn short(text: &str) -> String {
    /// More make a label long, and a caption is a sentence.
    const WORDS: usize = 2;
    let words = words_of_label(text);
    let telling: Vec<&str> = words.iter().map(String::as_str).filter(|word| !SMALL.contains(word)).collect();
    if telling.is_empty() {
        slug(text)
    } else {
        telling.into_iter().take(WORDS).collect::<Vec<_>>().join("-")
    }
}

/// The name of the file of the first picture of a figure, without its folder and its extension.
fn name_of_picture(figure: &Figure) -> String {
    let source = figure.pictures.first().map_or("", |picture| picture.source.as_str());
    Path::new(source).file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// The label decker would give to a panel of a figure: that of the figure and the letter of
/// the panel, `fig:tank-a`. `None` when there is no such panel.
pub(crate) fn suggested_for_panel(figure: &str, rank: usize) -> String {
    format!("{figure}-{}", decker_layout::Numeral::LowerLetter.write(rank + 1))
}

/// What is already written `@name`: the labels, the keys of the entries, the acronyms.
fn names_taken(document: &Document, companions: &Companions) -> BTreeSet<String> {
    let mut taken = document.labels();
    taken.extend(companions.acronyms());
    for bibliography in &companions.bibliography {
        taken.extend(bibliography.keys.iter().cloned());
    }
    taken
}

/// How the label of a block starts and the words it is made of; `None` for a block that prints
/// no number to refer to. A figure or a table prints one with its caption.
fn prefix_and_words(kind: &BlockKind) -> Option<(&'static str, String)> {
    let caption = || kind.text(&Part::Caption).map(Text::to_plain).unwrap_or_default();
    match kind {
        BlockKind::Heading(heading) if heading.numbered => Some(("sec", heading.text.to_plain())),
        BlockKind::Figure(_) => Some(("fig", caption())),
        BlockKind::Table(_) => Some(("tab", caption())),
        BlockKind::Code(_) => Some(("lst", caption())),
        BlockKind::Equation(equation) if equation.numbered => Some(("eq", String::new())),
        BlockKind::Theorem(theorem) if theorem.is_numbered() => Some(("thm", theorem.name.clone())),
        _ => None,
    }
}

/// The words for a formula that defines something: `E = m c^2` gives the name of the notation
/// `E` is the symbol of, or else `E`. Empty when its left side is more than a symbol.
fn of_formula(source: &str, companions: &Companions, language: &str) -> String {
    let Some((left, _)) = source.split_once('=') else { return String::new() };
    // `:=` defines too; `<=`, `>=` and `!=` do not.
    let left = left.trim_end_matches(':').replace('&', "");
    let left = left.trim();
    // `f(x, t)` is about `f`.
    let before = left.split_once('(').map_or(left, |(name, _)| name).trim_end();
    if let Some(notations) = &companions.notations {
        let fallback = notations.default_language();
        let named = |wanted: &str| {
            notations.notations.iter().find(|notation| {
                let symbol = notation.symbol.resolve(language, fallback).map(|symbol| symbol.typst.as_str());
                notation.name == wanted || symbol == Some(wanted)
            })
        };
        if let Some(notation) = named(left).or_else(|| named(before)) {
            return notation.name.replace('.', "-");
        }
    }
    // Before a bracket, a longer name is a function of Typst: `hat(x)` is not about `hat`.
    let one = before == left || before.chars().count() == 1;
    if one && is_symbol(before) {
        before.to_string()
    } else {
        String::new()
    }
}

/// Whether a part of a formula is one symbol, maybe with an index: `E`, `phi`, `E_k`.
fn is_symbol(source: &str) -> bool {
    let (symbol, index) = source.split_once('_').map_or((source, None), |(symbol, index)| (symbol, Some(index)));
    let plain = |part: &str| !part.is_empty() && part.chars().all(char::is_alphanumeric);
    symbol.starts_with(char::is_alphabetic) && plain(symbol) && index.is_none_or(plain)
}

/// A label that nothing has: `fig:tank`, else `fig:tank-2`.
fn free_label(prefix: &str, words: &str, taken: &BTreeSet<String>) -> String {
    let plain = format!("{prefix}:{words}");
    if !taken.contains(&plain) {
        return plain;
    }
    (2..).map(|number| format!("{plain}-{number}")).find(|label| !taken.contains(label)).unwrap_or(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::Folder;

    /// The labels suggested in a document, in its order, with these notations.
    fn labels(text: &str, notations: &str) -> Vec<String> {
        let place = tempfile::tempdir().expect("a folder to write in");
        std::fs::write(place.path().join("notations.toml"), notations).expect("written");
        let companions = Companions::of(&Folder::at(place.path()));
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let found = suggested(&document, Others::default(), &companions);
        document.blocks().iter().filter_map(|block| found.get(&block.id).cloned()).collect()
    }

    #[test]
    fn what_has_words_is_named_by_them_without_accents() {
        let text = "# The Wave Tank {#sec:the-wave-tank}\n\n# The wave tank\n\n## L'été à Brest\n\n\
                    ![A long tank seen from above.](t.png)\n\n::: {.lemma name=\"Œuvre\"}\nX.\n:::\n\nWords.\n";
        assert_eq!(labels(text, ""), ["sec:wave-tank", "sec:ete-brest", "fig:long-tank", "thm:oeuvre"]);
    }

    #[test]
    fn what_prints_no_number_has_no_label() {
        let text = "# One {.unnumbered}\n\n::: {.remark}\nX.\n:::\n\n::: {.proof}\nX.\n:::\n\n$$ a $$ {.unnumbered}\n";
        assert_eq!(labels(text, ""), [] as [&str; 0]);
    }

    #[test]
    fn an_equation_takes_the_notation_it_defines_its_symbol_or_its_section() {
        let notations =
            "[notations.energy]\nsymbol = 'E'\ndescription = 'Kinetic énergie'\n\n[notations.speed]\nsymbol = 'c'\n";
        let text =
            "$$ a $$\n\n# Method {#sec:how}\n\n$$ energy = m c^2 $$\n\n$$ E &= m c^2 $$\n\n$$ speed(x) := 2 $$\n\n\
                    $$ a <= b $$\n\n$$ b $$\n\n$$ E_k = 1 $$\n\n$$ f(x) = x $$\n\n$$ hat(x) = 2 $$\n\n# Results\n\n$$ c + d = 1 $$\n\n![](media/Map of Brest.png)\n";
        let expected = [
            "eq:main",
            "eq:energy",
            "eq:energy-2",
            "eq:speed",
            "eq:how",
            "eq:how-2",
            "eq:E_k",
            "eq:f",
            "eq:how-3",
            "sec:results",
            "eq:results",
            "fig:map-brest",
        ];
        assert_eq!(labels(text, notations), expected);
    }

    #[test]
    fn a_name_being_typed_in_a_heading_does_not_change_what_is_offered() {
        for typed in ["", " \\@", " \\@e", " \\@eq:m"] {
            let text = format!("# Method{typed}\n\n$$ x $$\n");
            assert_eq!(labels(&text, ""), ["sec:method", "eq:method"], "{typed}");
        }
    }
}
