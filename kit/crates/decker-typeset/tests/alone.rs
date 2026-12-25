//! A chapter typeset alone looks as it does in the whole document: the same words at the same
//! places, the same numbers. Only what leads out of it is no link, and its last page is where the
//! chapter ends.

use std::collections::BTreeSet;
use std::ops::Range;

use decker_doc::{Block, BlockKind, Document};
use decker_typeset::{
    typeset, ChapterAlone, ChapterPlaces, Engine, Files, Geometry, Ground, Options, Typeset, UserTemplate,
};

/// Entries.
const ENTRIES: &str = "@book{knuth1984, author = {Knuth, Donald}, title = {The Book}, publisher = {P}, year = 1984}\n\
                     @book{airy1845, author = {Airy, George}, title = {Tides}, publisher = {F}, year = 1845}\n\
                     @book{airy1845b, author = {Airy, George}, title = {Waves}, publisher = {F}, year = 1845}\n\
                     @book{zorn1900, author = {Zorn, Anders}, title = {Last}, publisher = {F}, year = 1900}\n";

/// Acronyms.
const NOTATIONS: &str = "[acronyms.dns]\nshort = \"DNS\"\nlong = \"direct numerical simulation\"\n\n\
                        [acronyms.les]\nshort = \"LES\"\nlong = \"large eddy simulation\"\n";

/// Each chapter gives something to those after it, and takes from all.
fn thesis(layout: &str) -> Document {
    let words = "The water is deep and the tide is slow. ".repeat(60);
    let text = format!(
        "+++\ntitle = \"A thesis\"\nbibliography = [\"refs.bib\"]\n{layout}+++\n\n\
         # Preface {{-}}\n\nBefore all, see @sec:two and [@zorn1900].\n\n\
         # One {{#sec:one}}\n\n{words}^[A note, with [@airy1845].]\n\nBy @dns of $x$.\n\n$$ a = b $$ {{#eq:a}}\n\n\
         ## Inside {{#sec:inside}}\n\nIt cites [@knuth1984] and @eq:c of @sec:two, page [@sec:more]{{.page}}.\n\n{words}\n\n\
         | a | b |\n|---|---|\n| c | d |\n\n: A table. {{#tbl:one}}\n\n::: {{#thm:one .theorem}}\nTrue.\n:::\n\n\
         # Two {{#sec:two}}\n\n{words}\n\nAs in @eq:a, -@eq:a, @tbl:one, @thm:one and [@airy1845b; @airy1845].^[Another note.]\n\n\
         $$ c = d $$ {{#eq:c}}\n\nBy @dns and @les, @sec:inside on page [@sec:inside]{{.page}}.\n\n\
         ```python\nprint(1)\n```\n\n: A listing. {{#lst:one}}\n\n::: {{.theorem}}\nTrue too.\n:::\n\n\
         | a | b |\n|---|---|\n| c | d |\n\n: Another. {{#tbl:two}}\n\n\
         # Three\n\nSee @sec:inside, @lst:one and @tbl:one. By @les.\n\n\
         # More {{#sec:more .appendix}}\n\n$$ e = f $$ {{#eq:e}}\n\n{words}\n\n\
         # Last {{.appendix}}\n\nAfter @eq:e of @sec:more [@airy1845].\n"
    );
    let acronyms = BTreeSet::from(["dns".to_string(), "les".to_string()]);
    decker_doc::format::read(&text, &acronyms).expect("a document")
}

/// What documents are typeset with.
struct Bench {
    engine: Engine,
    files: Files,
    options: Options,
}

impl Bench {
    fn new() -> Bench {
        let notations = decker_science::NotationSet::from_toml(NOTATIONS).expect("notations");
        let options = Options::default().with_bibliography(ENTRIES).with_notations(&notations, "en");
        Bench { engine: Engine::new(), files: Files::none().with("refs.bib", ENTRIES.into()), options }
    }

