//! The formulas of a document, as Office Math.
//!
//! A formula of a decker document is Typst math; [`crate::math::omml`] writes it as the
//! math of Word. This file is the one place of the exporter that calls it, and tells it
//! what the document's notations stand for.

use std::collections::HashMap;
use std::rc::Rc;

use decker_science::notations::{flat_name, references, NotationSet, Rendered, Translated};

use super::Writer;
use crate::math::omml::{to_omml, Definition};

/// What each name of the notations stands for, by name (and by its flat name, which a
/// formula may use as well).
///
/// `Rc` is a pointer shared by several owners, counted: each formula's lookup holds one
/// to the same table, which is built once.
pub(crate) type Definitions = Rc<HashMap<String, Definition>>;

/// The table of what the names of the notations stand for: each notation, and each
/// style, which takes the symbol it is applied to as its one argument.
/// Symbols are those of `language`, one of the set's (see [`Symbols`]).
fn definitions(set: &NotationSet, language: &str) -> Definitions {
    let mut table = HashMap::new();
    for style in &set.styles {
        let definition = Definition { arguments: 1, source: style.template.typst.clone(), style: None };
        table.insert(flat_name(&style.name), definition.clone());
        table.insert(style.name.clone(), definition);
    }
    // Notations after styles: a name that is both is the notation, as for Typst.
    for notation in &set.notations {
        let definition = Definition {
            arguments: usize::from(notation.arguments),
            source: with_names(symbol_in(set, &notation.symbol, language).typst),
            style: (!notation.style.is_empty()).then(|| notation.style.clone()),
        };
        table.insert(flat_name(&notation.name), definition.clone());
        table.insert(notation.name.clone(), definition);
    }
    Rc::new(table)
}

/// A symbol with the notations it names (`@{speed} / @{flow.depth}`) as a formula names them
/// (`speed / flowdepth`).
fn with_names(mut symbol: String) -> String {
    for name in references(&symbol) {
        // The space keeps the name apart from a letter before it.
        symbol = symbol.replace(&format!("@{{{name}}}"), &format!(" {}", flat_name(&name)));
    }
    symbol
}

/// What the names of the notations stand for at each place of a document or a
/// presentation: Word and PowerPoint have no way to choose a symbol by language as they
/// print, so a formula is written with the symbols of the language of its place (its
/// passage, else its block or element, else the document: `NotationSet::language_at`).
/// A table is made once per language met.
pub(crate) struct Symbols<'a> {
    /// The notations, if there are some.
    set: Option<&'a NotationSet>,
    /// The language of the document or presentation.
    document: String,
    /// The tables made so far, by language of the set.
    tables: HashMap<String, Definitions>,
}

impl<'a> Symbols<'a> {
    /// The symbols of `set` for a document in `document` (its language tag).
    pub(crate) fn new(set: Option<&'a NotationSet>, document: &str) -> Symbols<'a> {
        Symbols { set, document: document.to_string(), tables: HashMap::new() }
    }

    /// The table for a place in `place` (`None`: no language of its own).
    pub(crate) fn at(&mut self, place: Option<&str>) -> Definitions {
        let Some(set) = self.set else { return Rc::default() };
        let language = set.language_at(place, &self.document);
        let table = self.tables.entry(language.to_string()).or_insert_with(|| definitions(set, language));
        Rc::clone(table)
    }
}

/// The text of a symbol in `language`, else in the default language of the set.
pub(crate) fn symbol_in(set: &NotationSet, symbol: &Translated, language: &str) -> Rendered {
    symbol.resolve(language, set.default_language()).cloned().unwrap_or_default()
}

/// The OMML of a formula (the content of its `<m:oMath>`), the notations' names replaced
/// by what they stand for. The PowerPoint export calls it too.
///
/// # Errors
///
/// A sentence saying why Office math cannot show it.
pub(crate) fn omml(definitions: &Definitions, source: &str) -> Result<String, String> {
    let table = Rc::clone(definitions);
    // A closure that answers for a name what it stands for; `to_omml` calls it for each
    // name it does not know itself. `move` gives it its own pointer to the table.
    let lookup = move |name: &str| table.get(name).cloned();
    to_omml(source, &lookup).map_err(|error| error.to_string())
}

impl Writer<'_> {
    /// The OMML of a formula: the content of its `<m:oMath>`, with the symbols of the
    /// language of its place (the formula's passage, else its block, else the document).
    ///
    /// # Errors
    ///
    /// A sentence saying why Word math cannot show it.
    pub(super) fn omml(&mut self, source: &str) -> Result<String, String> {
        let place = self.atom_language.clone().or_else(|| self.block_language.clone());
        omml(&self.symbols.at(place.as_deref()), source)
    }

    /// Reports a formula that could not be written as Word math.
    pub(super) fn unwritten_formula(&mut self, why: &str) {
        let message = format!(
            "Could not convert a formula to Word math: {why}. The formula source is written \
         instead."
        );
        self.warn("docx.formula", message);
    }
}
