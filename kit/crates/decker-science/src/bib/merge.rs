//! Two copies of a bibliography file made one, entry by entry.
//!
//! The entries are paired by key, and what each copy did since the file both started from is done to the other:
//! an entry added, changed or deleted. Where both changed one entry its fields are merged the same way, and only a
//! field that both changed differently leaves something to choose. Nobody's entry is dropped to avoid a choice:
//!
//! - two entries added under one key, for two different works, are both kept, the second under a key of its own;
//! - a key changed in one copy is changed in the other, so that an entry is not there twice.
//!
//! Citations have to follow both, which is the business of whoever has the text: see [`Followed`].

use std::collections::BTreeSet;

use super::parse::Read;
use super::patterns::KeyRule;
use super::source::{BibSource, Piece};
use super::{BibEntry, BibError, BibField, Known};

/// The keys to change in the citations of the three texts before they are merged, in this order: what each was, and
/// what it is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Followed {
    /// In the text both started from.
    pub base: Vec<(String, String)>,
    /// In ours.
    pub ours: Vec<(String, String)>,
    /// In theirs.
    pub theirs: Vec<(String, String)>,
}

/// What merging two copies of a bibliography left to do or to tell.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MergedEntries {
    /// The entries both changed in ways that cannot be joined: the key of each, and the text of theirs (`None` when
    /// they deleted it). The file has ours.
    pub differences: Vec<(String, Option<String>)>,
    /// Entries of theirs that are another work than ours of the same key: that key, and the one theirs has now.
    pub told_apart: Vec<(String, String)>,
    /// The citations to change.
    pub followed: Followed,
}

/// The fields of an entry, sorted by name, without what spaces alone change.
fn fields(entry: &BibEntry) -> Vec<(&str, String)> {
    let squeezed = |field: &BibField| field.value.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut fields: Vec<_> = entry.fields.iter().map(|field| (field.name.as_str(), squeezed(field))).collect();
    fields.retain(|(_, value)| !value.is_empty());
    fields.sort();
    fields
}

/// Whether two entries say the same under whatever keys, what a person keeps for themselves included.
fn is_same(one: &BibEntry, other: &BibEntry) -> bool {
    one.kind == other.kind && fields(one) == fields(other)
}

/// The entries whose key a copy changed: the key in `base`, and the new one.
fn renamings(base: &BibSource, copy: &BibSource) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for old in base.entries().filter(|old| copy.entry(&old.key).is_none()) {
        let is_free = |new: &&BibEntry| {
            base.entry(&new.key).is_none() && found.iter().all(|(_, taken)| *taken != new.key) && is_same(old, new)
        };
        if let Some(new) = copy.entries().find(is_free) {
            found.push((old.key.clone(), new.key.clone()));
        }
    }
    found
}

/// An entry with the fields of both; `None` when both changed one of them, or the type, differently.
fn joined(base: &BibEntry, ours: &BibEntry, theirs: &BibEntry) -> Option<BibEntry> {
    let kind = match (ours.kind == base.kind, theirs.kind == base.kind) {
        (true, _) => &theirs.kind,
        (_, true) => &ours.kind,
        _ if ours.kind == theirs.kind => &ours.kind,
        _ => return None,
    };
    let mut entry = BibEntry { kind: kind.clone(), ..ours.clone() };
    let value = |entry: &BibEntry, name: &str| fields(entry).into_iter().find(|(one, _)| *one == name).map(|one| one.1);
    let names: BTreeSet<&str> = base.fields.iter().chain(&theirs.fields).map(|field| field.name.as_str()).collect();
    for name in names {
        let (old, own, their) = (value(base, name), value(ours, name), value(theirs, name));
        if their == old || their == own {
            continue;
        }
        if own != old {
            return None;
        }
        entry.fields.retain(|field| field.name != name);
        entry.fields.extend(theirs.fields.iter().find(|field| field.name == name).cloned());
    }
    Some(entry)
}

