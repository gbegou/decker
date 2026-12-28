//! Two copies of a notation file made one, name by name.
//!
//! What the co-author did since the file both started from (a notation, an acronym, a style, a section or a language
//! added, changed or deleted) is done to ours. A name both changed differently is left as ours and given back for the
//! person to choose: a symbol is one thing, half of each would be a notation nobody wrote.

use super::model::{Entry, Group, NotationSet};
use super::source::{NotationSource, Verbatim};
use super::write::toml_key;
use super::NotationError;

/// How the name of a section of the lists starts among the names of a file: `groups.flow`.
const GROUPS: &str = "groups.";

/// How the name of a field of the file itself, which decker does not know, starts: `top:color`. No entry has a name
/// like it.
const TOP: &str = "top:";

/// One named thing of a file.
#[derive(Debug, Clone, PartialEq)]
enum Named {
    /// A notation, an acronym or a style.
    Entry(Entry),
    /// A section of the lists.
    Group(Group),
    /// A field of the file itself that decker does not know: its value.
    Unread(String),
}

impl NotationSet {
    /// What has this name.
    fn named(&self, name: &str) -> Option<Named> {
        if let Some(field) = name.strip_prefix(TOP) {
            return self.unread.get(field).cloned().map(Named::Unread);
        }
        match name.strip_prefix(GROUPS) {
            Some(key) => self.groups.iter().find(|group| group.key == key).cloned().map(Named::Group),
            None => self.entry(name).map(Named::Entry),
        }
    }

    /// Every name: the sections first, which the entries are in.
    fn all_names(&self) -> Vec<String> {
        let groups = self.groups.iter().map(|group| format!("{GROUPS}{}", group.key));
        let unread = self.unread.keys().map(|field| format!("{TOP}{field}"));
        groups.chain(self.items().iter().map(|item| item.name().to_string())).chain(unread).collect()
    }

    /// Gives a name something else to stand for; `None` takes it away.
    fn put_named(&mut self, name: &str, value: Option<Named>) {
        match value {
            Some(Named::Entry(entry)) => self.place_entry(name, entry),
            Some(Named::Unread(value)) => {
                self.unread.insert(name.trim_start_matches(TOP).to_string(), value);
            }
            Some(Named::Group(group)) => {
                match self.groups.iter_mut().find(|one| one.key == group.key) {
                    Some(own) => *own = group,
                    None => self.groups.push(group),
                }
                self.groups.sort_by_key(|group| group.key.matches('.').count());
            }
            None => {
                self.unread.retain(|field, _| name.strip_prefix(TOP) != Some(field));
                self.groups.retain(|group| name.strip_prefix(GROUPS) != Some(&group.key));
                self.styles.retain(|style| style.name != name);
                self.notations.retain(|notation| notation.name != name);
                self.acronyms.retain(|acronym| acronym.name != name);
            }
        }
    }
}

/// The languages of both: theirs when only they changed the list, else ours and those they added.
fn languages(base: &NotationSet, ours: &NotationSet, theirs: &NotationSet) -> Vec<String> {
    if ours.languages == base.languages {
        return theirs.languages.clone();
    }
    let added = theirs.languages.iter().filter(|one| !base.languages.contains(one) && !ours.languages.contains(one));
    ours.languages.iter().chain(added).cloned().collect()
}

