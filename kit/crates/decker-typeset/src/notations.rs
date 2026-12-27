//! The entries of the notations that Typst cannot read, found before a document uses them.
//!
//! The notations of a document are one module of Typst, and Typst stops at the first mistake: a symbol
//! that uses a name nobody knows, or a description with `$vect()$` where `vect` takes an argument, would
//! cost the document its pages. So the module is tried alone, once, when the file is read. The entry it
//! stops at is shown by its name, or its text as it is typed, and the others stay.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use decker_science::notations::{NotationSet, Rendered, Translated, NOTATIONS_MODULE};

use typst::syntax::Source;

use crate::engine::{Diagnostic, Engine};
use crate::files::Files;

/// An entry that Typst cannot read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenNotation {
    /// Its name, or the key of the group.
    pub name: String,
    /// What is wrong.
    pub message: String,
    /// Whether it is the symbol, the template or the forms, which the text prints. Otherwise it is a
    /// text that only the lists have: a description, a title.
    pub is_definition: bool,
}

/// The engine that tries the notations. It keeps nothing of the documents.
static ENGINE: LazyLock<Engine> = LazyLock::new(Engine::new);

/// The set with what Typst cannot read put as plain words, and what that was. `None` when all is well.
///
/// ```
/// use decker_science::NotationSet;
///
/// let set = NotationSet::from_toml("[notations.good]\nsymbol = 'x'\n[notations.bad]\nsymbol = 'nosuchname'\n")?;
/// let (_, broken) = decker_typeset::readable_notations(&set).expect("one is broken");
/// assert_eq!((broken.len(), broken[0].name.as_str()), (1, "bad"));
/// # Ok::<(), decker_science::NotationError>(())
/// ```
#[must_use]
pub fn readable_notations(set: &NotationSet) -> Option<(NotationSet, Vec<BrokenNotation>)> {
    let mut set = set.clone();
    let mut broken = Vec::new();
    let mut done = BTreeSet::new();
    for language in set.languages.clone() {
        // Each round puts one thing right: what is left when nothing more can be is for `typeset.rs`.
        while let Some((found, message)) = first_mistake(&set, &language) {
            if !done.insert(found.clone()) {
                break;
            }
            put_right(&mut set, &found);
            let is_definition = matches!(found, Found::Definition(_));
            let (Found::Definition(name) | Found::Entry(name) | Found::Title(name)) = found;
            broken.push(BrokenNotation { name, message, is_definition });
        }
    }
    (!broken.is_empty()).then_some((set, broken))
}

/// Where a mistake is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Found {
    /// In the definition of an entry, by its name in one word.
    Definition(String),
    /// In what a list says of an entry.
    Entry(String),
    /// In the title of a group, by its key.
    Title(String),
}

/// The first thing Typst refuses in the module of a set.
fn first_mistake(set: &NotationSet, language: &str) -> Option<(Found, String)> {
    let files = set.to_typst_files(language);
    let modules: Vec<(&str, &str)> = files.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    let source = format!("#import \"{NOTATIONS_MODULE}\"");
    // Code that may never end is tried apart, with the document that uses it (`rehearsal.rs`).
    if !crate::own_code::pieces(&Source::detached(source.as_str()), &modules).is_empty() {
        return None;
    }
    let errors = ENGINE.compile_aside(&source, &Files::none(), &modules, None).err()?;
    errors.0.iter().find_map(|error| Some((found_at(error, &modules)?, said(&error.message))))
}

/// What Typst says, in words for someone who has never seen the module.
fn said(message: &str) -> String {
    if message.starts_with("missing argument: arg") {
        return String::from("a notation in it needs an argument, as in `vect(u)`");
    }
    message.to_string()
}

