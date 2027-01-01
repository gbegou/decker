//! A text: a sequence of inline elements, and the few ways of changing it.
//!
//! **Positions are the reason for this shape.** A caret, a selection, a comment, a tracked
//! change all need to say "here" in a text. In a [`Text`], a place is one number: each
//! character counts for one, and so does each formula, citation or note, whatever it prints.
//! Every change goes through a few methods here, which keep the elements in one normal form,
//! so that two texts that read the same are equal.

use serde::{Deserialize, Serialize};
use std::ops::Range;
use ts_rs::TS;

use crate::inline::{Inline, InlineKind, Run};
use crate::style::{CharStyle, StyleChange};

/// The character that stands for an atom in [`Text::to_plain`]: Unicode's "object replacement
/// character", made for exactly this.
pub const ATOM: char = '\u{fffc}';

/// What can be wrong with a request made to a [`Text`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TextError {
    /// A place or a range is not inside the text.
    #[error("the range {start}..{end} is not inside a text of length {length}")]
    OutOfRange {
        /// The start of the range asked for.
        start: usize,
        /// The end of the range asked for, itself left out.
        end: usize,
        /// The length of the text.
        length: usize,
    },
}

/// A rich text: what a paragraph, a caption, a table cell or a note holds.
///
/// # Places
///
/// A text is a row of **places**. Each character of a run takes one place, and each atom (a
/// formula, a note, a citation…) takes one. An **offset** counts places from the start: 0
/// is before everything, [`Text::len`] is after everything. A range of offsets `2..5`
/// covers the places 2, 3 and 4, as everywhere in Rust.
///
/// A character here is a Unicode scalar value (Rust's `char`), not a byte and not what a
/// reader sees as one letter: "é" may be one or two. Moving the caret by whole visible
/// letters is the editor's work, on top of these offsets.
///
/// # One way to change a text
///
/// Every edit is [`Text::replace`]: put this in place of that range. Typing replaces an
/// empty range; deleting replaces by an empty text; making words bold replaces them by
/// themselves in bold ([`Text::restyled`]). Since `replace` gives back what it removed,
/// undoing any edit is one more `replace`.
///
/// ```
/// use decker_text::{CharStyle, StyleChange, Text};
///
/// let mut text = Text::plain("Deep water");
/// // Typing: nothing is replaced by something.
/// text.replace(4..4, Text::plain(" cold"))?;
/// assert_eq!(text.to_plain(), "Deep cold water");
/// // Bold: a range is replaced by itself, restyled.
/// let bold = text.restyled(5..9, &StyleChange::Bold(true))?;
/// let before = text.replace(5..9, bold)?;
/// assert_eq!(text.inlines().len(), 3);
/// // Undo: put back what was removed.
/// text.replace(5..9, before)?;
/// assert_eq!(text, Text::plain("Deep cold water"));
/// # Ok::<(), decker_text::TextError>(())
/// ```
///
/// # Normal form
///
/// A text never holds an empty run, nor two neighboring runs with the same style and the
/// same tracked change and comments: they are merged. A run holds no new-line character: each is a
/// [`InlineKind::LineBreak`] of its own. Two texts that read the same are therefore equal
/// (`==`). The elements are private so that this always holds; [`Text::inlines`] reads
/// them and [`Text::from_inlines`] builds a text from any list.
///
/// For a window, a text is the list of its elements. Read back from one, the list goes
/// through [`Text::from_inlines`], so that the normal form holds whatever was sent.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(from = "Vec<Inline>", into = "Vec<Inline>")]
#[ts(as = "Vec<Inline>")]
pub struct Text {
    /// The elements, in normal form.
    inlines: Vec<Inline>,
}

// `From` is the trait behind `.into()`: these two say how a text is made from a list of
// elements and turned back into one, which is what the two `serde` lines above use.
impl From<Vec<Inline>> for Text {
    fn from(inlines: Vec<Inline>) -> Text {
        Text::from_inlines(inlines)
    }
}

