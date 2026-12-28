//! Slides and layouts going from one presentation to another, with all they need.

use std::path::Path;

use decker_session::{create_presentation, create_with_layouts, OpenPresentation, ReuseError, PRESENTATION_FILE};
use decker_slides::edit::Selection;
use decker_slides::BroughtFormatting;
use decker_typeset::Engine;

/// A picture that is one, as SVG.
fn picture(color: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\"><rect width=\"9\" height=\"9\" fill=\"{color}\"/></svg>")
}

/// A slide that needs a picture, a drawing, an entry, a notation, a definition and a missing
/// video.
const RICH: &str = r##"
[[slides]]
section = "Results"

[[slides.elements]]
type = "picture"
rect = [40, 40, 200, 200]
source = "figures/tank.svg"

[[slides.elements]]
type = "picture"
rect = [240, 40, 200, 200]
source = "figures/sketch.drawing"

[[slides.elements]]
type = "text"
rect = [40, 300, 400, 80]

[[slides.elements.paragraphs]]
text = "As shown [@gill1982], $speed$ falls"

[[slides.elements]]
type = "typst"
rect = [40, 400, 400, 80]
source = "#badge[Deep] #image(\"figures/tank.svg\")"

[[slides.elements]]
type = "video"
rect = [500, 40, 200, 200]
source = "clips/lost.mp4"
"##;

/// The notations of a talk, with one symbol for the speed.
fn notations(symbol: &str) -> String {
    format!("version = 1\nlanguages = [\"en\"]\n\n[notations.speed]\nsymbol = '{symbol}'\n")
}

/// A new presentation in a folder, with some files.
fn talk(home: &Path, name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let path = home.join(name);
    create_presentation(&path, name, "Ocean").expect("made");
    for (file, text) in files {
        let file = path.join(file);
        std::fs::create_dir_all(file.parent().expect("in a folder")).expect("folder");
        std::fs::write(file, text).expect("written");
    }
    path
}

/// The talk slides are taken from.
fn theirs(home: &Path) -> OpenPresentation {
    let path = talk(
        home,
        "theirs",
        &[
            ("figures/tank.svg", &picture("red")),
            ("figures/sketch.drawing/presentation.toml", "decker = 1\n"),
            ("works.bib", "@article{gill1982,\n  author = {Gill, A.},\n  title = {Ocean dynamics},\n}\n"),
            ("notations.toml", &notations("u")),
            ("definitions.typ", "#let badge(body) = box(stroke: 1pt, body)\n"),
        ],
    );
    let file = path.join(PRESENTATION_FILE);
    let text = std::fs::read_to_string(&file).expect("read");
    let text = text.replacen("title = \"theirs\"", "title = \"theirs\"\nbibliography = [\"works.bib\"]", 1);
    std::fs::write(&file, text + RICH).expect("written");
    open(&path)
}

/// Opens a presentation.
fn open(path: &Path) -> OpenPresentation {
    OpenPresentation::open(path, "Ana").expect("it opens").0
}

#[test]
fn slides_bring_all_they_need() {
    let home = tempfile::tempdir().expect("a folder");
    let from = theirs(home.path());
    let path = talk(home.path(), "ours", &[]);
    let mut ours = open(&path);
    let carried = ours.bring_slides(&from, &[1], BroughtFormatting::Ours).expect("brought");
    assert_eq!(carried.missing, ["clips/lost.mp4"]);
    assert_eq!((carried.notations.len(), carried.definitions.len()), (0, 0));
    assert_eq!((carried.layouts.len(), carried.kept), (0, 0), "both have the layouts of a new presentation");
    assert_eq!(ours.presentation().slides().len(), 2);
    assert_eq!(ours.presentation().slides()[1].attrs.section, None, "it continues our section");
    for file in ["figures/tank.svg", "figures/sketch.drawing/presentation.toml", "definitions.typ", "references.bib"] {
        assert!(path.join(file).is_file(), "{file} came along");
    }
    assert_eq!(ours.presentation().meta.bibliography, ["references.bib"]);
    assert!(ours.companions().bibliography[0].file.entry("gill1982").is_some());
    assert!(ours.companions().notations.as_ref().is_some_and(|set| set.has("speed")));
    // One step of undo takes the slide and the name of the file of entries away.
    assert!(ours.undo().expect("undone"));
    assert_eq!(ours.presentation().slides().len(), 1);
    assert!(ours.presentation().meta.bibliography.is_empty());
}