impl NotationSource {
    /// Puts into this copy what the other copy did since `base`, the file both started from. Gives the names that
    /// were left as ours, each with the section of theirs as a file has it (`None` when they deleted it):
    /// those both changed, and those whose change would leave something else without what it needs.
    ///
    /// ```
    /// use decker_science::notations::NotationSource;
    ///
    /// let file = |rest: &str| NotationSource::parse(&format!("[notations.depth]\nsymbol = 'h'\n{rest}"));
    /// let mut ours = file("\n[notations.speed]\nsymbol = 'U'\n");
    /// let left = ours.merge(&file(""), &file("\n[notations.width]\nsymbol = 'b'\n"))?;
    /// assert!(left.is_empty());
    /// assert!(ours.text().contains("[notations.speed]") && ours.text().contains("[notations.width]"));
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The errors of reading one of the files; ours is then unchanged.
    pub fn merge(
        &mut self,
        base: &NotationSource,
        theirs: &NotationSource,
    ) -> Result<Vec<(String, Option<String>)>, NotationError> {
        let (before, ours, their) = (base.set()?, self.set()?, theirs.set()?);
        let mut next = ours.clone();
        next.languages = languages(&before, &ours, &their);
        let mut names = their.all_names();
        names.extend(before.all_names().into_iter().filter(|name| their.named(name).is_none()));
        let (mut wanted, mut left): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for name in names {
            let (old, own, new) = (before.named(&name), ours.named(&name), their.named(&name));
            if new == old || new == own {
                continue;
            }
            if own == old { &mut wanted } else { &mut left }.push(name);
        }
        // One entry may need another that comes with it: all together first, then what can go in alone.
        let mut all = next.clone();
        wanted.iter().for_each(|name| all.put_named(name, their.named(name)));
        if all.problems().is_empty() {
            next = all;
        } else {
            left.extend(put_what_fits(&mut next, &their, wanted));
        }
        let texts = theirs.verbatim();
        if next != ours {
            let change = |set: &mut NotationSet| {
                *set = next.clone();
                Ok(())
            };
            self.change_with(change, None, &written(&texts, &next, &their))?;
        }
        Ok(left.into_iter().map(|name| (name.clone(), text_of(&their, &name))).collect())
    }

    /// The notations and the acronyms a copy of this file gave another name, and nothing else: the name here, and the
    /// new one. The formulas a co-author writes meanwhile have the old one.
    ///
    /// ```
    /// use decker_science::notations::NotationSource;
    ///
    /// let base = NotationSource::parse("[notations.speed]\nsymbol = 'U'\n");
    /// let copy = NotationSource::parse("[notations.velocity]\nsymbol = 'U'\n");
    /// assert_eq!(base.renamings(&copy), [("speed".to_string(), "velocity".to_string())]);
    /// ```
    pub fn renamings(&self, copy: &NotationSource) -> Vec<(String, String)> {
        let (Ok(base), Ok(copy)) = (self.set(), copy.set()) else { return Vec::new() };
        let entries = |set: &NotationSet| -> Vec<Entry> {
            set.items().iter().filter_map(|item| set.entry(item.name())).collect()
        };
        let copies = entries(&copy);
        let mut found: Vec<(String, String)> = Vec::new();
        for old in entries(&base).iter().filter(|old| copy.entry(old.name()).is_none()) {
            let is_it = |new: &&Entry| {
                base.entry(new.name()).is_none()
                    && found.iter().all(|(_, taken)| taken != new.name())
                    && under(old.clone(), new.name()) == **new
            };
            if let Some(new) = copies.iter().find(is_it) {
                found.push((old.name().to_string(), new.name().to_string()));
            }
        }
        found
    }

    /// Gives notations the names a copy of the file gave them. One whose new name is taken here is left alone.
    pub fn follow(&mut self, renamings: &[(String, String)]) {
        for (old, new) in renamings {
            let Some(entry) = self.set().ok().and_then(|set| set.entry(old)) else { continue };
            // It fails when the name is taken: the two are then told apart by the merge.
            let _ = self.put(Some(old), under(entry, new));
        }
    }

    /// Takes a name as another file has it: one of those [`NotationSource::merge`] gave back, whose section is all
    /// of that file. A `text` of `None` deletes it.
    ///
    /// # Errors
    ///
    /// [`NotationError::Invalid`] when the entry needs one that is not in the file, or another needs the one to
    /// delete.
    pub fn take_named(&mut self, name: &str, text: Option<&str>) -> Result<(), NotationError> {
        let languages = self.set()?.languages;
        let given = text.map(|text| NotationSet::part_of_toml(text, languages)).transpose()?;
        let value = given.as_ref().and_then(|set| set.named(name));
        if text.is_some() && value.is_none() {
            return Err(NotationError::NoEntry(name.to_string()));
        }
        self.change(
            |set| {
                set.put_named(name, value);
                let problems = set.problems();
                if problems.is_empty() {
                    Ok(())
                } else {
                    Err(NotationError::Invalid(problems))
                }
            },
            None,
        )
    }
}

impl NotationSource {
    /// The section of a name as this file means it; `None` when it has none, or cannot be read.
    pub fn section(&self, name: &str) -> Option<String> {
        text_of(&self.set().ok()?, name)
    }

