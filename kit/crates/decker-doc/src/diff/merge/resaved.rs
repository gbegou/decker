//! What a program changed by itself when it saved a copy: LibreOffice writes a Word file its own way.
//!
//! It drops the bold of a formula and the sign after an alignment mark, gives every picture and column a width, and
//! names the language of a text that had none. None of that is the work of the co-author, and accepting it would
//! damage the document. Letters, numbers and signs that differ in a formula are theirs, and stay.

use decker_text::{Inline, InlineKind, Text};

use super::pairs::pairs;
use crate::block::{Block, BlockId, BlockKind};
use crate::diff::{align, each_text, Step};
use crate::document::Document;

/// Takes out of `theirs` what LibreOffice changed by itself in the document `seen`.
///
/// ```
/// use decker_doc::format::{read, write};
///
/// let document = |text: &str| read(text, &std::collections::BTreeSet::new()).unwrap();
/// let seen = document("$$ bold(x) &= a / b $$\n");
/// let mut theirs = document("$$ x & frac(a, b) $$\n");
/// decker_doc::resaved(&seen, &mut theirs);
/// assert_eq!(theirs.blocks()[0].kind, seen.blocks()[0].kind);
/// ```
pub fn resaved(seen: &Document, theirs: &mut Document) {
    if seen.meta.language != theirs.meta.language && !seen.blocks().is_empty() {
        theirs.meta.language.clone_from(&seen.meta.language);
    }
    let known = formulas(&mut seen.clone());
    let links = links(&mut seen.clone());
    let found = formulas(theirs);
    let mut right = found.clone();
    for step in align(&known, &found, |one, other| is_the_same_formula(one, other)) {
        if let Step::Same(one, other) = step {
            right[other].clone_from(&known[one]);
        }
    }
    let mut right = right.into_iter();
    each_formula(theirs, &mut |_, source| *source = right.next().unwrap_or_default());
    each_inline(theirs, &mut |inline| {
        let InlineKind::Run(run) = &mut inline.kind else { return };
        let Some(address) = run.style.link.as_ref().and_then(|link| link.strip_suffix('/')) else { return };
        if links.iter().any(|link| link == address) {
            run.style.link = Some(address.to_string());
        }
    });
    let pairs = pairs(seen.blocks(), theirs.blocks());
    let mut kinds: Vec<&mut BlockKind> = theirs.kinds_mut().collect();
    for (block, pair) in seen.blocks().iter().zip(pairs) {
        if let Some(at) = pair {
            sizes(block, kinds[at]);
        }
    }
}

/// Puts the sizes nobody had chosen back, and the descriptions of pictures that are only their file's name.
fn sizes(seen: &Block, theirs: &mut BlockKind) {
    match (&seen.kind, theirs) {
        (BlockKind::Figure(seen), BlockKind::Figure(theirs)) => {
            if seen.width.is_none() {
                theirs.width = None;
            }
            for (one, other) in seen.pictures.iter().zip(&mut theirs.pictures) {
                if one.width.is_none() {
                    other.width = None;
                }
                if one.alt.is_empty() && is_file_name(&other.alt) {
                    other.alt.clear();
                }
            }
        }
        (BlockKind::Table(seen), BlockKind::Table(theirs)) if seen.columns.len() == theirs.columns.len() => {
            for (one, other) in seen.columns.iter().zip(&mut theirs.columns) {
                other.width = one.width.and(other.width);
            }
        }
        _ => {}
    }
}

/// Whether a description of a picture is only the name of a file: LibreOffice puts it where there was none.
fn is_file_name(alt: &str) -> bool {
    let ending = std::path::Path::new(alt).extension().and_then(std::ffi::OsStr::to_str);
    !alt.contains(char::is_whitespace) && ending.is_some_and(|ending| (2..=7).contains(&ending.len()))
}

/// Calls `change` for each element of the texts of a document, those inside notes too.
pub(crate) fn each_inline(document: &mut Document, change: &mut dyn FnMut(&mut Inline)) {
    document.kinds_mut().for_each(|kind| each_text(kind, |_, text| within(text, change)));
}

/// The same for one text.
fn within(text: &mut Text, change: &mut dyn FnMut(&mut Inline)) {
    let mut inlines = std::mem::take(text).into_inlines();
    for inline in &mut inlines {
        change(inline);
        if let InlineKind::Note(note) = &mut inline.kind {
            within(&mut note.content, change);
        }
    }
    *text = Text::from_inlines(inlines);
}

