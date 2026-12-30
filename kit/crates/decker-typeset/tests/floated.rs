//! Figures and tables that float: the pages a reference and the lists name are those they are printed on, not
//! those they are written on.

use decker_doc::format::read;
use decker_typeset::{typeset, ByParts, Engine, Files, Moment, Options, Typeset};

/// A picture nearly as high as a page.
const TALL: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="450"><rect width="300" height="450" fill="#888"/></svg>"##;

/// Two chapters. The figures of the second are written at the foot of a page, one after the other.
fn text() -> String {
    let lines = "Water comes in and goes out again, twice a day, and the sand keeps the marks. ".repeat(30);
    format!(
        "+++\ntitle = \"Tides\"\nlang = \"en\"\n[layout]\nbase = \"Thesis\"\n+++\n\n::: {{.figures}}\n:::\n\n::: {{.tables}}\n:::\n\n\
         # Before\n\n{lines}\n\n# Marks\n\nQa [@fig:a]{{.page}} Qb [@fig:b]{{.page}} Qc [@tab:c]{{.page}} Qd [@fig:d]{{.page}} end.\n\n{lines}\n\n\
         ![Alpha.](tall.svg){{#fig:a alt=\"A grey box\" width=\"95%\" place=\"top\"}}\n\n![Beta.](tall.svg){{#fig:b alt=\"A grey box\" width=\"95%\" place=\"top\"}}\n\n\
         | X | Y |\n|---|---|\n| 1 | 2 |\n\n: Gamma. {{#tab:c place=\"top\"}}\n\n{lines}\n\n\
         ![Delta.](tall.svg){{#fig:d alt=\"A small box\" width=\"30%\"}}\n"
    )
}

/// The document, whole or by parts.
fn pages(by_parts: ByParts) -> Typeset {
    let document = read(&text(), &std::collections::BTreeSet::new()).expect("a document");
    let files = Files::none().with("tall.svg", TALL.as_bytes().to_vec());
    typeset(&Engine::new(), &document, &files, &Options { by_parts, ..Options::default() }).expect("typeset")
}

/// The number after the last `word` of a text.
fn number_after(text: &str, word: &str) -> String {
    let rest = text.split_once(word).unwrap_or_else(|| panic!("no {word} in {text}")).1;
    rest.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect()
}

#[test]
fn a_reference_and_the_lists_name_the_page_a_figure_floated_to() {
    for by_parts in [ByParts::Never, ByParts::Always] {
        let done = pages(by_parts);
        let texts: Vec<String> =
            (0..done.compiled.page_count()).map(|page| done.compiled.page_text(page).unwrap_or_default()).collect();
        let naming = texts.iter().find(|text| text.contains("Qa")).expect("the references");
        for (caption, reference) in [("Alpha.", "Qa"), ("Beta.", "Qb"), ("Gamma.", "Qc"), ("Delta.", "Qd")] {
            // The first is in a list, the last under the figure.
            let listed = texts.iter().find(|text| text.contains(caption)).expect("the list");
            let printed = texts.iter().rposition(|text| text.contains(caption)).expect("the figure");
            let page = done.compiled.page_number(printed).expect("a number").to_string();
            assert_eq!(number_after(naming, reference), page, "the reference to {caption}");
            assert_eq!(number_after(listed, caption), page, "{caption} in the list");
        }
        // The lists are still lists for who has the PDF read aloud.
        done.compiled.pdf("ua-1", Moment::from_unix(0)).expect("a PDF that meets PDF/UA");
    }
}
