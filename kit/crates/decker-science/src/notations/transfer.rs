//! Moving entries between two notation files: a document's and a person's library file.
//!
//! The same move serves both ways. "Insert" and "Update from library" take entries from the
//! library file into the document's; "Send to library" takes them from the document's into
//! the library file. An entry never travels alone: the entries and styles it refers to
//! (`@{name}`, `style`) and the groups it is in come with it, unless the target has them.
//!
//! Two files may not agree on their languages. A text written once for every language (a
//! symbol, units) follows the default language of the target; a text of a language the
//! target does not list adds that language to the target; a needed text (a symbol, the
//! forms of an acronym) the target's default language lacks is taken from the source's
//! default one. When nothing of that is needed, the entry is copied as it was written,
//! comments included.

use std::collections::HashSet;

use super::model::{Acronym, Entry, Group, Notation, NotationSet, Style, Translated};
use super::references::Item;
use super::source::{NotationSource, Verbatim};
use super::NotationError;

/// What is done with an entry the target has already, with other content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clash {
    /// The target's entry stays; the clash is reported.
    Keep,
    /// The source's entry takes the place of the target's.
    Take,
}

/// What a move did, as names.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Adopted {
    /// The entries and styles that were new to the target.
    pub added: Vec<String>,
    /// The entries and styles of the target that were replaced.
    pub replaced: Vec<String>,
    /// The entries and styles the target has with other content, left as they were.
    pub clashes: Vec<String>,
    /// The groups that were new to the target.
    pub groups: Vec<String>,
}

/// What a set of names brings with it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Closure {
    /// The names themselves and everything they refer to, each once, in file order:
    /// styles, notations, acronyms.
    pub entries: Vec<String>,
    /// The keys of the groups those are in, with their parents, parents first.
    pub groups: Vec<String>,
}

/// A text adapted to the target: see the module documentation. `neutral` says the text is
/// the same in every language when written once (a symbol), `needed` that the target's
/// default language must have one.
fn adapt(text: &Translated, from: &NotationSet, to: &NotationSet, neutral: bool, needed: bool) -> Translated {
    let (source, target) = (from.default_language(), to.default_language());
    if neutral {
        if let [(language, only)] = text.0.as_slice() {
            if language == source {
                return Translated::single(target, only.clone());
            }
        }
    }
    let mut out = text.clone();
    if needed && out.exact(target).is_none() {
        if let Some(found) = text.exact(source) {
            out.0.insert(0, (target.to_string(), found.clone()));
        }
    }
    out
}

/// A group of the source as the target keeps it.
fn adapt_group(group: &Group, from: &NotationSet, to: &NotationSet) -> Group {
    Group { key: group.key.clone(), title: adapt(&group.title, from, to, false, false) }
}

impl NotationSet {
    /// Whether a style, notation or acronym is called `name`.
    pub fn has(&self, name: &str) -> bool {
        self.item(name).is_some()
    }

    /// The style, notation or acronym called `name`, as an [`Entry`].
    pub fn entry(&self, name: &str) -> Option<Entry> {
        self.item(name).map(|item| match item {
            Item::Style(style) => Entry::Style(style.clone()),
            Item::Notation(notation) => Entry::Notation(notation.clone()),
            Item::Acronym(acronym) => Entry::Acronym(acronym.clone()),
        })
    }

