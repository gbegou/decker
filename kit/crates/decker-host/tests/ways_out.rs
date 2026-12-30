//! What an edition leaves out is in no file made of a document or a presentation, in any form. The ways out are listed
//! in `docs/dev/architecture/ways-out.md`, which this reads: each file marked "Left out" there is made here, and
//! searched for a secret word of each kind of content.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use decker_host::Host;
use hayro_syntax::object::{Object, ObjectIdentifier};
use hayro_syntax::Pdf;
use serde_json::{json, Value};

use crate::place::{call, open, Place};

/// The list of the ways out.
const LIST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../docs/dev/architecture/ways-out.md");

/// How each secret word starts.
const SECRET: &str = "zulu";

/// A document in two chapters, with an edition that shows the tag `zulutag` and the solutions.
const DOCUMENT: &str = r#"+++
title = "Tides"
bibliography = ["references.bib"]

[[pictures]]
file = "zulufile.png"
credit = "zulucredit"

[editions.client]
name = "For the client"

[editions.zuluedition]
name = "zuluname"
shows = ["zulutag", "solution"]

[layout.headings]
chapters = true
+++

::: {.chapter file="chapters/theory.md"}
:::

::: {.chapter file="chapters/tank.md"}
:::
"#;

/// The first chapter.
const THEORY: &str = r#"+++
main = "../document.md"
+++

# Theory

Forall waves [@forall2020].

::: {only="zulutag"}
Elsewhere, zuluother.
:::
"#;

/// The second one, with something of each kind in a block with a tag.
const TANK: &str = r#"+++
main = "../document.md"

[[comments]]
id = 1
text = "zulucomment"
+++

# Tank

Forall water.

1.  Find the speed.

    ::: {.answer lines="2" points="1"}
    :::

    ::: {.solution name="zulusolver"}
    The zulusolution.
    :::

::: {only="zulutag"}
## The zuluheading {#sec:zulusection}

