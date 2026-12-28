//! The symbols of formulas link to the list of symbols, which says where each is first used; the pages
//! look the same.

use std::collections::BTreeSet;

use decker_doc::Document;
use decker_science::NotationSet;
use decker_typeset::{typeset, Engine, Files, Options, PdfRequest, SymbolLinks, Typeset};

/// Notations of every kind: with a prefix, an argument, a style, made of others, and one never used.
const NOTATIONS: &str = "[styles.vect]\ntemplate = 'bold(#1)'\n\
    [notations.speed]\nstyle = 'vect'\nsymbol = 'u'\ndescription = 'Speed'\nunits = 'm s^-1'\n\
    [notations.flow.depth]\nsymbol = 'h_0'\ndescription = 'Depth'\n\
    [notations.mean]\nsymbol = 'overline(#1)'\ndescription = 'Mean'\n\
    [notations.ratio]\nsymbol = '@{speed} / @{flow.depth}'\ndescription = 'Ratio'\n\
    [notations.idle]\nsymbol = 'q'\ndescription = 'Never used'\n";

/// A text of three chapters, whose list comes first.
const TEXT: &str = "::: {.symbols}\n:::\n\n# One $speed$\n\nThe depth $flow.depth^2$ comes first.\n\n\
    # Two\n\n$$speed = mean(flow.depth)_1$$ {#eq:a}\n\nThen $speed$ and @eq:a.\n\n# Three\n\nLast, $ratio$.\n";

/// A document with or without the links.
fn document(links: bool) -> Document {
    let text = format!(
        "+++\ntitle = \"T\"\n[layout.symbols]\nlinks = {links}\n[layout.headings]\nchapters = true\n\
         [layout.running]\nheader = {{ left = \"{{section}}\" }}\n+++\n\n{TEXT}"
    );
    decker_doc::format::read(&text, &BTreeSet::new()).expect("a valid text")
}

/// The notations.
fn options() -> Options {
    Options::default().with_notations(&NotationSet::from_toml(NOTATIONS).expect("valid notations"), "en")
}

/// Its pages.
fn made(document: &Document) -> Typeset {
    let done = typeset(&Engine::new(), document, &Files::none(), &options()).expect("pages");
    assert!(done.failed.is_empty() && done.notations_problem.is_none(), "{:?}", done.failed);
    done
}

/// How many links each page of the PDF of a document has.
fn links_by_page(document: &Document, standard: &str) -> Vec<usize> {
    let (done, symbols, metadata) = (made(document), SymbolLinks::of(document, &options()), document.meta.written());
    let pdf = done
        .compiled
        .pdf_as(&PdfRequest { symbols: symbols.as_ref(), standard, metadata: Some(&metadata), ..PdfRequest::default() })
        .expect("a PDF");
    // Typst writes a file without tags when it finds them wrong.
    let has_tags = pdf.windows(15).any(|bytes| bytes == b"/StructTreeRoot");
    assert!(has_tags, "the PDF is not tagged");
    let pages = decker_typeset::pdf_pages::PdfPages::read(pdf).expect("it is read");
    pages.layout().pages.iter().map(|page| page.links.len()).collect()
}

#[test]
fn each_symbol_of_a_formula_links_to_its_line_which_says_the_first_page() {
    let linked = made(&document(true));
    // speed three times, depth twice, mean once, and once more for the 0 of h_0^2, which the power cuts from its h; ratio, which is speed, a line and depth, here and in the
    // list, where the line of the fraction leads nowhere; then the four pages the list gives.
    for standard in ["", "ua-1"] {
        let (with, without) = (links_by_page(&document(true), standard), links_by_page(&document(false), standard));
        assert_eq!(
            with.iter().sum::<usize>() - without.iter().sum::<usize>(),
            7 + 3 + 2 + 4,
            "{standard}: {with:?} {without:?}"
        );
    }
    let list = linked.compiled.page_text(1).expect("a page");
    let page = |name: &str| {
        let line = list.lines().skip_while(|line| !line.contains(name));
        line.take(3).find_map(|line| line.trim().split(' ').next_back()?.parse::<usize>().ok())
    };
    assert_eq!((page("Depth"), page("Ratio")), (Some(3), Some(5)), "{list}");
    // The title is not a first use: a table of contents prints it again.
    assert_eq!(page("Speed"), Some(4), "{list}");
}

#[test]
fn the_pages_of_the_text_look_the_same_with_the_links() {
    let (plain, linked) = (made(&document(false)), made(&document(true)));
    for page in 2..plain.compiled.page_count() {
        assert!(plain.compiled.png(page, 1.0) == linked.compiled.png(page, 1.0), "page {page}");
    }
}

#[test]
fn a_document_without_the_list_has_no_link() {
    let mut text = decker_doc::format::write(&document(true)).expect("it is written");
    text = text.replace("::: {.symbols}\n:::", "Text.");
    let without = decker_doc::format::read(&text, &BTreeSet::new()).expect("a valid text");
    assert!(!made(&without).written.source.contains("decker-symbol"));
}

#[test]
fn the_list_has_the_title_and_the_order_of_the_layout() {
    let page = |layout: &str| {
        let text = format!("+++\n[layout.symbols]\n{layout}+++\n\n::: {{.symbols}}\n:::\n\nWith $flow.depth$.\n");
        let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("a valid text");
        let set = NotationSet::from_toml(NOTATIONS).expect("valid notations");
        let options = Options::default().with_notations(&document.in_list_order(&set), "en");
        let done = typeset(&Engine::new(), &document, &Files::none(), &options).expect("pages");
        done.compiled.page_text(0).unwrap_or_default()
    };
    // The entries by their place, told by what the list says of each.
    let order = |page: &str| {
        let mut found: Vec<(usize, &str)> =
            ["Speed", "Depth", "Ratio"].into_iter().filter_map(|name| Some((page.find(name)?, name))).collect();
        found.sort_unstable();
        found.into_iter().map(|(_, name)| name).collect::<Vec<_>>()
    };
    let listed = page("");
    assert!(listed.contains("List of Symbols"), "{listed}");
    assert_eq!(order(&listed), ["Speed", "Depth", "Ratio"]);
    let used = page("order = \"first-use\"\ntitle = \"Notation\"\n");
    assert_eq!(order(&used), ["Depth", "Speed", "Ratio"]);
    assert!(used.contains("Notation") && !used.contains("List of Symbols"), "{used}");
}