    /// What `names` need: themselves, what they refer to (and what that refers to), and
    /// the groups of all of those.
    ///
    /// # Errors
    ///
    /// [`NotationError::NoEntry`] for a name the set does not have.
    pub fn closure(&self, names: &[String]) -> Result<Closure, NotationError> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut pending: Vec<String> = names.to_vec();
        while let Some(name) = pending.pop() {
            let Some(item) = self.item(&name) else { return Err(NotationError::NoEntry(name)) };
            if seen.insert(name) {
                pending.extend(item.references());
            }
        }
        let entries: Vec<String> =
            self.items().iter().map(|item| item.name().to_string()).filter(|name| seen.contains(name)).collect();
        let mut keys: HashSet<String> = HashSet::new();
        for name in &entries {
            let group = match self.item(name) {
                Some(Item::Notation(notation)) => notation.group.clone(),
                Some(Item::Acronym(acronym)) => acronym.group.clone(),
                _ => String::new(),
            };
            // The group and each of its parents: `a.b.c` brings `a`, `a.b` and `a.b.c`.
            let mut key = String::new();
            for level in group.split('.').filter(|level| !level.is_empty()) {
                key = if key.is_empty() { level.to_string() } else { format!("{key}.{level}") };
                keys.insert(key.clone());
            }
        }
        let groups = self.groups.iter().map(|group| group.key.clone()).filter(|key| keys.contains(key)).collect();
        Ok(Closure { entries, groups })
    }

    /// The entry `entry` of `self`, written as `to` keeps its texts.
    pub fn adapted(&self, entry: &Entry, to: &NotationSet) -> Entry {
        match entry {
            Entry::Style(style) => {
                Entry::Style(Style { description: adapt(&style.description, self, to, false, false), ..style.clone() })
            }
            Entry::Notation(notation) => Entry::Notation(Notation {
                symbol: adapt(&notation.symbol, self, to, true, true),
                units: adapt(&notation.units, self, to, true, false),
                description: adapt(&notation.description, self, to, false, false),
                ..notation.clone()
            }),
            Entry::Acronym(acronym) => Entry::Acronym(Acronym {
                short: adapt(&acronym.short, self, to, false, true),
                long: adapt(&acronym.long, self, to, false, true),
                description: adapt(&acronym.description, self, to, false, false),
                ..acronym.clone()
            }),
        }
    }

    /// Whether the entry `name` of this set is not the same as the one of that name in
    /// `library` (written as this set keeps its texts); `false` when the library has none.
    pub fn differs_from(&self, name: &str, library: &NotationSet) -> bool {
        match (self.entry(name), library.entry(name)) {
            (Some(mine), Some(theirs)) => mine != library.adapted(&theirs, self),
            _ => false,
        }
    }

    /// The notations and acronyms that nothing needs: those not in `used`, and not referred
    /// to (through any number of steps) by one that is. Styles are never listed.
    pub fn unneeded(&self, used: &HashSet<String>) -> Vec<String> {
        let mut keep: HashSet<String> = HashSet::new();
        let mut pending: Vec<String> = used.iter().cloned().collect();
        while let Some(name) = pending.pop() {
            if let Some(item) = self.item(&name) {
                if keep.insert(name) {
                    pending.extend(item.references());
                }
            }
        }
        let names = self.notations.iter().map(|n| &n.name).chain(self.acronyms.iter().map(|a| &a.name));
        names.filter(|name| !keep.contains(*name)).cloned().collect()
    }
}

/// The table of the file an entry is written in.
fn table_of(entry: &Entry) -> &'static str {
    match entry {
        Entry::Style(_) => "styles",
        Entry::Notation(_) => "notations",
        Entry::Acronym(acronym) if acronym.abbreviation => "abbreviations",
        Entry::Acronym(_) => "acronyms",
    }
}

impl NotationSource {
    /// Copies the entries `names` of `from`, with what they refer to and their groups, into
    /// this file. What the file has the same is left; what it has with other content is
    /// replaced when the policy says [`Clash::Take`] (`named` for the names asked for,
    /// `needed` for what they bring along) and else reported and left. The file is one
    /// valid set after it, or unchanged.
    ///
    /// # Errors
    ///
    /// [`NotationError::NoEntry`] when `from` lacks a name, the errors of reading either
    /// file, and [`NotationError::Invalid`] when the result would have problems.
    pub fn adopt(
        &mut self,
        from: &NotationSource,
        names: &[String],
        named: Clash,
        needed: Clash,
    ) -> Result<Adopted, NotationError> {
        let (mine, theirs) = (self.set()?, from.set()?);
        let closure = theirs.closure(names)?;
        let mut next = mine.clone();
        let mut done = Adopted::default();
        let mut kept = Verbatim::default();
        let found = from.verbatim();
        for name in &closure.entries {
            let Some(entry) = theirs.entry(name) else { continue };
            let adapted = theirs.adapted(&entry, &next);
            let policy = if names.contains(name) { named } else { needed };
            match mine.entry(name) {
                Some(old) if old == adapted => continue,
                Some(_) if policy == Clash::Keep => {
                    done.clashes.push(name.clone());
                    continue;
                }
                Some(_) => done.replaced.push(name.clone()),
                None => done.added.push(name.clone()),
            }
            for language in languages_of(&adapted) {
                if !next.languages.contains(&language) {
                    next.languages.push(language);
                }
            }
            next.place_entry(name, adapted.clone());
            let place = (table_of(&entry).to_string(), name.clone());
            if adapted == entry {
                if let Some(text) = found.get(&place) {
                    kept.insert(place, text.clone());
                }
            }
        }
        done.groups = bring_groups(&theirs, &mut next, &closure.groups);
        let problems = next.problems();
        if !problems.is_empty() {
            return Err(NotationError::Invalid(problems));
        }
        if next != mine {
            self.change_with(
                |set| {
                    *set = next;
                    Ok(())
                },
                None,
                &kept,
            )?;
        }
        Ok(done)
    }

