//! Tests of the pandoc export: what is written, and that pandoc itself reads it.

use std::collections::BTreeSet;
use std::process::Command;

use decker_doc::{Document, Printed};
use decker_science::notations::NotationSet;

use super::{export, write, Written};

/// A document that has a bit of everything.
const PAPER: &str = r#"+++
title = "Waves in a *shallow* tank"
language = "en"
date = "2026"
affiliations = ["University of Brest", "Ifremer"]
keywords = ["waves", "tanks"]
bibliography = ["references.bib"]
abstract = "We study $alpha$ waves."

[[authors]]
name = "Ana Le Gall"
affiliations = [1, 2]
email = "ana@example.org"

[[authors]]
name = "Ben O'Neil"
affiliations = [2]
+++

# Introduction {#sec:intro}

Deep **water** [@stokes1847, p. 3], as @airy1845 said.^[A note with $x^2$.]
See @fig:tank and @eq:one.

![The tank.](figures/tank.png){#fig:tank width=60%}

| Run | Depth |
|-----|------:|
| 1   | 0.4   |

: The runs. {#tab:runs}

The end, where $E = m c^2$.

$$ integral_0^oo e^(-x) dif x = 1 $$ {#eq:one}

$$
a &= b \
c &= d
$$ {#eq:two}

::: {#refs}
:::
"#;

/// The entries `PAPER` cites.
const REFERENCES: &str = "@article{stokes1847, author={Stokes, G. G.}, title={On the theory of oscillatory waves}, \
     journal={Trans. Camb. Phil. Soc.}, year={1847}}\n\
     @book{airy1845, author={Airy, G. B.}, title={Tides and waves}, publisher={Fellowes}, year={1845}}\n";

/// A picture of one white point, as a PNG file.
const PICTURE: [u8; 67] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x3a, 0x7e, 0x9b, 0x55, 0x00, 0x00, 0x00, 0x0a, 0x49,
    0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xfa, 0x0f, 0x00, 0x01, 0x05, 0x01, 0x02, 0xcf, 0xa0, 0x2e, 0xcd, 0x00, 0x00,
    0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Reads a document from its file format, `acronyms` being the keys of its acronyms.
fn read_with(text: &str, acronyms: &[&str]) -> Document {
    let acronyms: BTreeSet<String> = acronyms.iter().map(|key| key.to_string()).collect();
    decker_doc::format::read(text, &acronyms).expect("a document")
}

/// Writes a document given as its file format.
fn written(text: &str) -> Written {
    write(&Printed::of(&read_with(text, &[])))
}

#[test]
fn an_empty_document_is_an_empty_file() {
    let written = write(&Printed::of(&Document::new()));
    assert_eq!(written.markdown, "");
    assert!(written.diagnostics.is_empty());
}

#[test]
fn the_header_is_yaml_with_the_authors() {
    let markdown = written(PAPER).markdown;
    let header = "---\ntitle: \"Waves in a *shallow* tank\"\nauthor:\n  - \"Ana Le Gall^1,2^\"\n  - \
                  \"Ben O'Neil^2^\"\ninstitute:\n  - \"^1^University of Brest\"\n  - \"^2^Ifremer\"\ndate: \
                  \"2026\"\nlang: \"en\"\nkeywords:\n  - \"waves\"\n  - \"tanks\"\nbibliography:\n  - \
                  \"references.bib\"\nfigureTitle: \"Figure\"\ntableTitle: \"Table\"\ntitleDelim: \".\"\n\
                  figPrefix: \"Figure\"\ntblPrefix: \"Table\"\neqnPrefix: \"Equation\"\n\
                  eqnPrefixTemplate: \"$$p$$\u{a0}($$i$$)\"\nsecPrefix: \"Section\"\nlinkReferences: true\nheader-includes: |\n  ```{=latex}\n  \\usepackage{bm}\n  ```\nabstract: |\n  We study $\\alpha$ waves.\n---\n\n# Introduction";
    assert!(markdown.starts_with(header), "{markdown}");
    assert!(!markdown.contains("+++"), "{markdown}");
    assert!(!markdown.contains("ana@example.org"), "{markdown}");
}

#[test]
fn formulas_are_tex_math() {
    let markdown = written(PAPER).markdown;
    assert!(markdown.contains("where $E = m c^2$."), "{markdown}");
    assert!(markdown.contains("^[A note with $x^2$.]"), "{markdown}");
    assert!(markdown.contains("$$ \\int_0^\\infty e^{-x}"), "{markdown}");
    assert!(markdown.contains("$$ {#eq:one}"), "{markdown}");
    assert!(markdown.contains("$$\n\\begin{aligned}\n"), "{markdown}");
    assert!(markdown.contains("\\end{aligned}\n$$ {#eq:two}"), "{markdown}");
}

#[test]
fn citations_and_cross_references_are_kept() {
    let markdown = written(PAPER).markdown;
    assert!(markdown.contains("Deep **water** [@stokes1847, p. 3], as @airy1845 said."), "{markdown}");
    assert!(markdown.contains("See @fig:tank and @eq:one."), "{markdown}");
    assert!(markdown.contains("![The tank.](figures/tank.png){#fig:tank width=\"60%\"}"), "{markdown}");
    assert!(markdown.contains(": The runs. {#tbl:runs}"), "{markdown}");
    assert!(markdown.contains("::: {#refs}\n:::"), "{markdown}");
}

#[test]
fn tracked_changes_are_accepted_and_comments_dropped() {
    let text = "+++\n[[comments]]\nid = 3\ntext = \"Sure?\"\n+++\n\nDeep [shallow]{.deletion author=\"Ana\"}\
                [wide]{.insertion author=\"Ana\"} [water]{.comment id=\"3\"}.\n";
    let markdown = written(text).markdown;
    assert!(markdown.contains("Deep wide water."), "{markdown}");
    for gone in ["shallow", "insertion", "comment", "Sure?"] {
        assert!(!markdown.contains(gone), "{markdown}");
    }
}

#[test]
fn a_removed_theorem_goes_with_its_paragraphs() {
    let text = "::: {.theorem .deletion author=\"Ana\"}\nWaves are steep.\n\nThey break.\n:::\n\nAfter.\n";
    let markdown = written(text).markdown;
    assert!(!markdown.contains("steep") && !markdown.contains("break"), "{markdown}");
    assert!(markdown.contains("After."), "{markdown}");
}

#[test]
fn acronyms_are_words_and_index_marks_are_dropped() {
    let notations = "[acronyms.dns]\nshort = 'DNS'\nlong = 'direct numerical simulation'\n";
    let set = NotationSet::from_toml(notations).expect("notations");
    let document = read_with("A @dns, [@dns]{.long} and [@dns]{.plural}.[]{.index entry=\"tide\"}\n", &["dns"]);
    let written = write(&Printed::beside(&document, &set));
    assert!(written.markdown.contains("A DNS, direct numerical simulation and DNSs."), "{}", written.markdown);
    assert!(!written.markdown.contains("index"), "{}", written.markdown);
    // Without the notations, the key is written, and said.
    let written = write(&Printed::of(&document));
    assert!(written.markdown.contains("A dns, dns and dns."), "{}", written.markdown);
    assert_eq!(written.diagnostics.len(), 3);
    assert!(written.diagnostics.iter().all(|diagnostic| diagnostic.code == "pandoc.acronym"));
}

#[test]
fn notations_are_defined_before_the_header() {
    let notations = "[notations.velocity]\nsymbol = 'bold(u)'\ndescription = 'Velocity'\n";
    let set = NotationSet::from_toml(notations).expect("notations");
    let document = read_with("+++\ntitle = \"The $velocity$\"\n+++\n\nThe flow $velocity$.\n", &[]);
    let markdown = write(&Printed::beside(&document, &set)).markdown;
    assert!(markdown.starts_with("\\newcommand{\\velocity}{"), "{markdown}");
    assert!(markdown.contains("}\n\n---\ntitle: \"The $\\\\velocity$\"\n"), "{markdown}");
    assert!(markdown.contains("The flow $\\velocity$."), "{markdown}");
}

#[test]
fn a_formula_tex_cannot_be_told_is_reported_and_its_source_kept() {
    let written = written("Here $nothing_known(x)$ stays.\n\n$$ nothing_known(y) $$ {#eq:lost}\n");
    assert!(written.markdown.contains("Here `nothing_known(x)` stays."), "{}", written.markdown);
    assert!(written.markdown.contains("\n`nothing_known(y)`\n"), "{}", written.markdown);
    assert_eq!(written.diagnostics.len(), 2);
    assert!(written.diagnostics.iter().all(|diagnostic| diagnostic.code == "pandoc.formula"));
}

#[test]
fn pandoc_reads_the_exported_file() {
    let place = tempfile::tempdir().expect("a folder");
    let (from, to) = (place.path().join("paper"), place.path().join("exported"));
    std::fs::create_dir_all(from.join("figures")).expect("made");
    std::fs::write(from.join("figures/tank.png"), PICTURE).expect("written");
    std::fs::write(from.join("references.bib"), REFERENCES).expect("written");

    let file = to.join("paper.md");
    let (written, files) = export(&Printed::of(&read_with(PAPER, &[])), &from, &file).expect("exported");
    assert_eq!(files, ["paper.md", "references.bib", "figures/tank.png"]);
    assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
    assert!(to.join("figures/tank.png").exists());

    // The machines that have no pandoc check the rest only.
    if Command::new("pandoc").arg("--version").output().is_err() {
        return;
    }
    for output in ["paper.html", "paper.docx"] {
        let run = Command::new("pandoc")
            .args(["--standalone", "--citeproc", "--mathml", "paper.md", "-o", output])
            .current_dir(&to)
            .output()
            .expect("pandoc ran");
        let said = String::from_utf8_lossy(&run.stderr);
        assert!(run.status.success(), "{said}");
        assert!(!said.contains("Could not convert TeX math"), "{said}");
        assert!(to.join(output).exists());
    }
    let html = std::fs::read_to_string(to.join("paper.html")).expect("read");
    // `--citeproc` found the entries cited.
    assert!(html.contains("Fellowes"), "{html}");
}

#[test]
fn references_are_those_of_pandoc_crossref() {
    let text = "# Method {#sec:method}\n\n# Thanks {#sec:thanks .unnumbered}\n\nSee @tab:runs, @run:speed, @thm:a, -@sec:method, \
                [@sec:method]{.page} and @sec:thanks.\n\n| a |\n| --- |\n| 1 |\n\n: Runs. {#tab:runs widths=\"40%\"}\n\n\
                ```python\nrun()\n```\n\n: Speed. {#run:speed}\n\n::: {#thm:a .theorem name=\"Lagrange\"}\nTrue.\n:::\n\n\
                ::: {.proof}\nClear.\n:::\n\n$$ x $$ {.unnumbered}\n\n::: {.tables}\n:::\n";
    let written = written(text);
    for expected in [
        "codeBlockCaptions: true\n",
        "See @tbl:runs, @lst:speed, [Theorem\u{a0}1](#thm:a), [-@sec:method], ? and [Thanks](#sec:thanks).",
        ": Runs. {#tbl:runs}\n",
        ": Speed. {#lst:speed}\n",
        "\n**Theorem\u{a0}1 (Lagrange).**\nTrue.\n",
        "\n*Proof.*\nClear.\n",
        "\n$$ x $$\n",
        "```{=latex}\n\\listoftables\n```",
    ] {
        assert!(written.markdown.contains(expected), "{expected:?} is not in\n{}", written.markdown);
    }
    let codes: Vec<&str> = written.diagnostics.iter().map(|said| said.code).collect();
    assert_eq!(codes, ["pandoc.page"]);
}

#[test]
fn captions_are_in_the_language_of_the_document() {
    let markdown = written("+++\nlanguage = \"fr\"\n+++\n\n| A |\n|---|\n| 1 |\n\n: Un.\n").markdown;
    assert!(
        markdown.contains("tableTitle: \"Tableau\"\ntitleDelim: \"\u{a0}–\"\ntblPrefix: \"tableau\"\n"),
        "{markdown}"
    );
}
