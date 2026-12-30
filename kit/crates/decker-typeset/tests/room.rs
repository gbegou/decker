//! What is printed where there is little room: a long formula beside its number, a wide table, the
//! spaces of French punctuation at the end of a line, and the comma of a number.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_doc::{BlockKind, Document, Part};
use decker_typeset::{too_wide, typeset, Engine, Files, Geometry, Options, PdfRequest, Spot, Typeset};

use crate::common::everything;

fn made(text: &str) -> (Document, Typeset, Geometry) {
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("it is typeset");
    assert!(done.failed.is_empty(), "{:?}\n{}", done.failed, done.written.source);
    let geometry = Geometry::read(&done.compiled, &done.written);
    (document, done, geometry)
}

/// The kinds of the problems found.
fn problems(text: &str) -> Vec<&'static str> {
    let (document, done, geometry) = made(text);
    too_wide(&document, &done.compiled, &geometry).into_iter().map(|one| one.code).collect()
}

/// An equation of so many terms, as lines of the page.
fn equation(terms: usize) -> Vec<String> {
    let formula = vec!["M"; terms].join(" + ");
    let (_, done, _) = made(&format!("$$ {formula} $$ {{#eq:a}}\n"));
    done.compiled.page_text(0).expect("a page").lines().map(String::from).collect()
}

#[test]
fn the_number_of_a_long_equation_goes_below_it() {
    let own_line = |terms| equation(terms).iter().any(|line| line == "(1)");
    assert!(!own_line(5), "{:?}", equation(5));
    // Between the two, the equation leaves the center and keeps its number beside it.
    let first = (5..40).find(|terms| own_line(*terms)).expect("one is too long");
    assert!((15..20).contains(&first), "{first}");
    assert!((first..first + 6).all(own_line));
}

#[test]
fn no_equation_is_printed_over_its_number() {
    for terms in 12..26 {
        let formula = vec!["M"; terms].join(" + ");
        let (_, done, _) = made(&format!("$$ {formula} $$ {{#eq:a}}\n"));
        // Read from the page, two things over each other are not a space apart.
        let page = done.compiled.page_text(0).expect("a page");
        let line = page.lines().find(|line| line.contains("(1)")).expect("the number");
        assert!(line == "(1)" || line.ends_with(" (1)"), "{terms}: {page}");
    }
}

#[test]
fn an_equation_wider_than_the_text_is_a_problem() {
    let of = |terms: usize| format!("$$ {} $$ {{#eq:a}}\n", vec!["M"; terms].join(" + "));
    assert_eq!(problems(&of(17)), [""; 0]);
    assert_eq!(problems(&of(40)), ["equation.too-wide"]);
}

/// A table with one word in each of its columns.
fn table(words: &[&str]) -> String {
    let line = |cells: &[&str]| format!("| {} |\n", cells.join(" | "));
    let rule = format!("|{}\n", "---|".repeat(words.len()));
    format!("{}{rule}{}\n: Words. {{#tab:a}}\n", line(words), line(words))
}

#[test]
fn a_table_too_wide_is_made_to_fit_or_said() {
    // One long name among short words, then many: the columns share the room, then the text is smaller.
    let long = "mean_wall_pressure_2024";
    assert_eq!(problems(&table(&[long, "a b c d e f g h", long, "a b c d e f g h i j k l", "x"])), [""; 0]);
    let height = |spot: Spot| spot.bottom - spot.top;
    let first = |text: &str| {
        let (document, _, geometry) = made(text);
        let table = document.blocks().iter().find(|block| matches!(block.kind, BlockKind::Table(_))).expect("a table");
        height(geometry.stretch(table.id, &Part::Cell { row: 0, column: 0 }, 0, 1)[0])
    };
    let four = table(&[long; 4]);
    assert_eq!(problems(&four), [""; 0]);
    assert!(first(&four) < 0.99 * first(&table(&[long])), "it is printed smaller");
    assert_eq!(problems(&table(&[long; 8])), ["table.too-wide"]);
}

#[test]
fn columns_come_closer_before_a_cell_goes_on_two_lines() {
    let numbers = " | 1.00".repeat(9);
    let rule = "---|".repeat(10);
    // The name of the row, one letter longer each time: from four on, the table is wider than the text. Past eleven,
    // the columns would be too close, and the name goes on two lines.
    for more in 1..=11 {
        let name = format!("Case {} of all", "m".repeat(more));
        let text = format!("| Run | {}\n|{rule}\n| {name}{numbers} |\n\n: C. {{#tab:a}}\n", "Mach | ".repeat(9));
        let page = made(&text).1.compiled.page_text(0).expect("a page");
        assert!(page.contains(&name), "{more}: {page}");
    }
}

#[test]
fn a_title_of_a_column_stays_on_one_line_where_the_rest_leaves_room() {
    let cell = "words that can go on several lines of the cell without harm";
    let text = format!(
        "| Longitudinal wall pressure | Case | Other |\n|---|---|---|\n| 1 | {cell} | {cell} |\n\n: C. {{#tab:a}}\n"
    );
    let page = made(&text).1.compiled.page_text(0).expect("a page");
    assert!(page.contains("Longitudinal wall pressure"), "{page}");
}