    /// The entry that a section alone says, one of this file or of another with the same languages. `None` for a
    /// section of the lists, or when it cannot be read.
    pub fn read_section(&self, name: &str, text: &str) -> Option<Entry> {
        NotationSet::part_of_toml(text, self.set().ok()?.languages).ok()?.entry(name)
    }

    /// Keeps an entry of another file, given as its section, beside ours of the same name. Gives the name it has here.
    ///
    /// # Errors
    ///
    /// [`NotationError::NoEntry`] when the text has no such entry (a section of the lists has no second name), and
    /// the errors of [`NotationSource::put`].
    pub fn put_beside(&mut self, name: &str, text: &str) -> Result<String, NotationError> {
        let set = self.set()?;
        let given = NotationSet::part_of_toml(text, set.languages.clone())?;
        let entry = given.entry(name).ok_or_else(|| NotationError::NoEntry(name.to_string()))?;
        let free = set.free_name(name);
        self.put(None, under(entry, &free))?;
        Ok(free)
    }
}

/// An entry under another name.
fn under(mut entry: Entry, name: &str) -> Entry {
    let own = match &mut entry {
        Entry::Notation(notation) => &mut notation.name,
        Entry::Acronym(acronym) => &mut acronym.name,
        Entry::Style(style) => &mut style.name,
    };
    own.replace_range(.., name);
    entry
}

/// Puts in a set the names of another that leave it whole, one after the other until none does; gives the others.
fn put_what_fits(set: &mut NotationSet, from: &NotationSet, mut names: Vec<String>) -> Vec<String> {
    loop {
        let before = names.len();
        names.retain(|name| {
            let mut tried = set.clone();
            tried.put_named(name, from.named(name));
            let fits = tried.problems().is_empty();
            if fits {
                *set = tried;
            }
            !fits
        });
        if names.is_empty() || names.len() == before {
            return names;
        }
    }
}

/// The sections of their file that ours takes as they wrote them.
fn written(texts: &Verbatim, next: &NotationSet, theirs: &NotationSet) -> Verbatim {
    let is_theirs = |(table, key): &(String, String)| {
        let name = if table == "groups" { format!("{GROUPS}{key}") } else { key.clone() };
        let value = next.named(&name);
        value.is_some() && value == theirs.named(&name)
    };
    texts.iter().filter(|(place, _)| is_theirs(place)).map(|(place, text)| (place.clone(), text.clone())).collect()
}

