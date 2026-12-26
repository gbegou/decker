//! Finding words in a document, and replacing them.
//!
//! [`Document::find`] gives every place where some words are, in the order of the
//! document; [`Editor::replace_found`] and [`Editor::replace_all`] put other words in
//! their place.
//!
//! Words are looked for in the texts of the blocks: paragraphs, headings, cells,
//! captions. A formula, a citation or any other atom is not text: what is looked for
//! never runs across one. Text marked as deleted by a tracked change is not looked at
//! either, since it is on its way out. The words of notes are not looked at yet.

use std::ops::Range;

use decker_text::{Change as Tracked, InlineKind, Text, TextError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::typing::replace_text;
use super::{Change, EditError, Editor, Span};
use crate::document::Document;
use crate::operation::Operation;

/// What is looked for.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Query {
    /// The characters to look for, taken as they are (no wildcards); nothing is found when empty.
    pub words: String,
    /// Whether capitals count: `Water` is then not found by `water`.
    pub match_case: bool,
    /// Whether only whole words are found: `tank` is then not found in `tanker`.
    pub whole_words: bool,
}

/// A character standing for what is not text (an atom, deleted text) while looking:
/// nothing a person types is equal to it. It is the "object replacement character" of
/// Unicode, made for this.
const NOT_TEXT: char = '\u{FFFC}';

impl Query {
    /// Where the words are in one text, as ranges of its places, in order; two never overlap.
    /// Nothing is found for no words.
    ///
    /// ```
    /// use decker_doc::edit::Query;
    /// use decker_text::Text;
    ///
    /// let query = Query { words: "tank".into(), ..Query::default() };
    /// assert_eq!(query.places_in(&Text::plain("A tank, two tanks.")), [2..6, 12..16]);
    /// ```
    pub fn places_in(&self, text: &Text) -> Vec<Range<usize>> {
        let wanted: Vec<char> = self.words.chars().collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        matches(&places(text), &wanted, self).into_iter().map(|start| start..start + wanted.len()).collect()
    }
}

/// Words to put in the place of `old`: they take the style of its first character.
pub fn in_place_of(old: &Text, with: &str) -> Text {
    if with.is_empty() {
        return Text::new();
    }
    let first = old.inlines().first().and_then(decker_text::Inline::as_run);
    Text::styled(with, first.map(|run| run.style.clone()).unwrap_or_default())
}

impl Document {
    /// Every place where the words of a query are, in the order of the document.
    /// Nothing is found for an empty query.
    ///
    /// ```
    /// use decker_doc::edit::{Query, Span};
    /// use decker_doc::{BlockKind, Document, Paragraph};
    /// use decker_text::Text;
    ///
    /// let mut document = Document::new();
    /// let block = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Water and water.") }));
    ///
    /// let query = Query { words: "water".into(), ..Query::default() };
    /// assert_eq!(document.find(&query), [Span::body(block, 0, 5), Span::body(block, 10, 15)]);
    /// let exact = Query { match_case: true, ..query };
    /// assert_eq!(document.find(&exact), [Span::body(block, 10, 15)]);
    /// ```
    pub fn find(&self, query: &Query) -> Vec<Span> {
        let mut found = Vec::new();
        for block in self.blocks() {
            for part in block.kind.parts() {
                let Some(text) = block.kind.text(&part) else { continue };
                let places = query.places_in(text).into_iter();
                found.extend(places.map(|Range { start, end }| Span {
                    block: block.id,
                    part: part.clone(),
                    start,
                    end,
                }));
            }
        }
        found
    }
}

/// A text as one character for each of its places (see [`Text::len`]): the characters
/// of its runs, and [`NOT_TEXT`] for an atom or for a character marked as deleted.
fn places(text: &Text) -> Vec<char> {
    let mut places = Vec::with_capacity(text.len());
    for inline in text.inlines() {
        let deleted = inline.revision.as_ref().is_some_and(|revision| revision.change == Tracked::Deleted);
        match &inline.kind {
            InlineKind::Run(run) if !deleted => places.extend(run.text.chars()),
            _ => places.extend(std::iter::repeat_n(NOT_TEXT, inline.len())),
        }
    }
    places
}

