//! Changing a set of notations: entries, groups, languages.
//!
//! Every method here leaves the set valid, or changes nothing and says what is wrong: the
//! change is made on a copy, the copy is checked ([`NotationSet::problems`]), and only a
//! valid copy takes the place of the set.

use super::dimensionless::upright;
use super::model::{Entry, Group, NotationSet, Translated};
use super::NotationError;

/// Whether `key` can be the key of a group: levels made of letters, digits, `-` and `_`,
/// with dots between them. No level may be called `title`, which in the file is the key
/// of a group's title.
fn usable_group_key(key: &str) -> bool {
    let usable_level = |level: &str| {
        !level.is_empty()
            && level != "title"
            && level.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    !key.is_empty() && key.split('.').all(usable_level)
}

/// Puts `item` at place `at` of `list`, or at its end without a place.
///
/// `<T>` makes the function "generic": it is written once for a list of any type `T`, and
/// used below for styles, notations and acronyms.
fn place<T>(list: &mut Vec<T>, at: Option<usize>, item: T) {
    match at.and_then(|index| list.get_mut(index)) {
        Some(slot) => *slot = item,
        None => list.push(item),
    }
}

impl NotationSet {
    /// Runs `edit` on a copy, kept when the result is valid.
    ///
    /// `impl FnOnce(…)` is "a closure that is called once": each public method below
    /// passes its change as one.
    fn edited(
        &mut self,
        edit: impl FnOnce(&mut NotationSet) -> Result<(), NotationError>,
    ) -> Result<(), NotationError> {
        let mut next = self.clone();
        edit(&mut next)?;
        let problems = next.problems();
        if !problems.is_empty() {
            return Err(NotationError::Invalid(problems));
        }
        *self = next;
        Ok(())
    }

    /// Renames `old` everywhere it is referred to: in `@{old}`, and as the style of a
    /// notation.
    fn rename_references(&mut self, old: &str, new: &str) {
        for style in &mut self.styles {
            style.template.rename(old, new);
            style.description.rename(old, new);
        }
        for notation in &mut self.notations {
            if notation.style == old {
                notation.style = new.to_string();
            }
            notation.symbol.rename(old, new);
            notation.units.rename(old, new);
            notation.description.rename(old, new);
        }
        for acronym in &mut self.acronyms {
            for text in [&mut acronym.short, &mut acronym.long, &mut acronym.description] {
                text.rename(old, new);
            }
        }
    }

    /// Adds `entry`, or replaces the one named `old` with it, in place; a changed name is
    /// changed where the others refer to it. The fields decker does not know stay, unless `entry` has some.
    ///
    /// ```
    /// use decker_science::notations::{Entry, Notation, NotationSet, Rendered, Translated};
    ///
    /// let mut set = NotationSet::from_toml(
    ///     "[notations.depth]\nsymbol = 'h'\n[notations.ratio]\nsymbol = 'a / @{depth}'\n",
    /// )?;
    /// let symbol = Translated::single("en", Rendered::both("h"));
    /// let renamed = Notation { name: "height".into(), symbol, ..Default::default() };
    /// set.put(Some("depth"), Entry::Notation(renamed))?;
    /// assert_eq!(set.notations[1].symbol.0[0].1.typst, "a / @{height}");
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`NotationError::NoEntry`] when nothing is named `old`; [`NotationError::Invalid`]
    /// when the set would have problems (a name taken, a reference to nothing…). The set
    /// is then unchanged.
    pub fn put(&mut self, old: Option<&str>, mut entry: Entry) -> Result<(), NotationError> {
        // Who gives the entry may not have seen what decker does not know of it.
        if let Some(was) = old.and_then(|old| self.entry(old)) {
            if entry.unread().is_empty() {
                *entry.unread_mut() = was.unread().clone();
            }
        }
        self.edited(|set| {
            if let Some(old) = old {
                if set.item(old).is_none() {
                    return Err(NotationError::NoEntry(old.to_string()));
                }
                if old != entry.name() {
                    set.rename_references(old, entry.name());
                }
            }
            set.place_entry(old.unwrap_or(""), entry);
            Ok(())
        })
    }

    /// Puts `entry` where the entry named `old` is, or at the end of its list. An entry
    /// that changes kind (a notation made an acronym) leaves its old list.
    pub(super) fn place_entry(&mut self, old: &str, entry: Entry) {
        // `position` gives the index of the first element that fits, if any.
        let was_style = self.styles.iter().position(|style| style.name == old);
        let was_notation = self.notations.iter().position(|notation| notation.name == old);
        let was_acronym = self.acronyms.iter().position(|acronym| acronym.name == old);
        // Take the old entry out of the lists the new one does not go to. `retain` keeps
        // the elements for which the closure is true.
        if !matches!(entry, Entry::Style(_)) {
            self.styles.retain(|style| style.name != old || was_style.is_none());
        }
        if !matches!(entry, Entry::Notation(_)) {
            self.notations.retain(|notation| notation.name != old || was_notation.is_none());
        }
        if !matches!(entry, Entry::Acronym(_)) {
            self.acronyms.retain(|acronym| acronym.name != old || was_acronym.is_none());
        }
        match entry {
            Entry::Style(style) => place(&mut self.styles, was_style, style),
            Entry::Notation(mut notation) => {
                notation.symbol = upright(&notation.name, notation.symbol);
                place(&mut self.notations, was_notation, notation);
            }
            Entry::Acronym(acronym) => place(&mut self.acronyms, was_acronym, acronym),
        }
    }

    /// Removes the entry or style `name`; refused while others use it.
    ///
    /// # Errors
    ///
    /// [`NotationError::Used`] when other entries refer to it, with their names.
    pub fn remove(&mut self, name: &str) -> Result<(), NotationError> {
        let users = self.users(name);
        if !users.is_empty() {
            return Err(NotationError::Used { name: name.to_string(), users });
        }
        self.edited(|set| {
            set.styles.retain(|style| style.name != name);
            set.notations.retain(|notation| notation.name != name);
            set.acronyms.retain(|acronym| acronym.name != name);
            Ok(())
        })
    }

    /// Adds group `group`, or replaces the one of key `old`: its subsections and its
    /// entries follow a changed key.
    ///
    /// # Errors
    ///
    /// [`NotationError::GroupKey`] for a key that cannot be one,
    /// [`NotationError::GroupExists`] for a key already taken, [`NotationError::NoGroup`]
    /// when no group has the key `old`, and [`NotationError::Invalid`] when the set would
    /// have problems (a subgroup whose parent is missing).
    pub fn put_group(&mut self, old: Option<&str>, group: Group) -> Result<(), NotationError> {
        self.edited(|set| {
            let key = group.key.trim().to_string();
            if !usable_group_key(&key) {
                return Err(NotationError::GroupKey(key));
            }
            if old != Some(key.as_str()) && set.groups.iter().any(|g| g.key == key) {
                return Err(NotationError::GroupExists(key));
            }
            let mut group = Group { key, ..group };
            if let Some(was) = set.groups.iter().find(|one| old == Some(&one.key) && group.unread.is_empty()) {
                group.unread = was.unread.clone();
            }
            match old {
                Some(old) => set.replace_group(old, group)?,
                None => set.groups.push(group),
            }
            // Parents before their children: fewer dots first. The sort is stable, so
            // groups of the same level keep their order.
            set.groups.sort_by_key(|g| g.key.matches('.').count());
            Ok(())
        })
    }

    /// Puts `group` in place of the group of key `old`, and moves what was under the old
    /// key (subgroups, entries) under the new one.
    fn replace_group(&mut self, old: &str, group: Group) -> Result<(), NotationError> {
        let key = group.key.clone();
        let Some(slot) = self.groups.iter_mut().find(|g| g.key == old) else {
            return Err(NotationError::NoGroup(old.to_string()));
        };
        *slot = group;
        let prefix = format!("{old}.");
        // The key something under `old` has after the move; `None` for what is elsewhere.
        let moved = |k: &str| -> Option<String> {
            if k == old {
                Some(key.clone())
            } else {
                k.strip_prefix(&prefix).map(|rest| format!("{key}.{rest}"))
            }
        };
        let groups = self.groups.iter_mut().map(|g| &mut g.key);
        let of_notations = self.notations.iter_mut().map(|n| &mut n.group);
        let of_acronyms = self.acronyms.iter_mut().map(|a| &mut a.group);
        for group_key in groups.chain(of_notations).chain(of_acronyms) {
            if let Some(new_key) = moved(group_key) {
                *group_key = new_key;
            }
        }
        Ok(())
    }

    /// Removes group `key` and its subsections; their entries go to its parent (to no
    /// group for a top-level one).
    ///
    /// # Errors
    ///
    /// None of its own today: removing a group cannot make a valid set invalid. The
    /// result is there because the change goes through the same check as the others.
    pub fn remove_group(&mut self, key: &str) -> Result<(), NotationError> {
        self.edited(|set| {
            let prefix = format!("{key}.");
            let inside = |k: &str| k == key || k.starts_with(&prefix);
            let parent = key.rsplit_once('.').map(|(parent, _)| parent.to_string()).unwrap_or_default();
            set.groups.retain(|g| !inside(&g.key));
            for notation in set.notations.iter_mut().filter(|n| inside(&n.group)) {
                notation.group.clone_from(&parent);
            }
            for acronym in set.acronyms.iter_mut().filter(|a| inside(&a.group)) {
                acronym.group.clone_from(&parent);
            }
            Ok(())
        })
    }

    /// Sets the languages, the default first. A removed language loses its translations. A
    /// symbol or units written once, for every language, follows a change of the default.
    ///
    /// # Errors
    ///
    /// [`NotationError::NoLanguage`] for an empty list, [`NotationError::LanguageCode`]
    /// for something that is not a language code, and [`NotationError::Invalid`] when a
    /// removed language held the only text of a field that needs one (the short form of
    /// an acronym, or a symbol that exists only in one language, say).
    pub fn set_languages(&mut self, languages: Vec<String>) -> Result<(), NotationError> {
        self.edited(|set| {
            let languages: Vec<String> =
                languages.into_iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            if languages.is_empty() {
                return Err(NotationError::NoLanguage);
            }
            if languages.iter().any(|l| !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
                return Err(NotationError::LanguageCode);
            }
            if languages.iter().any(|l| l == "latex" || l == "typst") {
                return Err(NotationError::LanguageCode);
            }
            // A symbol or units written once ("the same in every language") belongs to the
            // default language only because it is the one a file falls back on: when the
            // default changes, it moves along, so that it stays the same everywhere.
            let old_default = set.default_language().to_string();
            if languages[0] != old_default {
                for notation in &mut set.notations {
                    for text in [&mut notation.symbol, &mut notation.units] {
                        if let [(language, _)] = text.0.as_mut_slice() {
                            if *language == old_default {
                                language.clone_from(&languages[0]);
                            }
                        }
                    }
                }
            }
            let keep = |text: &mut Translated| text.0.retain(|(language, _)| languages.contains(language));
            set.styles.iter_mut().for_each(|style| keep(&mut style.description));
            set.groups.iter_mut().for_each(|group| keep(&mut group.title));
            for notation in &mut set.notations {
                keep(&mut notation.description);
                keep(&mut notation.symbol);
                keep(&mut notation.units);
            }
            for acronym in &mut set.acronyms {
                keep(&mut acronym.short);
                keep(&mut acronym.long);
                keep(&mut acronym.description);
            }
            set.languages = languages;
            Ok(())
        })
    }

    /// A name no entry has, from `base` (letters only): `base`, else `baseb`, `basec`…
    /// Letters and not numbers, because a name holds no digit.
    ///
    /// ```
    /// use decker_science::NotationSet;
    ///
    /// let set = NotationSet::from_toml("[notations.depth]\nsymbol = 'h'\n")?;
    /// assert_eq!(set.free_name("depth"), "depthb");
    /// assert_eq!(set.free_name("width"), "width");
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    pub fn free_name(&self, base: &str) -> String {
        if self.item(base).is_none() {
            return base.to_string();
        }
        let mut candidates = ('b'..='z').map(|letter| format!("{base}{letter}"));
        candidates.find(|name| self.item(name).is_none()).unwrap_or_else(|| format!("{base}zz"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notations::{Acronym, Rendered};

    /// A set with a style, two groups, two notations and nothing wrong.
    fn set() -> NotationSet {
        NotationSet::from_toml(
            "[styles.vect]\ntemplate = 'bold(#1)'\n[groups.sym]\ntitle = 'Symbols'\n[groups.sym.greek]\ntitle = 'Greek'\n\
             [notations.depth]\ngroup = 'sym'\nsymbol = 'h'\n[notations.ratio]\nstyle = 'vect'\nsymbol = 'a / @{depth}'\n",
        )
        .expect("the file of the tests is valid")
    }

    /// The message of the error a change was refused with.
    fn refused(result: Result<(), NotationError>) -> String {
        result.expect_err("the change is refused").to_string()
    }

    #[test]
    fn a_refused_change_says_why_in_the_words_of_the_old_code() {
        let mut s = set();
        let group = |key: &str| Group { key: key.into(), ..Default::default() };
        assert_eq!(refused(s.put(Some("width"), Entry::Style(Default::default()))), "no entry named width");
        assert_eq!(refused(s.remove("depth")), "depth is used by ratio");
        assert_eq!(refused(s.remove("vect")), "vect is used by ratio");
        assert_eq!(
            refused(s.put_group(None, group("a b"))),
            "\"a b\" is not a usable short name for a group: letters, digits, - and _, with dots between levels"
        );
        assert!(refused(s.put_group(None, group("sym.title"))).contains("not a usable short name for a group"));
        assert_eq!(refused(s.put_group(None, group("sym"))), "a group sym exists");
        assert_eq!(refused(s.put_group(Some("nothing"), group("other"))), "no group nothing");
        assert_eq!(
            refused(s.put_group(None, group("other.sub"))),
            "group \"other.sub\": its parent \"other\" is missing"
        );
        assert_eq!(refused(s.set_languages(vec![" ".into()])), "at least one language is needed");
        assert_eq!(refused(s.set_languages(vec!["en GB".into()])), "a language is a code such as en, fr or pt-BR");
        assert_eq!(s, set(), "nothing was changed");
    }

    #[test]
    fn an_entry_that_changes_kind_leaves_its_old_list() {
        let mut s = set();
        let acronym = Acronym {
            name: "ratio".into(),
            short: Translated(vec![("en".into(), Rendered::both("R"))]),
            long: Translated(vec![("en".into(), Rendered::both("ratio"))]),
            ..Default::default()
        };
        s.put(Some("ratio"), Entry::Acronym(acronym)).unwrap();
        assert_eq!(s.notations.len(), 1);
        assert_eq!(s.acronym_names(), ["ratio"]);
    }

    #[test]
    fn a_renamed_group_takes_its_subgroups_and_entries_along() {
        let mut s = set();
        s.put_group(Some("sym"), Group { key: " symbols ".into(), ..Default::default() }).unwrap();
        let keys: Vec<&str> = s.groups.iter().map(|group| group.key.as_str()).collect();
        assert_eq!(keys, ["symbols", "symbols.greek"], "the key is taken without the space around it");
        assert_eq!(s.notations[0].group, "symbols");
        s.remove_group("symbols").unwrap();
        assert!(s.groups.is_empty(), "the subgroups go with their group");
        assert_eq!(s.notations[0].group, "", "a top-level group leaves its entries in no group");
    }

    #[test]
    fn a_language_holding_the_only_text_of_a_required_field_cannot_be_removed() {
        let mut s = NotationSet::from_toml(
            "languages = ['en', 'fr']\n[acronyms.mfn]\nshort = { fr = 'MFN' }\nlong = { fr = 'x' }\n",
        )
        .unwrap();
        assert!(refused(s.set_languages(vec!["en".into()])).contains("\"mfn\": the short form is missing"));
        s.set_languages(vec!["fr".into(), "en".into()]).unwrap();
        assert_eq!(s.default_language(), "fr");
    }

    #[test]
    fn a_free_name_takes_the_next_letter_until_none_is_left() {
        let mut s = NotationSet::default();
        for name in std::iter::once("aa".to_string()).chain(('b'..='z').map(|letter| format!("aa{letter}"))) {
            s.notations.push(crate::notations::Notation {
                name,
                symbol: Translated::single("en", Rendered::both("x")),
                ..Default::default()
            });
        }
        assert_eq!(s.free_name("aa"), "aazz");
        assert_eq!(s.free_name("bb"), "bb");
    }
}
