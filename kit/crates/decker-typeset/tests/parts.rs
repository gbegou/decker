//! A document typeset by parts, each chapter apart, is the document typeset whole: the same
//! pages, and the same place for every letter. **This is the test that fails when an upgrade of
//! Typst changes what `src/parts/table.rs` rests on.**

use std::collections::BTreeSet;

use decker_corpus::long::{Filling, Long};
use decker_doc::Document;
use decker_typeset::{typeset, typeset_after, ByParts, Engine, Files, Geometry, Moment, Options, Typeset};

/// Entries.
const ENTRIES: &str = "@book{knuth1984, author = {Knuth, Donald}, title = {The Book}, publisher = {P}, year = 1984}\n\
                     @book{airy1845, author = {Airy, George}, title = {Tides}, publisher = {F}, year = 1845}\n";

/// What a document is typeset with.
struct Bench {
    engine: Engine,
    files: Files,
    options: Options,
    /// How it is typeset by parts.
    way: ByParts,
}

impl Bench {
    fn new(files: Vec<(&str, String)>) -> Bench {
        let mut bench =
            Bench { engine: Engine::new(), files: Files::none(), options: Options::default(), way: ByParts::Always };
        for (name, content) in files {
            if name.ends_with(".bib") {
                bench.options = bench.options.with_bibliography(&content);
            }
            bench.files = bench.files.with(name, content.into_bytes());
        }
        bench
    }

    /// Typesets by parts, from the pages of a moment ago.
    fn parts(&self, document: &Document, before: Option<&Typeset>) -> Typeset {
        let options = Options { by_parts: self.way, ..self.options.clone() };
        typeset_after(&self.engine, document, &self.files, &options, before).expect("pages")
    }

    /// Typesets by parts and whole, and compares.
    fn same(&self, document: &Document, before: Option<&Typeset>, what: &str) -> Typeset {
        let parts = self.parts(document, before);
        assert!(parts.compiled.is_by_parts(), "{what}: it was typeset whole");
        let whole = typeset(&self.engine, document, &self.files, &self.options).expect("pages");
        assert!(!whole.compiled.is_by_parts());
        assert_same(&parts, &whole, what);
        parts
    }
}

/// What a page draws, thing by thing. Typst puts a running head in a group of its own or not by
/// how many marks nobody sees are on the page before it: groups that move nothing are left out.
fn drawing(done: &Typeset, page: usize) -> Vec<String> {
    let svg = done.compiled.svg(page).expect("a page");
    let nothing = ["<g>", "</g>", "<g class=\"typst-group\">"];
    svg.lines().map(str::trim).filter(|line| !nothing.contains(line)).map(String::from).collect()
}

/// Compares two runs, page by page.
fn assert_same(parts: &Typeset, whole: &Typeset, what: &str) {
    assert_eq!((&parts.failed, &parts.written), (&whole.failed, &whole.written), "{what}");
    assert_eq!(parts.compiled.page_count(), whole.compiled.page_count(), "{what}: the pages");
    for page in 0..whole.compiled.page_count() {
        let text = |done: &Typeset| done.compiled.page_text(page);
        assert_eq!(text(parts), text(whole), "{what}: page {page}");
        assert!(drawing(parts, page) == drawing(whole, page), "{what}: page {page} looks different");
        assert_eq!(parts.compiled.page_label(page), whole.compiled.page_label(page), "{what}: page {page}");
        assert_eq!(parts.compiled.page_size(page), whole.compiled.page_size(page), "{what}: page {page}");
    }
    let places = |done: &Typeset| Geometry::read(&done.compiled, &done.written);
    assert!(places(parts) == places(whole), "{what}: the places of the letters");
    // The links, the outline, the numbers of the pages, the tags, the title: all of it.
    for standard in ["", "a-2b"] {
        let pdf = |done: &Typeset| done.compiled.pdf(standard, Moment::from_unix(0)).expect("a PDF");
        assert!(pdf(parts) == pdf(whole), "{what}: the PDF {standard}");
    }
}