    /// Copies the groups `keys` of `from`, with their parents, into this file when it lacks
    /// them. Returns the keys copied.
    ///
    /// # Errors
    ///
    /// The errors of reading either file.
    pub fn adopt_groups(&mut self, from: &NotationSource, keys: &[String]) -> Result<Vec<String>, NotationError> {
        let (mine, theirs) = (self.set()?, from.set()?);
        let mut wanted: Vec<String> = Vec::new();
        for key in keys {
            let mut part = String::new();
            for level in key.split('.').filter(|level| !level.is_empty()) {
                part = if part.is_empty() { level.to_string() } else { format!("{part}.{level}") };
                wanted.push(part.clone());
            }
        }
        let mut next = mine.clone();
        let brought = bring_groups(&theirs, &mut next, &wanted);
        if next != mine {
            self.change_with(
                |set| {
                    *set = next;
                    Ok(())
                },
                None,
                &Verbatim::new(),
            )?;
        }
        Ok(brought)
    }

    /// Removes the notations and acronyms of the file that nothing needs: those not in
    /// `used`, and not referred to by one that is (see [`NotationSet::unneeded`]). Returns
    /// the names removed. Styles and groups stay.
    ///
    /// # Errors
    ///
    /// The errors of reading the file.
    pub fn keep_only(&mut self, used: &HashSet<String>) -> Result<Vec<String>, NotationError> {
        let gone = self.set()?.unneeded(used);
        if gone.is_empty() {
            return Ok(gone);
        }
        let names: HashSet<&String> = gone.iter().collect();
        self.change_with(
            |set| {
                set.notations.retain(|n| !names.contains(&n.name));
                set.acronyms.retain(|a| !names.contains(&a.name));
                Ok(())
            },
            None,
            &Verbatim::default(),
        )?;
        Ok(gone)
    }
}

/// Copies the groups `keys` of `theirs` that `next` lacks into `next`, adding the languages
/// of their titles; returns the keys copied.
fn bring_groups(theirs: &NotationSet, next: &mut NotationSet, keys: &[String]) -> Vec<String> {
    let mut brought = Vec::new();
    for key in keys {
        if next.groups.iter().any(|group| &group.key == key) {
            continue;
        }
        if let Some(group) = theirs.groups.iter().find(|group| &group.key == key) {
            let adapted = adapt_group(group, theirs, next);
            for (language, _) in &adapted.title.0 {
                if !next.languages.contains(language) {
                    next.languages.push(language.clone());
                }
            }
            next.groups.push(adapted);
            brought.push(key.clone());
        }
    }
    next.groups.sort_by_key(|group| group.key.matches('.').count());
    brought
}

/// The languages an entry has texts in.
fn languages_of(entry: &Entry) -> Vec<String> {
    let fields: Vec<&Translated> = match entry {
        Entry::Style(style) => vec![&style.description],
        Entry::Notation(n) => vec![&n.symbol, &n.units, &n.description],
        Entry::Acronym(a) => vec![&a.short, &a.long, &a.description],
    };
    fields.into_iter().flat_map(|text| text.0.iter().map(|(language, _)| language.clone())).collect()
}

#[cfg(test)]
mod tests {
    //! Entries move between files with what they need, as written, and clashes are told.

    use super::*;

    /// A library file: a style, a group tree, two notations that depend on others, an acronym.
    const LIBRARY: &str = "languages = ['en', 'fr']\n\n[styles.vect]\ntemplate = 'bold(#1)'\n\n\
[groups.flow]\ntitle = { en = 'Flow', fr = 'Écoulement' }\n\n[groups.flow.wall]\ntitle = 'Wall'\n\n\
# the thickness, as the library has it\n[notations.thickness]\ngroup = 'flow.wall'\nstyle = 'vect'\nsymbol = 'delta'\n\n\
[notations.reynolds]\nsymbol = 'R_(@{thickness})'\ndescription = { en = 'Reynolds', fr = 'Reynolds (fr)' }\n\n\
[notations.mach]\nsymbol = { en = 'Ma', fr = 'M' }\n\n[acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n";

