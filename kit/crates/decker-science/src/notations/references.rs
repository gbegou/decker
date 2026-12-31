//! References between entries: a text may use another entry by writing `@{name}`.
//!
//! The symbol of a Reynolds number, say, is written `italic("Re")_(@{thickness})`, so that
//! changing the symbol of the thickness changes it there too. This file finds those
//! references, and answers the questions built on them: who uses whom, in which order the
//! entries must be defined, and which entries a choice of keywords brings along.

use std::collections::HashSet;

use super::model::{Acronym, Notation, NotationSet, Rendered, Style, Translated};

/// Finds the first reference `@{name}` in `text`, and gives the text before it, the name,
/// and the text after it. `None` when there is no reference.
///
/// An `@{` that is not followed by a name (letters and dots) and a `}` is ordinary text:
/// it is skipped, and stays in the text before the reference.
///
/// The three `&str` given back are slices of `text`: they borrow from it, nothing is
/// copied.
pub(super) fn next_reference(text: &str) -> Option<(&str, &str, &str)> {
    let mut from = 0;
    // `while let` loops for as long as the pattern matches: here, while an `@{` is found.
    while let Some(found) = text[from..].find("@{") {
        let open = from + found;
        let after = &text[open + 2..];
        if let Some(close) = after.find('}') {
            let name = &after[..close];
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic() || c == '.') {
                return Some((&text[..open], name, &after[close + 1..]));
            }
        }
        from = open + 2;
    }
    None
}

/// The names `text` refers to with `@{name}`, in order.
///
/// ```
/// use decker_science::notations::references;
///
/// assert_eq!(references("Based on @{thickness} and @{blq.re}"), ["thickness", "blq.re"]);
/// assert!(references("@{x1} and @{}").is_empty(), "a name is made of letters");
/// ```
pub fn references(text: &str) -> Vec<String> {
    let mut names = vec![];
    let mut rest = text;
    while let Some((_, name, after)) = next_reference(rest) {
        names.push(name.to_string());
        rest = after;
    }
    names
}

/// `text` where each reference to `old` is a reference to `new`.
pub(super) fn rename_in(text: &mut String, old: &str, new: &str) {
    // In `format!`, `{{` and `}}` are how a brace itself is written.
    *text = text.replace(&format!("@{{{old}}}"), &format!("@{{{new}}}"));
}

impl Rendered {
    /// The names both spellings refer to.
    pub(super) fn references(&self) -> Vec<String> {
        let mut names = references(&self.latex);
        names.extend(references(&self.typst));
        names
    }

    /// Renames the references to `old` in both spellings.
    pub(super) fn rename(&mut self, old: &str, new: &str) {
        rename_in(&mut self.latex, old, new);
        rename_in(&mut self.typst, old, new);
    }
}

impl Translated {
    /// The names the text refers to, in any language.
    pub(super) fn references(&self) -> Vec<String> {
        self.0.iter().flat_map(|(_, text)| text.references()).collect()
    }

    /// Renames the references to `old` in every language.
    pub(super) fn rename(&mut self, old: &str, new: &str) {
        for (_, text) in &mut self.0 {
            text.rename(old, new);
        }
    }
}

