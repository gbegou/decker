//! What a notation file holds, as plain data: the types, with nothing they can do but
//! answer simple questions about themselves.
//!
//! Two kinds of "per" run through them. A [`Rendered`] is a text per format (Typst, LaTeX);
//! a [`Translated`] is a [`Rendered`] per language. Symbols, units, descriptions, titles and
//! the forms of acronyms are all [`Translated`], and are all read the same way: the wanted
//! language, else the default language of the file. A symbol the same in every language is
//! simply one entry, in the default language.

/// A text written once per target format.
///
/// A symbol is not written the same in LaTeX (`\delta`) and in Typst (`delta`), so both
/// spellings are kept side by side.
// `derive` asks the compiler to write the usual code for a type: `Debug` prints it in test
// failures, `Clone` copies it, `PartialEq` and `Eq` compare two values with `==`, and
// `Default` builds the empty value (`Rendered::default()`, two empty strings).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rendered {
    /// The text for LaTeX.
    pub latex: String,
    /// The text for Typst.
    pub typst: String,
}

impl Rendered {
    /// The same text in every format.
    ///
    /// `impl Into<String>` lets the caller pass a `&str` or a `String`: anything that can
    /// be turned into a `String`.
    pub fn both(text: impl Into<String>) -> Self {
        let text = text.into();
        Self { latex: text.clone(), typst: text }
    }

    /// Whether there is no text in any format.
    pub fn is_empty(&self) -> bool {
        self.latex.is_empty() && self.typst.is_empty()
    }
}

/// A text written once per language, as (language, text) pairs in the order of the file.
///
/// This is a "tuple struct": a struct whose only field has no name and is reached as `.0`.
/// A list of pairs is used instead of a map because there are two or three languages at
/// most and their order in the file is to be kept.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Translated(pub Vec<(String, Rendered)>);

impl Translated {
    /// The text in `language`, else in `fallback`; `None` without either. A translation
    /// that is empty counts as missing.
    ///
    /// ```
    /// use decker_science::notations::{Rendered, Translated};
    ///
    /// let title = Translated(vec![("en".into(), Rendered::both("Symbols"))]);
    /// assert_eq!(title.resolve("fr", "en"), Some(&Rendered::both("Symbols")));
    /// assert_eq!(title.resolve("fr", "de"), None);
    /// ```
    pub fn resolve(&self, language: &str, fallback: &str) -> Option<&Rendered> {
        let get = |wanted: &str| self.0.iter().find(|(l, text)| l == wanted && !text.is_empty()).map(|(_, text)| text);
        get(language).or_else(|| get(fallback))
    }

    /// Whether there is no text in any language.
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|(_, text)| text.is_empty())
    }

    /// A text that is the same in every language: one entry, in `default`, the default
    /// language of the file. Readers fall back on it for every other language.
    ///
    /// ```
    /// use decker_science::notations::{Rendered, Translated};
    ///
    /// let symbol = Translated::single("en", Rendered::both("u"));
    /// assert_eq!(symbol.resolve("fr", "en"), Some(&Rendered::both("u")));
    /// ```
    pub fn single(default: &str, text: Rendered) -> Self {
        Translated(vec![(default.to_string(), text)])
    }

    /// The text written for exactly `language`, without falling back; `None` when there is
    /// none or it is empty.
    pub fn exact(&self, language: &str) -> Option<&Rendered> {
        self.0.iter().find(|(one, text)| one == language && !text.is_empty()).map(|(_, text)| text)
    }

    /// Sets the text of `language`, keeping the others; an empty text takes the language
    /// out. A new language goes last.
    pub fn put(&mut self, language: &str, text: Rendered) {
        match self.0.iter().position(|(one, _)| one == language) {
            Some(at) if text.is_empty() => {
                self.0.remove(at);
            }
            Some(at) => self.0[at].1 = text,
            None if !text.is_empty() => self.0.push((language.to_string(), text)),
            None => {}
        }
    }
}

/// The fields of a section that decker does not know, by name, each with its value as TOML writes it. They come from
/// another program, or from a newer decker: they are kept, and told in the Problems panel.
pub type Unread = std::collections::BTreeMap<String, String>;

/// A template applied to symbols, so that all vectors, say, change look in one place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Style {
    /// The name of the style: the name of the function (Typst) or command (LaTeX) made
    /// from it.
    pub name: String,
    /// What is written around a symbol; `#1` stands for the symbol (`bold(#1)`).
    pub template: Rendered,
    /// What the style is for, for the person who edits the file.
    pub description: Translated,
    /// The fields decker does not know: see [`Unread`].
    pub unread: Unread,
}

/// A section of the lists (the nomenclature, the list of acronyms).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Group {
    /// The path of the group, its levels set apart by dots: `symbols.greek` is the group
    /// `greek` inside the group `symbols`.
    pub key: String,
    /// The heading printed above the group's entries.
    pub title: Translated,
    /// The fields decker does not know: see [`Unread`].
    pub unread: Unread,
}

/// A notation: a symbol with a name, used in formulas by that name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Notation {
    /// The name the notation is used by: `$velocity$` in Typst, `\velocity` in LaTeX.
    pub name: String,
    /// The key of its [`Group`]; empty for a notation in no group.
    pub group: String,
    /// The name of the [`Style`] applied to its symbol; empty for none.
    pub style: String,
    /// How many arguments the symbol takes (`#1`, `#2`…): above zero, the notation is a
    /// function (`norm(x)`).
    pub arguments: u8,
    /// What orders it in its list, instead of its name.
    pub sort: String,
    /// The keywords a document selects entries by (see
    /// [`NotationSet::subset`](super::NotationSet::subset)).
    pub keywords: Vec<String>,
    /// The symbol itself, per language: usually one text, in the default language, which
    /// every other language falls back on.
    pub symbol: Translated,
    /// What the notation stands for, as printed in the nomenclature.
    pub description: Translated,
    /// Its units, as printed in the nomenclature; empty for none. Per language like the
    /// symbol, since decimal and unit conventions differ between languages.
    pub units: Translated,
    /// The fields decker does not know: see [`Unread`].
    pub unread: Unread,
}

