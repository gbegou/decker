//! What a part need not be told of the others: the formulas and figures it does not name, when their
//! numbers start again in each chapter.
//!
//! Typst counts by going through all the formulas there are, so a part that is told of them has to
//! be laid out again when one is added anywhere. In a thesis whose formulas are numbered 1.1, 1.2,
//! 2.1, a new one in chapter 5 changes nothing in chapter 2, unless a page there prints its number.
//! So a part is told of the formulas and figures of the parts it **needs** only: those that have
//! a label it names, and, where a part starts with a title that has no number (its formulas go on
//! from those before), the part before too.
//!
//! When in doubt a part is needed: it costs time, and leaving it out would cost a wrong number.

use std::collections::HashSet;

use decker_doc::Document;

/// Whose numbers start again in each chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Apart {
    /// Those of the formulas.
    pub(crate) equations: bool,
    /// Those of all that has a caption, and of the theorems.
    pub(crate) figures: bool,
}

impl Apart {
    /// What the layout of a document says. Typst starts the numbers again at a title that has one.
    pub(crate) fn of(document: &Document) -> Apart {
        let layout = decker_layout::resolve(&document.layout, &document.meta.language);
        let again = layout.headings.numbering.is_some();
        Apart {
            equations: again && layout.numbering.equations_by_section,
            figures: again && layout.numbering.figures_by_section,
        }
    }

    /// Whether anything can be left out.
    pub(super) fn any(self) -> bool {
        self.equations || self.figures
    }
}

/// Whether the stretch of a part starts with the title of a chapter that has a number, at which
/// others start again. `block` is the source of its first block; one wrapped in something else
/// is not looked into.
pub(super) fn starts_again(block: &str) -> bool {
    // The title comes last.
    let call = block.strip_prefix("#heading(").and_then(|rest| rest.split_once('['));
    call.is_some_and(|(arguments, _)| !arguments.contains("numbering"))
}

/// All that may be a label in a source: what is between angle brackets or quotes, and what follows
/// an `@`, as the raw Typst of a person may refer.
pub(super) fn names(source: &str) -> HashSet<&str> {
    let mut found = HashSet::new();
    for (open, close) in [('<', '>'), ('"', '"')] {
        for (at, _) in source.match_indices(open) {
            let rest = &source[at + 1..];
            // A label is short: a bracket or a quote left open does not take the rest of the chapter.
            let end = rest.char_indices().take(LONGEST).find(|(_, letter)| *letter == close);
            found.extend(end.map(|(end, _)| &rest[..end]));
        }
    }
    for (at, _) in source.match_indices('@') {
        let rest = &source[at + 1..];
        let of_label = |letter: char| letter.is_alphanumeric() || "_-.:".contains(letter);
        let name = rest.split(|letter| !of_label(letter)).next().unwrap_or_default();
        // Typst leaves the point that ends the sentence out of the label.
        found.extend([name, name.trim_end_matches(['.', ':'])]);
    }
    found
}

/// The most characters looked at for the end of a label.
const LONGEST: usize = 200;

/// Which parts the part of rank `own` needs. `named` says whether it names something of another,
/// `again` whether the numbers start again with a part.
pub(super) fn needed(
    count: usize,
    own: usize,
    named: impl Fn(usize) -> bool,
    again: impl Fn(usize) -> bool,
) -> Vec<bool> {
    let mut needed: Vec<bool> = (0..count).map(|rank| rank == own || named(rank)).collect();
    // From the last: what one adds is before it.
    for rank in (1..count).rev() {
        if needed[rank] && !again(rank) {
            needed[rank - 1] = true;
        }
    }
    needed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_may_name_a_label_is_found() {
        let source = "By #box[#ref(<eq:a>)]<w12-0>, $a < b$, #ref(label(\"a b\")) and @fig:one. Or @tab:x: yes.";
        let found = names(source);
        for name in ["eq:a", "a b", "fig:one", "tab:x"] {
            assert!(found.contains(name), "{name} of {found:?}");
        }
    }

    #[test]
    fn a_part_that_goes_on_from_another_needs_it_too() {
        // The third names the fourth, which has a title without a number, as the third itself has not.
        let again = |rank: usize| rank != 3;
        assert_eq!(needed(5, 4, |rank| rank == 3, again), [false, false, true, true, true]);
        assert_eq!(needed(5, 1, |_| false, again), [false, true, false, false, false]);
    }

    #[test]
    fn the_numbers_start_again_at_a_title_that_has_one() {
        assert!(starts_again("#heading(level: 1, [On numbering (again)]);<ch:waves>"));
        assert!(!starts_again("#heading(level: 1, numbering: none, [Summary]);"));
        assert!(!starts_again("Words."));
    }
}
