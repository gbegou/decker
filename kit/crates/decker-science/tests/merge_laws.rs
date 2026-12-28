//! What must hold whatever two people did to one bibliography, or to one file of notations: a value either wrote is
//! in the merged file or among the differences to choose from, and nothing changes where nobody did anything.

use std::collections::BTreeMap;

use decker_science::bib::{BibEntry, BibSource, KeyRule};
use decker_science::notations::NotationSource;
use proptest::prelude::*;

/// The things of a file: each has a name and a few fields. The key of an entry, or the name of a notation.
type Things = BTreeMap<String, BTreeMap<&'static str, String>>;

/// What one person does.
#[derive(Debug, Clone)]
enum Deed {
    /// Writes a field of a thing; adds the thing if it is not there.
    Write(&'static str, &'static str),
    /// Takes a field out.
    Cut(&'static str, &'static str),
    /// Takes a thing out.
    Drop(&'static str),
}

const NAMES: [&str; 5] = ["alpha", "beta", "gamma", "delta", "omega"];

/// A few deeds on the fields given.
fn deeds(fields: &'static [&'static str]) -> impl Strategy<Value = Vec<Deed>> {
    let (name, field) = (proptest::sample::select(&NAMES[..]), proptest::sample::select(fields));
    let one = prop_oneof![
        4 => (name.clone(), field.clone()).prop_map(|(name, field)| Deed::Write(name, field)),
        1 => (name.clone(), field).prop_map(|(name, field)| Deed::Cut(name, field)),
        1 => name.prop_map(Deed::Drop),
    ];
    proptest::collection::vec(one, 0..8)
}

/// What the things become. Each value written is one that nobody else has; the first field is never cut, since a thing
/// needs it.
fn done(mut things: Things, deeds: &[Deed], who: &str, fields: &[&'static str]) -> Things {
    for (rank, deed) in deeds.iter().enumerate() {
        let value = format!("{who}{rank}x");
        match deed {
            Deed::Write(name, field) => {
                let thing = things.entry((*name).to_string()).or_default();
                thing.entry(fields[0]).or_insert_with(|| value.clone());
                thing.insert(field, value);
            }
            Deed::Cut(name, field) if *field != fields[0] => {
                things.get_mut(*name).map(|thing| thing.remove(field));
            }
            Deed::Cut(..) => {}
            Deed::Drop(name) => {
                things.remove(*name);
            }
        }
    }
    things
}

/// The values of a copy that are not in the base: what its author wrote.
fn written(copy: &Things, base: &Things) -> Vec<String> {
    let old = |value: &String| base.values().any(|thing| thing.values().any(|one| one == value));
    copy.values().flat_map(|thing| thing.values()).filter(|value| !old(value)).cloned().collect()
}

const OF_AN_ENTRY: &[&str] = &["title", "year", "note"];
const OF_A_NOTATION: &[&str] = &["symbol", "description", "units"];

/// The bibliography that holds these things.
fn bibliography(things: &Things) -> String {
    let one = |(key, fields): (&String, &BTreeMap<&str, String>)| {
        let fields: Vec<String> = fields.iter().map(|(name, value)| format!("  {name} = {{{value}}}")).collect();
        format!("@article{{{key},\n{},\n}}\n", fields.join(",\n"))
    };
    things.iter().map(one).collect::<Vec<_>>().join("\n")
}

/// The notations that hold these things.
fn notations(things: &Things) -> String {
    let one = |(name, fields): (&String, &BTreeMap<&str, String>)| {
        let fields: String = fields.iter().map(|(name, value)| format!("{name} = \"{value}\"\n")).collect();
        format!("[notations.{name}]\n{fields}")
    };
    things.iter().map(one).collect::<Vec<_>>().join("\n")
}

/// Three copies: the one both started from, and those of the two people.
fn copies(fields: &'static [&'static str]) -> impl Strategy<Value = [Things; 3]> {
    (deeds(fields), deeds(fields), deeds(fields)).prop_map(|(start, ours, theirs)| {
        let base = done(Things::new(), &start, "base", fields);
        let (ours, theirs) = (done(base.clone(), &ours, "own", fields), done(base.clone(), &theirs, "their", fields));
        [base, ours, theirs]
    })
}

proptest! {
    #[test]
    fn no_field_of_an_entry_is_lost([base, ours, theirs] in copies(OF_AN_ENTRY)) {
        let read = |things: &Things| BibSource::parse(&bibliography(things));
        let mut merged = read(&ours);
        let told = merged.merge(&read(&base), &read(&theirs), &KeyRule::default());
        let text = merged.text();
        for value in written(&ours, &base) {
            prop_assert!(text.contains(&value), "ours, {value}, is gone from\n{text}");
        }
        for value in written(&theirs, &base) {
            let waits = told.differences.iter().any(|(_, theirs)| theirs.as_ref().is_some_and(|one| one.contains(&value)));
            prop_assert!(waits || text.contains(&value), "theirs, {value}, is gone from\n{text}\n{told:?}");
        }
    }

    #[test]
    fn entries_only_one_person_changed_are_as_that_person_left_them([base, _, theirs] in copies(OF_AN_ENTRY)) {
        let read = |things: &Things| BibSource::parse(&bibliography(things));
        let of = |source: &BibSource| source.entries().cloned().collect::<Vec<_>>();
        let sorted = |mut entries: Vec<BibEntry>| { entries.sort_by(|a, b| a.key.cmp(&b.key)); entries };
        let mut merged = read(&base);
        let told = merged.merge(&read(&base), &read(&theirs), &KeyRule::default());
        prop_assert!(told.differences.is_empty());
        prop_assert_eq!(sorted(of(&merged)), sorted(of(&read(&theirs))));
        let mut merged = read(&theirs);
        merged.merge(&read(&base), &read(&base), &KeyRule::default());
        prop_assert_eq!(merged.text(), bibliography(&theirs));
    }

    #[test]
    fn no_field_of_a_notation_is_lost([base, ours, theirs] in copies(OF_A_NOTATION)) {
        let read = |things: &Things| NotationSource::parse(&notations(things));
        let mut merged = read(&ours);
        let told = merged.merge(&read(&base), &read(&theirs)).expect("the files can be read");
        prop_assert!(merged.set().is_ok(), "{}", merged.text());
        for value in written(&ours, &base) {
            prop_assert!(merged.text().contains(&value), "ours, {value}, is gone from\n{}", merged.text());
        }
        for value in written(&theirs, &base) {
            let waits = told.iter().any(|(_, theirs)| theirs.as_ref().is_some_and(|one| one.contains(&value)));
            prop_assert!(waits || merged.text().contains(&value), "theirs, {value}, is gone from\n{}\n{told:?}", merged.text());
        }
    }

    #[test]
    fn notations_only_we_changed_stay_to_the_letter([base, ours, _] in copies(OF_A_NOTATION)) {
        let read = |things: &Things| NotationSource::parse(&notations(things));
        let mut merged = read(&ours);
        prop_assert!(merged.merge(&read(&base), &read(&base)).expect("read").is_empty());
        prop_assert_eq!(merged.text(), notations(&ours));
    }
}
