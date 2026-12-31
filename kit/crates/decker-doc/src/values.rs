//! The named values in the formulas of a document: where they are used, and the document with the numbers in
//! their place, which is what a file made for another program has.

use std::borrow::Cow;
use std::collections::BTreeMap;

use decker_science::values::{uses, For, Values, EXERCISE_POINTS};
use decker_text::language::has_decimal_comma;
use decker_text::{InlineKind, Text};

use crate::block::{BlockId, BlockKind};
use crate::diff::each_formula;
use crate::document::{Document, Position};
use crate::meta::Metadata;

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

    /// The names of the values that the title and the abstract use, which have no place in the blocks.
    pub fn values_in_title(&self) -> Vec<String> {
        let texts = [&self.meta.title, &self.meta.summary].into_iter().flat_map(Text::inlines);
        let used = texts.filter_map(|inline| match &inline.kind {
            InlineKind::Math(math) => Some(uses(&math.source)),
            _ => None,
        });
        used.flatten().map(|used| used.name).collect()
    }

    /// The document with the numbers in the place of the names of the values; itself when it uses none.
    ///
    /// ```
    /// use decker_doc::format::{read, write};
    /// use decker_science::Values;
    ///
    /// let document = read("+++\nlanguage = \"fr\"\n+++\n\nLe tube fait $val.D1$.\n", &Default::default())?;
    /// let (values, _) = Values::parse("[values.D1]\nvalue = 0.25\nunit = \"m\"\n").expect("TOML");
    /// assert!(write(&document.with_values(&values, &Default::default()))?.contains(r#"$"0,25" thin "m"$"#));
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    ///
    /// `by_exercise` has the points of the exercises, for the blocks that print them
    /// ([`exercise_points`](crate::exercise_points)).
    #[must_use]
    pub fn with_values(&self, values: &Values, by_exercise: &BTreeMap<BlockId, f64>) -> Cow<'_, Document> {
        if values.list.is_empty() && by_exercise.is_empty() {
            return Cow::Borrowed(self);
        }
        let form = For::Files { comma: has_decimal_comma(&self.meta.language) };
        let mut document = self.clone();
        let mut has_changed = false;
        let mut replace = |block: Option<BlockId>, source: &mut String| {
            let own = block.and_then(|block| by_exercise.get(&block));
            let values = own
                .map(|points| values.with_number(EXERCISE_POINTS, *points))
                .map_or(Cow::Borrowed(values), Cow::Owned);
            if let Cow::Owned(written) = values.in_formula(source, form) {
                *source = written;
                has_changed = true;
            }
        };
        each_formula(&mut document, &mut |block, source| replace(Some(block), source));
        formulas_of_title(&mut document.meta, &mut |source| replace(None, source));
        if has_changed {
            Cow::Owned(document)
        } else {
            Cow::Borrowed(self)
        }
    }
}

impl Metadata {
    /// Puts the numbers in the place of the names of the values, in the title and the abstract.
    pub fn put_values(&mut self, values: &Values) {
        let form = For::Files { comma: has_decimal_comma(&self.language) };
        formulas_of_title(self, &mut |source| *source = values.in_formula(source, form).into_owned());
    }
}

/// Calls `change` for the source of each formula of the title and of the abstract.
fn formulas_of_title(meta: &mut Metadata, change: &mut dyn FnMut(&mut String)) {
    for text in [&mut meta.title, &mut meta.summary] {
        formulas_in(text, change);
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
