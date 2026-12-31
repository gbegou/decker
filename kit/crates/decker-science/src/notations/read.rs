//! Reading a notation file (the format is described in the [module](super)).
//!
//! The text is first read as TOML by the `toml` crate, which gives a tree of tables and
//! values; this file walks that tree and builds the [`NotationSet`]. Everything wrong on
//! the way is collected as a [`Problem`], so that one reading names all the mistakes of a
//! file and not only the first.

use std::path::Path;

// `Table` is a TOML table (`[section]` or `{ key = value }`): a map from keys to values.
// `Value` is any TOML value: a string, a number, an array, a table…
use toml::{Table, Value};

use super::dimensionless::upright;
use super::model::{Acronym, Group, Notation, NotationSet, Rendered, Style, Translated, Unread};
use super::problems::{Place, Problem};
use super::{NotationError, NOTATIONS_FILE};

/// Whether a key names a format, not a language.
fn is_format(key: &str) -> bool {
    key == "latex" || key == "typst"
}

/// The string at `key`, empty when there is none or when it is not a string.
fn text_of(table: &Table, key: &str) -> String {
    // `and_then` goes on only when the value is there; `unwrap_or` gives the fallback.
    table.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

/// The keywords of an entry: the strings of its `keywords` array.
fn keywords_of(table: &Table) -> Vec<String> {
    let Some(keywords) = table.get("keywords").and_then(Value::as_array) else { return vec![] };
    keywords.iter().filter_map(|keyword| keyword.as_str().map(str::to_string)).collect()
}

/// The fields of a table that decker does not know, as they are written.
fn unread(table: &Table, known: &[&str]) -> Unread {
    let others = table.iter().filter(|(key, _)| !known.contains(&key.as_str()));
    others.map(|(key, value)| (key.clone(), value.to_string())).collect()
}

/// The languages of the file: English when the file does not say.
fn read_languages(top: &Table, problems: &mut Vec<Problem>) -> Vec<String> {
    match top.get("languages") {
        Some(Value::Array(codes)) => codes.iter().filter_map(|code| code.as_str().map(str::to_string)).collect(),
        Some(_) => {
            problems.push(Problem::new(Place::Key("languages".into()), "must be a list of language codes"));
            vec![]
        }
        None => vec!["en".into()],
    }
}

/// What reading needs all along: the default language, and the problems found so far.
struct Reader {
    /// The language of a text written without saying which.
    default: String,
    /// What is wrong with the file.
    problems: Vec<Problem>,
}

impl Reader {
    /// Records a problem.
    fn problem(&mut self, place: &Place, message: String) {
        self.problems.push(Problem::new(place.clone(), message));
    }

    /// A field written per format: a string, the same in every format, or a table with
    /// one string per format.
    fn rendered(&mut self, place: &Place, key: &str, value: &Value) -> Rendered {
        match value {
            Value::String(text) => Rendered::both(text.clone()),
            Value::Table(table) => {
                for unknown in table.keys().filter(|k| !is_format(k)) {
                    self.problem(place, format!("{key} has an unknown format {unknown:?} (expected latex, typst)"));
                }
                Rendered { latex: text_of(table, "latex"), typst: text_of(table, "typst") }
            }
            _ => {
                self.problem(place, format!("{key} must be a string or a table with keys latex and typst"));
                Rendered::default()
            }
        }
    }

    /// A field written per format that may be absent.
    fn rendered_at(&mut self, place: &Place, key: &str, table: &Table) -> Rendered {
        match table.get(key) {
            Some(value) => self.rendered(place, key, value),
            None => Rendered::default(),
        }
    }

    /// A field written per language: a value in the default language, or a table with one
    /// value per language. Each value is itself written per format (see
    /// [`Reader::rendered`]), which is why a table whose keys are all formats is one text
    /// in the default language and not a list of languages.
    fn translated(&mut self, place: &Place, key: &str, value: Option<&Value>) -> Translated {
        match value {
            None => Translated::default(),
            // The `if` after the pattern is a "guard": the arm is taken only when it holds.
            Some(Value::Table(table)) if !table.is_empty() && !table.keys().all(|k| is_format(k)) => {
                if table.keys().any(|k| is_format(k)) {
                    self.problem(
                        place,
                        format!(
                            "{key} mixes languages and formats: write {key}.<language> = {{ latex = ..., typst = ... }}"
                        ),
                    );
                    return Translated::default();
                }
                let texts = table.iter().map(|(language, text)| {
                    (language.clone(), self.rendered(place, &format!("{key}.{language}"), text))
                });
                Translated(texts.collect())
            }
            Some(value) => Translated(vec![(self.default.clone(), self.rendered(place, key, value))]),
        }
    }

    /// The table at `key` of the top of the file; an empty one when there is none.
    fn table(&mut self, top: &Table, key: &str) -> Table {
        match top.get(key) {
            Some(Value::Table(table)) => table.clone(),
            Some(_) => {
                self.problem(&Place::Key(key.to_string()), "must be a table".into());
                Table::new()
            }
            None => Table::new(),
        }
    }

    /// The entries of the table at `key`, as (name, value), names with a prefix included.
    ///
    /// `[notations.blq.thickness]` is, for TOML, a table `thickness` inside a table `blq`.
    /// So a table that lacks the entry's own `field` (`symbol`, `short`, `template`) and
    /// whose values are all tables is taken as holding the entries of prefix `blq`.
    fn entries(&mut self, top: &Table, key: &str, field: &str) -> Vec<(String, Value)> {
        let mut out = vec![];
        for (name, value) in self.table(top, key) {
            match value.as_table() {
                Some(table)
                    if !table.is_empty() && !table.contains_key(field) && table.values().all(Value::is_table) =>
                {
                    out.extend(table.iter().map(|(child, inner)| (format!("{name}.{child}"), inner.clone())));
                }
                _ => out.push((name, value)),
            }
        }
        out
    }

    /// Reads `[styles.*]`.
    fn styles(&mut self, top: &Table, styles: &mut Vec<Style>) {
        for (name, value) in self.entries(top, "styles", "template") {
            let place = Place::Style(name.clone());
            let Some(table) = value.as_table() else {
                self.problem(&place, "must be a table".into());
                continue;
            };
            let template = self.rendered_at(&place, "template", table);
            let description = self.translated(&place, "description", table.get("description"));
            let unread = unread(table, &["template", "description"]);
            styles.push(Style { name, template, description, unread });
        }
    }

    /// Reads the groups of `table`, and inside each its subgroups: in `[groups.symbols]`,
    /// every key but `title` is a subgroup. `parent` is the key of the group `table`
    /// belongs to, empty at the top.
    fn groups(&mut self, table: &Table, parent: &str, groups: &mut Vec<Group>) {
        for (name, value) in table {
            // A value that is no table is a field of the group, known or not.
            if name == "title" || (!parent.is_empty() && !value.is_table()) {
                continue;
            }
            let key = if parent.is_empty() { name.clone() } else { format!("{parent}.{name}") };
            let place = Place::Group(key.clone());
            let Some(inner) = value.as_table() else {
                self.problem(&place, "must be a table".into());
                continue;
            };
            let title = self.translated(&place, "title", inner.get("title"));
            let mut unread = unread(inner, &["title"]);
            unread.retain(|name, _| !inner.get(name).is_some_and(Value::is_table));
            groups.push(Group { key: key.clone(), title, unread });
            self.groups(inner, &key, groups);
        }
    }

    /// Reads `[notations.*]`.
    fn notations(&mut self, top: &Table, notations: &mut Vec<Notation>) {
        for (name, value) in self.entries(top, "notations", "symbol") {
            let place = Place::Notation(name.clone());
            let Some(table) = value.as_table() else {
                self.problem(&place, "must be a table".into());
                continue;
            };
            let symbol = upright(&name, self.translated(&place, "symbol", table.get("symbol")));
            // At most nine arguments, `#1` to `#9`, as in LaTeX. When the number is not
            // said, it is the highest one the symbol names: `lr(|| #1 ||)` takes one.
            // After `clamp` the number fits in a `u8`, so the fallback of `try_from` is
            // never used.
            let arguments = match table.get("arguments").and_then(Value::as_integer) {
                Some(said) => said.clamp(0, 9),
                None => i64::from(symbol.0.iter().map(|(_, text)| highest_argument(&text.typst)).max().unwrap_or(0)),
            };
            notations.push(Notation {
                group: text_of(table, "group"),
                style: text_of(table, "style"),
                arguments: u8::try_from(arguments).unwrap_or(0),
                sort: text_of(table, "sort"),
                keywords: keywords_of(table),
                symbol,
                description: self.translated(&place, "description", table.get("description")),
                units: self.translated(&place, "units", table.get("units")),
                unread: unread(
                    table,
                    &["group", "style", "arguments", "sort", "keywords", "symbol", "description", "units"],
                ),
                name,
            });
        }
    }

    /// Reads `[acronyms.*]`, or `[abbreviations.*]` when `abbreviation` is true.
    fn acronyms(&mut self, top: &Table, abbreviation: bool, acronyms: &mut Vec<Acronym>) {
        let key = if abbreviation { "abbreviations" } else { "acronyms" };
        for (name, value) in self.entries(top, key, "short") {
            let place = if abbreviation { Place::Abbreviation(name.clone()) } else { Place::Acronym(name.clone()) };
            let Some(table) = value.as_table() else {
                self.problem(&place, "must be a table".into());
                continue;
            };
            acronyms.push(Acronym {
                group: text_of(table, "group"),
                sort: text_of(table, "sort"),
                keywords: keywords_of(table),
                short: self.translated(&place, "short", table.get("short")),
                long: self.translated(&place, "long", table.get("long")),
                description: self.translated(&place, "description", table.get("description")),
                abbreviation,
                unread: unread(table, &["group", "sort", "keywords", "short", "long", "description"]),
                name,
            });
        }
    }
}

impl NotationSet {
    /// Reads a notation file's text.
    ///
    /// ```
    /// use decker_science::NotationSet;
    ///
    /// let set = NotationSet::from_toml("[notations.velocity]\nsymbol = 'u'\ndescription = 'Velocity'\n")?;
    /// assert_eq!(set.notations[0].name, "velocity");
    /// assert_eq!(set.notations[0].symbol.0[0].1.typst, "u");
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`NotationError::Toml`] when the text is not TOML, with the line of the mistake;
    /// [`NotationError::Invalid`] when it is TOML but not a valid notation file, with
    /// every [`Problem`] found.
    pub fn from_toml(text: &str) -> Result<NotationSet, NotationError> {
        let (set, mut problems) = Self::read(text, None)?;
        // A file of the right shape can still be wrong: a name used twice, a reference to
        // nothing.
        problems.extend(set.problems());
        if problems.is_empty() {
            Ok(set)
        } else {
            Err(NotationError::Invalid(problems))
        }
    }

    /// Reads some sections of a file that lists these languages. What they need and is not among them is no error.
    pub(super) fn part_of_toml(text: &str, languages: Vec<String>) -> Result<NotationSet, NotationError> {
        let (set, problems) = Self::read(text, Some(languages))?;
        if problems.is_empty() {
            Ok(set)
        } else {
            Err(NotationError::Invalid(problems))
        }
    }

    /// Reads a notation file's text as [`NotationSet::from_toml`] does, and leaves out the entries that
    /// are wrong instead of refusing them all: a document is shown with the others. Gives what is wrong.
    ///
    /// ```
    /// use decker_science::NotationSet;
    ///
    /// let (set, problems) = NotationSet::sound_in("[notations.speed]\nsymbol = 'u'\n[notations.u2]\nsymbol = 'v'\n")?;
    /// assert_eq!((set.notations.len(), problems.len()), (1, 1));
    /// assert_eq!(problems[0].place.name(), "u2");
    /// # Ok::<(), decker_science::NotationError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Those of [`NotationSet::from_toml`], when the file is not TOML or says no language.
    pub fn sound_in(text: &str) -> Result<(NotationSet, Vec<Problem>), NotationError> {
        let (mut set, mut said) = Self::read(text, None)?;
        // An entry left out can be what another refers to: until nothing is wrong.
        loop {
            said.extend(set.leave_missing_groups());
            let problems = set.problems();
            if problems.is_empty() {
                return Ok((set, said));
            }
            let left: Vec<bool> = problems.iter().map(|problem| set.leave_out(&problem.place)).collect();
            said.extend(problems);
            if !left.contains(&true) {
                return Err(NotationError::Invalid(said));
            }
        }
    }

    /// Takes the entries whose group is not in the file out of it. Gives what was wrong.
    fn leave_missing_groups(&mut self) -> Vec<Problem> {
        let mut said = Vec::new();
        let groups: Vec<String> = self.groups.iter().map(|group| group.key.clone()).collect();
        let notations = self.notations.iter_mut().map(|one| (&one.name, &mut one.group));
        let acronyms = self.acronyms.iter_mut().map(|one| (&one.name, &mut one.group));
        for (name, group) in notations.chain(acronyms).filter(|(_, group)| !group.is_empty()) {
            if !groups.contains(group) {
                said.push(Problem::new(Place::Entry(name.clone()), format!("its group {group:?} does not exist")));
                group.clear();
            }
        }
        said
    }

    /// Leaves out what is at a place: the last entry of a name, which is the one too many when it is
    /// used twice. Gives whether there was one.
    fn leave_out(&mut self, place: &Place) -> bool {
        /// Removes the last of `entries` that is named so.
        fn last<T>(entries: &mut Vec<T>, is_it: impl Fn(&T) -> bool) -> bool {
            entries.iter().rposition(is_it).map(|at| entries.remove(at)).is_some()
        }
        let name = place.name();
        match place {
            Place::Key(_) => false,
            Place::Group(_) => last(&mut self.groups, |group| group.key == name),
            _ => {
                last(&mut self.acronyms, |one| one.name == name)
                    || last(&mut self.notations, |one| one.name == name)
                    || last(&mut self.styles, |one| one.name == name)
            }
        }
    }

    /// Reads a text, and what is wrong with its shape. `languages` takes the place of those it lists.
    fn read(text: &str, languages: Option<Vec<String>>) -> Result<(NotationSet, Vec<Problem>), NotationError> {
        // `parse` reads the text as the type the variable asks for. `map_err` turns the
        // `toml` crate's error into ours, and `?` returns it to the caller at once if
        // there is one.
        let top: Table = text.parse().map_err(|error: toml::de::Error| NotationError::Toml(error.to_string()))?;
        let mut problems = vec![];
        let languages = languages.unwrap_or_else(|| read_languages(&top, &mut problems));
        let default = languages.first().cloned().unwrap_or_else(|| "en".into());
        let mut reader = Reader { default, problems };
        let known = ["version", "languages", "styles", "groups", "notations", "acronyms", "abbreviations"];
        let mut set = NotationSet { languages, unread: unread(&top, &known), ..NotationSet::default() };
        reader.styles(&top, &mut set.styles);
        let groups = reader.table(&top, "groups");
        reader.groups(&groups, "", &mut set.groups);
        reader.notations(&top, &mut set.notations);
        reader.acronyms(&top, false, &mut set.acronyms);
        reader.acronyms(&top, true, &mut set.acronyms);
        Ok((set, reader.problems))
    }

    /// Reads the notation file of a folder ([`NOTATIONS_FILE`]); `None` when the folder
    /// has none.
    ///
    /// # Errors
    ///
    /// [`NotationError::Io`] when the file is there but cannot be read, and the errors of
    /// [`NotationSet::from_toml`].
    pub fn load(folder: &Path) -> Result<Option<NotationSet>, NotationError> {
        text_in(folder)?.map(|text| Self::from_toml(&text)).transpose()
    }

    /// Reads the notation file of a folder as [`NotationSet::sound_in`] does: with what is wrong in it.
    ///
    /// # Errors
    ///
    /// As [`NotationSet::load`], but for the entries that are wrong.
    pub fn load_sound(folder: &Path) -> Result<Option<(NotationSet, Vec<Problem>)>, NotationError> {
        // `transpose` turns an optional result into the result of an option, which `?` and the caller take.
        text_in(folder)?.map(|text| Self::sound_in(&text)).transpose()
    }
}

/// The text of the notation file of a folder, when there is one.
fn text_in(folder: &Path) -> Result<Option<String>, NotationError> {
    let path = folder.join(NOTATIONS_FILE);
    if !path.exists() {
        return Ok(None);
    }
    std::fs::read_to_string(&path).map(Some).map_err(|error| NotationError::Io(path.display().to_string(), error))
}

/// The highest argument a symbol names (`#1` to `#9`); 0 when it names none.
pub(super) fn highest_argument(symbol: &str) -> u8 {
    let mut highest = 0;
    let mut after_hash = false;
    for character in symbol.chars() {
        if after_hash {
            // `to_digit` gives the value of a digit, `None` for anything else.
            if let Some(digit) = character.to_digit(10).and_then(|digit| u8::try_from(digit).ok()) {
                highest = highest.max(digit);
            }
        }
        after_hash = character == '#';
    }
    highest
}
