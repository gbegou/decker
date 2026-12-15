//! What is wrong with a set of notations: names, references, groups, missing texts.
//!
//! A problem is data, not an error: a set with problems can still be shown and corrected.
//! [`NotationSet::from_toml`] refuses a file with problems, and the editing methods refuse
//! a change that would create one, both with
//! [`NotationError::Invalid`](super::NotationError::Invalid).

use std::collections::HashSet;
use std::fmt;

use super::model::{NotationSet, Translated};
use super::names::{flat_name, valid_name};
use super::references::Item;

/// What a [`Problem`] is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// A key at the top of the file: `languages`, `notations`.
    Key(String),
    /// A group, by its key.
    Group(String),
    /// A style, a notation or an acronym, by its name, when its kind does not matter.
    Entry(String),
    /// A style of the file being read, by its name.
    Style(String),
    /// A notation of the file being read, by its name.
    Notation(String),
    /// An acronym of the file being read, by its name.
    Acronym(String),
    /// An abbreviation of the file being read, by its name.
    Abbreviation(String),
}

impl Place {
    /// The key, or the name, without its kind.
    pub fn name(&self) -> &str {
        // `|` between patterns: one arm for several variants that hold the same thing.
        match self {
            Place::Key(name)
            | Place::Group(name)
            | Place::Entry(name)
            | Place::Style(name)
            | Place::Notation(name)
            | Place::Acronym(name)
            | Place::Abbreviation(name) => name,
        }
    }
}

// `Display` is the trait behind `{}` in `format!` and behind `.to_string()`: implementing
// it says how a `Place` is written in a message. (A trait is a set of functions a type
// promises to have.)
impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `{name:?}` writes the name between quotes, as Rust would in source code.
        match self {
            Place::Key(name) => write!(f, "{name}"),
            Place::Group(name) => write!(f, "group {name:?}"),
            Place::Entry(name) => write!(f, "{name:?}"),
            Place::Style(name) => write!(f, "style {name:?}"),
            Place::Notation(name) => write!(f, "notation {name:?}"),
            Place::Acronym(name) => write!(f, "acronym {name:?}"),
            Place::Abbreviation(name) => write!(f, "abbreviation {name:?}"),
        }
    }
}

/// One thing wrong with a set of notations or with a notation file.
///
/// Written with `{}` or `.to_string()`, it is one line: the place, a colon, the message.
///
/// ```
/// use decker_science::notations::{Place, Problem};
///
/// let problem = Problem::new(Place::Entry("speed".into()), "the symbol is missing");
/// assert_eq!(problem.to_string(), "\"speed\": the symbol is missing");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// What the problem is about.
    pub place: Place,
    /// What is wrong with it.
    pub message: String,
}

impl Problem {
    /// A problem at `place`.
    pub fn new(place: Place, message: impl Into<String>) -> Self {
        Self { place, message: message.into() }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.message)
    }
}

/// The problems in one line, a semicolon between them: the message of
/// [`NotationError::Invalid`](super::NotationError::Invalid).
pub(super) fn join(problems: &[Problem]) -> String {
    problems.iter().map(Problem::to_string).collect::<Vec<_>>().join("; ")
}