    fn typeset(&self, document: &Document, options: &Options) -> Typeset {
        let done = typeset(&self.engine, document, &self.files, options).expect("pages");
        assert!(done.failed.is_empty(), "{:?}", done.failed);
        done
    }

    /// The options to typeset a chapter alone with, given the pages of the whole.
    fn alone(&self, document: &Document, chapter: &Range<usize>, places: ChapterPlaces) -> (Document, Options) {
        let blocks = document.blocks();
        let own = document.excerpt(&blocks[chapter.clone()]);
        let alone = ChapterAlone::new(&blocks[..chapter.start], &own, &blocks[chapter.end..], places);
        (own, Options { alone: Some(alone.into()), ..self.options.clone() })
    }
}

/// Where the chapters of a document are.
fn chapters(document: &Document) -> Vec<Range<usize>> {
    let starts = |block: &Block| matches!(&block.kind, BlockKind::Heading(heading) if heading.level <= 1);
    let blocks = document.blocks();
    let mut at: Vec<usize> = (0..blocks.len()).filter(|rank| starts(&blocks[*rank])).collect();
    at.push(blocks.len());
    at.windows(2).map(|pair| pair[0]..pair[1]).collect()
}

/// The words of a page, and the number on it.
fn page(done: &Typeset, page: usize) -> (Option<String>, Option<String>) {
    (done.compiled.page_text(page), done.compiled.page_label(page))
}

/// Where each letter of a block is, from left to right, counting the pages from `from`. How tall a
/// reference is taken to be is left out: one written as text is made of letters of the text.
fn letters(geometry: &Geometry, block: &Block, from: usize) -> Vec<(usize, i64, i64)> {
    let thousandths = |length: f64| (length * 1000.0).round() as i64;
    let texts = geometry.texts().iter().filter(|text| text.block == block.id);
    let spots = texts.flat_map(|text| text.spots.iter().flatten().copied().collect::<Vec<_>>());
    spots.map(|spot| (spot.page - from, thousandths(spot.left), thousandths(spot.right))).collect()
}

/// The page of a block, from 0.
fn page_of(geometry: &Geometry, block: &Block) -> usize {
    geometry.block(block.id).and_then(|there| there.boxes.first()).expect("on a page").page
}

/// The pages a chapter is told of, for the chapter that starts at `first`.
fn places(whole: &Typeset, there: &Geometry, document: &Document, first: &Block) -> ChapterPlaces {
    let number = |block: &Block| whole.compiled.page_number(page_of(there, block));
    let labels = document.blocks().iter().filter_map(|block| Some((block.attrs.label.clone()?, number(block)?)));
    let pages = whole.compiled.page_number(whole.compiled.page_count() - 1);
    let columns = (!document.layout.headings.chapters).then_some(usize::from(document.layout.page.columns));
    let lines = there.block(first.id).map_or(0, |one| whole.compiled.lines_before(&one.boxes[0], columns));
    ChapterPlaces { first: number(first), pages, lines, labels: labels.collect() }
}

/// Compares each chapter alone with the same in the whole document.
fn assert_same(bench: &Bench, document: &Document, name: &str) {
    let whole = bench.typeset(document, &bench.options);
    let there = Geometry::read(&whole.compiled, &whole.written);
    for (rank, chapter) in chapters(document).into_iter().enumerate() {
        let what = format!("{name}, chapter {rank}");
        let first = &document.blocks()[chapter.start];
        let (own, options) = bench.alone(document, &chapter, places(&whole, &there, document, first));
        let alone = bench.typeset(&own, &options);
        let here = Geometry::read(&alone.compiled, &alone.written);
        let start = page_of(&there, first);
        for block in own.blocks() {
            assert_eq!(letters(&here, block, 0), letters(&there, block, start), "{what}: {:?}", block.kind);
        }
        for rank in 0..alone.compiled.page_count() {
            assert_eq!(page(&alone, rank), page(&whole, start + rank), "{what}: page {rank}");
        }
    }
}

