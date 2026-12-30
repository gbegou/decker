//! What an edition leaves out is in no file made of a document or a presentation, in any form. The ways out are listed
//! in `docs/dev/architecture/ways-out.md`, which this reads: each file marked "Left out" there is made here, and
//! searched for a secret word of each kind of content.

use std::collections::BTreeSet;
use std::path::Path;

use decker_host::Host;
use serde_json::{json, Value};

use crate::place::{call, open, Place};

mod secrets;

use secrets::{all, beside, listed, Ways, DECK, DOCUMENT, IN_DECK, IN_DOCUMENT, TANK, THEORY};

/// Makes a file with a call that says where, and gives all that is in it.
fn made(host: &Host, place: &Place, name: &str, asked: impl FnOnce(&Path) -> Value) -> String {
    let path = place.path(name);
    let reply = call(host, asked(&path));
    assert!(["Exported", "Done"].contains(&reply["type"].as_str().unwrap_or_default()), "{name}: {reply}");
    all("", &path)
}

/// All that a question answers, for a window that shows an edition. Without one a window shows everything: there is
/// nothing to leave out, so the first edition is asked for.
fn said(host: &Host, kind: &str, session: u64, form: Option<&str>, edition: Option<&str>) -> String {
    let asked = json!({"session": session, "form": form, "edition": edition.unwrap_or("client")});
    let reply = call(host, json!({"type": kind, "value": asked}));
    assert_ne!(reply["type"], "Failed", "{kind} {form:?}: {reply}");
    // Where things are is said by numbers, which can be those looked for.
    let text = &reply["value"];
    if form.is_some() {
        text["text"].to_string()
    } else {
        format!("{}{}{}", text["source"], text["html"], text)
    }
}

/// What the window of a document gives that is no file: a copy of all of it, and the sources of its exports.
fn shown_of_document(host: &Host, session: u64, way: &str, edition: Option<&str>) -> Option<String> {
    match way {
        "Clipboard" => {
            // From the first words for everybody to the last ones, with all that is hidden between.
            let query = json!({"words": "Forall", "match_case": true, "whole_words": true});
            let found = call(host, json!({"type": "Find", "value": {"session": session, "query": query}}));
            let found = found["value"].as_array().expect("the places");
            let ends = [&found[0], &found[found.len() - 1]];
            let [anchor, focus] = ends.map(|at| json!({"block": at["block"], "part": at["part"], "offset": at["end"]}));
            let text = json!({"type": "Text", "value": {"anchor": anchor, "focus": focus}});
            let select = json!({"type": "Select", "value": text});
            call(host, json!({"type": "Input", "value": {"session": session, "input": select}}));
            Some(said(host, "CopyRich", session, None, edition))
        }
        "Source panel" => {
            Some(["Typst", "Latex"].map(|form| said(host, "SourceView", session, Some(form), edition)).concat())
        }
        _ => None,
    }
}

/// The same for the window of a presentation, whose slides are copied.
fn shown_of_slides(host: &Host, session: u64, way: &str, edition: Option<&str>) -> String {
    if way == "Source panel" {
        return said(host, "SourceView", session, Some("Typst"), edition);
    }
    let model = call(host, json!({"type": "SlidesModel", "value": {"session": session}}));
    let slides = model["value"]["slides"].as_array().expect("slides").iter();
    let slides: Vec<&Value> = slides.map(|slide| &slide["id"]).collect();
    let all = json!({"type": "Slides", "value": slides});
    call(host, json!({"type": "SlidesSelect", "value": {"session": session, "selection": all}}));
    said(host, "SlidesCopy", session, None, edition)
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

/// What the window calls a format of the list.
fn asked_as(format: &str) -> &'static str {
    match format {
        "Word" => "Word",
        "LaTeX" => "Latex",
        "Typst project" => "TypstProject",
        _ => "Pandoc",
    }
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
        if let Some(shown) = shown_of_document(&host, session, way, edition) {
            return shown;
        }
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
        let format = asked_as(format);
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
            // A copy names an entry and a notation, and has none of what they stand for.
            ("Clipboard", &["zulucomment", "zulucredit", "zuludescription", "zuluentry"]),
            ("Source panel", &["zulucomment", "zuludescription", "zuluentry"]),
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
            "Clipboard" | "Source panel" => return shown_of_slides(&host, session, way, edition),
            "PDF" => {
                let forms = [
                    json!("Clicks"),
                    json!("Slides"),
                    json!("Notes"),
                    json!({"Sheets": {"per_page": 2, "lines": false}}),
                ];
                let pdf = |(rank, of): (usize, Value)| {
                    made(&host, &place, &name(&rank.to_string()), |path| {
                        let choices = json!({"edition": edition, "tagged": true});
                        json!({"type": "SlidesExportPdf", "value": {
                            "session": session, "path": path, "pages": of, "choices": choices}})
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
            ("Clipboard", &["98765", "zulucomment", "zulucredit", "zuludescription", "zuluentry"]),
            ("Source panel", &["zulucomment", "zuludescription", "zuluentry", "zulunotes"]),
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
