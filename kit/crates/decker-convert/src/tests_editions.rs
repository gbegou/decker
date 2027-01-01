//! What an edition leaves out, in the files made for other programs: none of its words, and numbers of its own in the
//! editions that show it. All is tried on solutions, and on blocks with a tag of the author's own.

use std::collections::BTreeSet;
use std::io::{Cursor, Read as _};
use std::path::Path;

use decker_doc::{Asked, Document, Printed};

use crate::docx::tests::PICTURE;

/// A word of every solution, and the name of a picture that only a solution shows.
const SECRETS: [&str; 2] = ["Bernoulli", "answer.png"];

/// Two questions with their solutions, one of which holds several blocks in an item of a list.
const PAPER: &str = "+++
title = \"Pumps\"

[[pictures]]
file = \"answer.png\"
credit = \"From Bernoulli\"
+++

1.  Find the speed.

    ::: {.solution}
    By Bernoulli, one,

    two for Bernoulli:

    $$ v = 3 quad \"Bernoulli\" $$ {#eq:v}

    ![Bernoulli](answer.png){#fig:v}

    1.  Bernoulli again.

    From @eq:v and @fig:v.
    :::

2.  Find the flow.

::: {.solution name=\"Bernoulli\"}
Bernoulli.
:::

$$ q = 1 $$ {#eq:q}

![The pump](pump.png){#fig:q}

See @eq:q and @fig:q.
";

/// Which copy is made of a text, and what is only in one of them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Copy {
    /// Whether it is the one that shows all.
    is_key: bool,
    /// Whether blocks with a tag stand for the solutions.
    is_tagged: bool,
}

/// Each of them.
const COPIES: [Copy; 4] = [
    Copy { is_key: false, is_tagged: false },
    Copy { is_key: true, is_tagged: false },
    Copy { is_key: false, is_tagged: true },
    Copy { is_key: true, is_tagged: true },
];

impl Copy {
    /// The document of a text with solutions.
    fn of(self, text: &str, acronyms: &BTreeSet<String>) -> Document {
        let editions = "+++\n[editions.yankee]\nname = \"For students\"\n\n[editions.zulu]\n\
                        shows = [\"solution\", \"tutoring\"]\n\n[tags.tutoring]\nletter = \"T\"\n+++\n";
        let mut text = text.replace("+++\n\n", &editions.replacen("+++\n", "\n", 1).replacen("+++\n", "+++\n\n", 1));
        if self.is_tagged {
            text = text.replace(".solution name=\"Bernoulli\"", "only=\"tutoring\"");
            text = text.replace(".solution", "only=\"tutoring\"");
        }
        let document = decker_doc::format::read(&text, acronyms).expect("a document");
        if !self.is_key {
            return document;
        }
        let asked = Asked { edition: Some("zulu"), ..Default::default() };
        let printed = Printed::new(&document, asked).expect("an edition");
        printed.with_names().clone()
    }
}

/// The paper, for the students or the key, in a folder with its pictures.
fn paper(copy: Copy) -> (Document, tempfile::TempDir) {
    let document = copy.of(PAPER, &BTreeSet::new());
    let folder = tempfile::tempdir().expect("a folder");
    for name in ["answer.png", "pump.png"] {
        std::fs::write(folder.path().join(name), PICTURE).expect("written");
    }
    (document, folder)
}

/// The name and the bytes of every file in a folder, and of those inside the archives among them.
pub(crate) fn everything_in(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("a folder").map(|entry| entry.expect("an entry")) {
        if entry.path().is_dir() {
            found.extend(everything_in(&entry.path()));
        } else {
            unpacked(
                entry.file_name().to_string_lossy().into(),
                std::fs::read(entry.path()).expect("read"),
                &mut found,
            );
        }
    }
    found
}

/// Adds a file, and what it holds when it is an archive.
pub(crate) fn unpacked(name: String, bytes: Vec<u8>, found: &mut Vec<(String, Vec<u8>)>) {
    if bytes.starts_with(b"PK") {
        let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).expect("an archive");
        for rank in 0..archive.len() {
            let mut file = archive.by_index(rank).expect("an entry");
            let mut inside = Vec::new();
            file.read_to_end(&mut inside).expect("read");
            let inner = file.name().to_string();
            unpacked(inner, inside, found);
        }
    }
    found.push((name, bytes));
}

/// Whether a word is in one of the files, or in its name.
pub(crate) fn says(files: &[(String, Vec<u8>)], word: &str) -> bool {
    let holds = |bytes: &[u8]| bytes.windows(word.len()).any(|window| window == word.as_bytes());
    files.iter().any(|(name, bytes)| name.contains(word) || holds(bytes))
}

/// Exports the paper in each edition, and looks for their words in all that is written.
fn hides_and_shows(export: impl Fn(&Document, &Path, &Path)) {
    for copy in COPIES {
        let (document, from) = paper(copy);
        let to = tempfile::tempdir().expect("a folder");
        export(&document, from.path(), to.path());
        let written = everything_in(to.path());
        assert!(says(&written, "Find the flow"), "the questions");
        assert_eq!(says(&written, SECRETS[0]), copy.is_key, "{copy:?}");
        if !copy.is_key {
            assert!(!says(&written, SECRETS[1]), "the picture of a solution");
            // Nor that there is another edition.
            assert!(["tutoring", "zulu", "yankee"].iter().all(|word| !says(&written, word)), "{copy:?}");
        }
    }
}

#[test]
fn a_word_file_has_no_hidden_solution_nor_in_the_copy_it_keeps() {
    hides_and_shows(|document, from, to| {
        crate::docx::export(&Printed::of(document), from, &to.join("paper.docx")).expect("exported");
    });
}

#[test]
fn a_latex_folder_has_no_hidden_solution() {
    hides_and_shows(|document, from, to| {
        crate::latex::export(&Printed::of(document), from, to).expect("exported");
    });
}

#[test]
fn the_markdown_for_pandoc_has_no_hidden_solution() {
    hides_and_shows(|document, from, to| {
        crate::pandoc::export(&Printed::of(document), from, &to.join("main.md")).expect("exported");
    });
}

#[test]
fn a_typst_project_has_no_hidden_solution() {
    hides_and_shows(|document, from, to| {
        let files = decker_typeset::Files::folder(from);
        let options = decker_typeset::Options::default();
        crate::typst_project::export(&decker_typeset::Engine::new(), &Printed::of(document), &files, &options, to)
            .expect("exported");
    });
}

#[test]
fn what_a_solution_numbers_leaves_the_other_numbers_as_they_are() {
    let (document, folder) = paper(COPIES[1]);
    let latex = crate::latex::write(&Printed::of(&document)).tex;
    assert!(latex.contains("\\newenvironment{solution}"), "{latex}");
    assert!(latex.contains("\\begin{solution}[Bernoulli]\nBernoulli.\n\\end{solution}"), "{latex}");
    let markdown = crate::pandoc::write(&Printed::of(&document)).markdown;
    assert!(markdown.contains("\\tag{S1}") && markdown.contains("Figure\u{a0}S1. Bernoulli"), "{markdown}");
    assert!(markdown.contains("{#eq:q}") && markdown.contains("{#fig:q}"), "{markdown}");
    let word = crate::docx::write(&Printed::of(&document), folder.path()).expect("written").bytes;
    let mut parts = Vec::new();
    unpacked("paper.docx".into(), word, &mut parts);
    let body = parts.iter().find(|(name, _)| name == "word/document.xml").expect("the body");
    let body = String::from_utf8_lossy(&body.1);
    // One counted figure and one counted formula: those of the solution have their number written.
    assert_eq!(body.matches("SEQ Figure").count(), 1, "{body}");
    assert_eq!(body.matches("SEQ Equation").count(), 1);
    assert!(body.contains(">S1<"));
}

#[test]
fn solutions_have_the_letter_that_the_document_gives_them() {
    let latex = |tag: &str| {
        let text = format!("+++\n[tags.solution]\n{tag}\n+++\n\n::: {{.solution}}\nSo $$ a $$ {{#eq:a}}\n:::\n");
        let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("a document");
        let asked = Asked { edition: Some("all"), ..Default::default() };
        crate::latex::write(&Printed::new(&document, asked).expect("an edition")).tex
    };
    let own = latex("letter = \"A\"");
    assert!(own.contains("\\begin{solution}") && own.contains("\\startapart{A}"), "{own}");
    assert!(!own.contains("\\startapart{S}") && !own.contains("\\begin{apart}"), "{own}");
    let counted = latex("apart = false");
    assert!(counted.contains("\\begin{solution}") && !counted.contains("apart"), "{counted}");
}

/// A question and its solution, which cites, uses a notation and has a note that the question has not.
const CITING: &str = "+++
bibliography = [\"refs.bib\"]
+++

The $speed$ first [@zoe], with a note.^[Of the question.]

::: {.solution}
By [@ada; @zoe] and $losses$, the @npsh.^[Of the solution.]
:::

Then [@bob], with another.^[The last.]

::: {.symbols}
:::
";

/// The entries it cites, one that nothing cites, and one that `bob` takes fields from.
const ENTRIES: &str = "@book{ada, title = {Answers}, author = {Ada, A.}, year = 2001}

@book{bob, title = {Bends}, author = {Bob, B.}, year = 2002, crossref = {set}}

@book{set, title = {Set}, year = 2002}

@book{zoe, title = {Zones}, author = {Zoe, Z.}, year = 2003}

@book{spare, title = {Spare}, author = {Spa, S.}, year = 2004}
";

/// That document, its notations, and the folder with its bibliography.
fn citing(copy: Copy) -> (Document, decker_science::NotationSet, tempfile::TempDir) {
    let document = copy.of(CITING, &BTreeSet::from(["npsh".to_string()]));
    let set = decker_science::NotationSet::from_toml(
        "[notations.speed]\nsymbol = 'U'\ndescription = 'mean speed'\n\
         [notations.losses]\nsymbol = 'K'\ndescription = 'loss factor'\n\
         [acronyms.npsh]\nshort = 'NPSH'\nlong = 'net positive suction head'\n",
    );
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("refs.bib"), ENTRIES).expect("written");
    (document, set.expect("a set"), folder)
}

#[test]
fn what_only_hidden_solutions_cite_or_use_is_in_no_file() {
    for copy in COPIES {
        let (document, set, from) = citing(copy);
        let (from, to) = (from.path(), tempfile::tempdir().expect("a folder"));
        let place = |name: &str| to.path().join(name);
        crate::docx::export(&Printed::beside(&document, &set), from, &place("word/paper.docx")).expect("exported");
        crate::latex::export(&Printed::beside(&document, &set), from, &place("latex")).expect("exported");
        crate::pandoc::export(&Printed::beside(&document, &set), from, &place("pandoc/main.md")).expect("exported");
        let options = decker_typeset::Options::default()
            .with_notations(&Printed::of(&document).still_named(&set), "en")
            .with_bibliography(ENTRIES);
        let files = decker_typeset::Files::folder(from);
        crate::typst_project::export(
            &decker_typeset::Engine::new(),
            &Printed::of(&document),
            &files,
            &options,
            &place("typst"),
        )
        .expect("exported");
        for format in ["word", "latex", "pandoc", "typst"] {
            let written = everything_in(&place(format));
            for secret in ["Answers", "loss factor", "losses", "net positive"] {
                // Word prints no name of a notation, and pandoc no description.
                let is_there = says(&written, secret);
                assert!(!is_there || copy.is_key, "{format} has {secret}");
            }
            assert_eq!(says(&written, "Answers"), copy.is_key, "{format}");
            assert!(["Zones", "Bends", "{Set}", "Spare"].iter().all(|title| says(&written, title)), "{format}");
        }
    }
}

#[test]
fn a_note_and_an_entry_of_a_solution_move_no_other_number() {
    let (document, set, from) = citing(COPIES[1]);
    let latex = crate::latex::write(&Printed::beside(&document, &set)).tex;
    assert!(latex.contains("\\nocite{zoe,bob}\n\\begin{solution}"), "{latex}");
    assert!(latex.contains("lstlisting,footnote"), "{latex}");
    let written = crate::pandoc::write(&Printed::beside(&document, &set));
    assert_eq!(written.diagnostics.iter().filter(|one| one.code == "pandoc.edition-numbers").count(), 1);
    let word = crate::docx::write(&Printed::beside(&document, &set), from.path()).expect("written").bytes;
    let mut parts = Vec::new();
    unpacked("paper.docx".into(), word, &mut parts);
    let part = |name: &str| {
        let found = parts.iter().find(|(one, _)| name == one).expect("the part");
        String::from_utf8_lossy(&found.1).into_owned()
    };
    let body = part("word/document.xml");
    assert!(body.contains("w:customMarkFollows=\"1\" w:id=\"2\"/><w:t>S1</w:t>"), "{body}");
    assert_eq!(body.matches("customMarkFollows").count(), 1);
    assert!(part("word/footnotes.xml").contains("<w:t>S1</w:t>"));
    // The marks are not of the text when the file comes back.
    let place = tempfile::tempdir().expect("a folder");
    std::fs::write(place.path().join("key.docx"), &parts.last().expect("the file").1).expect("written");
    let back = crate::import(&place.path().join("key.docx"), &place.path().join("back"));
    let (_, problems) = back.expect("read");
    let text = std::fs::read_to_string(place.path().join("back/document.md")).expect("read");
    assert!(text.contains("^[Of the solution.]") && !text.contains("S1"), "{text} {problems:?}");
}

/// Lettered equations in a block with a tag, and one that cuts a row of the text.
const ROWS: &str =
    "$$ a = c $$ {.lettered}\n\n::: {only=\"internal\"}\n$$ c = d $$ {.lettered}\n\n$$ e = f $$ {.aligned}\n:::\n\n\
                    $$ g = h $$ {.aligned}\n\n$$ i = j $$\n";

#[test]
fn the_letters_of_a_row_are_those_of_the_pages() {
    let document = decker_doc::format::read(ROWS, &BTreeSet::new()).expect("a document");
    let asked = Asked { edition: Some("all"), ..Default::default() };
    let all = Printed::new(&document, asked).expect("an edition");
    let latex = crate::latex::write(&all).tex;
    assert!(latex.contains("\\begin{apart}{I}\n\\begin{subequations}\n\\begin{align}\nc & = d"), "{latex}");
    // The row of the text goes on after it: 1b.
    let goes_on =
        "\\addtocounter{equation}{-1}\n\\begin{subequations}\n\\setcounter{equation}{1}\n\\begin{equation}\ng = h";
    assert!(latex.contains(goes_on), "{latex}");
    let folder = tempfile::tempdir().expect("a folder");
    for (printed, wanted) in [(&all, [1, 1, 1]), (&Printed::of(&document), [0, 0, 1])] {
        let word = crate::docx::write(printed, folder.path()).expect("written").bytes;
        let mut parts = Vec::new();
        unpacked("rows.docx".into(), word, &mut parts);
        let body = parts.iter().find(|(name, _)| name == "word/document.xml").expect("the body");
        let body = String::from_utf8_lossy(&body.1);
        let has = |said: &str| body.matches(said).count();
        assert_eq!([has(">I1a<"), has(">I1b<"), has(">b<")], wanted, "{body}");
    }
}

#[test]
fn a_picture_left_out_is_not_painted_for_word() {
    let drawing =
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"><rect width=\"9\" height=\"9\"/></svg>";
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("shown.svg"), drawing).expect("written");
    // It would be warned of, were it painted.
    std::fs::write(folder.path().join("whisper.svg"), drawing.replace("<rect", "<WHISPER")).expect("written");
    let text = "![Shown.](shown.svg)\n\n::: {only=\"internal\"}\n![WHISPER.](whisper.svg)\n:::\n";
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let to = tempfile::tempdir().expect("a folder");
    crate::docx::export(&Printed::of(&document), folder.path(), &to.path().join("out.docx")).expect("exported");
    let written = everything_in(to.path());
    assert!(!says(&written, "WHISPER") && !says(&written, "whisper"));
    let media: Vec<&str> =
        written.iter().map(|(name, _)| name.as_str()).filter(|name| name.starts_with("word/media/")).collect();
    assert_eq!(media.len(), 2, "one drawing and its picture: {media:?}");
}
