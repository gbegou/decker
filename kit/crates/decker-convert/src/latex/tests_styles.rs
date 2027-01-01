//! Tests of the numbers, running heads and captions of the LaTeX export.

use std::collections::BTreeSet;
use std::process::Command;

use super::tests::run;
use super::{write, Written};
use decker_doc::Printed;

/// A document with these lines under its title, and this text, as LaTeX.
fn written(layout: &str, body: &str) -> Written {
    let text = format!("+++\ntitle = \"Midterm & more\"\nlanguage = \"en\"\n\n{layout}\n+++\n\n{body}");
    write(&Printed::of(&decker_doc::format::read(&text, &BTreeSet::new()).expect("a document")))
}

/// The words of the PDF LaTeX makes of it, one space between them, its pages apart; `None` on a computer that
/// cannot make or read one.
pub(super) fn printed(written: &Written) -> Option<String> {
    for program in ["pdflatex", "pdftotext"] {
        Command::new(program).arg("-v").output().ok()?;
    }
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("main.tex"), &written.tex).expect("written");
    // References, the marks of the pages and their number are right the second time.
    for _ in 0..2 {
        if !run("pdflatex", "main.tex", folder.path()) {
            let log = std::fs::read(folder.path().join("main.log")).unwrap_or_default();
            panic!("{}\n{}", written.tex, String::from_utf8_lossy(&log));
        }
    }
    let output = Command::new("pdftotext").args(["main.pdf", "-"]).current_dir(folder.path()).output().ok()?;
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    let pages = text.split('\u{c}').map(|page| page.split_whitespace().collect::<Vec<_>>().join(" "));
    Some(pages.collect::<Vec<_>>().join("\u{c}"))
}

const EXAM: &str = "# Gate {#sec:gate}\n\n1. Force.\n2. Moment.\n    1. At the hinge.\n    2. Below.\n\n\
                    ## Part {#sec:part}\n\nSee @sec:gate and @sec:part.\n\n\\newpage\n\n# Venturi\n\nText.\n";

#[test]
fn headings_and_lists_are_numbered_as_the_layout_says() {
    let layout = "[layout.headings]\nnumbering = \"Problem 1\"\n\n[layout.lists]\nnumbering = \"(a)(i)\"";
    let written = written(layout, EXAM);
    assert!(written.tex.contains(r"\renewcommand{\@seccntformat}[1]{Problem \csname the#1\endcsname\quad}"));
    assert!(written.tex.contains(r"\renewcommand{\labelenumii}{(\theenumii)}"), "{}", written.tex);
    assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
    let Some(pdf) = printed(&written) else { return };
    for words in [
        "Problem 1 Gate",
        "(a) Force",
        "(b) Moment",
        "(ii) Below",
        "See Problem 1 and Problem 1.1",
        "Problem 2 Venturi",
    ] {
        assert!(pdf.contains(words), "no \"{words}\" in:\n{pdf}");
    }
}

#[test]
fn numbers_of_their_own_level_and_appendices_print_as_on_the_pages() {
    let layout = "[layout.headings]\nnumbering = \"I.A.\"\nown_number_only = true";
    let text = "# One\n\n## Two {#sec:two}\n\nSee @sec:two.\n\n# Data {.appendix}\n\n## More {.appendix}\n\nEnd.\n";
    let written = written(layout, text);
    let Some(pdf) = printed(&written) else { return };
    for words in ["I. One", "A. Two", "See Section I.A", "A Data", "A.1 More"] {
        assert!(pdf.contains(words), "no \"{words}\" in:\n{pdf}");
    }
}

#[test]
fn headings_without_numbers_have_none() {
    let written = written("[layout.headings]\nnumbered = false", "# Gate\n\nText.\n");
    let Some(pdf) = printed(&written) else { return };
    assert!(pdf.contains("Gate") && !pdf.contains("1 Gate"), "{pdf}");
}