/// A style, a notation or an acronym of a set, looked at without copying it.
///
/// The `'a` is a lifetime: it says that this value borrows from a [`NotationSet`] and
/// cannot outlive it. Styles, notations and acronyms share their names and refer to each
/// other, so many questions are asked of "an item" whatever its kind.
#[derive(Clone, Copy)]
pub(super) enum Item<'a> {
    /// A style.
    Style(&'a Style),
    /// A notation.
    Notation(&'a Notation),
    /// An acronym or an abbreviation.
    Acronym(&'a Acronym),
}

impl<'a> Item<'a> {
    /// The name of the item.
    pub(super) fn name(&self) -> &'a str {
        match self {
            Item::Style(style) => &style.name,
            Item::Notation(notation) => &notation.name,
            Item::Acronym(acronym) => &acronym.name,
        }
    }

    /// The names the item uses: its references, and for a notation its style.
    pub(super) fn references(&self) -> Vec<String> {
        match self {
            Item::Style(style) => [style.template.references(), style.description.references()].concat(),
            Item::Notation(notation) => {
                let mut names = if notation.style.is_empty() { vec![] } else { vec![notation.style.clone()] };
                names.extend(notation.symbol.references());
                names.extend(notation.description.references());
                names.extend(notation.units.references());
                names
            }
            Item::Acronym(acronym) => {
                [acronym.short.references(), acronym.long.references(), acronym.description.references()].concat()
            }
        }
    }

    /// Whether the item is used as a function: a style, or a notation with arguments.
    pub(super) fn takes_arguments(&self) -> bool {
        // `matches!` is true when the value fits the pattern; the `if` adds a condition
        // on what the pattern bound.
        matches!(self, Item::Style(_)) || matches!(self, Item::Notation(notation) if notation.arguments > 0)
    }
}

impl NotationSet {
    /// Styles, notations and acronyms, in that order.
    pub(super) fn items(&self) -> Vec<Item<'_>> {
        let styles = self.styles.iter().map(Item::Style);
        let notations = self.notations.iter().map(Item::Notation);
        styles.chain(notations).chain(self.acronyms.iter().map(Item::Acronym)).collect()
    }

    /// The style, notation or acronym called `name`.
    pub(super) fn item(&self, name: &str) -> Option<Item<'_>> {
        self.items().into_iter().find(|item| item.name() == name)
    }

    /// The names of the entries and styles that use `name`.
    pub fn users(&self, name: &str) -> Vec<String> {
        self.items()
            .into_iter()
            .filter(|item| item.name() != name && item.references().iter().any(|used| used == name))
            .map(|item| item.name().to_string())
            .collect()
    }

    /// The styles and entries, each after the items it uses (else in the order of the
    /// file): the order in which Typst and LaTeX need their definitions.
    pub(super) fn ordered(&self) -> Vec<Item<'_>> {
        let mut done = vec![];
        for item in self.items() {
            self.visit(item.name(), &mut done, &mut vec![]);
        }
        done.iter().filter_map(|name| self.item(name)).collect()
    }

    /// Adds `name` to `done`, after everything it uses. `path` holds the names being
    /// visited, from the first one down to this one: meeting one of them again means the
    /// entries refer to each other in a circle, and the visit stops there.
    ///
    /// The function calls itself (it is "recursive"): once for each name used.
    fn visit(&self, name: &str, done: &mut Vec<String>, path: &mut Vec<String>) {
        if done.iter().any(|d| d == name) || path.iter().any(|p| p == name) {
            return;
        }
        // `let … else` binds when the pattern matches and leaves the function otherwise.
        let Some(item) = self.item(name) else { return };
        path.push(name.to_string());
        for used in item.references() {
            self.visit(&used, done, path);
        }
        path.pop();
        done.push(name.to_string());
    }

    /// The set of the entries selected by `keywords`: those with one of them or with no keyword at
    /// all, and the entries they use. Every entry when `keywords` is empty. Styles, groups and
    /// languages are kept.
    ///
    /// ```
    /// use decker_science::NotationSet;
    ///
    /// let set = NotationSet::from_toml(
    ///     "[notations.speed]\nsymbol = 'c'\nkeywords = ['waves']\n[notations.depth]\nsymbol = 'h'\nkeywords = ['tank']\n",
    /// )?;
    /// let waves = set.subset(&["waves".to_string()]);
    /// assert_eq!(waves.notations.len(), 1);
    /// assert_eq!(waves.notations[0].name, "speed");
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    pub fn subset(&self, keywords: &[String]) -> NotationSet {
        if keywords.is_empty() {
            return self.clone();
        }
        let selected =
            |of_entry: &[String]| of_entry.is_empty() || of_entry.iter().any(|keyword| keywords.contains(keyword));
        let notations = self.notations.iter().filter(|n| selected(&n.keywords)).map(|n| n.name.clone());
        let acronyms = self.acronyms.iter().filter(|a| selected(&a.keywords)).map(|a| a.name.clone());
        // The names still to look at; each brings the names it uses.
        let mut pending: Vec<String> = notations.chain(acronyms).collect();
        let mut names: HashSet<String> = HashSet::new();
        while let Some(name) = pending.pop() {
            // `insert` says whether the name is new: one seen before is not followed again.
            if names.insert(name.clone()) {
                if let Some(item) = self.item(&name) {
                    pending.extend(item.references());
                }
            }
        }
        NotationSet {
            notations: self.notations.iter().filter(|n| names.contains(&n.name)).cloned().collect(),
            acronyms: self.acronyms.iter().filter(|a| names.contains(&a.name)).cloned().collect(),
            // "Struct update": the fields not named above are taken from this value.
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_at_sign_that_opens_no_name_is_ordinary_text() {
        assert_eq!(next_reference("a @{bb} c"), Some(("a ", "bb", " c")));
        assert_eq!(next_reference("@{ @{} @{x1} @{bb}"), Some(("@{ @{} @{x1} ", "bb", "")));
        assert_eq!(next_reference("@{never closed"), None);
        assert_eq!(next_reference("é@{é}"), None);
        assert_eq!(references("@{aa}@{blq.re} @{aa}"), ["aa", "blq.re", "aa"]);
    }

    #[test]
    fn a_rename_changes_the_references_and_nothing_else() {
        let mut text = "@{depth} and @{depths}, depth".to_string();
        rename_in(&mut text, "depth", "height");
        assert_eq!(text, "@{height} and @{depths}, depth");
    }

    #[test]
    fn the_users_of_an_entry_are_those_that_refer_to_it_or_have_it_as_style() {
        let set = NotationSet::from_toml(
            "[styles.vect]\ntemplate = 'bold(#1)'\n[notations.depth]\nsymbol = 'h'\n\
             [notations.speed]\nstyle = 'vect'\nsymbol = 'c'\ndescription = 'Speed over @{depth}'\n\
             [acronyms.sw]\nshort = 'SW'\nlong = 'shallow water (small @{depth})'\n",
        )
        .unwrap();
        assert_eq!(set.users("depth"), ["speed", "sw"]);
        assert_eq!(set.users("vect"), ["speed"]);
        assert!(set.users("speed").is_empty());
    }

    #[test]
    fn entries_that_refer_to_each_other_in_a_circle_are_still_all_ordered() {
        let mut set = NotationSet::default();
        for (name, symbol) in [("aa", "@{bb}"), ("bb", "@{aa}"), ("cc", "@{aa}")] {
            let symbol = Translated::single("en", Rendered::both(symbol));
            set.notations.push(Notation { name: name.into(), symbol, ..Default::default() });
        }
        let order: Vec<&str> = set.ordered().iter().map(Item::name).collect();
        assert_eq!(order, ["bb", "aa", "cc"]);
    }
}
