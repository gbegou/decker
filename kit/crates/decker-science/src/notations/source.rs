//! The text of a notation file, changed one entry at a time.
//!
//! [`NotationSet::to_toml`] writes the whole file again, which loses the comments and the
//! layout of a file kept by hand. A [`NotationSource`] holds the text instead: a change is
//! made on the set (so that every rule of the set is checked), and then only the sections
//! of the entries that changed are written again, in the place they were. What no change
//! touched (comments, blank lines, the order, a key this program does not know in a
//! section left alone) stays as it was.
//!
//! When the sections cannot be edited alone (the file has a layout the line reader does
//! not follow) the whole file is written again: the result is always the set that was
//! asked for.

use std::collections::HashMap;

use super::model::{Entry, Group, NotationSet, Unread};
use super::write::{toml_key, FileSection};
use super::NotationError;

/// The text of sections as they were written elsewhere, by (table, key): the section with
/// the comments above it, and the section alone (the header and its lines). A change that
/// copies entries from another file uses them so that the entries arrive as they were
/// written.
pub(super) type Verbatim = HashMap<(String, String), (String, String)>;

/// A section found in the text: where it starts and ends, in lines.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    /// The table: `notations`, `groups`…
    table: String,
    /// The name or key after the table.
    key: String,
    /// The line of the header.
    start: usize,
    /// The line after its last line with a value.
    end: usize,
    /// The first line of the comments right above the header: they belong to the section.
    first_comment: usize,
}

/// Whether a line is blank or a comment.
fn idle(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with('#')
}

/// The table and key of a header line (`[notations.speed]`), if the line is one.
fn header(line: &str) -> Option<(String, String)> {
    let inner = line.trim().strip_prefix('[')?;
    if inner.starts_with('[') {
        return None;
    }
    let inner = inner.split(']').next()?.trim();
    let (table, key) = inner.split_once('.')?;
    Some((table.trim().to_string(), key.trim().to_string()))
}

/// Every section of the text, in order.
fn find_sections(lines: &[&str]) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some((table, key)) = header(line) else { continue };
        let mut first_comment = index;
        while first_comment > 0 && lines[first_comment - 1].trim().starts_with('#') {
            first_comment -= 1;
        }
        // The comments above this header close the section before it.
        if let Some(last) = found.last_mut() {
            last.end = last_content(lines, last.start, first_comment);
        }
        found.push(Found { table, key, start: index, end: index + 1, first_comment });
    }
    if let Some(last) = found.last_mut() {
        last.end = last_content(lines, last.start, lines.len());
    }
    found
}

/// The line after the last line with a value in `from..to`, at least `from + 1`.
fn last_content(lines: &[&str], from: usize, to: usize) -> usize {
    let mut end = from + 1;
    for (index, line) in lines.iter().enumerate().take(to).skip(from + 1) {
        if !idle(line) {
            end = index + 1;
        }
    }
    end
}

/// The text of a notation file, with the changes that keep what they do not touch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotationSource {
    /// The text of the file.
    text: String,
}

impl NotationSource {
    /// Holds the text of a file (empty for a file that does not exist yet).
    pub fn parse(text: &str) -> NotationSource {
        NotationSource { text: text.to_string() }
    }

    /// The text as it stands.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The sections of the text as written, for another file to copy.
    pub(super) fn verbatim(&self) -> Verbatim {
        let lines: Vec<&str> = self.text.lines().collect();
        let mut out = Verbatim::new();
        for found in find_sections(&lines) {
            let alone = lines[found.start..found.end].join("\n") + "\n";
            let with = lines[found.first_comment..found.end].join("\n") + "\n";
            out.insert((found.table, found.key), (with, alone));
        }
        out
    }

    /// The set the text means.
    ///
    /// # Errors
    ///
    /// The errors of [`NotationSet::from_toml`].
    pub fn set(&self) -> Result<NotationSet, NotationError> {
        NotationSet::from_toml(&self.text)
    }

    /// Adds an entry, or changes the one named `old`; a changed name is followed by the
    /// `@{name}` references of the other entries. See [`NotationSet::put`].
    ///
    /// ```
    /// use decker_science::notations::{Entry, Notation, NotationSource, Rendered, Translated};
    ///
    /// let mut source = NotationSource::parse("# my notations\n\n[notations.depth]\nsymbol = 'h'\n");
    /// let symbol = Translated::single("en", Rendered::both("b"));
    /// let wider = Notation { name: "width".into(), symbol, ..Default::default() };
    /// source.put(None, Entry::Notation(wider))?;
    /// assert!(source.text().starts_with("# my notations\n"));
    /// assert!(source.text().contains("[notations.width]\nsymbol = \"b\"\n"));
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The errors of [`NotationSet::put`]. The text is then unchanged.
    pub fn put(&mut self, old: Option<&str>, entry: Entry) -> Result<(), NotationError> {
        let name = entry.name().to_string();
        self.change(|set| set.put(old, entry), old.map(|old| (old.to_string(), name)))
    }