impl From<Text> for Vec<Inline> {
    fn from(text: Text) -> Vec<Inline> {
        text.inlines
    }
}

impl Text {
    /// An empty text.
    pub fn new() -> Text {
        Text::default()
    }

    /// A text of plain characters.
    pub fn plain(text: &str) -> Text {
        Text::styled(text, CharStyle::default())
    }

    /// A text of characters with one style.
    pub fn styled(text: &str, style: CharStyle) -> Text {
        Text::from_inlines(vec![Inline::run(text, style)])
    }

    /// A text made of these elements, put in normal form (see [`Text`]).
    pub fn from_inlines(inlines: Vec<Inline>) -> Text {
        Text { inlines: normalised(inlines) }
    }

    /// The elements of the text, in order.
    pub fn inlines(&self) -> &[Inline] {
        &self.inlines
    }

    /// The elements of the text, given away: the text is consumed.
    ///
    /// `self` without `&` means the function takes the text itself, not a loan of it; the
    /// caller cannot use the text afterwards.
    pub fn into_inlines(self) -> Vec<Inline> {
        self.inlines
    }

    /// The number of places in the text: characters and atoms.
    pub fn len(&self) -> usize {
        self.inlines.iter().map(Inline::len).sum()
    }

    /// Whether the text holds nothing.
    pub fn is_empty(&self) -> bool {
        self.inlines.is_empty()
    }

    /// Whether the text is written from the right to the left: its first letter is one of Arabic, Hebrew or
    /// another such script, or the mark (U+200F) that stands for one. (The Unicode rule for a text whose direction nothing says.)
    ///
    /// ```
    /// use decker_text::Text;
    /// assert!(Text::plain("(1) שלום Navier").is_rtl());
    /// assert!(!Text::plain("Navier שלום").is_rtl());
    /// ```
    pub fn is_rtl(&self) -> bool {
        let says = |letter: &char| letter.is_alphabetic() || matches!(letter, '\u{200E}' | '\u{200F}');
        self.to_plain().chars().find(says).is_some_and(from_the_right)
    }

    /// The characters of the text, with [`ATOM`] in the place of each atom except a line
    /// break, which is a new line. The result has one character per place, so an offset in
    /// it is an offset in the text: this is what searching and spell-checking read.
    pub fn to_plain(&self) -> String {
        let mut plain = String::new();
        for inline in &self.inlines {
            match &inline.kind {
                InlineKind::Run(run) => plain.push_str(&run.text),
                InlineKind::LineBreak => plain.push('\n'),
                _ => plain.push(ATOM),
            }
        }
        plain
    }

    /// The words of the text on one line, for a list or a message: a formula as its source, a citation as
    /// `[key]`, a reference or an acronym by its name. A note and an index mark say nothing.
    ///
    /// ```
    /// use decker_text::markdown::{read, Names};
    ///
    /// let text = read("The speed $u$ [@knuth84]^[Not really.]", &Names::default());
    /// assert_eq!(text.to_words(), "The speed u [knuth84]");
    /// ```
    pub fn to_words(&self) -> String {
        let mut words = String::new();
        for inline in &self.inlines {
            match &inline.kind {
                InlineKind::Run(run) => words.push_str(&run.text),
                InlineKind::Math(math) => words.push_str(math.source.trim()),
                InlineKind::Citation(citation) => {
                    let keys: Vec<&str> = citation.items.iter().map(|item| item.key.as_str()).collect();
                    words.push_str(&format!("[{}]", keys.join("; ")));
                }
                InlineKind::Reference(reference) => {
                    let labels: Vec<&str> = reference.labels().map(String::as_str).collect();
                    words.push_str(&labels.join(" "));
                }
                InlineKind::Acronym(acronym) => words.push_str(&acronym.key),
                InlineKind::LineBreak => words.push(' '),
                InlineKind::Note(_) | InlineKind::IndexMark(_) => {}
            }
        }
        words
    }