/// What a layout needs for its level 1 to start pages.
const CHAPTERS: &str = "[layout.headings]\nchapters = true\n";

#[test]
fn each_chapter_alone_is_as_in_the_whole_whatever_the_layout() {
    let bench = Bench::new();
    let sides = "[layout.page]\ntwo_sided = true\n[layout.running.header]\nleft = \"{section}\"\nright = \"{page} / {pages}\"\n";
    let numbers =
        "[layout.numbering]\nequations_by_section = true\nfigures_by_section = true\nroman_front_matter = true\n";
    let by_author = "[layout.citations]\nstyle = \"apa\"\n";
    let layouts = [
        ("plain", String::new()),
        ("title page", String::from("[layout.page]\ntitle_page = true\n")),
        ("two sides", sides.to_string()),
        ("numbers", format!("{numbers}{sides}")),
        ("columns", String::from("[layout.page]\ncolumns = 2\n")),
        ("by author", by_author.to_string()),
        ("lines", String::from("[layout.text]\nline_numbers = true\n")),
        ("lines in columns", String::from("[layout.page]\ncolumns = 2\n[layout.text]\nline_numbers = true\n")),
    ];
    for (name, layout) in layouts {
        assert_same(&bench, &thesis(&format!("{CHAPTERS}{layout}")), name);
    }
}

#[test]
fn a_chapter_alone_has_the_template_of_the_document_without_its_title_page() {
    let mut bench = Bench::new();
    let template = |text: &str| UserTemplate { file: "own.typ".into(), text: text.into() };
    let page = "set page(margin: 90pt, numbering: \"1\", footer: context [Own #counter(page).display()])\n";
    let title = "align(center, text(2em, title))\npagebreak()\n[Dedicated to all.]\npagebreak()\n";
    let text = format!(
        "#let template(title: none, ..rest, body) = {{\n{page}{title}set text(fill: blue, size: 9pt)\nbody\n}}\n"
    );
    bench.options.template = Some(template(&text));
    assert_same(&bench, &thesis(CHAPTERS), "a template with a title page");

    // The title on the page of the text: the chapter has a page of its own without it.
    let text =
        "#let template(title: none, ..rest, body) = {\nset text(size: 9pt)\n[By the template: #title]\nbody\n}\n";
    bench.options.template = Some(template(text));
    let document = thesis("");
    let (own, options) = bench.alone(&document, &chapters(&document)[3], ChapterPlaces::default());
    let printed = bench.typeset(&own, &options).compiled.page_text(0).unwrap_or_default();
    assert!(printed.starts_with("3 Three") && !printed.contains("By the template"), "{printed}");

    // One that has no page to start on is left out, and the chapter shows.
    let text = "#let template(..rest, body) = block(stroke: 1pt, body)\n";
    bench.options.template = Some(template(text));
    let (own, options) = bench.alone(&document, &chapters(&document)[3], ChapterPlaces::default());
    assert!(bench.typeset(&own, &options).compiled.page_text(0).unwrap_or_default().contains("3 Three"));
}

#[test]
fn a_chapter_that_starts_no_page_has_its_numbers_too() {
    // On a page of its own it is not where it is in the whole: its words are compared.
    let (bench, document) = (Bench::new(), thesis(""));
    let whole = bench.typeset(&document, &bench.options);
    let printed: Vec<String> = (0..whole.compiled.page_count()).filter_map(|at| whole.compiled.page_text(at)).collect();
    let printed = printed.join("\n");
    let chapter = chapters(&document).remove(3);
    let (own, options) = bench.alone(&document, &chapter, ChapterPlaces::default());
    let alone = bench.typeset(&own, &options).compiled.page_text(0).unwrap_or_default();
    for line in alone.lines().filter(|line| *line != "1") {
        assert!(printed.contains(line), "{line:?} is not in the whole");
    }
    assert!(alone.starts_with("3 Three\nSee Section 1.1, Listing 1 and Table 1. By LES."), "{alone}");
}

