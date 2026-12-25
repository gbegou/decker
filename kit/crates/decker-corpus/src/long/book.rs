//! A thesis as they are written: nine chapters of some thirty pages rather than eighty of three,
//! an appendix, the layout made for it, lists of figures and tables, an index, and each figure in
//! a file of its own.
//!
//! The other fillings measure one cost each, or many short chapters. What a person feels depends on the
//! length of the chapter being written and on all that follows the numbers: the lists, the index,
//! numbers that start again in each chapter. The text is the same whether the chapters are in
//! `document.md` or in files of their own, so that the two can be compared.

use std::fmt::Write as _;

use super::{equations, formula, paragraphs, section, table, tank, Dice, ENTRIES};

/// The chapters, the appendix last.
const TITLES: [&str; 10] = [
    "Introduction",
    "Waves in a tank",
    "Theory",
    "The laboratory",
    "Small waves",
    "Steep waves",
    "Breaking waves",
    "Waves and wind",
    "Conclusion",
    "Calibration of the gauges",
];

/// The header, and what comes before the first chapter.
const FRONT: &str =
    "+++\ntitle = \"Waves in a tank\"\nbibliography = [\"works.bib\"]\n\n[[authors]]\nname = \"Ana Le Gall\"\n\n\
     [layout]\nbase = \"Thesis\"\n+++\n\n# Summary {.unnumbered}\n\nWaves were made in a tank, and measured.\n\n\
     ::: {.contents}\n:::\n\n::: {.figures}\n:::\n\n::: {.tables}\n:::\n\n";

/// What comes after the last chapter.
const BACK: &str = "::: {.bibliography}\n:::\n\n::: {.index}\n:::\n";

/// How many pages of text a chapter has, of some in all: an even number, as every second page starts a section.
fn length(pages: usize) -> usize {
    (pages / TITLES.len()).max(2).next_multiple_of(2)
}

/// The file of a chapter.
fn file(chapter: usize) -> String {
    format!("chapters/chapter-{}.md", chapter + 1)
}

/// The text of each chapter, from its title on.
fn chapters(pages: usize) -> Vec<String> {
    let mut dice = Dice(7);
    let length = length(pages);
    let written = TITLES.iter().enumerate().map(|(rank, title)| {
        let mut text = String::new();
        for page in rank * length..(rank + 1) * length {
            let appendix = if rank + 1 == TITLES.len() { " .appendix" } else { "" };
            let _ = match (page - rank * length) % 6 {
                0 if page == rank * length => write!(text, "# {title} {{#sec:s{page}{appendix}}}\n\n"),
                0 => write!(text, "## The part {page} {{#sec:s{page}}}\n\n"),
                2 | 4 => write!(text, "### A detail of it {{#sec:s{page}}}\n\n"),
                _ => Ok(()),
            };
            fill(page, &mut dice, &mut text);
        }
        text
    });
    written.collect()
}

/// About a page: two paragraphs, an equation, then a figure, a table or a paragraph more.
fn fill(page: usize, dice: &mut Dice, text: &mut String) {
    paragraphs(2, 8, dice, text, |dice| match dice.roll(8) {
        0 | 1 => format!("[@work{}]", dice.roll(ENTRIES)),
        2 => section(page, dice),
        3 => format!("holds^[A note on page {page}, {}.]", dice.roll(1000)),
        4 => format!("here[]{{.index entry=\"wave!kind {}\"}}", dice.roll(150)),
        _ => formula(page, dice),
    });
    equations(page, 1, text);
    match page % 5 {
        1 | 3 => {
            let _ = write!(text, "![The tank number {page}.](figures/f{page}.svg){{#fig:f{page} width=\"60%\"}}\n\n");
            paragraphs(1, 4, dice, text, |_| format!("in @fig:f{page}"));
        }
        4 => table(page, dice, text),
        _ => paragraphs(1, 7, dice, text, |_| format!("in @eq:e{page}-0")),
    }
}

/// The text of the document, with its chapters in it or only the names of their files.
pub(super) fn document(pages: usize, in_files: bool) -> String {
    let mut text = String::from(FRONT);
    for (rank, chapter) in chapters(pages).iter().enumerate() {
        if in_files {
            let _ = write!(text, "::: {{.chapter file=\"{}\"}}\n:::\n\n", file(rank));
        } else {
            text.push_str(chapter);
        }
    }
    text + BACK
}

/// The figures, each with another curve, and the files of the chapters when they have some.
pub(super) fn files(pages: usize, in_files: bool) -> Vec<(String, String)> {
    let figures = (0..length(pages) * TITLES.len()).filter(|page| matches!(page % 5, 1 | 3));
    let mut files: Vec<(String, String)> =
        figures.map(|page| (format!("figures/f{page}.svg"), tank(u32::try_from(page).unwrap_or(0)))).collect();
    if in_files {
        let chapters = chapters(pages).into_iter().enumerate();
        files.extend(
            chapters.map(|(rank, text)| (file(rank), format!("+++\nmain = \"../document.md\"\n+++\n\n{text}"))),
        );
    }
    files
}