    /// [`Text::to_words`] as if every tracked change were accepted: what a title says in a list of titles. The words
    /// of a title that a change takes out whole are still there.
    ///
    /// ```
    /// use decker_text::markdown::{read, Names};
    ///
    /// let words = |source: &str| read(source, &Names::default()).to_words_kept();
    /// assert_eq!(words("[Method]{.deletion}[Methods and means]{.insertion}"), "Methods and means");
    /// assert_eq!(words("[Method]{.deletion}"), "Method");
    /// ```
    pub fn to_words_kept(&self) -> String {
        let kept = self.clone().accepted().to_words();
        if kept.is_empty() {
            self.to_words()
        } else {
            kept
        }
    }

    /// A copy of a part of the text.
    ///
    /// # Errors
    ///
    /// [`TextError::OutOfRange`] when the range is not inside the text.
    pub fn slice(&self, range: Range<usize>) -> Result<Text, TextError> {
        self.check(&range)?;
        let (_, rest) = split(self.inlines.clone(), range.start);
        let (middle, _) = split(rest, range.end - range.start);
        Ok(Text { inlines: middle })
    }

    /// Puts `with` in place of a range, and gives back what was there.
    ///
    /// This is the one way a text changes; see [`Text`] for how typing, deleting and
    /// styling are written with it. To undo, replace the range `start..start + with.len()`
    /// by the text given back.
    ///
    /// # Errors
    ///
    /// [`TextError::OutOfRange`] when the range is not inside the text; the text is then
    /// unchanged.
    pub fn replace(&mut self, range: Range<usize>, with: Text) -> Result<Text, TextError> {
        self.check(&range)?;
        // `take` moves the elements out and leaves an empty list behind, so that they can
        // be cut and joined without copying them.
        let (mut kept, rest) = split(std::mem::take(&mut self.inlines), range.start);
        let (removed, after) = split(rest, range.end - range.start);
        kept.extend(with.inlines);
        kept.extend(after);
        self.inlines = normalised(kept);
        Ok(Text { inlines: removed })
    }

    /// A copy of a range with a style change applied to its characters. Atoms have no
    /// character style and are copied as they are.
    ///
    /// The text itself is not changed: pass the result to [`Text::replace`].
    ///
    /// # Errors
    ///
    /// [`TextError::OutOfRange`] when the range is not inside the text.
    pub fn restyled(&self, range: Range<usize>, change: &StyleChange) -> Result<Text, TextError> {
        let change = change.settled(&self.style_at((range.start + 1).min(range.end)));
        let mut inlines = self.slice(range)?.inlines;
        // `iter_mut` lends each element for changing, one after the other.
        for inline in inlines.iter_mut() {
            if let InlineKind::Run(run) = &mut inline.kind {
                run.style = run.style.with(&change);
            }
        }
        Ok(Text::from_inlines(inlines))
    }

    /// The style that typing at an offset takes: that of the character before, as in every
    /// word processor, or of the character after at the start of the text. Next to an atom
    /// or in an empty text it is the plain style.
    pub fn style_at(&self, offset: usize) -> CharStyle {
        let before = offset.checked_sub(1).and_then(|place| self.at(place));
        let found = before.or_else(|| self.at(offset).filter(|_| offset == 0));
        found.and_then(Inline::as_run).map(|run| run.style.clone()).unwrap_or_default()
    }

    /// The style of letters typed at an offset: [`Text::style_at`], without what belongs to the words before alone. At
    /// the end of a link, of a foreign word or of attributes decker does not know, the next words are none of it;
    /// inside one, they are.
    pub fn typing_style(&self, offset: usize) -> CharStyle {
        let (before, after) = (self.style_at(offset), self.at(offset).and_then(Inline::as_run));
        let after = after.map(|run| run.style.clone()).unwrap_or_default();
        CharStyle {
            link: before.link.filter(|link| after.link.as_ref() == Some(link)),
            language: before.language.filter(|language| after.language.as_ref() == Some(language)),
            unread: before.unread.filter(|unread| after.unread.as_ref() == Some(unread)),
            ..before
        }
    }