The [zuluwords]{.comment id="1"} of *zuluitalics*, `zuluverbatim`, [there](https://zululink.example), in @eq:zulu and [@zulu2020].^[A zulunote.]

-   A zuluitem.

$$ zulusymbol = "zuluformula" + val.Z $$ {#eq:zulu}

![A zulucaption, the @zuluacronym](zulufile.png){alt="A zulualt"}

| Case      | Speed |
|-----------|-------|
| zulucell  | 3     |

Table: The zulutable.

```python
zulucode = 1
```
:::

Forall the end.

::: {.symbols}
:::

::: {.credits}
:::
"#;

/// The kinds of content of [`DOCUMENT`], by their words, and what is written instead of a value.
const IN_DOCUMENT: [&str; 23] = [
    "zuluother",
    "zulusolver",
    "zulusolution",
    "zuluheading",
    "zuluwords",
    "zuluitalics",
    "zuluverbatim",
    "zululink",
    "zulunote",
    "zuluitem",
    "zuluformula",
    "98765",
    "zulucaption",
    "zuluacronym",
    "zulualt",
    "zulufile",
    "zulucredit",
    "zulucell",
    "zulutable",
    "zulucode",
    "zuluentry",
    "zuludescription",
    "zulucomment",
];

/// A presentation: a slide for all, one of the handout alone, a draft, and one with something of each kind.
const DECK: &str = r##"title = "Tides"
bibliography = ["references.bib"]

[[pictures]]
file = "zulufile.png"
credit = "zulucredit"

[editions.client]
name = "For the client"

[editions.zuluedition]
name = "zuluname"
shows = ["zulutag"]

[[slides]]
notes = "Said forall."

[[slides.elements]]
type = "text"
rect = [60, 30, 840, 80]
paragraphs = [{ text = "Forall {{slide}} of {{slides}}" }]

[[slides.elements]]
type = "references"
rect = [60, 200, 300, 80]

[[slides.elements]]
type = "symbols"
rect = [400, 200, 300, 80]

[[slides.elements]]
type = "credits"
rect = [60, 300, 300, 80]

[[slides.elements]]
type = "outline"
rect = [400, 300, 300, 80]

[[slides]]
only = ["handout"]

[[slides.elements]]
type = "text"
rect = [60, 30, 840, 80]
paragraphs = [{ text = "On paper" }]

[[slides]]
only = ["draft"]

[[slides.elements]]
type = "text"
rect = [60, 30, 840, 80]
paragraphs = [{ text = "zuludraft" }]

[[slides]]
name = "zuluslide"
section = "zulusection"
only = ["zulutag"]
notes = "Say zulunotes."

[[slides.elements]]
type = "text"
rect = [60, 30, 840, 80]
paragraphs = [{ text = "zuluwords, [there](https://zululink.example), $zulusymbol$ [@zulu2020] $val.Z$ @zuluacronym" }]

[[slides.elements]]
type = "formula"
rect = [60, 100, 300, 60]
source = "x = \"zuluformula\""

[[slides.elements]]
type = "picture"
source = "zulufile.png"
alt = "zulualt"
rect = [60, 200, 100, 100]

[[slides.elements]]
type = "table"
rect = [400, 200, 300, 100]
rows = [["zulucell", "3"]]

[[slides.elements]]
type = "typst"
source = "zulucode"
rect = [400, 320, 100, 40]

[[slides.elements]]
type = "group"
rect = [60, 320, 200, 100]

[[slides.elements.elements]]
type = "text"
rect = [0, 0, 1, 1]
paragraphs = [{ text = "zulugroup" }]

[[comments]]
id = 1
slide = 4
text = "zulucomment"
"##;

/// The kinds of content of [`DECK`].
const IN_DECK: [&str; 16] = [
    "zuluslide",
    "zulusection",
    "zulunotes",
    "zuluwords",
    "zululink",
    "zuluformula",
    "98765",
    "zulualt",
    "zulufile",
    "zulucredit",
    "zulucell",
    "zulucode",
    "zulugroup",
    "zuluentry",
    "zuludescription",
    "zulucomment",
];

/// Writes the files that a document and a presentation have beside them.
fn beside(folder: &Path) {
    let write = |name: &str, bytes: &[u8]| std::fs::write(folder.join(name), bytes).expect("written");
    write("values.toml", b"[values.Z]\nvalue = 98765\n");
    write(
        "notations.toml",
        b"[notations.zulusymbol]\nsymbol = \"w\"\ndescription = \"zuludescription\"\n\n\
          [acronyms.zuluacronym]\nshort = \"ZA\"\nlong = \"zuluacronym\"\n",
    );
    write(
        "references.bib",
        b"@book{forall2020, title={Forall}, author={One, A.}, year={2020}}\n\n\
          @book{zulu2020, title={The zuluentry}, author={Zuluwriter, A.}, year={2020}}\n",
    );
    let picture = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
    write("zulufile.png", &base64::Engine::decode(&base64::engine::general_purpose::STANDARD, picture).expect("bytes"));
}

/// All a PDF contains as one text: what its pages say, and each of its parts, opened. Its strings may be in UTF-16.
fn in_pdf(bytes: Vec<u8>) -> String {
    let read = Pdf::new(Arc::new(bytes.clone())).expect("a sound PDF");
    let mut all = String::new();
    let mut add = |bytes: &[u8]| {
        all.push_str(&String::from_utf8_lossy(bytes));
        for from in 0..2 {
            let units = bytes.get(from..).unwrap_or(&[]).as_chunks::<2>().0.iter().map(|two| u16::from_be_bytes(*two));
            all.push_str(&String::from_utf16_lossy(&units.collect::<Vec<u16>>()));
        }
    };
    add(&bytes);
    // By their numbers: `Pdf::objects` of hayro 0.4 gives the first one for ever.
    for number in 1..=i32::try_from(read.len()).expect("a small file") {
        if let Some(Object::Stream(stream)) = read.xref().get(ObjectIdentifier::new(number, 0)) {
            add(&stream.decoded().unwrap_or_default());
        }
    }
    let paper = decker_papers::pdf::Paper::read(bytes).expect("a PDF with pages");
    all + &paper.text(0..paper.pages()).concat()
}

/// Every file under a path as one text, with its name: the parts of an archive, and what a PDF contains.
fn all(name: &str, path: &Path) -> String {
    if path.is_dir() {
        let inside = std::fs::read_dir(path).expect("a folder").map(|one| one.expect("a file"));
        return inside.map(|one| all(&one.file_name().to_string_lossy(), &one.path())).collect();
    }
    let bytes = std::fs::read(path).expect("a file");
    let text = if bytes.starts_with(b"%PDF") {
        in_pdf(bytes)
    } else if let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(&bytes)) {
        let mut parts = String::new();
        for index in 0..archive.len() {
            let mut part = Vec::new();
            let mut file = archive.by_index(index).expect("a part");
            std::io::Read::read_to_end(&mut file, &mut part).expect("read");
            parts.push_str(file.name());
            parts.push_str(&String::from_utf8_lossy(&part));
        }
        parts
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    format!("{name}\n{text}\n")
}

/// The ways out that the table of a chapter of the list has, and what is said of the tagged parts.
fn listed(chapter: &str) -> Vec<(String, String)> {
    // On Windows git may check the list out with CR LF line ends: the chapters are found by LF alone.
    let list = std::fs::read_to_string(LIST).expect("the list").replace("\r\n", "\n");
    let after = list.split(&format!("\n## {chapter}\n")).nth(1).expect("the chapter");
    let table = after.split("\n## ").next().unwrap_or_default().lines().filter(|line| line.starts_with('|')).skip(2);
    let cells = table.map(|line| line.trim_matches('|').split('|').map(str::trim).collect::<Vec<_>>());
    cells.map(|cells| (cells[0].to_string(), cells[1].to_string())).collect()
}

/// The ways out of a kind of file that this test makes.
struct Ways<'a> {
    /// The chapter of the list.
    chapter: &'a str,
    /// The secret words.
    words: &'a [&'a str],
    /// The editions that leave out the secret words; `None` for the choice made without a word.
    editions: &'a [Option<&'a str>],
    /// Makes the file of a way out in an edition, at a place, and says all that is in it.
    make: &'a dyn Fn(&str, Option<&str>) -> String,
    /// The ways out that are tested, each with the words that its files never have, whatever the edition.
    tested: &'a [(&'a str, &'a [&'a str])],
    /// Those tested elsewhere.
    elsewhere: &'a [&'a str],
}