/// Where `wanted` starts in `places`. Two finds never overlap: looking for `aa` in
/// `aaaa` finds two, as replacing them one after the other would.
fn matches(places: &[char], wanted: &[char], query: &Query) -> Vec<usize> {
    let same = |a: char, b: char| {
        // Without regard to capitals, two letters are the same when their small forms
        // are. `to_lowercase` gives the small form as one or more characters.
        a == b || (!query.match_case && a.to_lowercase().eq(b.to_lowercase()))
    };
    let letter = |place: Option<&char>| place.is_some_and(|c| c.is_alphanumeric());
    let mut found = Vec::new();
    let mut start = 0;
    while start + wanted.len() <= places.len() {
        let end = start + wanted.len();
        let here = places[start..end].iter().zip(wanted).all(|(a, b)| same(*a, *b));
        // A whole word has no letter or digit just before it nor just after it.
        let whole = !query.whole_words
            || !(letter(start.checked_sub(1).and_then(|before| places.get(before))) || letter(places.get(end)));
        if here && whole {
            found.push(start);
            start = end;
        } else {
            start += 1;
        }
    }
    found
}

/// Puts words in the place of every find of a query in one text, from the last to the first.
fn replace_in(text: &mut Text, query: &Query, with: &str) -> Result<(), TextError> {
    for place in query.places_in(text).into_iter().rev() {
        let new = in_place_of(&text.slice(place.clone())?, with);
        text.replace(place, new)?;
    }
    Ok(())
}

impl Editor<'_> {
    /// Puts words in the place of a stretch of text that was found. The new words take
    /// the style of the first character they replace. The caret goes after them.
    ///
    /// When changes are tracked, what was there stays, marked as deleted.
    ///
    /// # Errors
    ///
    /// [`EditError`] if the stretch is not in the document.
    pub fn replace_found(&mut self, span: &Span, with: &str) -> Result<Change, EditError> {
        let (operation, length) = self.replacing(span, with)?;
        let caret = span.position(span.start + length);
        self.commit("Replace", vec![operation], Some(caret))
    }

    /// Puts words in the place of every find of a query, as one step to undo.
    ///
    /// ```
    /// use decker_doc::edit::{Editor, Query, Stamp};
    /// use decker_doc::{BlockKind, Document, Paragraph};
    /// use decker_text::Text;
    ///
    /// let mut document = Document::new();
    /// document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("A tank, two tanks.") }));
    /// let query = Query { words: "tank".into(), ..Query::default() };
    /// Editor::new(&mut document, Stamp::default()).replace_all(&query, "basin")?;
    /// assert_eq!(document.blocks()[0].kind.text(&decker_doc::Part::Body).unwrap().to_plain(), "A basin, two basins.");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// None is expected: the stretches are found in the document itself.
    pub fn replace_all(&mut self, query: &Query, with: &str) -> Result<Change, EditError> {
        let mut operations = Vec::new();
        // From the last find to the first: replacing one moves what follows it in the
        // same text, never what comes before.
        for span in self.document.find(query).iter().rev() {
            operations.push(self.replacing(span, with)?.0);
        }
        self.commit("Replace all", operations, None)
    }

    /// Puts words in the place of every find of a query in the title, the abstract and the
    /// keywords, as one step to undo. They are written in a panel and have no place in the
    /// pages, so they are not among the finds of [`Document::find`].
    ///
    /// # Errors
    ///
    /// None is expected: the stretches are found in the title block itself.
    pub fn replace_in_title_block(&mut self, query: &Query, with: &str) -> Result<Change, EditError> {
        let mut meta = self.document.meta.clone();
        for text in [&mut meta.title, &mut meta.summary] {
            replace_in(text, query, with)?;
        }
        for keyword in &mut meta.keywords {
            let mut text = Text::plain(keyword.as_str());
            replace_in(&mut text, query, with)?;
            *keyword = text.to_plain();
        }
        // A keyword with no words left is no keyword.
        meta.keywords.retain(|keyword| !keyword.trim().is_empty());
        self.commit("Replace in title block", vec![Operation::SetMetadata { meta: Box::new(meta) }], None)
    }

    /// The operation that puts words in the place of a stretch, with how many places
    /// what it puts there takes.
    fn replacing(&self, span: &Span, with: &str) -> Result<(Operation, usize), EditError> {
        let old = self.text(span.block, &span.part)?.slice(span.start..span.end)?;
        let put = self.replacement(span, in_place_of(&old, with))?;
        let length = put.len();
        Ok((replace_text(span, put), length))
    }
}

#[cfg(test)]
mod tests {
    use decker_text::{CharStyle, Inline, StyleChange};