    /// The stretch of the link a caret at an offset stands in: the characters around it
    /// that link to the same address, even across runs of other styles (a link bold in
    /// part). `None` when the caret is not in or at the edge of a link.
    ///
    /// It is what a window edits or removes when the person asks for the link of a bare
    /// caret: they should not have to select the whole link first.
    pub fn link_around(&self, offset: usize) -> Option<Range<usize>> {
        let address = self.style_at(offset).link?;
        // The places of the characters with that address, as a list of ranges.
        let mut stretches: Vec<Range<usize>> = Vec::new();
        let mut start = 0;
        for inline in &self.inlines {
            let end = start + inline.len();
            let linked = inline.as_run().is_some_and(|run| run.style.link.as_deref() == Some(address.as_str()));
            match stretches.last_mut() {
                Some(last) if linked && last.end == start => last.end = end,
                _ if linked => stretches.push(start..end),
                _ => {}
            }
            start = end;
        }
        // The stretch that holds the caret, or ends at it.
        stretches.into_iter().find(|stretch| stretch.start <= offset && offset <= stretch.end)
    }

    /// The element that covers a place: the run a character belongs to, or an atom. `None`
    /// at or after the end.
    pub fn at(&self, place: usize) -> Option<&Inline> {
        let mut start = 0;
        for inline in &self.inlines {
            let end = start + inline.len();
            if place < end {
                return Some(inline);
            }
            start = end;
        }
        None
    }

    /// The language of each element, in order (`None`: that of the block, else of the
    /// document).
    ///
    /// A run has its own. An atom (a formula, an acronym…) has no style, so it takes the
    /// language of the passage it stands in: that of the nearest runs on both sides when
    /// they agree, or of the one run beside it at an edge of the text. So in
    /// `[la vitesse $u$ du fluide]{lang=fr}` the formula is French, and its notations are
    /// printed as French notations are.
    pub fn languages(&self) -> Vec<Option<&str>> {
        // A run's own language (`Some(None)` when it has none); `None` for an atom.
        fn own(inline: &Inline) -> Option<Option<&str>> {
            inline.as_run().map(|run| run.style.language.as_deref())
        }
        let mut out = Vec::with_capacity(self.inlines.len());
        for (index, inline) in self.inlines.iter().enumerate() {
            if let Some(language) = own(inline) {
                out.push(language);
                continue;
            }
            // `find_map` gives the first run's language met going outwards, if any.
            let before = self.inlines[..index].iter().rev().find_map(own);
            let after = self.inlines[index + 1..].iter().find_map(own);
            out.push(match (before, after) {
                (Some(before), Some(after)) if before == after => before,
                (Some(one), None) | (None, Some(one)) => one,
                _ => None,
            });
        }
        out
    }

    /// The same as [`Text::at`], lent for changing: how the content of a note is reached
    /// to edit it. Changing the characters of a run this way is not allowed for; use
    /// [`Text::replace`].
    pub fn atom_at_mut(&mut self, place: usize) -> Option<&mut InlineKind> {
        let mut start = 0;
        for inline in self.inlines.iter_mut() {
            let end = start + inline.len();
            if place < end {
                // A run could be emptied or made equal to its neighbor through this loan,
                // which would break the normal form: only atoms are lent.
                return (!matches!(inline.kind, InlineKind::Run(_))).then_some(&mut inline.kind);
            }
            start = end;
        }
        None
    }

    /// Adds another text at the end.
    pub fn append(&mut self, other: Text) {
        let mut inlines = std::mem::take(&mut self.inlines);
        inlines.extend(other.inlines);
        self.inlines = normalised(inlines);
    }