/// Calls `change` for the source of each formula and the block it is in, always in the same order.
pub(crate) fn each_formula(document: &mut Document, change: &mut dyn FnMut(BlockId, &mut String)) {
    for (block, kind) in document.identified_kinds_mut() {
        if let BlockKind::Equation(equation) = kind {
            change(block, &mut equation.source);
        }
        let mut of_inline = |inline: &mut Inline| {
            if let InlineKind::Math(math) = &mut inline.kind {
                change(block, &mut math.source);
            }
        };
        each_text(kind, |_, text| within(text, &mut of_inline));
    }
}

/// The sources of the formulas.
fn formulas(document: &mut Document) -> Vec<String> {
    let mut found = Vec::new();
    each_formula(document, &mut |_, source| found.push(source.clone()));
    found
}

/// The addresses of the links.
fn links(document: &mut Document) -> Vec<String> {
    let mut found = Vec::new();
    each_inline(document, &mut |inline| {
        if let InlineKind::Run(run) = &inline.kind {
            found.extend(run.style.link.clone());
        }
    });
    found
}

/// Whether a formula is another one that LibreOffice saved.
fn is_the_same_formula(seen: &str, theirs: &str) -> bool {
    let (whole, saved) = (says(seen, false), says(theirs, false));
    whole == saved || says(seen, true) == saved
}

/// What a formula says, without how it is drawn: its names, numbers and signs. `no_aligned` leaves out the sign that
/// follows each alignment mark.
fn says(source: &str, no_aligned: bool) -> Vec<String> {
    /// The words that only draw.
    const DRAWN: [&str; 11] =
        ["bold", "upright", "italic", "cal", "scr", "frak", "sans", "bb", "mono", "frac", "display"];
    let mut words: Vec<String> = Vec::new();
    let mut is_joined = false;
    for letter in source.chars() {
        let is_word = letter.is_alphanumeric();
        match words.last_mut() {
            Some(last) if is_word && is_joined => last.push(letter),
            _ if letter.is_whitespace() || "(),/".contains(letter) => {}
            _ => words.push(letter.to_string()),
        }
        is_joined = is_word;
    }
    let is_sign = |word: &str| !word.chars().all(char::is_alphanumeric);
    let mut said: Vec<String> = Vec::new();
    let mut follows_mark = false;
    for word in words {
        if !(no_aligned && follows_mark && is_sign(&word)) && !DRAWN.contains(&word.as_str()) {
            said.push(if word == "dif" { String::from("d") } else { word.clone() });
        }
        follows_mark = word == "&";
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{read, write};

    /// Their copy without what LibreOffice did.
    fn cleaned(seen: &str, theirs: &str) -> String {
        let of = |text: &str| read(text, &std::collections::BTreeSet::new()).expect("a document");
        let mut theirs = of(theirs);
        resaved(&of(seen), &mut theirs);
        write(&theirs).expect("written")
    }

    #[test]
    fn a_formula_that_says_the_same_is_as_it_was() {
        let seen = "The $bold(u)$ and $u$.[^1]\n\n$$ cases(a &= b + c, d &= e/f) $$\n\n[^1]: Of $dif x$.\n";
        let saved = "The $u$ and $u$.[^1]\n\n$$ cases(a & b + c, d & frac(e, f)) $$\n\n[^1]: Of $d x$.\n";
        assert_eq!(cleaned(seen, saved), cleaned(seen, seen));
    }

    #[test]
    fn what_the_co_author_wrote_in_a_formula_is_kept() {
        let of = |formula: &str| format!("$$ {formula} $$\n");
        for changed in ["a &= b - c", "a &= b + 2 c", "a & b", "a &<= b + c"] {
            assert_eq!(cleaned(&of("a &= b + c"), &of(changed)), of(changed));
        }
    }

    #[test]
    fn sizes_nobody_chose_are_not_a_change() {
        let seen = "![A tank.](tank.svg)\n\n| A |\n| --- |\n| 1 |\n\n: T. {#tab:t}\n\n[Here](https://typst.app)\n";
        let saved = "![A tank.](tank.svg){width=\"33%\" alt=\"tank.svg\"}\n\n| A |\n| --- |\n| 1 |\n\n\
                     : T. {#tab:t widths=\"23%\"}\n\n[Here](https://typst.app/)\n";
        assert_eq!(cleaned(seen, saved), seen);
    }
}