/// The section of a name as a file has it; `None` when it has none.
fn text_of(set: &NotationSet, name: &str) -> Option<String> {
    if let Some(field) = name.strip_prefix(TOP) {
        return set.unread.get(field).map(|value| format!("{} = {value}\n", toml_key(field)));
    }
    let is_it = |table: &str, key: &str| match name.strip_prefix(GROUPS) {
        Some(group) => table == "groups" && key == group,
        None => table != "groups" && key == name,
    };
    set.file_sections().into_iter().find(|section| is_it(section.table, &section.key)).map(|section| section.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEPTH: &str = "[notations.depth]\nsymbol = \"h\"\n";

    /// Merges two copies, and gives our file with what was left.
    fn merge(base: &str, ours: &str, theirs: &str) -> (String, Vec<(String, Option<String>)>) {
        let mut source = NotationSource::parse(ours);
        let left = source.merge(&NotationSource::parse(base), &NotationSource::parse(theirs)).expect("they are read");
        (source.text().to_string(), left)
    }

    #[test]
    fn a_name_both_changed_stays_ours_and_theirs_is_given() {
        let (ours, theirs) = (DEPTH.replace("\"h\"", "\"d\""), DEPTH.replace("\"h\"", "\"H\""));
        let (text, left) = merge(DEPTH, &ours, &theirs);
        assert_eq!((text, left), (ours.clone(), vec![("depth".to_string(), Some(theirs.clone()))]));
        // Taking it afterwards, or keeping it beside ours.
        let mut source = NotationSource::parse(&ours);
        assert_eq!(source.put_beside("depth", &theirs).expect("kept"), "depthb");
        assert_eq!(source.text(), format!("{ours}\n{}", theirs.replace("depth", "depthb")));
        let mut source = NotationSource::parse(&ours);
        source.take_named("depth", Some(&theirs)).expect("taken");
        assert_eq!(source.text(), theirs);
        source.take_named("depth", None).expect("deleted");
        assert_eq!(source.text().trim(), "");
    }

    #[test]
    fn what_one_changed_or_deleted_is_done_unless_the_other_changed_it() {
        let changed = DEPTH.replace("\"h\"", "\"d\"");
        assert_eq!(merge(DEPTH, DEPTH, &changed), (changed.clone(), vec![]));
        assert_eq!(merge(DEPTH, &changed, DEPTH), (changed.clone(), vec![]));
        assert_eq!(merge(DEPTH, &changed, ""), (changed.clone(), vec![("depth".to_string(), None)]));
        let (text, left) = merge(DEPTH, "", &changed);
        assert_eq!((text.trim(), left), ("", vec![("depth".to_string(), Some(changed))]));
    }

    #[test]
    fn an_entry_we_need_is_not_deleted_and_one_that_needs_ours_comes() {
        let ours = format!("{DEPTH}\n[notations.ratio]\nsymbol = \"a / @{{depth}}\"\n");
        assert_eq!(merge(DEPTH, &ours, ""), (ours.clone(), vec![("depth".to_string(), None)]));
        let theirs = format!(
            "{DEPTH}\n[groups.flow]\ntitle = \"Flow\"\n\n[notations.speed]\ngroup = \"flow\"\nsymbol = \"U\"\n"
        );
        let (text, left) = merge(DEPTH, &ours, &theirs);
        assert!(left.is_empty(), "{left:?}");
        for part in ["[notations.ratio]", "[groups.flow]", "[notations.speed]"] {
            assert_eq!(text.matches(part).count(), 1, "{part} in {text}");
        }
    }

    #[test]
    fn a_field_decker_does_not_know_is_merged_like_the_others() {
        let base = "version = 1\n\n[notations.depth]\nsymbol = \"h\"\ncolor = \"blue\"\n";
        let ours = base.replace("version = 1\n", "version = 1\nshop = 3\n");
        // One entry's, one of the file, and a table of another program.
        let theirs = base.replace("blue", "red").replace("version = 1\n", "version = 1\nroom = 2\n")
            + "size = 2\n\n[other.tool]\nwidth = 12\n";
        let (text, left) = merge(base, &ours, &theirs);
        assert!(left.is_empty(), "{left:?}");
        for part in ["shop = 3", "room = 2", "color = \"red\"", "size = 2", "width = 12"] {
            assert_eq!(text.matches(part).count(), 1, "{part} in {text}");
        }
        // Changed by both, the entry is chosen between; saved, it still has the field.
        let (text, left) = merge(base, &base.replace("blue", "green"), &base.replace("blue", "red"));
        assert!(text.contains("green"));
        assert_eq!((left[0].0.as_str(), left[0].1.as_ref().unwrap().contains("red")), ("depth", true));
        // So is a field of the file.
        let ours = "room = 1\n\n[notations.depth]\nsymbol = \"h\"\n";
        let (text, left) = merge("", ours, &ours.replace('1', "2"));
        assert_eq!((text.as_str(), &left[..]), (ours, &[("top:room".to_string(), Some("room = 2\n".to_string()))][..]));
        let mut source = NotationSource::parse(&text);
        source.take_named("top:room", left[0].1.as_deref()).expect("taken");
        assert_eq!(source.text(), ours.replace('1', "2"));
    }

    #[test]
    fn a_language_and_a_section_title_are_merged_too() {
        let base = "languages = [\"en\"]\n\n[groups.flow]\ntitle = \"Flow\"\n";
        let ours = base.replace("\"Flow\"", "\"The flow\"");
        let theirs =
            base.replace("[\"en\"]", "[\"en\", \"fr\"]").replace("\"Flow\"", "{ en = \"Flow\", fr = \"Flux\" }");
        let (text, left) = merge(base, &ours, &theirs);
        assert!(text.contains("\"fr\"") && text.contains("The flow"), "{text}");
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].0, "groups.flow");
        let mut source = NotationSource::parse(&text);
        source.take_named("groups.flow", left[0].1.as_deref()).expect("taken");
        assert!(source.text().contains("Flux"), "{}", source.text());
    }
}