#[test]
fn what_has_the_same_name_here_is_never_replaced() {
    let home = tempfile::tempdir().expect("a folder");
    let from = theirs(home.path());
    let path = talk(
        home.path(),
        "ours",
        &[
            ("figures/tank.svg", &picture("blue")),
            ("references.bib", "@book{gill1982,\n  title = {Another book},\n}\n"),
            ("notations.toml", &notations("U")),
            ("definitions.typ", "#let mark = [x]\n"),
        ],
    );
    let mut ours = open(&path);
    let carried = ours.bring_slides(&from, &[1], BroughtFormatting::Ours).expect("brought");
    assert_eq!(carried.notations, ["speed"]);
    assert_eq!(carried.definitions, ["badge"]);
    assert_eq!(std::fs::read_to_string(path.join("figures/tank.svg")).expect("read"), picture("blue"));
    assert_eq!(std::fs::read_to_string(path.join("figures/tank-2.svg")).expect("read"), picture("red"));
    let source = ours.source().expect("written");
    assert!(source.contains("source = \"figures/tank-2.svg\""), "{source}");
    assert!(source.contains("#image(\"figures/tank-2.svg\")"), "{source}");
    // The key was another entry's: the citation brought follows the new one.
    assert!(source.contains("[@gill1982ocean]"), "{source}");
    let entries = &ours.companions().bibliography[0].file;
    assert_eq!(entries.entry("gill1982ocean").and_then(|entry| entry.get("title")), Some("Ocean dynamics"));
    // A second time, nothing is copied again.
    ours.bring_slides(&from, &[1], BroughtFormatting::Ours).expect("brought again");
    assert!(!path.join("figures/tank-3.svg").exists());
}

#[test]
fn a_name_that_leads_out_of_the_folder_is_not_followed() {
    let home = tempfile::tempdir().expect("a folder");
    std::fs::write(home.path().join("private.svg"), picture("red")).expect("written");
    let path = talk(home.path(), "theirs", &[]);
    let file = path.join(PRESENTATION_FILE);
    let text = std::fs::read_to_string(&file).expect("read") + &RICH.replace("figures/tank.svg", "../private.svg");
    std::fs::write(&file, text).expect("written");
    let mut ours = open(&talk(home.path(), "ours", &[]));
    let carried = ours.bring_slides(&open(&path), &[1], BroughtFormatting::Ours).expect("brought");
    assert!(carried.missing.contains(&"../private.svg".to_string()));
    assert!(!home.path().join("ours/figures/private.svg").exists());
}

#[test]
fn an_overview_shows_every_slide() {
    let home = tempfile::tempdir().expect("a folder");
    let mut from = theirs(home.path());
    let seen = from.overview(&Engine::new());
    assert_eq!(seen.slides.len(), 2);
    assert_eq!(seen.slides[0].title, "theirs");
    assert_eq!(seen.slides[1].section.as_deref(), Some("Results"));
    assert!(seen.slides.iter().all(|slide| slide.page.as_ref().is_some_and(|page| page.svg.contains("<svg"))));
}

#[test]
fn layouts_go_through_a_file_to_other_presentations() {
    let home = tempfile::tempdir().expect("a folder");
    let from = theirs(home.path());
    let saved = home.path().join("saved");
    from.save_layouts(&saved).expect("saved");
    let layouts = open(&saved);
    assert!(layouts.presentation().slides().is_empty());
    assert_eq!(layouts.presentation().layouts().len(), 7);

    let started = home.path().join("started");
    create_with_layouts(&started, "Why the sea rises", "", &layouts).expect("made");
    let started = open(&started);
    assert_eq!(started.presentation().slides()[0].title(), "Why the sea rises");
    assert_eq!(started.presentation().layouts().len(), 7);

    let mut ours = open(&talk(home.path(), "ours", &[]));
    ours.apply_layouts(&layouts).expect("applied");
    assert_eq!(ours.presentation().slides()[0].title(), "ours");
    let nothing = ours.bring_slides(&layouts, &[0], BroughtFormatting::Ours);
    assert!(matches!(nothing, Err(ReuseError::Nothing)));
    assert!(ours.selection() != &Selection::Nothing);
}

#[test]
fn a_picture_that_is_another_under_the_same_name_changes_its_slide() {
    let home = tempfile::tempdir().expect("a folder");
    let files = |color: &str| [("presentation.toml", RICH.to_string()), ("figures/tank.svg", picture(color))];
    let state = |name: &str, color: &str| {
        let files = files(color);
        let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
        OpenPresentation::open(&talk(home.path(), name, &files), "Ana").expect("opened").0.as_now()
    };
    let (red, again, blue) = (state("one", "red"), state("two", "red"), state("three", "blue"));
    let engine = Engine::new();
    assert!(decker_session::compare_states(&engine, &red, &again).changes.is_empty());
    let changed = decker_session::compare_states(&engine, &red, &blue);
    assert_eq!(changed.changes.len(), 1);
    assert!(changed.changes[0].changed && !changed.design);
}
