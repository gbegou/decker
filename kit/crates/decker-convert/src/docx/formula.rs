//! The formulas of a document, as Office Math.
//!
//! A formula of a decker document is Typst math; [`crate::math::omml`] writes it as the
//! math of Word. This file is the one place of the exporter that calls it, and tells it
//! what the document's notations stand for.

use std::collections::HashMap;
use std::rc::Rc;

use decker_science::notations::{flat_name, NotationSet, Rendered, Translated};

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
/// Symbols are those of `language`, the document's, else the default one of the file.
pub(crate) fn definitions(notations: Option<&NotationSet>, language: &str) -> Definitions {
    let mut table = HashMap::new();
    let Some(set) = notations else { return Rc::new(table) };
    for style in &set.styles {
        let definition = Definition { arguments: 1, source: style.template.typst.clone(), style: None };
        table.insert(flat_name(&style.name), definition.clone());
        table.insert(style.name.clone(), definition);
    }
    // Notations after styles: a name that is both is the notation, as for Typst.
    for notation in &set.notations {
        let definition = Definition {
            arguments: usize::from(notation.arguments),
            source: symbol_in(set, &notation.symbol, language).typst,
            style: (!notation.style.is_empty()).then(|| notation.style.clone()),
        };
        table.insert(flat_name(&notation.name), definition.clone());
        table.insert(notation.name.clone(), definition);
    }
    Rc::new(table)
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
    /// The OMML of a formula: the content of its `<m:oMath>`.
    ///
    /// # Errors
    ///
    /// A sentence saying why Word math cannot show it.
    pub(super) fn omml(&self, source: &str) -> Result<String, String> {
        omml(&self.definitions, source)
    }

    /// Reports a formula that could not be written as Word math.
    pub(super) fn unwritten_formula(&mut self, why: &str) {
        let message = format!("A formula could not be written as Word math: {why}. Its source is written instead.");
        self.warn("docx.formula", message);
    }
}