#[test]
fn headers_and_footers_are_written_and_the_first_page_has_no_header() {
    let heads = "header = { left = \"{title}\", right = \"{section}\" }\nfooter = { left = \"Set A\", center = \"{page}/{pages}\" }";
    let written_with = |more: &str| written(&format!("[layout.running]\n{heads}\n{more}"), EXAM);
    let Some(pdf) = printed(&written_with("")) else { return };
    let pages: Vec<&str> = pdf.split('\u{c}').collect();
    let titles = |page: &str| page.matches("Midterm & more").count();
    assert!(titles(pages[0]) == 1 && pages[0].contains("Set A 1/2"), "{}", pages[0]);
    // The title of the section is in the text and in the head.
    assert!(titles(pages[1]) == 1 && pages[1].matches("Venturi").count() == 2, "{}", pages[1]);
    assert!(pages[1].contains("Set A 2/2"), "{}", pages[1]);
    let pdf = printed(&written_with("first_page_header = true")).unwrap_or_default();
    assert_eq!(titles(pdf.split('\u{c}').next().unwrap_or_default()), 2, "{pdf}");
}

#[test]
fn chapters_formulas_figures_and_notes_are_numbered_as_the_layout_says() {
    let layout =
        "[layout.headings]\nchapters = true\nnumbering = \"Partie I.1\"\n\n[layout.notes]\nnumbering = \"a\"\n\n\
                  [layout.captions.kinds.table]\nname = \"Tab.\"\n\n[layout.running]\nheader = { left = \"{section}\" }";
    let text =
        "# Preface {.unnumbered}\n\nText.^[A note.]\n\n# First\n\n$$ a = b $$ {#eq:a}\n\n## Inside\n\nSee @eq:a \
                and @tab:t.\n\n| a |\n|---|\n| b |\n\n: Words. {#tab:t}\n\n\\newpage\n\nMore.\n";
    let written = written(layout, text);
    assert!(written.tex.contains("\\counterwithout{equation}{chapter}"), "{}", written.tex);
    let Some(pdf) = printed(&written) else { return };
    for words in ["Partie I", "I.1 Inside", "(1)", "Tab. 1", "Inside More"] {
        assert!(pdf.contains(words), "no \"{words}\" in:\n{pdf}");
    }
}

#[test]
fn what_latex_is_not_told_of_the_layout_is_said() {
    let written = written("[layout.page]\nwatermark = \"DRAFT\"\n\n[layout.notes]\nendnotes = true", "Text.\n");
    let said: Vec<&str> = written.diagnostics.iter().map(|one| one.message.as_str()).collect();
    assert!(said.iter().any(|one| one.contains("watermark") && one.contains("notes")), "{said:?}");
}

#[test]
fn a_plain_document_has_a_plain_preamble() {
    let tex = written("", "# Gate\n\n1. Force.\n\nText.\n").tex;
    let preamble = tex.split("\\begin{document}").next().unwrap_or_default();
    for word in ["renewcommand{\\the", "fancy", "makeatletter", "counterwith"] {
        assert!(!preamble.contains(word), "{preamble}");
    }
}

#[test]
fn pages_on_the_left_have_their_own_header_with_the_chapter_and_its_number() {
    let layout = "[layout.page]\ntwo_sided = true\n[layout.headings]\nchapters = true\n[layout.running]\n\
                  header_italic = true\nheader_rule = true\nheader = { right = \"{numbered section}\" }\n\
                  left_header = { left = \"{numbered chapter}\" }\nfooter = { right = \"p{page}\" }";
    let page = "\\newpage\n\n";
    let text = format!(
        "# Tides\n\nA.\n\n{page}Before.\n\n{page}## Deep\n\nB.\n\n{page}C.\n\n# Notes {{.unnumbered}}\n\nD.\n\n{page}E.\n"
    );
    let written = written(layout, &text);
    assert!(written.tex.contains("\\headrulewidth}{0.4pt}"), "{}", written.tex);
    let Some(pdf) = printed(&written) else { return };
    let page = |words: &str| {
        let found = pdf.split('\u{c}').find(|page| page.split(' ').any(|word| word == words));
        found.unwrap_or_else(|| panic!("no {words} in {pdf}")).to_string()
    };
    assert!(!page("A.").contains("1. Tides"), "{pdf}");
    assert!(page("Before.").contains("Chapter 1. Tides"), "{pdf}");
    assert!(page("B.").contains("1.1. Deep"), "{pdf}");
    assert!(page("C.").contains("Chapter 1. Tides"), "{pdf}");
    assert!(page("E.").contains("Notes") && !page("E.").contains("1. Tides"), "{pdf}");
}
