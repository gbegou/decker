//! Properties: what holds for any notation set and any bibliography, checked on many
//! generated ones.
//!
//! `proptest` builds random values from a description of their shape (a "strategy"), runs
//! the test on each, and when one fails looks for the smallest value that still fails.

use decker_science::bib::{BibEntry, BibField, BibFile, BibSource};
use decker_science::notations::{namespace_of, Acronym, Group, Notation, NotationSet, Rendered, Style, Translated};
use proptest::prelude::*;

/// The names the generated entries take: more of them than a set has entries.
const NAMES: [&str; 8] = ["aa", "bb", "cc", "dd", "blq.re", "blq.thick", "jet.thick", "norm"];

/// The name of a notation every generated set has, so that texts can refer to it.
const BASE: &str = "base";

/// A piece of text as people write them in a notation file: letters, LaTeX backslashes,
/// both kinds of quotes, accents, a line break, and references to the notation [`BASE`].
fn text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        "[a-z]{1,6}",
        Just("\\delta".to_string()),
        Just("\"".to_string()),
        Just("'".to_string()),
        Just(" ".to_string()),
        Just("é".to_string()),
        Just("\n".to_string()),
        Just("#1".to_string()),
        Just(format!("@{{{BASE}}}")),
    ];
    prop::collection::vec(piece, 1..5).prop_map(|pieces| pieces.concat())
}

/// A text per format: the same in both, or one each.
fn rendered() -> impl Strategy<Value = Rendered> {
    prop_oneof![text().prop_map(Rendered::both), (text(), text()).prop_map(|(latex, typst)| Rendered { latex, typst })]
}

/// A text per language, in some of the languages the generated sets have: in none of
/// them only when `required` is false.
fn translated(required: bool) -> impl Strategy<Value = Translated> {
    let languages = prop::sample::subsequence(vec!["en", "fr", "de"], usize::from(required)..=3);
    languages.prop_flat_map(|languages| {
        let texts = prop::collection::vec(rendered(), languages.len());
        texts.prop_map(move |texts| Translated(languages.iter().map(|l| l.to_string()).zip(texts).collect()))
    })
}

/// A symbol: a text in the default language, English, and sometimes another in French,
/// so that "the same everywhere" and "differs per language" are both generated.
fn symbol() -> impl Strategy<Value = Translated> {
    (rendered(), prop::option::of(rendered())).prop_map(|(en, fr)| {
        let mut symbol = Translated::single("en", en);
        if let Some(fr) = fr {
            symbol.put("fr", fr);
        }
        symbol
    })
}

/// A text that is there or not.
fn optional(strategy: impl Strategy<Value = String>) -> impl Strategy<Value = String> {
    prop_oneof![Just(String::new()), strategy]
}

/// The keywords of an entry.
fn keywords() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec("[a-z]{1,4}", 0..3)
}

/// A group of an entry: none, or one of the groups every generated set has.
fn group() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["", "sym", "sym.greek", "acr"]).prop_map(str::to_string)
}

/// A notation without its name, which [`set`] gives.
fn notation() -> impl Strategy<Value = Notation> {
    (group(), 0u8..=9, optional(text()), keywords(), symbol(), translated(false), translated(false)).prop_map(
        |(group, arguments, sort, keywords, symbol, description, units)| Notation {
            name: String::new(),
            group,
            style: String::new(),
            arguments,
            sort,
            keywords,
            symbol,
            description,
            units,
            ..Notation::default()
        },
    )
}

/// An acronym or an abbreviation without its name.
fn acronym() -> impl Strategy<Value = Acronym> {
    (group(), optional(text()), keywords(), translated(true), translated(true), translated(false), any::<bool>())
        .prop_map(|(group, sort, keywords, short, long, description, abbreviation)| Acronym {
            name: String::new(),
            group,
            sort,
            keywords,
            short,
            long,
            description,
            abbreviation,
            ..Acronym::default()
        })
}

/// The groups every generated set has, with generated titles. They come in the order a
/// file gives them back: a group, then its subgroups, then the next group.
fn groups() -> impl Strategy<Value = Vec<Group>> {
    prop::collection::vec(translated(false), 3).prop_map(|titles| {
        let keys = ["sym", "sym.greek", "acr"];
        keys.iter().zip(titles).map(|(key, title)| Group { key: key.to_string(), title, ..Group::default() }).collect()
    })
}

/// A valid set of notations built from generated entries.
fn set() -> impl Strategy<Value = NotationSet> {
    let names = Just(NAMES.to_vec()).prop_shuffle();
    let styles = prop::collection::vec((rendered(), translated(false)), 0..2);
    let notations = prop::collection::vec(notation(), 0..4);
    let acronyms = prop::collection::vec(acronym(), 0..3);
    (names, styles, groups(), notations, acronyms).prop_map(|(names, styles, groups, notations, acronyms)| {
        // Each entry takes the next name of the shuffled list, so that no name comes twice.
        let mut names = names.into_iter().map(str::to_string);
        let mut name = move || names.next().unwrap_or_default();
        let base =
            Notation { name: BASE.into(), symbol: Translated::single("en", Rendered::both("b")), ..Default::default() };
        // Collected at once: a second closure calling `name` could not exist while this
        // one is still to run.
        let named: Vec<Notation> =
            notations.into_iter().map(|notation| Notation { name: name(), ..notation }).collect();
        NotationSet {
            languages: vec!["en".into(), "fr".into(), "de".into()],
            styles: styles
                .into_iter()
                .map(|(template, description)| Style { name: name(), template, description, ..Style::default() })
                .collect(),
            groups,
            notations: std::iter::once(base).chain(named).collect(),
            acronyms: acronyms.into_iter().map(|acronym| Acronym { name: name(), ..acronym }).collect(),
            ..NotationSet::default()
        }
    })
}