impl NotationSet {
    /// What is wrong with the set, one [`Problem`] each; empty when the set is valid.
    ///
    /// ```
    /// use decker_science::notations::{Notation, NotationSet};
    ///
    /// let mut set = NotationSet::default();
    /// set.notations.push(Notation { name: "speed".into(), ..Default::default() });
    /// let problems = set.problems();
    /// assert_eq!(problems.len(), 1);
    /// assert_eq!(problems[0].to_string(), "\"speed\": the symbol is missing");
    /// ```
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = vec![];
        if self.languages.is_empty() {
            out.push(Problem::new(Place::Key("languages".into()), "at least one language is needed"));
        }
        self.name_problems(&mut out);
        self.group_problems(&mut out);
        for item in self.items() {
            self.item_problems(item, &mut out);
        }
        self.circle_problems(&mut out);
        out
    }

    /// Names that cannot be names, and names used twice.
    fn name_problems(&self, out: &mut Vec<Problem>) {
        // Two sets of names seen so far: as written, and in one word.
        let (mut seen, mut flat) = (HashSet::new(), HashSet::new());
        for item in self.items() {
            let name = item.name();
            let place = Place::Entry(name.to_string());
            if !valid_name(name) {
                out.push(Problem::new(
                    place.clone(),
                    "a name is two letters or more, without digits or signs, with at most one prefix (blq.thickness)",
                ));
            }
            if !seen.insert(name.to_string()) {
                out.push(Problem::new(place, "the name is used twice"));
            } else if !flat.insert(flat_name(name)) {
                // LaTeX has no prefixes: \blqthickness must be one command.
                let message = format!("written in one word ({}), it is another entry's name", flat_name(name));
                out.push(Problem::new(place, message));
            }
        }
    }

    /// Groups whose parent group does not exist.
    fn group_problems(&self, out: &mut Vec<Problem>) {
        for group in &self.groups {
            // `rsplit_once` cuts at the last dot: what is before it is the parent's key.
            if let Some((parent, _)) = group.key.rsplit_once('.') {
                if !self.has_group(parent) {
                    let message = format!("its parent {parent:?} is missing");
                    out.push(Problem::new(Place::Group(group.key.clone()), message));
                }
            }
        }
    }

    /// Whether a group has this key.
    fn has_group(&self, key: &str) -> bool {
        self.groups.iter().any(|group| group.key == key)
    }

    /// What is wrong with one style, notation or acronym on its own.
    fn item_problems(&self, item: Item<'_>, out: &mut Vec<Problem>) {
        let place = Place::Entry(item.name().to_string());
        // A closure that adds a problem at this item: it borrows `out` and `place`, so the
        // lines below only say what is wrong.
        let mut problem = |message: String| out.push(Problem::new(place.clone(), message));
        for used in item.references() {
            if self.item(&used).is_none() {
                problem(format!("refers to {used:?}, which does not exist"));
            }
        }
        let group = match item {
            Item::Notation(notation) => {
                // A symbol is needed in the default language, which every other falls back on.
                if notation.symbol.resolve(self.default_language(), self.default_language()).is_none() {
                    problem("the symbol is missing".into());
                }
                self.language_problems("symbol", &notation.symbol, &mut problem);
                self.language_problems("units", &notation.units, &mut problem);
                if !notation.style.is_empty() && !self.styles.iter().any(|style| style.name == notation.style) {
                    problem(format!("its style {:?} does not exist", notation.style));
                }
                self.language_problems("description", &notation.description, &mut problem);
                &notation.group
            }
            Item::Acronym(acronym) => {
                if acronym.short.is_empty() {
                    problem("the short form is missing".into());
                }
                if acronym.long.is_empty() {
                    problem("the long form is missing".into());
                }
                self.language_problems("short", &acronym.short, &mut problem);
                self.language_problems("long", &acronym.long, &mut problem);
                &acronym.group
            }
            Item::Style(style) => {
                if style.template.is_empty() {
                    problem("the template is missing".into());
                }
                // A style is in no group.
                return;
            }
        };
        if !group.is_empty() && !self.has_group(group) {
            problem(format!("its group {group:?} does not exist"));
        }
    }

    /// Texts written in a language the file does not list. `problem` records one.
    ///
    /// `&mut dyn FnMut(String)` is "any closure that takes a `String` and may change what
    /// it borrowed": the closure of [`NotationSet::item_problems`] is passed here.
    fn language_problems(&self, field: &str, text: &Translated, problem: &mut dyn FnMut(String)) {
        for (language, _) in &text.0 {
            if !self.languages.contains(language) {
                problem(format!("{field} is written in {language:?}, not a language of the file"));
            }
        }
    }

    /// Entries that use themselves, directly or through others: Typst and LaTeX could not
    /// define them.
    fn circle_problems(&self, out: &mut Vec<Problem>) {
        for item in self.items() {
            // Follow everything the item uses, and what those use, until its own name
            // comes back or nothing new is left.
            let mut pending = item.references();
            let mut visited = HashSet::new();
            while let Some(name) = pending.pop() {
                if name == item.name() {
                    let place = Place::Entry(item.name().to_string());
                    out.push(Problem::new(place, "refers to itself, directly or through other entries"));
                    break;
                }
                if visited.insert(name.clone()) {
                    if let Some(used) = self.item(&name) {
                        pending.extend(used.references());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_is_written_as_its_place_then_its_message() {
        let written = |place: Place| Problem::new(place, "must be a table").to_string();
        assert_eq!(written(Place::Key("notations".into())), "notations: must be a table");
        assert_eq!(written(Place::Group("sym.greek".into())), "group \"sym.greek\": must be a table");
        assert_eq!(written(Place::Entry("speed".into())), "\"speed\": must be a table");
        assert_eq!(written(Place::Style("vect".into())), "style \"vect\": must be a table");
        assert_eq!(written(Place::Notation("speed".into())), "notation \"speed\": must be a table");
        assert_eq!(written(Place::Acronym("cfd".into())), "acronym \"cfd\": must be a table");
        assert_eq!(written(Place::Abbreviation("wrt".into())), "abbreviation \"wrt\": must be a table");
    }

    #[test]
    fn a_place_gives_its_name_without_its_kind() {
        assert_eq!(Place::Abbreviation("wrt".into()).name(), "wrt");
        assert_eq!(Place::Group("sym.greek".into()).name(), "sym.greek");
    }

    #[test]
    fn a_valid_set_has_no_problem_and_each_mistake_has_one() {
        let mut set = NotationSet::from_toml(
            "[groups.sym]\ntitle = 'Symbols'\n[notations.depth]\ngroup = 'sym'\nsymbol = 'h'\n\
             [acronyms.cfd]\nshort = 'CFD'\nlong = 'computational fluid dynamics'\n",
        )
        .unwrap();
        assert_eq!(set.problems(), []);
        set.notations[0].symbol = Default::default();
        set.notations[0].description = Translated(vec![("de".into(), crate::notations::Rendered::both("Tiefe"))]);
        set.acronyms[0].name = "depth".into();
        set.groups[0].key = "sym.greek".into();
        set.languages.clear();
        let problems: Vec<String> = set.problems().iter().map(Problem::to_string).collect();
        assert_eq!(
            problems,
            [
                "languages: at least one language is needed",
                "\"depth\": the name is used twice",
                "group \"sym.greek\": its parent \"sym\" is missing",
                "\"depth\": the symbol is missing",
                "\"depth\": description is written in \"de\", not a language of the file",
                "\"depth\": its group \"sym\" does not exist",
                "\"depth\": short is written in \"en\", not a language of the file",
                "\"depth\": long is written in \"en\", not a language of the file",
            ]
        );
    }
}