    /// The names of a set's notations.
    fn names(source: &NotationSource) -> Vec<String> {
        source.set().unwrap().notations.into_iter().map(|n| n.name).collect()
    }

    #[test]
    fn an_entry_comes_with_its_dependencies_groups_and_comments() {
        let library = NotationSource::parse(LIBRARY);
        let mut document =
            NotationSource::parse("languages = ['en', 'fr']\n\n# mine\n[notations.depth]\nsymbol = 'h'\n");
        let done = document.adopt(&library, &["reynolds".to_string()], Clash::Keep, Clash::Keep).unwrap();
        assert_eq!(done.added, ["vect", "thickness", "reynolds"]);
        assert_eq!(done.groups, ["flow", "flow.wall"]);
        let text = document.text();
        assert!(text.starts_with("languages = ['en', 'fr']\n\n# mine\n[notations.depth]"), "{text}");
        assert!(text.contains("# the thickness, as the library has it\n[notations.thickness]"), "{text}");
        assert!(text.contains("symbol = 'R_(@{thickness})'"), "as written: {text}");
        assert_eq!(names(&document), ["depth", "thickness", "reynolds"]);
        // Again: nothing is new, nothing changes.
        let before = document.text().to_string();
        assert_eq!(
            document.adopt(&library, &["reynolds".to_string()], Clash::Keep, Clash::Keep).unwrap(),
            Adopted::default()
        );
        assert_eq!(document.text(), before);
    }

    #[test]
    fn a_clash_is_told_and_left_or_taken() {
        let library = NotationSource::parse(LIBRARY);
        let mine = "[notations.mach]\nsymbol = 'M'\n";
        let mut document = NotationSource::parse(mine);
        let done = document.adopt(&library, &["mach".to_string()], Clash::Keep, Clash::Keep).unwrap();
        assert_eq!(done.clashes, ["mach"]);
        assert_eq!(document.text(), mine);
        let done = document.adopt(&library, &["mach".to_string()], Clash::Take, Clash::Keep).unwrap();
        assert_eq!(done.replaced, ["mach"]);
        // The library has two languages, the document one: the file now has both.
        let set = document.set().unwrap();
        assert_eq!(set.languages, ["en", "fr"]);
        assert_eq!(set.notations[0].symbol.0.len(), 2);
    }

    #[test]
    fn a_text_for_every_language_follows_the_default_of_the_target() {
        let library = NotationSource::parse(
            "languages = ['fr', 'en']\n[notations.speed]\nsymbol = 'u'\ndescription = { fr = 'Vitesse' }\n",
        );
        let mut document = NotationSource::parse("languages = ['en']\n");
        document.adopt(&library, &["speed".to_string()], Clash::Keep, Clash::Keep).unwrap();
        let set = document.set().unwrap();
        assert_eq!(set.notations[0].symbol.0[0].0, "en", "the symbol is for the document's default language");
        assert_eq!(set.languages, ["en", "fr"], "the French description adds French");
        assert!(set.notations[0].description.exact("fr").is_some());
    }

    #[test]
    fn only_what_nothing_needs_is_dropped() {
        let mut document = NotationSource::parse(LIBRARY);
        let used: HashSet<String> = ["reynolds".to_string()].into();
        let gone = document.keep_only(&used).unwrap();
        assert_eq!(gone, ["mach", "cfd"]);
        assert_eq!(names(&document), ["thickness", "reynolds"], "thickness is needed by reynolds");
        assert!(document.text().contains("[styles.vect]"), "styles stay");
    }

    #[test]
    fn a_name_the_source_lacks_is_an_error() {
        let library = NotationSource::parse(LIBRARY);
        let mut document = NotationSource::parse("");
        assert!(document.adopt(&library, &["nothing".to_string()], Clash::Keep, Clash::Keep).is_err());
    }

    #[test]
    fn an_entry_differs_from_its_twin_when_its_content_does() {
        let library = NotationSource::parse(LIBRARY).set().unwrap();
        let mine = NotationSet::from_toml("languages = ['en', 'fr']\n[notations.mach]\nsymbol = { en = 'Ma', fr = 'M' }\n[notations.depth]\nsymbol = 'h'\n").unwrap();
        assert!(!mine.differs_from("mach", &library));
        assert!(!mine.differs_from("depth", &library), "no twin, no difference");
        let other = NotationSet::from_toml("[notations.mach]\nsymbol = 'x'\n").unwrap();
        assert!(other.differs_from("mach", &library));
    }
}
