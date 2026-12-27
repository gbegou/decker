//! Formulas drawn alone, each as a small picture: the symbols in the list of the notations.
//!
//! They are typeset together, a page each, which takes hardly longer than one; when one is refused,
//! they are tried one by one so that the others are still drawn.

use std::fmt::Write as _;

use crate::engine::Engine;
use crate::files::Files;

/// Draws formulas (Typst's math, without the dollars), each as an SVG picture as large as
/// what it prints; `None` for one that Typst refuses.
///
/// ```
/// let engine = decker_typeset::Engine::new();
/// let drawn = decker_typeset::draw_formulas(&engine, &["bold(u)", "no-such-name"]);
/// assert!(drawn[0].as_ref().is_some_and(|svg| svg.starts_with("<svg")));
/// assert!(drawn[1].is_none());
/// ```
pub fn draw_formulas(engine: &Engine, formulas: &[&str]) -> Vec<Option<String>> {
    // All together first, a page each: one mistake refuses them all, and then each is drawn
    // alone to find which are sound.
    pages(engine, formulas)
        .unwrap_or_else(|| formulas.iter().map(|one| pages(engine, &[one])?.into_iter().next().flatten()).collect())
}

/// The formulas, a page each; `None` when Typst refuses one of them.
fn pages(engine: &Engine, formulas: &[&str]) -> Option<Vec<Option<String>>> {
    // The edges are those of the ink: an index under the line would be cut else.
    let mut source =
        String::from("#set page(width: auto, height: auto, margin: 2pt, fill: none)\n#set text(size: 14pt, top-edge: \"bounds\", bottom-edge: \"bounds\")\n");
    for (rank, formula) in formulas.iter().enumerate() {
        let next = if rank > 0 { "#pagebreak()\n" } else { "" };
        // Writing to a text cannot fail.
        let _ = writeln!(source, "{next}${}$", formula.trim());
    }
    let drawn = engine.compile(&source, &Files::none()).ok()?;
    // A `$` in a formula could make another number of pages: which is which is then not known.
    (drawn.page_count() == formulas.len()).then(|| (0..formulas.len()).map(|page| drawn.svg(page)).collect())
}
