//! Who tracked which change, in a file whose changes are merged as those of one person.
//!
//! A Word file is saved by one person and may hold the tracked changes of several. The merge marks all that differs
//! as one author's; this gives each its own back, by the words.

use decker_text::{Change, Text};

use crate::block::Part;
use crate::document::Document;
use crate::edit::Stamp;
use crate::operation::Operation;

/// Words somebody inserted or deleted with tracked changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedWords {
    /// Who.
    pub author: String,
    /// What they did.
    pub change: Change,
    /// The words, on one line.
    pub words: String,
}

/// The stretches of a text with one change by one author, with their places.
fn stretches(text: &Text) -> Vec<(std::ops::Range<usize>, SignedWords)> {
    let mut found: Vec<(std::ops::Range<usize>, SignedWords)> = Vec::new();
    let mut at = 0;
    for inline in text.inlines() {
        let end = at + inline.len();
        if let Some(mark) = &inline.revision {
            let words = Text::from_inlines(vec![inline.clone()]).to_words();
            match found.last_mut() {
                Some((range, one)) if range.end == at && one.author == mark.author && one.change == mark.change => {
                    range.end = end;
                    one.words.push_str(&words);
                }
                _ => found.push((at..end, SignedWords { author: mark.author.clone(), change: mark.change, words })),
            }
        }
        at = end;
    }
    found
}

/// Whether two stretches have the same words, in any order: " and wide" added to "deep and cold" is as well
/// "wide and " added there, and the merge may say either.
fn same_words(one: &str, other: &str) -> bool {
    let sorted = |text: &str| {
        let mut words: Vec<String> = text.split_whitespace().map(str::to_string).collect();
        words.sort_unstable();
        words
    };
    sorted(one) == sorted(other)
}

/// The texts of a document whose words are changed in blocks.
fn texts(document: &Document) -> impl Iterator<Item = (crate::BlockId, Part, &Text)> {
    document.blocks().iter().flat_map(|block| {
        let text = |part: Part| block.kind.text(&part).map(|text| (block.id, part, text));
        block.kind.parts().into_iter().filter_map(text).collect::<Vec<_>>()
    })
}

/// The words of a document whose change is tracked, with who changed them. Those signed by nobody are left out.
pub fn signed_words(document: &Document) -> Vec<SignedWords> {
    let all = texts(document).flat_map(|(_, _, text)| stretches(text)).map(|(_, one)| one);
    all.filter(|one| !one.author.trim().is_empty() && !one.words.trim().is_empty()).collect()
}

impl Document {
    /// Gives the changes `stamp` signs to whoever tracked them, when that is one person.
    ///
    /// ```
    /// use decker_doc::edit::Stamp;
    /// use decker_doc::format::{read, write};
    ///
    /// let read = |text: &str| read(text, &std::collections::BTreeSet::new()).unwrap();
    /// let signed = decker_doc::signed_words(&read("It is [very]{.insertion author=\"Eve\"} deep.\n"));
    /// let mut merged = read("It is [very]{.insertion author=\"Ben\"} [cold]{.deletion author=\"Ben\"}.\n");
    /// merged.sign(&Stamp { author: "Ben".into(), date: String::new() }, &signed);
    /// let written = write(&merged).unwrap();
    /// assert!(written.contains("[very]{.insertion author=\"Eve\"} [cold]{.deletion author=\"Ben\"}"), "{written}");
    /// ```
    pub fn sign(&mut self, stamp: &Stamp, signed: &[SignedWords]) {
        let author = |mark: &SignedWords| {
            let words = mark.words.trim();
            let is_theirs = |one: &&SignedWords| {
                one.change == mark.change && (one.words.contains(words) || same_words(&one.words, words))
            };
            let mut all = signed.iter().filter(is_theirs);
            let first = all.next().filter(|_| !words.is_empty())?;
            all.all(|one| one.author == first.author).then(|| first.author.clone())
        };
        let mut operations = Vec::new();
        for (block, part, text) in texts(self) {
            for (range, mark) in stretches(text).into_iter().filter(|(_, mark)| mark.author == stamp.author) {
                let Some(author) = author(&mark) else { continue };
                let Ok(old) = text.slice(range.clone()) else { continue };
                let mut inlines = old.into_inlines();
                if !inlines.iter().flat_map(|one| &one.revision).all(|mark| mark.date == stamp.date) {
                    continue;
                }
                inlines.iter_mut().flat_map(|one| &mut one.revision).for_each(|mark| mark.author.clone_from(&author));
                let (part, with) = (part.clone(), Text::from_inlines(inlines));
                operations.push(Operation::ReplaceText { block, part, start: range.start, end: range.end, with });
            }
        }
        for operation in operations {
            // The same words with another name: nothing to refuse.
            let _ = self.apply(operation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{read, write};

    #[test]
    fn a_change_is_signed_by_who_tracked_it_when_the_merge_marks_it_one_word_further() {
        let of = |text: &str| read(text, &std::collections::BTreeSet::new()).expect("a document");
        let signed = signed_words(&of("Deep[ and wide]{.insertion author=\"Eve\"} and cold.\n"));
        let mut merged = of("Deep and [wide and ]{.insertion author=\"Ben\"}cold.\n");
        merged.sign(&Stamp { author: "Ben".into(), date: String::new() }, &signed);
        let written = write(&merged).expect("written");
        assert!(written.contains("[wide and ]{.insertion author=\"Eve\"}"), "{written}");
    }
}