#[test]
fn the_lines_of_a_chapter_that_starts_in_a_page_go_on_from_those_before() {
    let bench = Bench::new();
    for columns in [1, 2] {
        let document = thesis(&format!("[layout.page]\ncolumns = {columns}\n[layout.text]\nline_numbers = true\n"));
        let whole = bench.typeset(&document, &bench.options);
        let there = Geometry::read(&whole.compiled, &whole.written);
        let told = |chapter: &Range<usize>| places(&whole, &there, &document, &document.blocks()[chapter.start]);
        let chapters = chapters(&document);
        let (chapter, next) = (&chapters[3], &chapters[4]);
        let (own, options) = bench.alone(&document, chapter, told(chapter));
        let alone = bench.typeset(&own, &options).compiled.page_text(0).unwrap_or_default();
        let printed: Vec<usize> = alone.lines().filter_map(|line| line.parse().ok()).collect();
        let (first, last) = (told(chapter).lines, told(next).lines);
        // Its title and its one paragraph, then the number of the page.
        assert_eq!((printed[..2].to_vec(), last), (vec![first + 1, first + 2], first + 2), "{alone}");
    }
}

#[test]
fn without_the_pages_of_the_whole_a_page_elsewhere_is_not_known() {
    let (bench, document) = (Bench::new(), thesis(CHAPTERS));
    let chapter = chapters(&document).remove(1);
    let (own, options) = bench.alone(&document, &chapter, ChapterPlaces::default());
    let alone = bench.typeset(&own, &options);
    assert_eq!(alone.compiled.page_label(0).as_deref(), Some("1"));
    let words: String = (0..alone.compiled.page_count()).filter_map(|at| alone.compiled.page_text(at)).collect();
    assert!(words.contains("of Chapter 2, page •."), "{words}");
}

#[test]
fn notes_kept_for_the_end_are_at_the_end_of_the_chapter_under_their_numbers() {
    let (bench, document) = (Bench::new(), thesis(&format!("{CHAPTERS}[layout.notes]\nendnotes = true\n")));
    let chapter = chapters(&document).remove(2);
    let (own, options) = bench.alone(&document, &chapter, ChapterPlaces::default());
    let alone = bench.typeset(&own, &options);
    let last = alone.compiled.page_text(alone.compiled.page_count() - 1).unwrap_or_default();
    assert!(last.contains("2 Another note.") && !last.contains("A note"), "{last}");
}

#[test]
fn a_letter_typed_in_a_chapter_alone_is_echoed() {
    let (bench, document) = (Bench::new(), thesis(CHAPTERS));
    let chapter = chapters(&document).remove(3);
    let (own, options) = bench.alone(&document, &chapter, ChapterPlaces::default());
    let ground = Ground::new(bench.typeset(&own, &options), own.clone());
    let text = decker_doc::format::write(&own).expect("text").replace("By @les", "Now by @les");
    let mut typed = own.clone();
    let acronyms = BTreeSet::from(["les".to_string()]);
    let mut wanted = decker_doc::format::read(&text, &acronyms).expect("a document");
    wanted.meta = own.meta.clone();
    let stamp = decker_doc::edit::Stamp::default();
    decker_doc::edit::Editor::new(&mut typed, stamp).rewrite(&wanted).expect("rewritten");
    let (own, options) = {
        let blocks = document.blocks();
        let alone =
            ChapterAlone::new(&blocks[..chapter.start], &typed, &blocks[chapter.end..], ChapterPlaces::default());
        (typed, Options { alone: Some(alone.into()), ..bench.options.clone() })
    };
    assert!(ground.echo(&bench.engine, &own, &bench.files, &options).is_some_and(|echo| !echo.pages.is_empty()));
}
