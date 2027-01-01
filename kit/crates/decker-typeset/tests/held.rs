//! Numbers that wait to be updated (`Metadata::numbers_on_demand`): just updated, the pages are
//! those Typst counts itself; after an edit, what was there keeps its number, and what is new says
//! that it has none yet.

use std::collections::BTreeSet;

use decker_doc::Document;
use decker_typeset::{typeset, typeset_after, ByParts, Engine, Files, Geometry, Held, Options, Typeset};

/// Entries.
const ENTRIES: &str = "@book{knuth1984, author = {Knuth, Donald}, title = {The Book}, publisher = {P}, year = 1984}\n";

/// A document from its text.
fn read(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// A paper with one of everything that has a number, and a reference to each in both forms.
fn paper(layout: &str, more: &str) -> Document {
    let words = "The water is deep and the tide is slow. ".repeat(20);
    read(&format!(
        "+++\ntitle = \"A paper\"\nbibliography = [\"refs.bib\"]\n{layout}+++\n\n::: {{.contents}}\n:::\n\n\
         # One {{#sec:one}}\n\n{more}\n\n{words}^[A note.]\n\n$$ a = b $$ {{#eq:a}}\n\n\
         $$ a &= integral_0^1 b \\ &= c / d $$ {{#eq:lines}}\n\n$$ x = y $$ {{.unnumbered}}\n\n\
         ## Inside {{#sec:inside}}\n\nSee @eq:a, -@eq:a, [@eq:a]{{.parens}}, @eq:lines, @sec:inside, -@sec:inside, @thm:t and @lst:one of [@knuth1984].\n\n\
         ### Deep {{#sec:deep}}\n\nSee @sec:deep.\n\n\
         | a | b |\n|---|---|\n| c | d |\n\n: A table. {{#tbl:one}}\n\n\
         # Two {{#sec:two}}\n\n{words} See @tbl:one, -@tbl:one, @fig:one, -@fig:one, @fig:a, -@fig:b, [@fig:a]{{.parens}}, and page [@sec:one]{{.page}}.\n\n\
         ![A figure.](wave.svg){{#fig:one}}\n\n\
         ::: {{#fig:both .subfigures}}\n![P](wave.svg){{#fig:a}}\n![Q](wave.svg){{#fig:b}}\n\nTwo.\n:::\n\n\
         ::: {{#thm:t .theorem}}\nTrue.\n:::\n\n::: {{.lemma}}\nTrue too.\n:::\n\n::: {{.remark}}\nWell.\n:::\n\n\
         ```python\nprint(1)\n```\n\n: A listing. {{#lst:one}}\n\n# Thanks {{.unnumbered}}\n\nTo all.\n\n\
         # More {{#sec:more .appendix}}\n\n$$ e = f $$ {{#eq:e}}\n\nBy @eq:e and @sec:more.\n\n\
         ::: {{.figures}}\n:::\n\n::: {{.tables}}\n:::\n"
    ))
}

/// What the documents are typeset with.
struct Bench {
    engine: Engine,
    files: Files,
    options: Options,
}

impl Bench {
    fn new() -> Bench {
        let wave = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><path d=\"M0 0h9v9z\"/></svg>";
        let files = Files::none().with("refs.bib", ENTRIES.into()).with("wave.svg", wave.into());
        Bench { engine: Engine::new(), files, options: Options::default().with_bibliography(ENTRIES) }
    }

    /// Typesets with numbers that wait, as a window does.
    fn held(&self, document: &Document, held: Held, before: Option<&Typeset>) -> Typeset {
        let options = Options { held: Some(held), by_parts: ByParts::WhenLong, ..self.options.clone() };
        typeset_after(&self.engine, document, &self.files, &options, before).expect("pages")
    }

    /// Typesets with the numbers Typst counts.
    fn counted(&self, document: &Document) -> Typeset {
        typeset(&self.engine, document, &self.files, &self.options).expect("pages")
    }
}

/// The words of all the pages.
fn words(done: &Typeset) -> Vec<String> {
    (0..done.compiled.page_count()).filter_map(|page| done.compiled.page_text(page)).collect()
}

/// Where each letter is, from left to right, with its page. How tall a reference is taken to be is
/// left out: a number that waits is made of letters of the text, one that is counted is not.
fn places(done: &Typeset) -> Vec<(String, usize, i64, i64)> {
    let thousandths = |length: f64| (length * 1000.0).round() as i64;
    let geometry = Geometry::read(&done.compiled, &done.written);
    let spots = geometry.texts().iter().flat_map(|text| {
        let name = format!("{:?} {:?}", text.block, text.part);
        text.spots.iter().flatten().map(move |spot| (name.clone(), *spot))
    });
    spots.map(|(name, spot)| (name, spot.page, thousandths(spot.left), thousandths(spot.right))).collect()
}

#[test]
fn numbers_just_updated_are_those_typst_counts() {
    let bench = Bench::new();
    let sections = "[layout.numbering]\nequations_by_section = true\nfigures_by_section = true\nroman_tables = true\n";
    // A letter does not number its headings.
    let numbered = decker_layout::bases().iter().filter(|layout| layout.headings.numbered);
    let bases = numbered.map(|layout| {
        (layout.base.clone(), format!("[layout]\nbase = {:?}\nbase_version = {}\n", layout.base, layout.base_version))
    });
    let others = [
        ("sections", sections),
        ("French", "language = \"fr\"\n"),
        ("chapters", "[layout.headings]\nchapters = true\n"),
    ];
    let layouts = others.map(|(name, layout)| (name.to_string(), layout.to_string())).into_iter().chain(bases);
    for (name, layout) in layouts {
        // A piece of Typst that sets something: the document is typeset as one source, chapters or not.
        let document = paper(&layout, "```{=typst .from-here}\n#set text(fill: black)\n```");
        let (held, counted) = (bench.held(&document, Held::updated(&document), None), bench.counted(&document));
        assert!(!held.compiled.is_by_parts(), "{name}");
        assert!(held.written.source.contains("decker.held("), "{name}: nothing waits");
        for (page, (held, counted)) in words(&held).iter().zip(words(&counted)).enumerate() {
            assert_eq!(*held, counted, "{name}: page {page}");
        }
        assert_eq!(held.compiled.page_count(), counted.compiled.page_count(), "{name}");
        let (left, right) = (places(&held), places(&counted));
        let first = left.iter().zip(&right).find(|(held, counted)| held != counted);
        assert!(left.len() == right.len() && first.is_none(), "{name}: not at the same place: {first:?}");
    }
}

/// A document made another by an edit: what they have in common keeps its id.
fn rewritten(before: &Document, wanted: &Document) -> Document {
    let mut document = before.clone();
    let stamp = decker_doc::edit::Stamp::default();
    decker_doc::edit::Editor::new(&mut document, stamp).rewrite(wanted).expect("rewritten");
    document
}

/// A paper before and after a section and a formula come first in it, with the ids it had.
fn grown() -> (Document, Document) {
    let before = read(
        "# One {#sec:one}\n\n$$ a = b $$ {#eq:a}\n\nBy @eq:a of @sec:one.\n\n# Two {#sec:two}\n\n$$ c = d $$ {#eq:c}\n\n\
         By @eq:c of @sec:two.\n",
    );
    let after = read(
        "# New {#sec:new}\n\n$$ x = y $$ {#eq:x}\n\nBy @eq:x of @sec:new.\n\n# One {#sec:one}\n\n$$ a = b $$ {#eq:a}\n\n\
         By @eq:a of @sec:one.\n\n# Two {#sec:two}\n\n$$ c = d $$ {#eq:c}\n\nBy @eq:c of @sec:two.\n",
    );
    let grown = rewritten(&before, &after);
    (before, grown)
}

#[test]
fn what_was_there_keeps_its_number_and_what_is_new_has_none_until_the_update() {
    let bench = Bench::new();
    let (before, after) = grown();
    let held = Held::updated(&before);
    assert!(!held.is_due());
    let first = bench.held(&before, held.clone(), None);
    let held = held.on(&after);
    assert!(held.is_due());
    let then = bench.held(&after, held, Some(&first));
    let text = words(&then).join("\n");
    for line in [
        "• New",
        "(•)",
        "By Equation (•) of Section •.",
        "1 One",
        "By Equation (1) of Section 1.",
        "By Equation (2) of Section 2.",
    ] {
        assert!(text.contains(line), "{line:?} is not in {text}");
    }
    let updated = bench.held(&after, Held::updated(&after), Some(&then));
    assert_eq!(words(&updated), words(&bench.counted(&after)));
}

#[test]
fn a_chapter_that_was_not_edited_waits_and_the_one_in_hand_is_right() {
    let chapters = |text: &str| read(&format!("+++\n[layout.headings]\nchapters = true\n+++\n\n{text}"));
    let first = "# One {#sec:one}\n\n$$ a = b $$ {#eq:a}\n\nBy @eq:a.\n\n";
    let second = "# Two {#sec:two}\n\n$$ c = d $$ {#eq:c}\n\nBy @eq:c of @sec:two.\n";
    let bench = Bench::new();
    let before = chapters(&format!("{first}{second}"));
    let was = bench.held(&before, Held::updated(&before), None);
    assert!(was.compiled.is_by_parts() && !was.compiled.has_old_numbers() && !was.held);

    let after = chapters(&format!("{first}$$ x = y $$ {{#eq:x}}\n\nBy @eq:x.\n\n{second}"));
    let after = rewritten(&before, &after);
    let held = Held::updated(&before).on(&after);
    let then = bench.held(&after, held, Some(&was));
    assert!(then.compiled.has_old_numbers());
    let shown = words(&then);
    // The new formula is right at once; the next chapter still counts from the old ones.
    assert!(shown[0].contains("By Equation (2)."), "{shown:?}");
    assert!(shown[1].contains("By Equation (2) of Chapter 2."), "{shown:?}");

    let updated = bench.held(&after, Held::updated(&after), Some(&then));
    assert!(!updated.compiled.has_old_numbers());
    assert_eq!(words(&updated), words(&bench.counted(&after)));
}
