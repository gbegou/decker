//! The solutions that the files of a document leave out: how many, and what refers to them.

use std::collections::BTreeSet;

use decker_doc::{Block, BlockKind, Diagnostic, Document, InSolution, Place, Solutions};
use decker_text::InlineKind;

use super::{atoms, Checked};

/// A reference, outside the solutions, to a formula or a figure of a solution that is hidden: the students would
/// read `?` there.
pub(super) fn references(checked: &Checked<'_>, found: &mut Vec<Diagnostic>) {
    if checked.document.meta.solutions == Solutions::Hide {
        found.extend(references_to(checked.document, checked.others.with(checked.document)));
    }
}

/// The references of a document, outside its solutions, to what is in the solutions among `blocks`.
fn references_to<'a>(document: &Document, blocks: impl Iterator<Item = &'a Block>) -> Vec<Diagnostic> {
    let mut reading = InSolution::default();
    let mut labels = BTreeSet::new();
    for block in blocks.filter(|block| reading.next(block)) {
        labels.extend(block.attrs.label.as_deref());
        if let BlockKind::Figure(figure) = &block.kind {
            labels.extend(figure.pictures.iter().filter_map(|picture| picture.label.as_deref()));
        }
    }
    if labels.is_empty() {
        return Vec::new();
    }
    let own = document.in_solutions();
    let atoms = atoms(document).into_iter().filter(|atom| !own.contains(&atom.block));
    let wrong = atoms.filter_map(|atom| match atom.kind {
        InlineKind::Reference(reference) if labels.contains(reference.label.as_str()) => {
            let message = format!("\"{}\" is in a solution, which exported files leave out.", reference.label);
            let hint = "Move what you refer to out of the solution, or remove the cross-reference.";
            Some(Diagnostic::error("reference.solution", atom.place(), message).with_hint(hint))
        }
        _ => None,
    });
    wrong.collect()
}

/// What a file made of this document leaves out because its solutions are hidden: nothing when it shows them or
/// has none.
///
/// ```
/// use decker_doc::format::read;
/// use decker_session::solutions_left_out;
///
/// let text = "By @eq:v.\n\n::: {.solution}\nSo:\n\n$$ v = 1 $$ {#eq:v}\n:::\n";
/// let mut document = read(text, &Default::default())?;
/// let said: Vec<_> = solutions_left_out(&document).into_iter().map(|one| one.code).collect();
/// assert_eq!(said, ["solutions.hidden", "reference.solution"]);
/// document.meta.solutions = decker_doc::Solutions::Show;
/// assert!(solutions_left_out(&document).is_empty());
/// # Ok::<(), decker_doc::format::FormatError>(())
/// ```
pub fn solutions_left_out(document: &Document) -> Vec<Diagnostic> {
    if !document.hides_solutions() {
        return Vec::new();
    }
    let count = document.blocks().iter().filter(|block| block.kind.is_solution()).count();
    let message =
        if count == 1 { "One solution was left out.".into() } else { format!("{count} solutions were left out.") };
    let mut said = vec![Diagnostic::note("solutions.hidden", Place::Document, message)];
    said.extend(references_to(document, document.blocks().iter()));
    said
}
