//! The language of a document and that of the interface are two things. What is typeset or exported is the same whatever
//! the person's language, and says its words in the document's; what the commands answer is in the person's.

use std::path::Path;
use std::process::Command;

// Only what reads the words of a file, whatever its kind, is used here.
#[allow(dead_code)]
#[path = "../../decker-host/tests/ways_out/secrets.rs"]
mod secrets;

const DOCUMENT: &str = r#"+++
title = "Tides"
language = "LANGUAGE"
date = "TODAY"
keywords = ["tide", "pump"]
abstract = "One tank."
+++

::: {.contents}
:::

::: {.figures}
:::

# Alpha {#sec:alpha}

See @sec:alpha, @fig:tank, @tab:steps, @eq:one and @thm:one. She said "yes".

![A tank](tank.svg){#fig:tank}

| a | b |
|---|---|
| 1 | 2 |

: The steps {#tab:steps}

$$ a = b $$ {#eq:one}

::: {.lemma #thm:one}
It holds.
:::

1.  How deep?

    ::: {.answer lines="2" points="2"}
    :::
"#;

const DECK: &str = r#"title = "Tides"
language = "LANGUAGE"

[[slides]]
section = "Alpha"

[[slides.elements]]
type = "outline"
rect = [400, 300, 300, 80]

[[slides.elements]]
type = "text"
rect = [60, 30, 840, 80]
paragraphs = [{ text = "She said \"yes\", slide {{slide}}." }]
"#;

const TANK: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20"/></svg>"#;

/// Runs `decker` in the folder of a test, for a person of this language, and gives what it prints.
fn decker(home: &Path, person: &str, arguments: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_decker"))
        .args(arguments)
        .current_dir(home)
        .env("DECKER_SETTINGS_FOLDER", home.join("config"))
        .env("DECKER_LANGUAGE", person)
        .output()
        .expect("the program runs");
    let printed = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    printed(&output.stdout) + &printed(&output.stderr)
}

/// A document or a presentation in a language, in the folder `work` of a new folder.
fn written(name: &str, text: &str, language: &str) -> tempfile::TempDir {
    let home = tempfile::tempdir().expect("a folder");
    let folder = home.path().join("work");
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::write(folder.join(name), text.replace("LANGUAGE", language)).expect("written");
    std::fs::write(folder.join("tank.svg"), TANK).expect("written");
    home
}

/// All the words of what a person of this language makes of it, in every format.
fn made(home: &Path, person: &str, formats: &[(&str, &str)]) -> Vec<(String, String)> {
    let make = |(format, name): &(&str, &str)| {
        let to = home.join("made").join(person).join(name);
        let out = to.to_string_lossy();
        let told = match *format {
            "pdf" => decker(home, person, &["typeset", "work", "-o", &out]),
            _ => decker(home, person, &["export", "work", "--to", format, "-o", &out]),
        };
        assert!(to.exists(), "{format} for {person}: {told}");
        ((*format).to_string(), words_in(&to))
    };
    formats.iter().map(make).collect()
}

/// What a file or a folder says. Of a PDF, the words of its pages: the rest has the time it was made.
fn words_in(path: &Path) -> String {
    if path.extension().is_none_or(|ending| ending != "pdf") {
        return secrets::all("", path);
    }
    let paper = decker_papers::pdf::Paper::read(std::fs::read(path).expect("a file")).expect("a PDF with pages");
    paper.text(0..paper.pages()).concat()
}

/// Makes the same document for a person of each language, and compares. `own` are words a format has to hold, `other`
/// those none may.
fn same_for_everybody(name: &str, text: &str, language: &str, formats: &[(&str, &str)], own: &[&str], other: &[&str]) {
    let home = written(name, text, language);
    let (english, french) = (made(home.path(), "en", formats), made(home.path(), "fr", formats));
    for ((format, english), (_, french)) in english.iter().zip(&french) {
        assert!(english == french, "{format} of a document in {language} changes with the language of the person");
        for word in other {
            assert!(!english.contains(word), "{format} in {language} says {word}");
        }
    }
    let pages = &english[0].1;
    for word in own {
        assert!(pages.contains(word), "the pages in {language} do not say {word}");
    }
}

/// What the words of `written` say in the pages of a document, in English and in French.
const ENGLISH: [&str; 9] =
    ["Abstract", "Keywords", "Contents", "List of Figures", "Figure 1", "Table 1", "Equation (1)", "Lemma 1", "points"];
const FRENCH: [&str; 9] = [
    "Résumé",
    "Mots-clés",
    "Table des matières",
    "Liste des figures",
    "la figure 1",
    "tableau 1",
    "équation (1)",
    "lemme 1",
    "«",
];

#[test]
fn a_document_says_its_own_words_to_everybody() {
    let formats = [("pdf", "a.pdf"), ("word", "a.docx"), ("latex", "latex"), ("typst", "typst"), ("pandoc", "pandoc")];
    let french = DOCUMENT.replace("See @sec:alpha, @fig:tank", "Voir la @fig:tank, @sec:alpha");
    same_for_everybody("document.md", DOCUMENT, "en-GB", &formats, &ENGLISH, &["Résumé", "Tableau", "Lemme"]);
    same_for_everybody("document.md", &french, "fr", &formats, &FRENCH, &["Keywords", "List of Figures"]);
}

#[test]
fn a_presentation_says_its_own_words_to_everybody() {
    let formats = [("pdf", "a.pdf"), ("powerpoint", "a.pptx"), ("typst", "typst")];
    same_for_everybody("presentation.toml", DECK, "en-GB", &formats, &["“yes”"], &["«"]);
    same_for_everybody("presentation.toml", DECK, "fr", &formats, &["«"], &["“"]);
}

#[test]
fn the_commands_answer_in_the_language_of_the_person() {
    for (name, text) in [("document.md", DOCUMENT), ("presentation.toml", DECK)] {
        for language in ["en-GB", "fr"] {
            let home = written(name, text, language);
            let told =
                |person: &str| decker(home.path(), person, &["export", "work", "--to", "word", "--edition", "nothing"]);
            assert_ne!(told("en"), told("fr"), "{name} in {language}");
        }
    }
}

#[test]
fn doctor_speaks_to_the_person_and_a_report_of_a_problem_stays_in_english() {
    let home = tempfile::tempdir().expect("a folder");
    let told = decker(home.path(), "fr", &["doctor"]);
    assert!(told.contains("polices\u{a0}: ") && told.contains("familles de polices incluses"), "{told}");
    assert!(told.contains("dossiers de travail\u{a0}: decker peut écrire dans"), "{told}");
    assert!(told.contains("dictionnaires\u{a0}: intégrés pour "), "{told}");
    for english in ["built", "installed for", "fonts:", "programs:", "working folders:", "writable", "settings folder"]
    {
        assert!(!told.contains(english), "{english} in {told}");
    }
    assert!(decker(home.path(), "en", &["doctor"]).contains("[ok] fonts: "));
}