impl BibSource {
    /// Puts into this copy what the other copy did since `base`, the file both started from. `rule` gives a key to an
    /// entry of theirs whose key we gave to another work.
    ///
    /// ```
    /// use decker_science::bib::{BibSource, KeyRule};
    ///
    /// let base = BibSource::parse("@book{doe, title = {Waves}, year = 2001}\n");
    /// let mut ours = BibSource::parse("@book{doe, title = {Waves}, year = 2002}\n\n@book{roe, title = {Shocks}}\n");
    /// let theirs = BibSource::parse("@book{doe, title = {Waves in tanks}, year = 2001}\n\n@book{ito, title = {Ice}}\n");
    ///
    /// let merged = ours.merge(&base, &theirs, &KeyRule::default());
    /// assert!(merged.differences.is_empty());
    /// let doe = ours.entry("doe").unwrap();
    /// assert_eq!((doe.get("title"), doe.get("year")), (Some("Waves in tanks"), Some("2002")));
    /// assert_eq!(ours.entries().map(|entry| entry.key.as_str()).collect::<Vec<_>>(), ["doe", "roe", "ito"]);
    /// ```
    pub fn merge(&mut self, base: &BibSource, theirs: &BibSource, rule: &KeyRule) -> MergedEntries {
        let mut merged = MergedEntries::default();
        let (mut base, mut theirs) = (base.clone(), theirs.clone());
        self.follow_keys(&mut base, &mut theirs, &mut merged.followed);
        self.tell_apart(&base, &mut theirs, rule, &mut merged);
        self.bring_definitions(&base, &theirs);

        // Their second entry of a key is not one anybody can cite. It is kept if it is news.
        let mut seen = BTreeSet::new();
        for piece in &theirs.pieces {
            let Piece::Entry { source, read } = piece else { continue };
            if seen.insert(read.entry.key.clone()) {
                self.take_theirs(&base, source, read, &mut merged);
            } else if ![&base, &*self].iter().any(|copy| copy.has(&read.entry)) {
                self.append_text(source.clone(), read.clone());
            }
        }
        let gone: Vec<&BibEntry> = base.entries().filter(|old| theirs.entry(&old.key).is_none()).collect();
        for old in gone {
            match self.entry(&old.key) {
                Some(own) if is_same(own, old) => drop(self.remove(&old.key)),
                Some(_) => merged.differences.push((old.key.clone(), None)),
                None => {}
            }
        }
        merged
    }

    /// Keeps an entry of another file, given as its text, beside ours of the same key. Gives the key it has here.
    ///
    /// # Errors
    ///
    /// [`BibError::NoSuchKey`] when the text holds no entry, and the errors of [`BibSource::put`].
    pub fn put_beside(&mut self, text: &str, rule: &KeyRule) -> Result<String, BibError> {
        let given = BibSource::parse(text);
        let mut entry = given.entries().next().cloned().ok_or_else(|| BibError::NoSuchKey(String::new()))?;
        entry.key = self.free_key(rule, &entry.key, &entry);
        let key = entry.key.clone();
        self.put(None, entry)?;
        Ok(key)
    }

    /// Whether an entry with the same key and the same fields is in the file.
    fn has(&self, entry: &BibEntry) -> bool {
        self.entries().any(|one| one.key == entry.key && is_same(one, entry))
    }

    /// Puts what they did to one entry into our file.
    fn take_theirs(&mut self, base: &BibSource, source: &str, read: &Read, merged: &mut MergedEntries) {
        let their = &read.entry;
        let (old, own) = (base.entry(&their.key), self.entry(&their.key));
        if old.is_some_and(|old| is_same(old, their)) || own.is_some_and(|own| is_same(own, their)) {
            return;
        }
        let both = match (old, own) {
            (None, None) => return self.append_text(source.to_string(), read.clone()),
            (Some(old), Some(own)) if is_same(old, own) => {
                // As they wrote it.
                let _ = self.put_text(source);
                return;
            }
            (Some(old), Some(own)) => joined(old, own, their),
            _ => None,
        };
        let is_put = both.is_some_and(|entry| self.put(Some(&their.key), entry).is_ok());
        if !is_put {
            merged.differences.push((their.key.clone(), Some(source.to_string())));
        }
    }