    /// The text cut where a line is empty: its paragraphs, for a text of several such as the notes of a slide. An
    /// empty line more, or one before the first words, stays a line break of the paragraph after it.
    ///
    /// ```
    /// use decker_text::Text;
    ///
    /// let words = |text: &str| Text::plain(text).paragraphs().iter().map(Text::to_plain).collect::<Vec<_>>();
    /// assert_eq!(words("one\ntwo\n\nthree"), ["one\ntwo", "three"]);
    /// assert_eq!(words("one\n\n\ntwo\n\n"), ["one", "\ntwo\n\n"]);
    /// ```
    pub fn paragraphs(&self) -> Vec<Text> {
        let is_break = |inline: Option<&Inline>| inline.is_some_and(|one| matches!(one.kind, InlineKind::LineBreak));
        let mut found = vec![Vec::new()];
        let mut rank = 0;
        while let Some(inline) = self.inlines.get(rank) {
            let starts_empty =
                found.last().is_some_and(|last: &Vec<Inline>| last.iter().all(|one| is_break(Some(one))));
            let goes_on = self.inlines[rank..].iter().any(|one| !is_break(Some(one)));
            if is_break(Some(inline)) && is_break(self.inlines.get(rank + 1)) && goes_on && !starts_empty {
                found.push(Vec::new());
                rank += 2;
            } else if let Some(last) = found.last_mut() {
                last.push(inline.clone());
                rank += 1;
            }
        }
        found.into_iter().map(Text::from_inlines).collect()
    }

    /// Refuses a range that is not inside the text, or that ends before it starts.
    fn check(&self, range: &Range<usize>) -> Result<(), TextError> {
        let length = self.len();
        if range.start <= range.end && range.end <= length {
            Ok(())
        } else {
            Err(TextError::OutOfRange { start: range.start, end: range.end, length })
        }
    }
}

/// Cuts a list of elements at an offset, into what is before and what is after. A run that
/// the offset falls inside is cut in two. An offset past the end gives everything, and
/// nothing.
fn split(inlines: Vec<Inline>, offset: usize) -> (Vec<Inline>, Vec<Inline>) {
    let mut before = Vec::new();
    let mut after = Vec::new();
    // The number of places still to put in `before`.
    let mut left = offset;
    for inline in inlines {
        let length = inline.len();
        if left >= length {
            left -= length;
            before.push(inline);
        } else if left == 0 {
            after.push(inline);
        } else if let InlineKind::Run(run) = inline.kind {
            // The cut is inside this run. `char_indices` gives each character with the
            // byte it starts at, which is what cutting a `String` needs.
            let byte = run.text.char_indices().nth(left).map_or(run.text.len(), |(byte, _)| byte);
            let (head, tail) = run.text.split_at(byte);
            let part = |text: &str| Inline {
                kind: InlineKind::Run(Run { text: text.to_string(), style: run.style.clone() }),
                revision: inline.revision.clone(),
                comments: inline.comments.clone(),
                unread: None,
            };
            before.push(part(head));
            after.push(part(tail));
            left = 0;
        }
    }
    (before, after)
}

/// Puts a list of elements in normal form: no empty run, and neighboring runs with the
/// same style and tracked change merged.
fn normalised(inlines: Vec<Inline>) -> Vec<Inline> {
    let mut result: Vec<Inline> = Vec::with_capacity(inlines.len());
    for inline in inlines.into_iter().flat_map(without_new_lines) {
        if inline.is_empty() {
            continue;
        }
        // `last_mut` lends the last element pushed, if there is one, for changing.
        if let (Some(last), InlineKind::Run(run)) = (result.last_mut(), &inline.kind) {
            if let InlineKind::Run(previous) = &mut last.kind {
                if previous.style == run.style && last.revision == inline.revision && last.comments == inline.comments {
                    previous.text.push_str(&run.text);
                    continue;
                }
            }
        }
        result.push(inline);
    }
    result
}