    use super::*;
    use crate::edit::Stamp;
    use crate::{BlockKind, Paragraph, Part};

    /// A document with one paragraph.
    fn document(text: Text) -> (Document, crate::BlockId) {
        let mut document = Document::new();
        let block = document.push(BlockKind::Paragraph(Paragraph { text }));
        (document, block)
    }

    /// A query for these words, capitals not counting.
    fn query(words: &str) -> Query {
        Query { words: words.into(), ..Query::default() }
    }

    #[test]
    fn whole_words_are_told_from_parts_of_words() {
        let (document, block) = document(Text::plain("A tanker, a tank; tank2 (tank)."));
        assert_eq!(document.find(&query("tank")).len(), 4);
        let whole = Query { whole_words: true, ..query("tank") };
        assert_eq!(document.find(&whole), [Span::body(block, 12, 16), Span::body(block, 25, 29)]);
        assert!(document.find(&query("")).is_empty());
    }

    #[test]
    fn words_are_not_found_across_a_formula_and_places_count_it() {
        let text = Text::from_inlines(vec![
            Inline::run("wa", CharStyle::default()),
            Inline::math("x"),
            Inline::run("ter water", CharStyle::default()),
        ]);
        let (document, block) = document(text);
        // "wa" + formula + "ter" is not "water"; the second one starts after 7 places.
        assert_eq!(document.find(&query("water")), [Span::body(block, 7, 12)]);
    }

    #[test]
    fn finds_do_not_overlap_and_accents_and_capitals_are_letters() {
        let (document, _) = document(Text::plain("aaaa Été ÉTÉ"));
        assert_eq!(document.find(&query("aa")).len(), 2);
        assert_eq!(document.find(&query("été")).len(), 2);
        assert_eq!(document.find(&Query { match_case: true, ..query("Été") }).len(), 1);
    }

    #[test]
    fn new_words_take_the_style_of_what_they_replace_and_all_go_in_one_step() {
        let (mut document, block) = document(Text::plain("A tank, two tanks."));
        let bold = StyleChange::Bold(true);
        Editor::new(&mut document, Stamp::default()).restyle(&Span::body(block, 2, 6), &bold).expect("styled");
        let change =
            Editor::new(&mut document, Stamp::default()).replace_all(&query("tank"), "basin").expect("replaced");
        let now = document.text(block, &Part::Body).expect("the text");
        assert_eq!(now.to_plain(), "A basin, two basins.");
        assert!(now.style_at(4).bold, "the first one was bold");
        assert!(!now.style_at(15).bold);

        document.apply_all(change.undo).expect("undone");
        assert_eq!(document.text(block, &Part::Body).expect("the text").to_plain(), "A tank, two tanks.");
    }

    #[test]
    fn a_tracked_replacement_keeps_the_old_words_which_are_not_found_again() {
        let (mut document, block) = document(Text::plain("A tank."));
        document.meta.track_changes = true;
        let stamp = Stamp { author: "Ana".into(), date: String::new() };
        let change =
            Editor::new(&mut document, stamp).replace_found(&Span::body(block, 2, 6), "basin").expect("replaced");
        // "tank" is still there, struck; the caret is after "basin".
        assert_eq!(document.text(block, &Part::Body).expect("the text").to_plain(), "A tankbasin.");
        assert_eq!(change.caret.map(|caret| caret.offset), Some(11));
        assert!(document.find(&query("tank")).is_empty());
    }

    #[test]
    fn the_title_block_is_replaced_in_one_step_with_its_styles() {
        let (mut document, _) = document(Text::plain("A tank."));
        document.meta.title = Text::from_inlines(vec![
            Inline::run("The tank and the ", CharStyle::default()),
            Inline::run("tank", CharStyle { italic: true, ..CharStyle::default() }),
        ]);
        document.meta.keywords = vec!["Tank".into(), "waves".into()];
        let before = document.meta.clone();

        let change = Editor::new(&mut document, Stamp::default())
            .replace_in_title_block(&query("tank"), "basin")
            .expect("replaced");
        assert_eq!(document.meta.title.to_plain(), "The basin and the basin");
        assert!(document.meta.title.style_at(20).italic && !document.meta.title.style_at(5).italic);
        assert_eq!(document.meta.keywords, ["basin", "waves"]);
        assert_eq!(document.find(&query("tank")).len(), 1, "the pages are not touched");
        document.apply_all(change.undo).expect("undone");
        assert_eq!(document.meta, before);
    }
}