    /// Gives the same keys to the entries that one copy renamed, in the three files.
    fn follow_keys(&mut self, base: &mut BibSource, theirs: &mut BibSource, followed: &mut Followed) {
        let (own, their) = (renamings(base, self), renamings(base, theirs));
        for (old, new) in &own {
            // An entry both renamed has the key we gave it.
            let there = their.iter().find(|(one, _)| one == old).map_or(old, |(_, there)| there);
            if there != new && theirs.entry(there).is_some() && theirs.rename(there, new).is_err() {
                continue;
            }
            // Both cannot fail: the key is in the file, and the new one is not.
            let _ = base.rename(old, new);
            followed.base.push((old.clone(), new.clone()));
            followed.theirs.push((there.clone(), new.clone()));
        }
        for (old, new) in their.into_iter().filter(|(old, _)| own.iter().all(|(one, _)| one != old)) {
            if self.entry(&old).is_some() && self.rename(&old, &new).is_err() {
                continue;
            }
            let _ = base.rename(&old, &new);
            followed.base.push((old.clone(), new.clone()));
            followed.ours.push((old, new));
        }
    }

    /// Gives another key to the entries they added under a key we gave to another work.
    fn tell_apart(&self, base: &BibSource, theirs: &mut BibSource, rule: &KeyRule, merged: &mut MergedEntries) {
        let clashing: Vec<BibEntry> = theirs
            .entries()
            .filter(|entry| base.entry(&entry.key).is_none())
            .filter(|entry| {
                self.entry(&entry.key).is_some_and(|own| {
                    let ours = Known::of(&BibSource { pieces: vec![entry_piece(own)], eol: String::new() });
                    !is_same(own, entry) && ours.same_as(entry, None).is_none()
                })
            })
            .cloned()
            .collect();
        for entry in clashing {
            let is_taken = |key: &str| [self, base, &*theirs].iter().any(|copy| copy.entry(key).is_some());
            let key = rule.free_key(&entry.key, &entry, is_taken);
            if theirs.rename(&entry.key, &key).is_ok() {
                merged.followed.theirs.push((entry.key.clone(), key.clone()));
                merged.told_apart.push((entry.key, key));
            }
        }
    }

    /// Brings the abbreviations and comments they wrote between the entries, at the top: an entry may need them.
    fn bring_definitions(&mut self, base: &BibSource, theirs: &BibSource) {
        let new: Vec<&str> = theirs
            .between()
            .filter(|line| ![base, &*self].iter().any(|copy| copy.between().any(|one| one == *line)))
            .collect();
        if !new.is_empty() {
            self.pieces.insert(0, Piece::Gap(new.join(&self.eol) + &self.eol + &self.eol));
        }
    }

    /// The lines between the entries that say something.
    fn between(&self) -> impl Iterator<Item = &str> {
        let gaps = self.pieces.iter().filter_map(|piece| match piece {
            Piece::Gap(text) => Some(text.as_str()),
            Piece::Entry { .. } => None,
        });
        gaps.flat_map(str::lines).map(str::trim_end).filter(|line| !line.trim().is_empty())
    }
}

