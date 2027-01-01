//! A document typeset by parts, each chapter apart, is the document typeset whole: the same
//! pages, and the same place for every letter. **This is the test that fails when an upgrade of
//! Typst changes what `src/parts/table.rs` rests on.**

use std::collections::BTreeSet;

use decker_corpus::long::{Filling, Long};
use decker_doc::Document;
use decker_typeset::{
    typeset, typeset_after, typeset_showing, ByParts, Engine, Files, Geometry, Moment, Options, Typeset,
};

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
    fn new<N: AsRef<str>>(files: Vec<(N, String)>) -> Bench {
        let mut bench =
            Bench { engine: Engine::new(), files: Files::none(), options: Options::default(), way: ByParts::Always };
        for (name, content) in files {
            let name = name.as_ref();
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
    read(&thesis_text(layout, more))
}

/// The text of [`thesis`].
fn thesis_text(layout: &str, more: &str) -> String {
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
    format!("+++\ntitle = \"A thesis\"\nbibliography = [\"refs.bib\"]\n{layout}+++\n\n{body}")
}

/// A document after an edit, from its text before and after: what was added has new names, and the rest
/// those it had. Read again, every block after would have another name, and every part be a new one.
fn added(before: &str, after: &str) -> Document {
    let (mut document, after) = (read(before), read(after));
    let same = document.blocks().iter().zip(after.blocks()).take_while(|(old, new)| old.kind == new.kind).count();
    let more = after.blocks().len() - document.blocks().len();
    for (rank, block) in after.blocks()[same..same + more].iter().enumerate() {
        document.insert(same + rank, block.attrs.clone(), block.kind.clone());
    }
    assert!(document.blocks().iter().zip(after.blocks()).all(|(one, other)| one.kind == other.kind));
    document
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
fn the_symbols_link_to_a_list_in_another_part() {
    let mut bench = Bench::new(vec![("refs.bib", ENTRIES.to_string())]);
    let notations = "[notations.speed]\nsymbol = 'u'\n[notations.depth]\nsymbol = 'h'\n";
    let set = decker_science::NotationSet::from_toml(notations).expect("valid notations");
    bench.options = bench.options.with_notations(&set, "en");
    let layout = format!("{CHAPTERS}[layout.symbols]\nlinks = true\n");
    let more = "With $speed$ here.\n\n# Symbols\n\n::: {.symbols}\n:::\n\nThen $depth$ and $speed$.";
    let before = bench.same(&thesis(&layout, more), None, "links");
    // The first page of a symbol follows the text before it, in another part.
    let (old, new) = (thesis_text(&layout, more), thesis_text(&layout, &format!("$depth$\n\n\\newpage\n\n{more}")));
    bench.same(&added(&old, &new), Some(&before), "links after an edit");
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

/// A part is told of the titles of the others without their words, which would lay all out again at each letter of a
/// title: but for those that it prints.
#[test]
fn every_form_of_a_reference_to_another_chapter_is_that_of_the_whole() {
    let bench = Bench::new(vec![("refs.bib", ENTRIES.to_string())]);
    let forms = ["title", "page", "number", "short", "full", "with-page"];
    let all: Vec<String> = ["sec:one", "sec:inside", "sec:more", "eq:a", "tbl:one"]
        .iter()
        .flat_map(|label| forms.map(|form| format!("[@{label}]{{.{form}}}")))
        .collect();
    let more = format!("To {}.", all.join(", "));
    let before = bench.same(&thesis(CHAPTERS, &more), None, "at first");
    assert!(before.compiled.page_text(4).is_some());
    let printed: String =
        (0..before.compiled.page_count()).filter_map(|page| before.compiled.page_text(page)).collect();
    assert!(printed.contains("To One,") && printed.contains("Inside,"), "{printed}");
    // A title that changes in its chapter changes where it is printed.
    let other = thesis_text(CHAPTERS, &more).replace("## Inside", "## Deep inside");
    let after = bench.same(&read(&other), Some(&before), "another title");
    let printed: String = (0..after.compiled.page_count()).filter_map(|page| after.compiled.page_text(page)).collect();
    assert!(printed.contains("Deep inside,"), "{printed}");
}

/// Numbers that start again in each chapter are not told to the others (`parts/apart.rs`): what each
/// prints must stay right, whoever names what, and after a chapter without a number.
#[test]
fn numbers_by_chapter_stay_right_after_each_edit() {
    let bench = Bench::new(vec![("refs.bib", ENTRIES.to_string())]);
    let layout = format!(
        "{CHAPTERS}[layout.numbering]\nequations_by_section = true\nfigures_by_section = true\n\
         [layout.running.header]\nleft = \"{{section}}\"\n"
    );
    let table = |label: &str| format!("| a | b |\n|---|---|\n| c | d |\n\n: More. {{#tbl:{label}}}");
    let edits = [
        ("at first", String::new()),
        ("a formula", "$$ x = y $$ {#eq:x}".to_string()),
        ("one that others go on from", "# Aside {-}\n\n$$ x = y $$ {#eq:x}\n\n$$ y = z $$".to_string()),
        ("nothing", String::new()),
        ("named from its chapter", "# Aside {-}\n\nBy @eq:x and @eq:c.\n\n$$ x = y $$ {#eq:x}".to_string()),
        ("a table", table("more")),
        ("two tables", format!("{}\n\nWords, see @tbl:more.\n\n{}", table("more"), table("last"))),
        ("a list of them", format!("::: {{.tables}}\n:::\n\n{}", table("more"))),
        ("a chapter before", "# New\n\n$$ x = y $$\n\nWith @eq:e and @tbl:one.".to_string()),
        ("raw", "```{=typst}\nBy @eq:a.\n```".to_string()),
        ("a lemma", "::: {.lemma #lem:x}\nTrue.\n:::\n\nBy @lem:x and @lst:one.".to_string()),
        (
            "one of the author's own in a new chapter",
            "# New\n\n::: {.theorem kind=\"postulate\" #thm:x}\nTrue.\n:::\n\nBy @thm:x and @lst:one.".to_string(),
        ),
    ];
    let mut last: Option<Typeset> = None;
    for (what, more) in edits {
        let document = added(&thesis_text(&layout, "Words."), &thesis_text(&layout, &format!("Words.\n\n{more}")));
        last = Some(bench.same(&document, last.as_ref(), what));
    }
}

/// Without a clock: the other chapters are laid out again only when the pages are first shown without
/// them (`early`).
#[test]
fn a_formula_numbered_by_chapter_leaves_alone_the_chapters_that_do_not_name_its_own() {
    let bench = Bench::new(Vec::<(&str, String)>::new());
    let follows = |by_section: bool, named: &str| -> bool {
        let of = |more: &str| {
            format!(
                "+++\ntitle = \"T\"\n{CHAPTERS}[layout.numbering]\nequations_by_section = {by_section}\n+++\n\n\
                 # One\n\n$$ a = b $$ {{#eq:a}}\n\nWords.\n\n{more}\n\n# Two\n\n$$ c = d $$ {{#eq:c}}\n\nBy @{named}.\n"
            )
        };
        let options = Options { by_parts: ByParts::Always, ..Options::default() };
        let first = bench.parts(&read(&of("")), None);
        let early = std::sync::atomic::AtomicBool::new(false);
        let show = |_: Typeset| early.store(true, std::sync::atomic::Ordering::Relaxed);
        let more = added(&of(""), &of("$$ x = y $$ {#eq:x}"));
        typeset_showing(&bench.engine, &more, &bench.files, &options, Some(&first), Some(&show)).expect("pages");
        early.into_inner()
    };
    assert!(!follows(true, "eq:c"), "the second chapter has the numbers it had");
    assert!(follows(true, "eq:a"), "it names a formula of the first: it is asked for again");
    assert!(follows(false, "eq:c"), "its formula has another number");
}

#[test]
fn what_reaches_from_a_chapter_to_the_next_is_typeset_whole() {
    let bench = Bench::new(vec![("refs.bib", ENTRIES.to_string())]);
    let raw = |typst: &str| format!("```{{=typst}}\n{typst}\n```");
    let whole = |document: &Document| !bench.parts(document, None).compiled.is_by_parts();
    let from_here = "```{=typst .from-here}\n#set text(fill: red)\n```";
    assert!(whole(&thesis(CHAPTERS, from_here)));
    assert!(whole(&thesis(CHAPTERS, &raw("#counter(page).update(7)"))));
    assert!(whole(&thesis("", "Words.")), "without chapters");
    // What acts where it is written only is no hindrance.
    bench.same(&thesis(CHAPTERS, &raw("#text(fill: red)[Red.]")), None, "raw");
    let rule = thesis(CHAPTERS, &raw("#set text(fill: red)\nRed."));
    assert!(!whole(&rule));
    bench.same(&rule, None, "raw with a rule");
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
fn long(filling: Filling, pages: usize) -> (Bench, Document) {
    let long = Long { filling, pages };
    let mut document = read(&long.document());
    document.layout.headings.chapters = true;
    (Bench::new(long.files()), document)
}

#[test]
fn the_benchmark_thesis_is_the_same_by_parts() {
    for filling in [Filling::Thesis, Filling::Book] {
        let (bench, document) = long(filling, if cfg!(debug_assertions) { 6 } else { 40 });
        bench.same(&document, None, "the thesis");
    }
}

/// Too long for every run of the tests: `cargo test --release -p decker-typeset --test parts -- --ignored`.
#[test]
#[ignore = "typesets more than two hundred pages, several times"]
fn a_thesis_of_two_hundred_pages_is_the_same_by_parts_after_each_edit() {
    for filling in [Filling::Thesis, Filling::Book] {
        edited(filling);
    }
}

/// Edits a long thesis in the middle, and compares after each edit.
fn edited(filling: Filling) {
    let (mut bench, document) = long(filling, 270);
    // As in a window: chapters of four pages go together.
    bench.way = ByParts::WhenLong;
    let first = bench.same(&document, None, "at first");
    assert!(first.compiled.page_count() > 200, "{} pages", first.compiled.page_count());
    let long = Long { filling, pages: 270 };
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