/// `items` with the entries of one prefix brought together, each after the last one of
/// its prefix: TOML reads `[notations.blq.re]` and `[notations.blq.thick]` as one table
/// `blq`, wherever in the file they are.
///
/// `name` gives the name of an item; it is a parameter so that the function serves for
/// styles, notations and acronyms alike.
fn prefixes_together<T>(items: Vec<T>, name: impl Fn(&T) -> &str) -> Vec<T> {
    let mut out: Vec<T> = vec![];
    for item in items {
        let after = namespace_of(name(&item))
            .and_then(|prefix| out.iter().rposition(|placed| namespace_of(name(placed)) == Some(prefix)));
        match after {
            Some(index) => out.insert(index + 1, item),
            None => out.push(item),
        }
    }
    out
}

/// What a set is after a trip through its file. The file does not keep everything: a
/// translation left empty is not written, acronyms are written before abbreviations, and
/// the entries of one prefix come back together.
fn as_the_file_keeps_it(mut set: NotationSet) -> NotationSet {
    let filled = |text: &mut Translated| text.0.retain(|(_, t)| !t.is_empty());
    set.styles.iter_mut().for_each(|style| filled(&mut style.description));
    set.groups.iter_mut().for_each(|group| filled(&mut group.title));
    for notation in &mut set.notations {
        filled(&mut notation.description);
        filled(&mut notation.symbol);
        filled(&mut notation.units);
    }
    for acronym in &mut set.acronyms {
        filled(&mut acronym.short);
        filled(&mut acronym.long);
        filled(&mut acronym.description);
    }
    set.styles = prefixes_together(set.styles, |style| &style.name);
    set.notations = prefixes_together(set.notations, |notation| &notation.name);
    // `partition` cuts a list in two by a condition, keeping the order in each half.
    let (abbreviations, acronyms): (Vec<Acronym>, Vec<Acronym>) =
        set.acronyms.into_iter().partition(|a| a.abbreviation);
    set.acronyms = prefixes_together(acronyms, |acronym| &acronym.name);
    set.acronyms.extend(prefixes_together(abbreviations, |acronym| &acronym.name));
    set
}

/// The value of a field of a bibliography entry: text with balanced braces, as the
/// writer needs to put braces around it.
fn field_value() -> impl Strategy<Value = String> {
    let piece = prop_oneof!["[A-Za-z0-9 ,.:'-]{1,8}", Just("{TeX}".to_string()), Just("é".to_string())];
    let pieces = prop::collection::vec(piece, 1..4).prop_map(|pieces| pieces.concat());
    pieces.prop_filter("a value left empty is not written", |value| !value.trim().is_empty())
}

/// A field: a braced text, or a number or macro kept as written.
fn field() -> impl Strategy<Value = BibField> {
    let braced = field_value().prop_map(|value| (value, false));
    let raw = "[a-z0-9]{1,6}".prop_map(|value| (value, true));
    ("[a-z]{2,8}", prop_oneof![braced, raw]).prop_map(|(name, (value, raw))| BibField { name, value, raw })
}

/// An entry, with any type but the three that are not entries.
fn entry() -> impl Strategy<Value = BibEntry> {
    let kind =
        "[a-z]{3,9}".prop_filter("not an entry", |kind| !["comment", "string", "preamble"].contains(&kind.as_str()));
    (kind, "[a-zA-Z0-9:_-]{1,10}", prop::collection::vec(field(), 0..5)).prop_map(|(kind, key, fields)| BibEntry {
        kind,
        key,
        fields,
    })
}

/// The entries of a bibliography, no two with one key.
fn bibliography() -> impl Strategy<Value = Vec<BibEntry>> {
    prop::collection::vec(entry(), 0..5).prop_map(|mut entries| {
        let mut seen = std::collections::HashSet::new();
        entries.retain(|entry| seen.insert(entry.key.clone()));
        entries
    })
}

// `proptest!` is a macro: it turns each `fn name(value in strategy)` into a test that
// runs its body on many generated values.
proptest! {
    #[test]
    fn a_set_written_to_its_file_and_read_back_is_the_same_set(set in set()) {
        let written = set.to_toml();
        // `map_err` and `?`: a file that is not read fails the test, with the error
        // and the file in its message.
        let read = NotationSet::from_toml(&written).map_err(|error| TestCaseError::fail(format!("{error}\n{written}")))?;
        prop_assert_eq!(&read, &as_the_file_keeps_it(set), "{}", written);
        // From then on, writing and reading change nothing.
        let again = NotationSet::from_toml(&read.to_toml()).map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(&again, &read);
        prop_assert_eq!(again.to_toml(), read.to_toml());
    }

    #[test]
    fn a_bibliography_written_and_read_back_is_the_same(entries in bibliography()) {
        let mut written = BibSource::parse("% mine\n");
        for entry in &entries {
            written.put(None, entry.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
        }
        let text = written.text();
        prop_assert!(text.starts_with("% mine\n"), "{}", text);
        let read: Vec<BibEntry> = BibFile::parse(&text).entries().cloned().collect();
        prop_assert_eq!(read, entries, "{}", text);
    }

    #[test]
    fn any_text_is_read_as_a_bibliography_without_stopping_the_program(text in "[@{}(),=\"# \n\\\\a-c0-9é%]{0,60}") {
        prop_assert_eq!(BibSource::parse(&text).text(), text.clone());
        // Listing what was read works on whatever it is.
        BibFile::parse(&text).entries().for_each(|entry| drop(entry.missing()));
        let _ = decker_science::bib::bib_keys(&text);
    }
}
