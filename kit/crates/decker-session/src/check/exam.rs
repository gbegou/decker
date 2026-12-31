//! Whether the papers and the key of an exam agree: the same questions with the same points, and a solution for each.
//!
//! The editions that print one file of values are compared: they are the copies of one variant. Their order is always
//! the same, since they are made from one text.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::{hidden_from, points_among, Block, BlockId, Diagnostic, Edition, Place, Theorem, Why};
use decker_science::values::VALUES_FILE;

use super::Checked;

/// An edition, and the blocks it leaves out.
type Copy<'a> = (&'a Edition, BTreeMap<BlockId, Why>);

/// Finds the questions that only some copies of a variant print, those whose points are not the same in each, and the
/// solutions that a key leaves out.
pub(super) fn agrees(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    let blocks = checked.document.blocks();
    let mut variants: Vec<(&str, Vec<Copy<'_>>)> = Vec::new();
    for edition in &checked.document.meta.editions {
        let file = if edition.values.is_empty() { VALUES_FILE } else { edition.values.as_str() };
        let copy = (edition, hidden_from(blocks, &edition.shows));
        match variants.iter_mut().find(|(values, _)| *values == file) {
            Some((_, copies)) => copies.push(copy),
            None => variants.push((file, vec![copy])),
        }
    }
    if variants.is_empty() {
        return;
    }
    // Other lists and exercises are in the copies they are wanted in: a list of advice for whoever marks.
    let is_asked = |own: &&[Block]| own.iter().any(|block| block.kind.answer().is_some() || block.kind.is_solution());
    let questions: Vec<&[Block]> = checked.document.question_blocks().into_iter().filter(is_asked).collect();
    for (_, copies) in &variants {
        found.extend(questions.iter().filter_map(|question| differs(question, copies)));
    }
    for (edition, hidden) in variants.iter().flat_map(|(_, copies)| copies) {
        if edition.shows.iter().any(|tag| tag == Theorem::SOLUTION) {
            solutions_left_out(blocks, edition, hidden, found);
        }
    }
}

/// What the copies of a variant do not have alike of a question.
fn differs(question: &[Block], copies: &[Copy<'_>]) -> Option<Diagnostic> {
    let place = Place::Block(question.first()?.id);
    let (with, without): (Vec<&Copy<'_>>, Vec<&Copy<'_>>) =
        copies.iter().partition(|(_, hidden)| !hidden.contains_key(&question[0].id));
    if with.is_empty() {
        return None;
    }
    if !without.is_empty() {
        let message = format!("This question is in {}, but not in {}.", names(&with), names(&without));
        let hint = "To print it in all of them, remove its tags under Show in.";
        return Some(Diagnostic::warning("exam.question", place, message).with_hint(hint));
    }
    let points = |copy: &Copy<'_>| points_among(question, &copy.0.shows);
    let usual = points(with[0]);
    let other = with.iter().find(|copy| points(copy) != usual)?;
    let said = |points: Option<f64>| points.map_or_else(|| "no points".into(), |points| format!("{points}"));
    let message = format!(
        "This question's points differ: {} in {}, {} in {}.",
        said(usual),
        with[0].0.title(),
        said(points(other)),
        other.0.title()
    );
    let hint = "Check the tags of its parts and answer spaces.";
    Some(Diagnostic::warning("exam.points", place, message).with_hint(hint))
}

/// The names of some editions: "Paper, Key and Key B".
fn names(copies: &[&Copy<'_>]) -> String {
    let titles: Vec<&str> = copies.iter().map(|(edition, _)| edition.title()).collect();
    match titles.split_last() {
        Some((last, [])) => (*last).to_string(),
        Some((last, before)) => format!("{} and {last}", before.join(", ")),
        None => String::new(),
    }
}

/// The solutions a key leaves out, while it prints the question and no other solution of it.
fn solutions_left_out(blocks: &[Block], key: &Edition, hidden: &BTreeMap<BlockId, Why>, found: &mut Vec<Diagnostic>) {
    let solutions = blocks.iter().enumerate().filter(|(_, block)| block.kind.is_solution());
    let (out, printed): (Vec<usize>, Vec<usize>) =
        solutions.map(|(at, _)| at).partition(|at| hidden.contains_key(&blocks[*at].id));
    let answered: BTreeSet<usize> = printed.into_iter().filter_map(|at| asked_before(blocks, at)).collect();
    for at in out {
        let Some(question) = asked_before(blocks, at) else { continue };
        if hidden.contains_key(&blocks[question].id) || answered.contains(&question) {
            continue;
        }
        let message = format!("{} prints this question without its solution.", key.title());
        let hint = "Remove the solution's tags under Show in, or add one of them to the edition.";
        found.push(Diagnostic::warning("exam.solution", Place::Block(blocks[at].id), message).with_hint(hint));
    }
}

/// The rank of what the solution at `at` answers: the block it is in, or the last one before it that is neither an
/// answer space nor has a tag.
fn asked_before(blocks: &[Block], at: usize) -> Option<usize> {
    let depth = blocks[at].attrs.depth();
    let is_asked = |block: &Block| {
        let is_beside = block.attrs.depth() == depth && block.kind.answer().is_none() && block.readers().are_all();
        block.attrs.depth() < depth || is_beside
    };
    blocks[..at].iter().rposition(is_asked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companions::Companions;
    use crate::others::Others;

    /// What Problems says of an exam with a paper and a key for each of two variants.
    fn said(text: &str) -> Vec<String> {
        let editions = "+++\n[editions.paper]\nname = \"Paper\"\n\n[editions.key]\nname = \"Key\"\n\
                        shows = [\"solution\", \"marking\"]\n\n[editions.paper-b]\nname = \"Paper B\"\n\
                        shows = [\"b\"]\nvalues = \"values-B.toml\"\n+++\n\n";
        let document = decker_doc::format::read(&format!("{editions}{text}"), &Default::default()).expect("a document");
        let companions = Companions::default();
        let checked = Checked { document: &document, others: Others::default(), companions: &companions, folder: None };
        let mut found = Vec::new();
        agrees(&checked, &mut found);
        found.into_iter().map(|one| one.message).collect()
    }

    const ANSWER: &str = "    ::: {.answer points=\"2\"}\n    :::\n\n";
    const SOLUTION: &str = "    ::: {.solution}\n    So.\n    :::\n\n";

    #[test]
    fn a_paper_and_a_key_that_agree_need_no_word() {
        let advice = "::: {only=\"marking\"}\n1.  Be kind.\n:::\n";
        assert_eq!(said(&format!("1.  Why?\n\n{ANSWER}{SOLUTION}2.  How?\n\n{ANSWER}{advice}")), [] as [&str; 0]);
        // The question of another variant is in no copy of this one.
        assert_eq!(
            said(&format!("::: {{.exercise only=\"b\"}}\nWhy?\n\n{}:::\n", ANSWER.replace("    ", ""))),
            [""; 0]
        );
    }

    #[test]
    fn a_question_or_points_that_only_the_key_has_are_told() {
        let answer = ANSWER.replace("    ", "");
        let tagged = format!("::: {{.exercise only=\"marking\"}}\nWhy?\n\n{answer}:::\n");
        assert_eq!(said(&tagged), ["This question is in Key, but not in Paper."]);
        let more = ANSWER.replace(".answer", ".answer only=\"marking\"");
        let two = format!("1.  Why?\n\n{ANSWER}    And?\n\n{more}");
        assert_eq!(said(&two), ["This question's points differ: 2 in Paper, 4 in Key."]);
    }

    #[test]
    fn a_solution_that_the_key_leaves_out_is_told_unless_it_prints_another() {
        let tagged = SOLUTION.replace(".solution", ".solution only=\"long\"");
        assert_eq!(said(&format!("1.  Why?\n\n{ANSWER}{tagged}")), ["Key prints this question without its solution."]);
        assert_eq!(said(&format!("1.  Why?\n\n{ANSWER}{tagged}{SOLUTION}")), [] as [&str; 0]);
    }
}