/// Takes the new-line characters out of a run: each becomes a [`InlineKind::LineBreak`]
/// between the pieces of the run. A line break is then always the same thing in the model,
/// whether it was typed, pasted or read from a file, and it still takes one place.
fn without_new_lines(inline: Inline) -> Vec<Inline> {
    let InlineKind::Run(run) = &inline.kind else { return vec![inline] };
    if !run.text.contains('\n') {
        return vec![inline];
    }
    let mut pieces = Vec::new();
    // `split` gives the pieces between the new lines; `enumerate` numbers them from 0.
    for (number, piece) in run.text.split('\n').enumerate() {
        if number > 0 {
            pieces.push(Inline { kind: InlineKind::LineBreak, ..inline.clone() });
        }
        let kind = InlineKind::Run(Run { text: piece.to_string(), style: run.style.clone() });
        pieces.push(Inline { kind, ..inline.clone() });
    }
    pieces
}

/// Whether a letter belongs to a script written from the right to the left: the blocks Unicode keeps for them.
pub fn from_the_right(letter: char) -> bool {
    matches!(letter, '\u{200F}' | '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFE}'
        | '\u{10800}'..='\u{10FFF}' | '\u{1E800}'..='\u{1EFFF}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_line_in_a_run_is_a_line_break() {
        let text = Text::plain("a\nb\n");
        assert_eq!(text.inlines().len(), 4);
        assert!(matches!(text.inlines()[1].kind, InlineKind::LineBreak));
        assert_eq!((text.len(), text.to_plain().as_str()), (4, "a\nb\n"));
    }

    /// "Deep **cold** $x$ water": plain, bold, plain, a formula, plain.
    fn sample() -> Text {
        let bold = CharStyle { bold: true, ..CharStyle::default() };
        Text::from_inlines(vec![
            Inline::run("Deep ", CharStyle::default()),
            Inline::run("cold", bold),
            Inline::run(" ", CharStyle::default()),
            Inline::math("x"),
            Inline::run(" water", CharStyle::default()),
        ])
    }

    #[test]
    fn the_link_around_a_caret_covers_its_runs_of_other_styles() {
        let link = CharStyle { link: Some("https://typst.app".to_string()), ..CharStyle::default() };
        let bold_link = CharStyle { bold: true, ..link.clone() };
        let text = Text::from_inlines(vec![
            Inline::run("See ", CharStyle::default()),
            Inline::run("the ", link),
            Inline::run("site", bold_link),
            Inline::run(" now", CharStyle::default()),
        ]);
        // Inside, and at either edge of the link (the character before the caret decides).
        assert_eq!(text.link_around(6), Some(4..12));
        assert_eq!(text.link_around(12), Some(4..12));
        assert_eq!(text.link_around(5), Some(4..12));
        // Before the link and in the words after it, no link.
        assert_eq!(text.link_around(4), None);
        assert_eq!(text.link_around(14), None);
    }

    #[test]
    fn an_atom_takes_one_place() {
        let text = sample();
        assert_eq!(text.len(), 17);
        assert_eq!(text.to_plain(), format!("Deep cold {ATOM} water"));
        assert_eq!(text.to_plain().chars().count(), text.len());
    }

    #[test]
    fn neighbouring_runs_of_one_style_are_merged() {
        let text = Text::from_inlines(vec![
            Inline::run("a", CharStyle::default()),
            Inline::run("", CharStyle { bold: true, ..CharStyle::default() }),
            Inline::run("b", CharStyle::default()),
        ]);
        assert_eq!(text, Text::plain("ab"));
        assert_eq!(text.inlines().len(), 1);
    }

    #[test]
    fn a_slice_cuts_through_runs_and_keeps_their_styles() {
        let slice = sample().slice(3..11).unwrap();
        assert_eq!(slice.to_plain(), format!("p cold {ATOM}"));
        assert!(slice.inlines()[1].as_run().unwrap().style.bold);
    }

    #[test]
    fn characters_of_several_bytes_are_one_place_each() {
        let mut text = Text::plain("naïve café");
        assert_eq!(text.len(), 10);
        let removed = text.replace(2..3, Text::plain("i")).unwrap();
        assert_eq!((text.to_plain().as_str(), removed.to_plain().as_str()), ("naive café", "ï"));
    }

    #[test]
    fn replacing_gives_back_what_undoes_it() {
        let mut text = sample();
        let with = Text::plain("warm");
        let length = with.len();
        let removed = text.replace(5..11, with).unwrap();
        assert_eq!(text.to_plain(), "Deep warm water");
        // The runs around the replacement had the same style: they are one run now.
        assert_eq!(text.inlines().len(), 1);
        text.replace(5..5 + length, removed).unwrap();
        assert_eq!(text, sample());
    }

    #[test]
    fn a_range_outside_the_text_is_refused_and_changes_nothing() {
        let mut text = sample();
        let error = text.replace(10..18, Text::new()).unwrap_err();
        assert_eq!(error.to_string(), "the range 10..18 is not inside a text of length 17");
        assert_eq!(text, sample());
        // A range written backwards is refused too; `5..3` is built this way so that the
        // linter does not take it for a slip.
        let backwards = Range { start: 5, end: 3 };
        assert!(text.slice(backwards).is_err());
    }

    #[test]
    fn restyling_leaves_atoms_and_merges_what_becomes_alike() {
        let text = sample();
        let bold = text.restyled(0..text.len(), &StyleChange::Bold(true)).unwrap();
        // "Deep cold " is one bold run now, then the formula, then " water".
        assert_eq!(bold.inlines().len(), 3);
        assert_eq!(bold.to_plain(), text.to_plain());
    }

    #[test]
    fn typing_takes_the_style_of_the_character_before() {
        let text = sample();
        assert!(!text.style_at(0).bold);
        assert!(!text.style_at(5).bold, "after the space, before the bold word");
        assert!(text.style_at(6).bold && text.style_at(9).bold);
        assert!(text.style_at(11).is_plain(), "after the formula");
        let bold_start = Text::styled("a", CharStyle { bold: true, ..CharStyle::default() });
        assert!(bold_start.style_at(0).bold, "at the start, the style of what follows");
        assert!(Text::new().style_at(0).is_plain());
    }

    #[test]
    fn an_atom_takes_the_language_of_the_passage_it_stands_in() {
        let french = CharStyle { language: Some("fr".into()), ..CharStyle::default() };
        let text = Text::from_inlines(vec![
            Inline::run("la vitesse ", french.clone()),
            Inline::math("u"),
            Inline::run(" du fluide", french.clone()),
            Inline::run(" and ", CharStyle::default()),
            Inline::math("v"),
        ]);
        assert_eq!(text.languages(), [Some("fr"), Some("fr"), Some("fr"), None, None]);
        let edge = Text::from_inlines(vec![Inline::run("vitesse ", french), Inline::math("u")]);
        assert_eq!(edge.languages(), [Some("fr"), Some("fr")], "at the end, the run before");
        assert_eq!(Text::from_inlines(vec![Inline::math("u")]).languages(), [None]);
    }

    #[test]
    fn the_content_of_a_note_is_reached_to_edit_it() {
        let mut text = Text::from_inlines(vec![Inline::run("a", CharStyle::default()), Inline::note(Text::plain("n"))]);
        assert!(text.atom_at_mut(0).is_none(), "a run is not lent");
        let Some(InlineKind::Note(note)) = text.atom_at_mut(1) else { panic!("the note is at place 1") };
        note.content.append(Text::plain("ote"));
        let InlineKind::Note(note) = &text.inlines()[1].kind else { panic!() };
        assert_eq!(note.content.to_plain(), "note");
    }
}
