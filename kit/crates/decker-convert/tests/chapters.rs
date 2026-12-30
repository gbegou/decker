//! A document whose chapters are in files of their own, exported to LaTeX and to Typst in files too, and
//! read back from them.

use std::collections::BTreeSet;
use std::path::Path;

use decker_convert::{docx, from_latex, from_typst, latex, typst_project};
use decker_doc::{Asked, Document, Printed};
use decker_typeset::{Engine, Files, Options};

/// A thesis in files: its front matter in the main file, a list at its end, a chapter of an appendix.
const THESIS: &str = r#"+++
title = "Waves"
bibliography = ["refs.bib"]

[layout.headings]
chapters = true

[layout.numbering]
roman_front_matter = true
+++

# Thanks {.unnumbered}

To all.

::: {.chapter file="chapters/tank.md"}
# Tank {#ch:tank}

Deep $x^2$, see @fig:tank and @ch:more, after [@stokes].

![A square.](figures/square.svg){#fig:tank}

- one
- two
:::

# Between

Words of the main file.

::: {.chapter file="theory.md"}
# Theory

$$ a = b $$ {#eq:a}
:::

::: {.chapter file="chapters/more.md"}
# More {.appendix #ch:more}

After @eq:a.
:::

::: {.bibliography}
:::
"#;

/// The bibliography of [`THESIS`].
const REFERENCES: &str = "@book{stokes, author = {Stokes, George}, title = {Waves}, year = {1847}}\n";

/// A tiny picture: an SVG square.
const PICTURE: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;

/// A folder with the document, and what it reads there.
fn thesis(text: &str) -> (tempfile::TempDir, Document) {
    let place = tempfile::tempdir().expect("a folder");
    let from = place.path().join("thesis");
    std::fs::create_dir_all(from.join("figures")).expect("made");
    std::fs::write(from.join("figures/square.svg"), PICTURE).expect("written");
    std::fs::write(from.join("refs.bib"), REFERENCES).expect("written");
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    (place, document)
}

/// The text of a file.
fn text(folder: &Path, name: &str) -> String {
    std::fs::read_to_string(folder.join(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The files of the chapters of a document, with the title of each.
fn chapters(document: &Document) -> Vec<(String, String)> {
    let title = |rank: usize| document.blocks()[rank].kind.text(&decker_doc::Part::Body).map(|text| text.to_plain());
    let files = document.chapter_files();
    files.iter().map(|one| (one.file.to_string(), title(one.blocks.start).unwrap_or_default())).collect()
}

#[test]
fn a_latex_project_has_a_file_for_each_chapter_that_has_one() {
    let (place, document) = thesis(THESIS);
    let (from, to) = (place.path().join("thesis"), place.path().join("tex"));
    let (written, files) = latex::export(&Printed::of(&document), &from, &to).expect("exported");
    assert_eq!(files[..4], ["main.tex", "chapters/tank.tex", "theory.tex", "chapters/more.tex"]);
    let main = text(&to, "main.tex");
    let body = main.split_once("\\begin{document}").expect("a body").1;
    let kept: Vec<&str> = body.lines().filter(|line| line.starts_with('\\') && !line.contains("title")).collect();
    assert_eq!(
        kept,
        [
            "\\pagenumbering{roman}",
            "\\date{}",
            "\\chapter*{Thanks}",
            "\\clearpage",
            "\\pagenumbering{arabic}",
            "\\include{chapters/tank}",
            "\\chapter{Between}",
            "\\include{theory}",
            "\\appendix",
            "\\include{chapters/more}",
            "\\bibliography{refs}",
            "\\end{document}"
        ]
    );
    let tank = text(&to, "chapters/tank.tex");
    assert!(tank.starts_with("% !TeX root = ../main.tex\n\n\\chapter{Tank}\\label{ch:tank}\n\nDeep"), "{tank}");
    assert!(tank.ends_with("\\end{itemize}\n") && text(&to, "theory.tex").starts_with("% !TeX root = main.tex\n"));
    // The whole is still given as one text, for what looks through it.
    assert!(written.tex.contains("\\chapter{Tank}") && !main.contains("includeonly"));
}

#[test]
fn a_latex_project_made_for_one_chapter_says_to_print_it_alone() {
    let (place, document) = thesis(THESIS);
    let (from, to) = (place.path().join("thesis"), place.path().join("tex"));
    let theory = || Asked { chapter: Some("theory.md"), ..Default::default() };
    latex::export_for(&Printed::new(&document, theory()).expect("an edition"), &from, &to, latex::Drawings::default())
        .expect("exported");
    let main = text(&to, "main.tex");
    let wanted = "% Prints this chapter only. Remove the next line to print them all.\n\\includeonly{theory}\n\n\\begin{document}";
    assert!(main.contains(wanted), "{main}");
    // Sections are read with `\input`, which knows nothing of this.
    let (_, paper) = thesis(&THESIS.replace("chapters = true", "chapters = false"));
    latex::export(&Printed::new(&paper, theory()).expect("an edition"), &from, &to).expect("exported");
    let main = text(&to, "main.tex");
    assert!(main.contains("\\input{theory}") && !main.contains("\\include"), "{main}");
}

#[test]
fn the_chapters_come_back_from_latex_in_their_files() {
    let (place, document) = thesis(THESIS);
    let (from, to, back) = (place.path().join("thesis"), place.path().join("tex"), place.path().join("back"));
    latex::export(&Printed::of(&document), &from, &to).expect("exported");
    let imported = from_latex::import(&to.join("main.tex"), &back).expect("imported");
    assert_eq!(
        chapters(&imported.document),
        [("chapters/tank.md", "Tank"), ("chapters/theory.md", "Theory"), ("chapters/more.md", "More")]
            .map(|(file, title)| (file.to_string(), title.to_string()))
    );
    assert!(
        text(&back, "chapters/more.md").contains("# More {#ch:more .appendix}"),
        "{}",
        text(&back, "chapters/more.md")
    );
    assert!(text(&back, "document.md").contains("# Between"));
}

#[test]
fn a_typst_project_has_a_file_for_each_chapter_and_gives_the_same_pages() {
    let (place, document) = thesis(THESIS);
    let (from, to, back) = (place.path().join("thesis"), place.path().join("typst"), place.path().join("back"));
    let engine = Engine::new();
    let options = Options::default().with_bibliography(REFERENCES);
    let (files, said) = typst_project::export(&engine, &Printed::of(&document), &Files::folder(&from), &options, &to)
        .expect("exported");
    assert_eq!(files[..4], ["main.typ", "chapters/tank.typ", "theory.typ", "chapters/more.typ"], "{said:?}");
    assert!(said.is_empty(), "{said:?}");
    let main = text(&to, "main.typ");
    assert!(main.contains("\n#include \"chapters/tank.typ\"\n") && main.contains("= Between"), "{main}");
    assert!(!main.contains("= Tank") && main.contains("#show: decker.appendices"), "{main}");
    assert!(text(&to, "chapters/tank.typ").starts_with("#import \"../decker.typ\"\n\n= Tank <ch:tank>\n"));
    // From the folder alone.
    let alone = engine.compile(&main, &Files::folder(&to)).expect("typeset from the export");
    let here = decker_typeset::typeset(&engine, &document, &Files::folder(&from), &options).expect("typeset");
    let pages = |compiled: &decker_typeset::Compiled| {
        (0..compiled.page_count()).map(|page| compiled.page_text(page)).collect::<Vec<_>>()
    };
    assert_eq!(pages(&alone), pages(&here.compiled));

    let imported = from_typst::import(&to.join("main.typ"), &back).expect("imported");
    assert_eq!(
        chapters(&imported.document),
        [("chapters/tank.md", "Tank"), ("chapters/theory.md", "Theory"), ("chapters/more.md", "More")]
            .map(|(file, title)| (file.to_string(), title.to_string()))
    );
    assert!(back.join("figures/square.svg").exists() && !text(&back, "document.md").contains("#include"));
}

#[test]
fn a_bibliography_in_a_chapter_is_found_from_its_folder() {
    let text_of = THESIS
        .replace("::: {.bibliography}\n:::\n", "")
        .replace("- one\n- two\n", "::: {.bibliography}\n:::\n\nWords.\n");
    let (place, document) = thesis(&text_of);
    let (from, to) = (place.path().join("thesis"), place.path().join("typst"));
    let options = Options::default().with_bibliography(REFERENCES);
    typst_project::export(&Engine::new(), &Printed::of(&document), &Files::folder(&from), &options, &to)
        .expect("exported");
    assert!(text(&to, "chapters/tank.typ").contains("\"../refs.bib\""));
    let imported = from_typst::import(&to.join("main.typ"), &place.path().join("back")).expect("imported");
    assert_eq!(imported.document.meta.bibliography, ["refs.bib"]);
}

#[test]
fn chapters_that_need_to_be_in_one_file_are_exported_so_and_it_is_said() {
    // What raw Typst names is seen from the main file: in the folder of the chapter it is not there.
    let raw = "```{=typst}\n#image(\"figures/square.svg\")\n```\n";
    let (place, document) = thesis(&THESIS.replace("- one\n- two\n", raw));
    let (from, to) = (place.path().join("thesis"), place.path().join("typst"));
    let options = Options::default().with_bibliography(REFERENCES);
    let (files, said) =
        typst_project::export(&Engine::new(), &Printed::of(&document), &Files::folder(&from), &options, &to)
            .expect("exported");
    let codes: Vec<&str> = said.iter().map(|one| one.code).collect();
    assert_eq!((files[0].as_str(), files[1].as_str(), codes), ("main.typ", "decker.typ", vec!["typst.one-file"]));
    assert!(text(&to, "main.typ").contains("= Tank"));
}

/// The words of a Word file, with nothing between the paragraphs.
fn words(file: &Path) -> String {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(file).expect("a file")).expect("a Word file");
    let xml = std::io::read_to_string(archive.by_name("word/document.xml").expect("the text")).expect("letters");
    let pieces = xml.split('<').filter_map(|piece| piece.split_once('>').map(|(_, text)| text));
    pieces.collect()
}

#[test]
fn a_chapter_goes_to_word_alone_with_the_numbers_and_the_words_it_has_in_the_whole() {
    let (place, document) =
        thesis(&THESIS.replace("After @eq:a.", "After @eq:a and @fig:tank.").replace(
            "[layout.numbering]",
            "[layout.numbering]\nfigures_by_section = true\nequations_by_section = true",
        ));
    let (from, to) = (place.path().join("thesis"), place.path().join("more.docx"));
    let problems = docx::export(
        &Printed::new(&document, Asked { chapter: Some("chapters/more.md"), ..Default::default() })
            .expect("an edition"),
        &from,
        &to,
    )
    .expect("exported");
    assert!(problems.is_empty(), "{problems:?}");
    let text = words(&to);
    assert!(text.contains("More"), "{text}");
    // What is in the other chapters is said in words: there is nothing to go to.
    assert!(text.contains("Figure 1.1") || text.contains("Figure\u{a0}1.1"), "{text}");
    assert!(!text.contains("Waves") && !text.contains("Words of the main file") && !text.contains("Theory"), "{text}");

    docx::export(
        &Printed::new(&document, Asked { chapter: Some("theory.md"), ..Default::default() }).expect("an edition"),
        &from,
        &to,
    )
    .expect("exported");
    let text = words(&to);
    // The third chapter of the whole.
    assert!(text.contains("3.1"), "the number of its formula: {text}");
    let refused = docx::export(
        &Printed::new(&document, Asked { chapter: Some("none.md"), ..Default::default() }).expect("an edition"),
        &from,
        &to,
    )
    .expect_err("no such chapter");
    assert_eq!(refused.to_string(), "none.md is not a chapter of this document.");
}

#[test]
fn a_chapter_is_opened_and_not_imported() {
    let (place, _) = thesis(THESIS);
    let folder = place.path().join("thesis");
    std::fs::create_dir_all(folder.join("chapters")).expect("made");
    let file = folder.join("chapters/tank.md");
    std::fs::write(&file, "+++\nmain = \"../document.md\"\n+++\n\n# Tank\n").expect("written");
    let refused = decker_convert::import(&file, &place.path().join("new")).expect_err("a chapter");
    let said = refused.to_string();
    assert!(said.starts_with("tank.md is a chapter of the decker document") && said.contains("Open it"), "{said}");
    assert!(!place.path().join("new").exists());
}
