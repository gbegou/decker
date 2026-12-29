//! The named values in the formulas of a document: where they are used, and the document with the numbers in
//! their place, which is what a file made for another program has.

use std::borrow::Cow;

use decker_science::values::{uses, For, Values};
use decker_text::language::has_decimal_comma;
use decker_text::{InlineKind, Text};

use crate::block::BlockKind;
use crate::diff::each_formula;
use crate::document::{Document, Position};

impl Document {
    /// Every use of a value in a formula, in reading order: the name, and the place of the formula.
    ///
    /// ```
    /// let document = decker_doc::format::read("The pipe is $val.D1$ wide.\n\n$$\nA = pi num.D1^2 / 4\n$$\n", &Default::default())?;
    /// let names: Vec<_> = document.value_uses().into_iter().map(|(name, _)| name).collect();
    /// assert_eq!(names, ["D1", "D1"]);
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    pub fn value_uses(&self) -> Vec<(String, Position)> {
        let mut found = Vec::new();
        let mut spots = self.notation_spots().into_iter().peekable();
        for block in self.blocks() {
            if let BlockKind::Equation(equation) = &block.kind {
                found.extend(uses(&equation.source).into_iter().map(|used| (used.name, Position::body(block.id, 0))));
            }
            while let Some(spot) = spots.next_if(|spot| spot.at.block == block.id) {
                if let InlineKind::Math(math) = &spot.inline.kind {
                    found.extend(uses(&math.source).into_iter().map(|used| (used.name, spot.at.clone())));
                }
            }
        }
        found
    }

    /// The document with the numbers in the place of the names of the values; itself when it uses none.
    ///
    /// ```
    /// use decker_doc::format::{read, write};
    /// use decker_science::Values;
    ///
    /// let document = read("+++\nlanguage = \"fr\"\n+++\n\nLe tube fait $val.D1$.\n", &Default::default())?;
    /// let (values, _) = Values::parse("[values.D1]\nvalue = 0.25\nunit = \"m\"\n").expect("TOML");
    /// assert!(write(&document.with_values(&values))?.contains(r#"$"0,25" thin "m"$"#));
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    #[must_use]
    pub fn with_values(&self, values: &Values) -> Cow<'_, Document> {
        if values.list.is_empty() {
            return Cow::Borrowed(self);
        }
        let form = For::Files { comma: has_decimal_comma(&self.meta.language) };
        let mut document = self.clone();
        let mut has_changed = false;
        let mut replace = |source: &mut String| {
            if let Cow::Owned(written) = values.in_formula(source, form) {
                *source = written;
                has_changed = true;
            }
        };
        each_formula(&mut document, &mut replace);
        for text in [&mut document.meta.title, &mut document.meta.summary] {
            formulas_in(text, &mut replace);
        }
        if has_changed {
            Cow::Owned(document)
        } else {
            Cow::Borrowed(self)
        }
    }
}

/// Calls `change` for the source of each formula of a text of the title block.
fn formulas_in(text: &mut Text, change: &mut dyn FnMut(&mut String)) {
    for place in 0..text.len() {
        if let Some(InlineKind::Math(math)) = text.atom_at_mut(place) {
            change(&mut math.source);
        }
    }
}