/// An acronym (long form at its first use, short afterwards) or an abbreviation (always
/// its short form).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Acronym {
    /// The name it is used by: `@cfd` in a text.
    pub name: String,
    /// The key of its [`Group`]; empty for an acronym in no group.
    pub group: String,
    /// What orders it in its list, instead of its name.
    pub sort: String,
    /// The keywords a document selects entries by.
    pub keywords: Vec<String>,
    /// The short form: "CFD".
    pub short: Translated,
    /// The long form: "computational fluid dynamics".
    pub long: Translated,
    /// A longer explanation, printed in the list after the long form.
    pub description: Translated,
    /// Whether this is an abbreviation, which never prints its long form in the text.
    pub abbreviation: bool,
    /// The fields decker does not know: see [`Unread`].
    pub unread: Unread,
}

/// What a notation file holds.
///
/// The ways of reading, checking, changing and writing a set are methods of this type,
/// written in the other files of this module, one topic per file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotationSet {
    /// The languages of the descriptions; the first is the default.
    pub languages: Vec<String>,
    /// The styles, in the order of the file.
    pub styles: Vec<Style>,
    /// The sections of the lists, parents before their children.
    pub groups: Vec<Group>,
    /// The notations, in the order of the file.
    pub notations: Vec<Notation>,
    /// The acronyms and the abbreviations, in the order of the file.
    pub acronyms: Vec<Acronym>,
    /// The fields decker does not know: see [`Unread`].
    pub unread: Unread,
}

// `Default` is written by hand here, not derived, because the empty set is not "nothing
// everywhere": it has one language, English.
impl Default for NotationSet {
    fn default() -> Self {
        Self {
            languages: vec!["en".into()],
            styles: vec![],
            groups: vec![],
            notations: vec![],
            acronyms: vec![],
            unread: Unread::new(),
        }
    }
}

impl NotationSet {
    /// The language of a text written without saying which: the first of the file.
    pub fn default_language(&self) -> &str {
        // `first()` gives an `Option<&String>`; `map_or` turns it into a `&str`, with
        // English for a set that has no language at all (which `problems` reports).
        self.languages.first().map_or("en", String::as_str)
    }

    /// The names of the acronyms and abbreviations.
    pub fn acronym_names(&self) -> Vec<String> {
        self.acronyms.iter().map(|acronym| acronym.name.clone()).collect()
    }

    /// The fields decker does not know, each with the names of what has it: none for one of the file itself.
    pub fn unread(&self) -> std::collections::BTreeMap<&str, Vec<&str>> {
        let of_styles = self.styles.iter().map(|one| (one.name.as_str(), &one.unread));
        let of_groups = self.groups.iter().map(|one| (one.key.as_str(), &one.unread));
        let of_notations = self.notations.iter().map(|one| (one.name.as_str(), &one.unread));
        let of_acronyms = self.acronyms.iter().map(|one| (one.name.as_str(), &one.unread));
        let mut fields: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
        for (name, unread) in of_styles.chain(of_groups).chain(of_notations).chain(of_acronyms) {
            for field in unread.keys() {
                fields.entry(field).or_default().push(name);
            }
        }
        for field in self.unread.keys() {
            fields.entry(field).or_default();
        }
        fields
    }

    /// The keywords of the entries, each once, sorted.
    pub fn keywords(&self) -> Vec<String> {
        let of_notations = self.notations.iter().flat_map(|notation| &notation.keywords);
        let of_acronyms = self.acronyms.iter().flat_map(|acronym| &acronym.keywords);
        // A `BTreeSet` is a set kept sorted: collecting into it drops what comes twice
        // and orders the rest.
        let keywords: std::collections::BTreeSet<&String> = of_notations.chain(of_acronyms).collect();
        keywords.into_iter().cloned().collect()
    }
}

/// A style, a notation or an acronym, as one value: what the editing methods take.
///
/// An `enum` is a type whose value is one of several cases ("variants"), each carrying its
/// own data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A style.
    Style(Style),
    /// A notation.
    Notation(Notation),
    /// An acronym or an abbreviation.
    Acronym(Acronym),
}

impl Entry {
    /// The fields decker does not know.
    pub fn unread(&self) -> &Unread {
        match self {
            Entry::Style(style) => &style.unread,
            Entry::Notation(notation) => &notation.unread,
            Entry::Acronym(acronym) => &acronym.unread,
        }
    }

    /// The same, to change them.
    pub(super) fn unread_mut(&mut self) -> &mut Unread {
        match self {
            Entry::Style(style) => &mut style.unread,
            Entry::Notation(notation) => &mut notation.unread,
            Entry::Acronym(acronym) => &mut acronym.unread,
        }
    }

    /// The name of the entry.
    pub fn name(&self) -> &str {
        // `match` looks at which variant the value is; each arm binds the data inside.
        match self {
            Entry::Style(style) => &style.name,
            Entry::Notation(notation) => &notation.name,
            Entry::Acronym(acronym) => &acronym.name,
        }
    }
}