/// What the line of a mistake is about. `NotationSet::to_typst` writes the definition of an entry from
/// `#let name =`, what a list says of it from `(name: "…"`, and a title after the key of its group.
fn found_at(error: &Diagnostic, modules: &[(&str, &str)]) -> Option<Found> {
    let file = error.file.as_deref()?;
    let (_, text) = modules.iter().find(|(name, _)| *name == file)?;
    let above: Vec<&str> = text.lines().take(error.line?).collect();
    let quoted = |rest: &str| rest.split('"').next().map(String::from);
    // From the mistake up: a symbol may be typed on several lines.
    above.iter().rev().find_map(|line| {
        let line = line.trim_start();
        if let Some(rest) = line.strip_prefix("#let ") {
            return rest.split_whitespace().next().map(|name| Found::Definition(name.to_string()));
        }
        if let Some(rest) = line.strip_prefix("(name: \"") {
            return quoted(rest).map(Found::Entry);
        }
        line.strip_prefix("key: \"").and_then(quoted).map(Found::Title)
    })
}

/// Puts plain words where the mistake is.
fn put_right(set: &mut NotationSet, found: &Found) {
    use decker_science::notations::flat_name;
    match found {
        Found::Definition(name) => {
            // In a formula, letters between quotes are words.
            let named = Rendered { latex: String::new(), typst: format!("\"{name}\"") };
            for style in set.styles.iter_mut().filter(|one| flat_name(&one.name) == *name) {
                style.template.typst = String::from("#1");
            }
            for notation in set.notations.iter_mut().filter(|one| flat_name(&one.name) == *name) {
                notation.style.clear();
                notation.symbol = Translated(vec![(set.languages[0].clone(), named.clone())]);
            }
            for acronym in set.acronyms.iter_mut().filter(|one| flat_name(&one.name) == *name) {
                as_typed(&mut acronym.short);
                as_typed(&mut acronym.long);
            }
        }
        Found::Entry(name) => {
            for notation in set.notations.iter_mut().filter(|one| one.name == *name) {
                as_typed(&mut notation.description);
                as_typed(&mut notation.units);
            }
            for acronym in set.acronyms.iter_mut().filter(|one| one.name == *name) {
                as_typed(&mut acronym.description);
            }
        }
        Found::Title(key) => {
            set.groups.iter_mut().filter(|one| one.key == *key).for_each(|group| as_typed(&mut group.title));
        }
    }
}

/// Makes a text print letter for letter: in Typst, a string.
fn as_typed(text: &mut Translated) {
    for (_, form) in &mut text.0 {
        // `{:?}` writes a text between quotes, with a backslash before those inside it.
        form.typst = format!("#{:?}", form.typst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_broken_entry_is_named_and_the_others_stay() {
        let set = NotationSet::from_toml(
            "languages = ['en', 'fr']\n[groups.wall]\ntitle = 'At $nowall$'\n\
             [notations.vect]\nsymbol = 'bold(#1)'\ndescription = 'Vector'\n\
             [notations.norm]\nsymbol = 'x'\ndescription = 'Norm of $vect()$'\n\
             [notations.blq.bad]\nsymbol = 'nosuchname'\ngroup = 'wall'\n\
             [notations.good]\nsymbol = 'y'\ndescription = 'Good'\n\
             [acronyms.abc]\nshort = 'ABC'\nlong = 'a $nob$ c'\n",
        )
        .expect("a valid set");
        let (mended, broken) = readable_notations(&set).expect("four are broken");
        let mut names: Vec<&str> = broken.iter().map(|one| one.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["abc", "blqbad", "norm", "wall"], "{broken:?}");
        assert!(broken.iter().any(|one| one.message.contains("vect(u)")), "{broken:?}");
        assert_eq!(readable_notations(&mended), None);
        assert_eq!(
            mended.notations.iter().find(|one| one.name == "good"),
            set.notations.iter().find(|one| one.name == "good")
        );
    }

    #[test]
    fn a_sound_set_is_left_alone() {
        let set = NotationSet::from_toml("[notations.speed]\nsymbol = 'u'\nunits = 'm s^-1'\n").expect("a valid set");
        assert_eq!(readable_notations(&set), None);
    }
}