/// An entry as a piece of a file, for a file of that entry alone.
fn entry_piece(entry: &BibEntry) -> Piece {
    let read = Read { entry: entry.clone(), head: String::new(), fields: Vec::new() };
    Piece::Entry { source: String::new(), read }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Merges two copies, and gives our file with what is left to do.
    fn merge(base: &str, ours: &str, theirs: &str) -> (String, MergedEntries) {
        let mut source = BibSource::parse(ours);
        let merged = source.merge(&BibSource::parse(base), &BibSource::parse(theirs), &KeyRule::default());
        (source.text(), merged)
    }

    /// Pairs of keys as a test writes them.
    fn pairs(given: &[(&str, &str)]) -> Vec<(String, String)> {
        given.iter().map(|(from, to)| (from.to_string(), to.to_string())).collect()
    }

    const DOE: &str = "@book{doe, title = {Waves}, year = 2001}\n";

    #[test]
    fn entries_added_by_both_are_all_there_as_they_were_written() {
        let ours = format!("{DOE}\n@Book( roe,\n  title = \"Shocks\")\n");
        let theirs = format!("{DOE}\n@Article{{ito ,title={{Ice}}}}\n");
        let (text, merged) = merge(DOE, &ours, &theirs);
        assert_eq!(text, format!("{ours}\n@Article{{ito ,title={{Ice}}}}\n"));
        assert_eq!(merged, MergedEntries::default());
    }

    #[test]
    fn an_entry_deleted_here_or_there_is_gone_unless_the_other_changed_it() {
        let changed = DOE.replace("2001", "2002");
        assert_eq!(merge(DOE, DOE, ""), (String::new(), MergedEntries::default()));
        assert_eq!(merge(DOE, "", DOE), (String::new(), MergedEntries::default()));
        let (text, merged) = merge(DOE, &changed, "");
        assert_eq!((text, merged.differences), (changed.clone(), vec![("doe".to_string(), None)]));
        let (text, merged) = merge(DOE, "", &changed);
        assert_eq!((text.as_str(), merged.differences), ("", vec![("doe".into(), Some(changed.trim_end().into()))]));
    }

    #[test]
    fn a_field_both_changed_leaves_ours_and_gives_theirs() {
        let (text, merged) = merge(DOE, &DOE.replace("2001", "2002"), &DOE.replace("2001", "2003"));
        assert_eq!(text, DOE.replace("2001", "2002"));
        let theirs = DOE.replace("2001", "2003").trim_end().to_string();
        assert_eq!(merged.differences, [("doe".into(), Some(theirs.clone()))]);
        let mut source = BibSource::parse(&text);
        assert_eq!(source.put_beside(&theirs, &KeyRule::default()).expect("kept"), "doewaves");
        assert_eq!(source.entries().count(), 2);
    }

    #[test]
    fn two_works_under_one_key_are_both_kept_and_their_citations_follow() {
        let ours = "@book{roe2001, title = {Shock tubes}, year = 2001}\n";
        let theirs = "@book{roe2001, title = {Ice in tanks}, year = 2001}\n";
        let (text, merged) = merge("", ours, theirs);
        assert!(text.contains("@book{roe2001, title = {Shock tubes}") && text.contains("{Ice in tanks}"), "{text}");
        assert_eq!(merged.told_apart, pairs(&[("roe2001", "roe2001ice")]));
        assert_eq!(merged.followed.theirs, merged.told_apart);
        // One work that each wrote in their own way is a choice.
        let (_, merged) = merge("", ours, &ours.replace("2001}", "2001, pages = 3}"));
        assert_eq!((merged.told_apart.len(), merged.differences.len()), (0, 1));
    }

    #[test]
    fn a_key_changed_in_one_copy_is_changed_in_the_other() {
        let renamed = DOE.replace("{doe,", "{doe2001,");
        let ours = DOE.replace("Waves", "Long waves");
        let (text, merged) = merge(DOE, &ours, &renamed);
        assert_eq!(text, renamed.replace("Waves", "Long waves"));
        let to_new = pairs(&[("doe", "doe2001")]);
        let followed = Followed { base: to_new.clone(), ours: to_new.clone(), theirs: vec![] };
        assert_eq!((merged.followed, merged.differences), (followed, vec![]));
        // And the other way.
        let (text, merged) = merge(DOE, &renamed, &ours);
        assert_eq!(text, renamed.replace("Waves", "Long waves"));
        assert_eq!((merged.followed.ours, merged.followed.theirs), (vec![], to_new));
        // Both: ours is kept.
        let (text, merged) = merge(DOE, &renamed, &DOE.replace("{doe,", "{waves,"));
        assert_eq!((text, merged.followed.theirs), (renamed, pairs(&[("waves", "doe2001")])));
    }

    #[test]
    fn the_abbreviations_they_defined_come_with_their_entries() {
        let theirs = format!("@string{{jfm = \"J. Fluid Mech.\"}}\n{DOE}\n@article{{ito, journal = jfm}}\n");
        let (text, _) = merge(DOE, &format!("{DOE}\n@book{{roe, title = {{Shocks}}}}\n"), &theirs);
        assert_eq!(text.matches("@string{jfm").count(), 1);
        assert!(text.contains("journal = jfm") && text.contains("Shocks"), "{text}");
        assert_eq!(merge(DOE, &text, &theirs).0, text, "once");
    }
}