    /// Removes an entry or a style. See [`NotationSet::remove`].
    ///
    /// # Errors
    ///
    /// The errors of [`NotationSet::remove`]. The text is then unchanged.
    pub fn remove(&mut self, name: &str) -> Result<(), NotationError> {
        self.change(|set| set.remove(name), None)
    }

    /// Adds a group, or changes the one of key `old`. See [`NotationSet::put_group`].
    ///
    /// # Errors
    ///
    /// The errors of [`NotationSet::put_group`]. The text is then unchanged.
    pub fn put_group(&mut self, old: Option<&str>, group: Group) -> Result<(), NotationError> {
        self.change(|set| set.put_group(old, group), None)
    }

    /// Removes a group. See [`NotationSet::remove_group`].
    ///
    /// # Errors
    ///
    /// The errors of [`NotationSet::remove_group`]. The text is then unchanged.
    pub fn remove_group(&mut self, key: &str) -> Result<(), NotationError> {
        self.change(|set| set.remove_group(key), None)
    }

    /// Sets the languages of the file, the default first. See [`NotationSet::set_languages`].
    ///
    /// # Errors
    ///
    /// The errors of [`NotationSet::set_languages`]. The text is then unchanged.
    pub fn set_languages(&mut self, languages: Vec<String>) -> Result<(), NotationError> {
        self.change(|set| set.set_languages(languages), None)
    }

    /// Moves the section of the notation or acronym `name` just before the one named
    /// `before`, or to the end of its table without one: the order of a list.
    ///
    /// # Errors
    ///
    /// [`NotationError::NoEntry`] when a name is not in the file.
    pub fn move_entry(&mut self, name: &str, before: Option<&str>) -> Result<(), NotationError> {
        let text = self.text.clone();
        let lines: Vec<&str> = text.lines().collect();
        let sections = find_sections(&lines);
        let at = |wanted: &str| sections.iter().position(|one| one.key == wanted && one.table != "styles");
        let from = at(name).ok_or_else(|| NotationError::NoEntry(name.to_string()))?;
        let to = match before {
            Some(other) => Some(at(other).ok_or_else(|| NotationError::NoEntry(other.to_string()))?),
            None => None,
        };
        let cut = &sections[from];
        let moved: Vec<&str> = lines[cut.first_comment..cut.end].to_vec();
        // The line the section is put before: that of the other section (with its
        // comments), or after the last section of the same table.
        let target = match to {
            Some(other) => sections[other].first_comment,
            None => {
                sections.iter().filter(|one| one.table == cut.table).map(|one| one.end).max().unwrap_or(lines.len())
            }
        };
        let mut result: Vec<&str> = Vec::new();
        let mut inserted = false;
        for (index, line) in lines.iter().enumerate() {
            if index == target && !inserted {
                result.extend(&moved);
                result.push("");
                inserted = true;
            }
            if index < cut.first_comment || index >= cut.end {
                result.push(line);
            }
        }
        if !inserted {
            result.push("");
            result.extend(&moved);
        }
        let mut next = result.join("\n");
        next.push('\n');
        // A move must leave the same entries: anything else is not applied.
        NotationSet::from_toml(&next)?;
        self.text = next;
        Ok(())
    }

    /// Makes `edit` on the set the text means, and writes the sections that differ.
    /// `renamed` is an entry whose name changed: (old name, new name).
    pub(super) fn change(
        &mut self,
        edit: impl FnOnce(&mut NotationSet) -> Result<(), NotationError>,
        renamed: Option<(String, String)>,
    ) -> Result<(), NotationError> {
        self.change_with(edit, renamed, &Verbatim::new())
    }