#[test]
fn a_figure_that_floats_on_the_first_page_is_under_the_title() {
    for top in ["true", "false"] {
        let table = "| Alpha | b |\n|---|---|\n| 1 | 2 |\n\n: C. {#tab:a}\n";
        let text = format!("+++\ntitle = \"Omega\"\n[layout.figures]\ntop = {top}\n+++\n\nBefore.\n\n{table}");
        let page = made(&text).1;
        let geometry = Geometry::read(&page.compiled, &page.written);
        let table = geometry.texts().iter().find(|text| matches!(text.part, Part::Cell { .. })).expect("a cell");
        let words = page.compiled.page_text(0).expect("a page");
        assert!(words.find("Omega") < words.find("Alpha"), "{words}");
        assert!(table.spots[0].expect("printed").top > 90.0, "the title is above");
    }
}

#[test]
fn widths_someone_chose_are_kept_and_a_word_over_the_next_column_is_said() {
    let text = "| pressure_at_the_wall | b |\n|---|---|\n| 1 | 2 |\n\n: C. {#tab:a widths=\"5% 20%\"}\n";
    assert_eq!(problems(text), ["table.too-wide"]);
    assert_eq!(problems(&text.replace("5% 20%", "50% 20%")), [""; 0]);
}

#[test]
fn a_french_quotation_mark_stays_with_its_word_at_every_line_end() {
    // One more letter at a time moves every sign to the end of a line sooner or later.
    for more in 0..40 {
        let sentence = "on dit « ici » et « là » ; où ? par « là » ! et voici : « oui » ";
        let text = format!("+++\nlanguage = \"fr\"\n+++\n\n{} {}\n", "m".repeat(more), sentence.repeat(6));
        let (_, done, _) = made(&text);
        for line in done.compiled.page_text(0).expect("a page").lines() {
            assert!(!line.trim_end().ends_with('«'), "{more}: {line}");
            assert!(!line.starts_with(['»', ';', ':', '!', '?']), "{more}: {line}");
        }
    }
}

#[test]
fn the_comma_of_a_number_follows_the_language() {
    // A list has a gap after its comma, which is read back as a space.
    let page = |text: &str| made(text).1.compiled.page_text(0).expect("a page");
    let french = |body: &str| page(&format!("+++\nlanguage = \"fr\"\n+++\n\n{body}\n"));
    assert!(french("$0,25$").contains("0,25"));
    assert!(french("$$ x = 0,25 $$").contains("0,25"));
    assert!(french("$1, 2$").contains("1, 2"));
    assert!(page("$0,25$\n").contains("0, 25"));
    assert!(page("Un [nombre $0,25$ ici]{lang=\"fr\"} here.\n").contains("0,25"));
    assert!(page("::: {lang=\"fr\"}\nUn nombre $0,25$.\n:::\n").contains("0,25"));
    assert!(french("[one $0,25$ here]{lang=\"en\"}").contains("0, 25"));
}

#[test]
fn a_wide_table_of_a_document_without_columns_stays_under_the_title() {
    let one = {
        let table = "| Alpha | b |\n|---|---|\n| 1 | 2 |\n\n: C. {#tab:a .wide}\n";
        let text = format!("+++\ntitle = \"Omega\"\n[layout.page]\ncolumns = 1\n+++\n\nBefore.\n\n{table}");
        made(&text).1.compiled.page_text(0).expect("a page")
    };
    let at = |word: &str| one.find(word).expect("printed");
    assert!(at("Omega") < at("Before") && at("Before") < at("Alpha"), "{one}");
}

#[test]
fn a_mistake_beside_a_number_with_a_comma_sets_aside_its_formula_alone() {
    let text = "+++\nlanguage = \"fr\"\n+++\n\nOn a $unknown = 1,23$ ici.\n\nEt $x = 0,5$.\n";
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("it is typeset");
    let page = done.compiled.page_text(0).expect("a page");
    assert!(page.contains("unknown = 1,23") && page.contains("0,5"), "{page}");
}

#[test]
fn an_accessible_pdf_has_the_words_of_a_number_and_of_an_equation_above_its_number() {
    let long = vec!["M"; 18].join(" + ");
    let text =
        format!("+++\ntitle = \"T\"\nlanguage = \"fr\"\n+++\n\nUn $0,25$.\n\n$$ {long} $$ {{#eq:a}}\n\nVoir @eq:a.\n");
    let (document, done, _) = made(&text);
    let request = PdfRequest {
        standard: "ua-1",
        tagged: true,
        pages: None,
        metadata: Some(&document.meta.written()),
        now: None,
        symbols: None,
    };
    let pdf = everything(&done.compiled.pdf_as(&request).expect("PDF/UA"));
    assert!(pdf.contains("0,25"), "the number is said as one");
    assert!(pdf.contains("M plus M plus"), "the words of the equation");
}

#[test]
fn a_block_of_an_unknown_kind_prints_its_text_and_one_of_your_own_its_name() {
    let page = |text: &str| made(text).1.compiled.page_text(0).expect("a page");
    let slip = page("::: {.toc}\nHere.\n\nThere.\n:::\n");
    assert!(slip.starts_with("Here.") && slip.contains("There.") && !slip.contains("Toc"), "{slip}");
    let own = page("::: {.theorem kind=\"postulate\"}\nHere.\n:::\n");
    assert!(own.contains("Postulate 1. Here."), "{own}");
}