/// A document from its text.
fn read(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// A small thesis with something of everything that a chapter takes from the others.
fn thesis(layout: &str, more: &str) -> Document {
    let words = "The water is deep and the tide is slow. ".repeat(60);
    let body = format!(
        "::: {{.contents}}\n:::\n\n# Preface {{-}}\n\nBefore all, see @sec:two.\n\n\
         # One {{#sec:one}}\n\n{words}^[A note, with [@airy1845].]\n\n$$ a = b $$ {{#eq:a}}\n\n\
         ## Inside {{#sec:inside}}\n\nIt cites [@knuth1984] and @eq:c of @sec:two.\n\n{words}\n\n\
         | a | b |\n|---|---|\n| c | d |\n\n: A table. {{#tbl:one}}\n\n\
         # Two {{#sec:two}}\n\n{words}\n\nAs in @eq:a, @tbl:one and [@airy1845].^[Another note.]\n\n$$ c = d $$ {{#eq:c}}\n\n\
         ```python\nprint(1)\n```\n\n: A listing. {{#lst:one}}\n\n\\newpage\n\n{more}\n\n\
         # Three\n\nSee @sec:inside, @lst:one and @tbl:one.\n\n\
         # More {{#sec:more .appendix}}\n\n$$ e = f $$ {{#eq:e}}\n\n{words}\n\n\
         # Last {{.appendix}}\n\nAfter @eq:e of @sec:more.\n"
    );
    read(&format!("+++\ntitle = \"A thesis\"\nbibliography = [\"refs.bib\"]\n{layout}+++\n\n{body}"))
}

const CHAPTERS: &str = "[layout.headings]\nchapters = true\n";

#[test]
fn a_thesis_by_parts_is_the_same_whatever_its_layout() {
    let bench = Bench::new(vec![("refs.bib", ENTRIES.to_string())]);
    let page = "[layout.page]\ntitle_page = true\n";
    let sides = "[layout.page]\ntwo_sided = true\n[layout.running.header]\nleft = \"{section}\"\nright = \"{page} / {pages}\"\n";
    let numbers =
        "[layout.numbering]\nequations_by_section = true\nfigures_by_section = true\nroman_front_matter = true\n";
    let layouts = [
        ("plain", String::new()),
        ("title page", page.to_string()),
        ("two sides", sides.to_string()),
        ("numbers", format!("{numbers}{sides}")),
        ("endnotes", String::from("[layout.notes]\nendnotes = true\n")),
        ("columns", String::from("[layout.page]\ncolumns = 2\n")),
        ("line numbers", String::from("[layout.text]\nline_numbers = true\n")),
    ];
    for (name, layout) in layouts {
        bench.same(&thesis(&format!("{CHAPTERS}{layout}"), "Words."), None, name);
    }
}

#[test]
fn after_each_edit_the_parts_are_those_of_the_whole() {
    let bench = Bench::new(vec![("refs.bib", ENTRIES.to_string())]);
    let mut last: Option<Typeset> = None;
    let edits = [
        ("at first", "Words."),
        ("a word", "Words more."),
        ("a formula", "Words more.\n\n$$ x = y $$ {#eq:x}\n\nBy @eq:x."),
        ("a chapter", "Words.\n\n# New\n\n$$ x = y $$\n\nIn it."),
        ("the chapter gone", "Words."),
        ("a mistake", "Words $x + nothing$."),
        ("a mistake in a formula alone", "Words.\n\n$$ x + nothing $$ {#eq:x}\n\nBy @eq:x."),
        ("mended", "Words $x$."),
        ("a page", "Words.\n\n\\newpage\n\nMore."),
        ("a label that is nowhere", "Words, see @eq:nowhere."),
    ];
    for (what, more) in edits {
        last = Some(bench.same(&thesis(CHAPTERS, more), last.as_ref(), what));
    }
}

#[test]
fn what_reaches_from_a_chapter_to_the_next_is_typeset_whole() {
    let bench = Bench::new(vec![("refs.bib", ENTRIES.to_string())]);
    let raw = |typst: &str| format!("```{{=typst}}\n{typst}\n```");
    let whole = |document: &Document| !bench.parts(document, None).compiled.is_by_parts();
    assert!(whole(&thesis(CHAPTERS, &raw("#set text(fill: red)"))));
    assert!(whole(&thesis(CHAPTERS, &raw("#counter(page).update(7)"))));
    assert!(whole(&thesis("", "Words.")), "without chapters");
    // What acts where it is written only is no hindrance.
    bench.same(&thesis(CHAPTERS, &raw("#text(fill: red)[Red.]")), None, "raw");
}

#[test]
fn a_file_that_changes_is_seen_by_the_chapters_that_use_it() {
    let document = thesis(CHAPTERS, "Words.");
    let mut bench = Bench::new(vec![("refs.bib", ENTRIES.to_string())]);
    let before = bench.same(&document, None, "before");
    bench.files = Files::none().with("refs.bib", ENTRIES.replace("Tides", "Waves").into_bytes());
    let after = bench.same(&document, Some(&before), "after");
    let printed = |done: &Typeset| {
        (0..done.compiled.page_count())
            .any(|page| done.compiled.page_text(page).is_some_and(|text| text.contains("Waves")))
    };
    assert!(!printed(&before) && printed(&after));
}

/// The benchmark's thesis with chapters.
fn long(pages: usize) -> (Bench, Document) {
    let long = Long { filling: Filling::Thesis, pages };
    let mut document = read(&long.document());
    document.layout.headings.chapters = true;
    (Bench::new(long.files()), document)
}

#[test]
fn the_benchmark_thesis_is_the_same_by_parts() {
    let (bench, document) = long(if cfg!(debug_assertions) { 6 } else { 24 });
    bench.same(&document, None, "the thesis");
}

/// Too long for every run of the tests: `cargo test --release -p decker-typeset --test parts -- --ignored`.
#[test]
#[ignore = "typesets more than two hundred pages, several times"]
fn a_thesis_of_two_hundred_pages_is_the_same_by_parts_after_each_edit() {
    let (mut bench, document) = long(270);
    // As in a window: chapters of four pages go together.
    bench.way = ByParts::WhenLong;
    let first = bench.same(&document, None, "at first");
    assert!(first.compiled.page_count() > 200, "{} pages", first.compiled.page_count());
    let long = Long { filling: Filling::Thesis, pages: 270 };
    let start = long.document();
    let middle = start.len() / 2 + start[start.len() / 2..].find("\n\n").expect("a paragraph");
    let mut last = first;
    for (what, added) in
        [("a word", "Words."), ("a formula", "$$ z = 1 $$ {#eq:new}\n\nBy @eq:new."), ("a chapter", "# New\n\nWords.")]
    {
        let mut document = read(&format!("{}\n\n{added}{}", &start[..middle], &start[middle..]));
        document.layout.headings.chapters = true;
        last = bench.same(&document, Some(&last), what);
    }
}