    /// [`NotationSource::change`], where the sections of `verbatim` are written as they
    /// are there instead of as the set writes them.
    pub(super) fn change_with(
        &mut self,
        edit: impl FnOnce(&mut NotationSet) -> Result<(), NotationError>,
        renamed: Option<(String, String)>,
        verbatim: &Verbatim,
    ) -> Result<(), NotationError> {
        let old = self.set()?;
        let mut next = old.clone();
        edit(&mut next)?;
        let renamed = renamed.filter(|(from, to)| from != to);
        let mut text = self.text.clone();
        if let Some((from, to)) = &renamed {
            // The other entries refer to the entry as `@{name}`: the text follows.
            text = text.replace(&format!("@{{{from}}}"), &format!("@{{{to}}}"));
        }
        let write = |verbatim: &Verbatim| {
            let mut edited = sync(&text, &old, &next, renamed.as_ref(), verbatim);
            if old.languages != next.languages {
                edited = with_languages(&edited, &next);
            }
            with_unread(edited, &old.unread, &next.unread)
        };
        let mut edited = write(verbatim);
        // The edited text must mean exactly the set asked for; if not, write it without
        // the sections copied as they were, and if that is not enough, all of it.
        let mut kept = NotationSet::from_toml(&edited).is_ok_and(|read| read == next);
        if !kept && !verbatim.is_empty() {
            edited = write(&Verbatim::new());
            kept = NotationSet::from_toml(&edited).is_ok_and(|read| read == next);
        }
        self.text = if kept { edited } else { next.to_toml() };
        Ok(())
    }
}

/// The text with its `languages` line (before the first section) written for `set`; the
/// line is added after `version`, or at the top, when the text has none.
fn with_languages(text: &str, set: &NotationSet) -> String {
    let line = set.head().lines().nth(1).unwrap_or_default().to_string();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let top = lines.iter().position(|line| header(line).is_some()).unwrap_or(lines.len());
    let found = lines[..top].iter().position(|one| one.trim_start().starts_with("languages"));
    match found {
        Some(at) => lines[at] = line,
        None => {
            let after =
                lines[..top].iter().position(|one| one.trim_start().starts_with("version")).map_or(0, |i| i + 1);
            lines.insert(after, line);
        }
    }
    join(&lines)
}

/// The text with the fields of the file itself that decker does not know changed from `old` to `next`: the lines of
/// those that differ go, and are written again before the first section.
fn with_unread(text: String, old: &Unread, next: &Unread) -> String {
    if old == next {
        return text;
    }
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let top = lines.iter().position(|line| header(line).is_some()).unwrap_or(lines.len());
    let mut head: Vec<String> = lines.drain(..top).collect();
    let is_gone = |line: &String| {
        let key = line.split('=').next().unwrap_or_default().trim();
        line.contains('=') && old.iter().any(|(name, value)| toml_key(name) == key && next.get(name) != Some(value))
    };
    head.retain(|line| !is_gone(line));
    let after = head.iter().rposition(|line| !idle(line)).map_or(0, |at| at + 1);
    let new = next.iter().filter(|(name, value)| old.get(*name) != Some(*value));
    head.splice(after..after, new.map(|(name, value)| format!("{} = {value}", toml_key(name))));
    join(&[head, lines].concat())
}