impl Ways<'_> {
    /// Makes every file, and looks for the words.
    fn check(&self) {
        let mut wanted = BTreeSet::new();
        for (way, state) in listed(self.chapter) {
            match state.as_str() {
                "Left out" => assert!(wanted.insert(way.clone()), "{way} is there twice"),
                "Everything" | "Open" => {}
                other => panic!("{way}: {other:?} is not one of the three answers"),
            }
        }
        let tested = self.tested.iter().map(|(way, _)| *way).chain(self.elsewhere.iter().copied());
        assert_eq!(wanted, tested.map(String::from).collect(), "{}: the list and the test have the same", self.chapter);
        let mut wrong = Vec::new();
        for (way, never) in self.tested {
            for edition in self.editions {
                let said = (self.make)(way, *edition).to_lowercase();
                let mut words = vec![SECRET];
                words.extend(self.words.iter().filter(|word| !word.starts_with(SECRET)));
                wrong.extend(words.iter().filter_map(|word| {
                    let at = said.find(word)?;
                    let near: String = said[at..].chars().take(40).collect();
                    Some(format!("{way}, {edition:?} has {near:?}"))
                }));
            }
            // The words are found where they should be: else this would look for nothing.
            let said = (self.make)(way, Some("zuluedition")).to_lowercase();
            let missing: BTreeSet<&str> = self.words.iter().copied().filter(|word| !said.contains(word)).collect();
            if missing != never.iter().copied().collect() {
                wrong.push(format!("{way}, the whole has not {missing:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}:\n{}", self.chapter, wrong.join("\n"));
    }
}

/// Makes a file with a call that says where, and gives all that is in it.
fn made(host: &Host, place: &Place, name: &str, asked: impl FnOnce(&Path) -> Value) -> String {
    let path = place.path(name);
    let reply = call(host, asked(&path));
    assert!(["Exported", "Done"].contains(&reply["type"].as_str().unwrap_or_default()), "{name}: {reply}");
    all("", &path)
}

/// The document or the presentation written in a folder, and open.
fn opened(host: &Host, folder: &Path, files: &[(&str, &str)], shown: &str) -> u64 {
    std::fs::create_dir_all(folder.join("chapters")).expect("made");
    beside(folder);
    files.iter().for_each(|(name, text)| std::fs::write(folder.join(name), text).expect("written"));
    let session = open(host, &folder.join(shown));
    call(host, json!({"type": "Settle", "value": {"session": session}}));
    session
}

#[test]
fn no_file_of_a_document_has_anything_of_what_its_edition_leaves_out() {
    let place = Place::new();
    let (host, _pushes) = place.host();
    let files = [("document.md", DOCUMENT), ("chapters/theory.md", THEORY), ("chapters/tank.md", TANK)];
    let folder = place.path("tides");
    let session = opened(&host, &folder, &files, "document.md");
    let chapters = ["chapters/theory.md", "chapters/tank.md"].map(|name| open(&host, &folder.join(name)));
    let export = |way: &str, edition: Option<&str>| {
        let (format, only) = way.split_once(", ").map_or((way, false), |(format, _)| (format, true));
        let name = |rank: usize| format!("{way}-{}-{rank}", edition.unwrap_or("usual"));
        if format.starts_with("PDF") {
            let pdf = |rank: usize, session: u64| {
                made(&host, &place, &name(rank), |path| {
                    let choices = json!({"edition": edition, "tagged": true});
                    json!({"type": "ExportPdf", "value": {"session": session, "path": path, "choices": choices}})
                })
            };
            return match format {
                "PDF" => pdf(0, session),
                _ => pdf(1, chapters[0]) + &pdf(2, chapters[1]),
            };
        }
        let format = match format {
            "Word" => "Word",
            "LaTeX" => "Latex",
            "Typst project" => "TypstProject",
            _ => "Pandoc",
        };
        let export = |rank: usize, session: u64| {
            made(&host, &place, &name(rank), |path| {
                json!({"type": "Export", "value": {
                    "session": session, "format": format, "path": path, "chapter_only": only, "edition": edition}})
            })
        };
        if only {
            export(1, chapters[0]) + &export(2, chapters[1])
        } else {
            export(0, session)
        }
    };
    Ways {
        chapter: "Documents",
        words: &IN_DOCUMENT,
        editions: &[None, Some("client"), Some("booklet")],
        make: &export,
        tested: &[
            ("PDF", &["zulufile", "zulucomment"]),
            ("PDF of a chapter", &["zulufile", "zulucomment"]),
            ("Word", &[]),
            ("Word, a chapter", &["zuludescription"]),
            ("LaTeX", &["zulualt", "zulucomment"]),
            ("LaTeX, a chapter", &["zulualt", "zulucomment"]),
            ("Typst project", &["zulucomment"]),
            ("Typst project, a chapter", &["zulucomment"]),
            ("Markdown for pandoc", &["zuluacronym", "zuludescription", "zulucomment"]),
        ],
        elsewhere: &[],
    }
    .check();
}

#[test]
fn no_file_of_a_presentation_has_anything_of_what_its_edition_leaves_out() {
    let place = Place::new();
    let (host, _pushes) = place.host();
    let session = opened(&host, &place.path("talk"), &[("presentation.toml", DECK)], "");
    let export = |way: &str, edition: Option<&str>| {
        let name = |of: &str| format!("{way}-{of}-{}", edition.unwrap_or("usual"));
        let format = match way {
            "PDF" => {
                let forms = [
                    json!("Talk"),
                    json!("Handout"),
                    json!("Notes"),
                    json!({"Sheets": {"per_page": 2, "lines": false}}),
                ];
                let pdf = |(rank, of): (usize, Value)| {
                    made(&host, &place, &name(&rank.to_string()), |path| {
                        let choices = json!({"edition": edition, "tagged": true});
                        json!({"type": "SlidesExportPdf", "value": {
                            "session": session, "path": path, "of": of, "choices": choices}})
                    })
                };
                return forms.into_iter().enumerate().map(pdf).collect();
            }
            "PowerPoint" => "PowerPoint",
            "Typst project" => "TypstProject",
            _ => "Svg",
        };
        made(
            &host,
            &place,
            &name("file"),
            |path| json!({"type": "Export", "value": {"session": session, "format": format, "path": path, "edition": edition}}),
        )
    };
    // Letters are lines in a picture of a slide: of all the words, only a link is one.
    let drawn: Vec<&str> = IN_DECK.into_iter().filter(|word| *word != "zululink").collect();
    Ways {
        chapter: "Presentations",
        words: &IN_DECK,
        editions: &[None, Some("talk"), Some("handout"), Some("client")],
        make: &export,
        tested: &[
            ("PDF", &["zulufile", "zulucomment"]),
            ("PowerPoint", &["zulufile", "zulucomment"]),
            ("Typst project", &["zulunotes", "zulucomment"]),
            ("Pictures", &drawn),
        ],
        elsewhere: &["Presenting"],
    }
    .check();
    // So the number of pictures tells the rest.
    let pictures =
        |edition: &str| std::fs::read_dir(place.path(&format!("Pictures-file-{edition}"))).expect("a folder").count();
    assert_eq!(["usual", "talk", "client", "zuluedition"].map(pictures), [2, 1, 1, 2]);
    // The slides that are not in the talk are hidden slides of a PowerPoint file, when all are asked for.
    let hidden = |edition| {
        let file = export("PowerPoint", edition);
        (file.matches("show=\"0\"").count(), file.contains("On paper"), file.contains("zuludraft"))
    };
    assert_eq!([hidden(None), hidden(Some("all"))], [(0, false, false), (3, true, true)]);
}

#[test]
fn what_leaves_with_both_is_one_of_the_three_answers() {
    let said: BTreeSet<String> = listed("Both").into_iter().map(|(_, state)| state).collect();
    assert_eq!(said, ["Everything", "Left out"].map(String::from).into());
}