/// Puts `text` between its lines, keeping its final line break.
fn join(lines: &[String]) -> String {
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// The text with the sections of `old` that changed in `next` written again, the ones
/// that went removed, and the new ones added at the end.
///
/// `renamed` is an entry whose name changed (old name, new name): its section stays in
/// its place under the new name, and the `@{name}` references in the text are already
/// changed.
fn sync(
    text: &str,
    old: &NotationSet,
    next: &NotationSet,
    renamed: Option<&(String, String)>,
    verbatim: &Verbatim,
) -> String {
    let current: Vec<&str> = text.lines().collect();
    let found = find_sections(&current);
    let new_sections = next.file_sections();
    let old_sections = old.file_sections();
    let mut lines: Vec<String> = current.iter().map(|line| (*line).to_string()).collect();
    let mut done: Vec<&FileSection> = Vec::new();
    // Edit from the end, so that the line numbers of the sections still to do hold.
    for place in found.iter().rev() {
        let before = old_sections.iter().find(|one| one.table == place.table && one.key == place.key);
        let new_key = match renamed {
            Some((from, to)) if *from == place.key && place.table != "groups" => to.as_str(),
            _ => place.key.as_str(),
        };
        let new = new_sections.iter().find(|one| one.table == place.table && one.key == new_key);
        match (new, before) {
            (Some(new), Some(before)) => {
                // What the section was, with the rename applied, is what it stays if
                // the entry is the same.
                let same = renamed.map_or_else(
                    || before.text.clone(),
                    |(from, to)| {
                        let moved = before.text.replace(&format!("@{{{from}}}"), &format!("@{{{to}}}"));
                        moved.replacen(&format!(".{from}]"), &format!(".{to}]"), 1)
                    },
                );
                if new.text != same {
                    let text =
                        verbatim.get(&(new.table.to_string(), new.key.clone())).map_or(new.text.as_str(), |v| &v.1);
                    lines.splice(place.start..place.end, text.trim_end().lines().map(str::to_string));
                } else if new_key != place.key {
                    lines[place.start] = new.text.lines().next().unwrap_or_default().to_string();
                }
                done.push(new);
            }
            (None, Some(_)) => {
                let blank_after = lines.get(place.end).is_some_and(|line| line.trim().is_empty());
                let end = if blank_after { place.end + 1 } else { place.end };
                lines.drain(place.first_comment..end);
            }
            _ => {}
        }
    }
    let mut out = join(&lines);
    for section in new_sections.iter().filter(|one| !done.contains(one)) {
        if !out.ends_with("\n\n") {
            out.push('\n');
        }
        let text =
            verbatim.get(&(section.table.to_string(), section.key.clone())).map_or(section.text.as_str(), |v| &v.0);
        out.push_str(text);
    }
    out.trim_end().to_string() + "\n"
}

#[cfg(test)]
mod tests {
    //! The text of a notation file is changed where the change is, and nowhere else.

    use super::*;
    use crate::notations::{Notation, Rendered, Translated};

    /// A file written by hand: comments, a blank line layout, an unknown key.
    const FILE: &str = "# Notations of the tank paper.\nversion = 1\nlanguages = [\"en\"]\n\n\
# the depth\n[notations.depth]\nsymbol = 'h'\n# a note on it\ncolor = 'blue'\n\n\
# the ratio\n[notations.ratio]\nsymbol = 'a / @{depth}'\n\n[notations.width]\nsymbol = 'b'\n";

    /// A notation with a symbol, for adding.
    fn notation(name: &str, symbol: &str) -> Entry {
        Entry::Notation(Notation {
            name: name.into(),
            symbol: Translated::single("en", Rendered::both(symbol)),
            ..Default::default()
        })
    }

    #[test]
    fn adding_keeps_comments_order_and_unknown_keys() {
        let mut source = NotationSource::parse(FILE);
        source.put(None, notation("speed", "u")).expect("added");
        assert!(source.text().starts_with(FILE), "{}", source.text());
        assert!(source.text().ends_with("[notations.speed]\nsymbol = \"u\"\n"));
    }

    #[test]
    fn changing_one_entry_leaves_the_others_as_written() {
        let mut source = NotationSource::parse(FILE);
        source.put(Some("width"), notation("width", "w")).expect("changed");
        assert_eq!(source.text(), FILE.replace("symbol = 'b'", "symbol = \"w\""));
    }

    #[test]
    fn renaming_keeps_the_place_and_follows_the_references() {
        let mut source = NotationSource::parse(FILE);
        source.put(Some("depth"), notation("height", "h")).expect("renamed");
        let text = source.text();
        assert!(
            text.contains("# the depth\n[notations.height]\nsymbol = 'h'\n# a note on it\ncolor = 'blue'\n"),
            "{text}"
        );
        assert!(text.contains("symbol = 'a / @{height}'"), "{text}");
        assert!(text.contains("# the ratio"), "{text}");
        assert_eq!(source.set().expect("reads").notations[0].name, "height");
    }

    #[test]
    fn removing_takes_the_section_and_its_comments() {
        let mut source = NotationSource::parse(FILE);
        source.remove("width").expect("removed");
        assert_eq!(source.text(), FILE.replace("\n[notations.width]\nsymbol = 'b'\n", ""));
        // The ratio uses the depth: it is kept.
        assert!(source.remove("depth").is_err());
        assert!(source.text().contains("# the depth"));
    }

    #[test]
    fn moving_an_entry_moves_its_comments_with_it() {
        let mut source = NotationSource::parse(FILE);
        source.move_entry("width", Some("depth")).expect("moved");
        let names: Vec<String> = source.set().expect("reads").notations.into_iter().map(|n| n.name).collect();
        assert_eq!(names, ["width", "depth", "ratio"]);
        assert!(source.text().contains("# the depth\n[notations.depth]"));
        source.move_entry("width", None).expect("moved back");
        assert_eq!(source.set().expect("reads").notations[2].name, "width");
    }

    #[test]
    fn a_file_that_does_not_exist_yet_is_made() {
        let mut source = NotationSource::parse("");
        source.put(None, notation("speed", "u")).expect("added");
        assert_eq!(NotationSource::parse(source.text()).set().expect("reads").notations.len(), 1);
    }

    #[test]
    fn a_change_the_set_refuses_leaves_the_text() {
        let mut source = NotationSource::parse(FILE);
        assert!(source.put(None, notation("depth", "x")).is_err(), "a name is taken");
        assert_eq!(source.text(), FILE);
    }
}
