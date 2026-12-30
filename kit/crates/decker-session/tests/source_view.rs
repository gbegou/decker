//! The source of what is open, with the place of each block, slide and element in it.

use decker_session::{OpenDocument, OpenPresentation, SourceForm, SourceView};
use decker_typeset::Engine;

/// The text of each place, cut as a window does: in UTF-16 units.
fn cut(view: &SourceView) -> Vec<String> {
    let units: Vec<u16> = view.text.encode_utf16().collect();
    view.places.iter().map(|place| String::from_utf16_lossy(&units[place.start..place.end])).collect()
}

/// A document typeset from this text, in both forms, with the text of each block in them.
fn document(text: &str) -> [Vec<String>; 2] {
    let folder = tempfile::tempdir().expect("a folder");
    std::fs::write(folder.path().join("document.md"), text).expect("written");
    let engine = Engine::new();
    let (mut open, _) = OpenDocument::open(folder.path(), "Ada").expect("opened");
    assert!(open.source_view(&engine, SourceForm::Typst, None).is_err(), "no pages yet");
    open.refresh(&engine);
    [SourceForm::Decker, SourceForm::Typst].map(|form| {
        let view = open.source_view(&engine, form, None).expect("written");
        let ids: Vec<_> = view.places.iter().filter_map(|place| place.block).collect();
        assert_eq!(ids, open.document().blocks().iter().map(|block| block.id).collect::<Vec<_>>());
        cut(&view)
    })
}

#[test]
fn each_block_has_its_place_in_both_sources() {
    let text = "+++\ntitle = \"Tides 🌊\"\n+++\n\n# Tides 🌊 {#sec:tides}\n\nSee @sec:tides. Then *calm*.\n\n\
                - one\n- two 🌊\n    - deeper\n\n$$ E = m c^2 $$ {#eq:energy}\n\nLast.\n";
    let [markdown, typst] = document(text);
    assert_eq!(
        markdown,
        [
            "# Tides 🌊 {#sec:tides}",
            "See @sec:tides.\nThen *calm*.",
            "- one",
            "- two 🌊",
            "    - deeper",
            "$$ E = m c^2 $$ {#eq:energy}",
            "Last."
        ]
    );
    assert_eq!(typst[0], "= Tides 🌊 <sec:tides>");
    assert_eq!(typst[1], "See @sec:tides. Then _calm_.");
    assert_eq!(typst[2..5], ["- one", "- two 🌊", "- deeper"]);
    assert!(typst[5].contains("<eq:energy>"), "{}", typst[5]);
    assert_eq!(typst[6], "Last.");
}

#[test]
fn a_block_inside_another_has_its_own_place_in_that_of_the_other() {
    let [markdown, typst] = document(
        "::: theorem\nWater rises.\n\nAnd *falls*.\n\n$$ a = b $$ {#eq:in}\n:::\n\n> Said.\n>\n> Said again.\n\n\
         - An item.\n\n    What continues it.\n\n- Next.\n\n::: {#sec:here}\n> One.\n>\n> Two.\n:::\n\nLast.\n",
    );
    assert_eq!(markdown[0], "::: {.theorem}\nWater rises.\n\nAnd *falls*.\n\n$$ a = b $$ {#eq:in}\n:::");
    let inside = |found: &[String]| found.iter().map(|text| text.trim().to_string()).collect::<Vec<_>>();
    assert_eq!(
        inside(&markdown[1..]),
        [
            "And *falls*.",
            "$$ a = b $$ {#eq:in}",
            "> Said.\n>\n> Said again.",
            "> Said again.",
            "- An item.\n\n    What continues it.",
            "What continues it.",
            "- Next.",
            "::: {#sec:here}\n> One.\n>\n> Two.\n:::",
            "> Two.",
            "Last."
        ]
    );
    assert!(typst[0].starts_with("#decker.theorem-block(") && typst[0].contains("Water rises."), "{}", typst[0]);
    assert_eq!(typst[1..3], ["And _falls_.", "$ a = b $ <eq:in>"]);
    assert!(typst[3].starts_with("#decker.quote-block["), "{}", typst[3]);
    assert_eq!(typst[4..8], ["Said again.", "- An item.", "What continues it.", "- Next."]);
    assert!(typst[8].contains("One.") && typst[8].contains("Two."), "{}", typst[8]);
    assert_eq!(typst[9..], ["Two.", "Last."]);
}

#[test]
fn each_slide_and_each_element_has_its_place_in_both_sources() {
    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples/talk");
    let folder = tempfile::tempdir().expect("a folder");
    for file in std::fs::read_dir(&sample).expect("the sample").flatten().filter(|file| file.path().is_file()) {
        std::fs::copy(file.path(), folder.path().join(file.file_name())).expect("copied");
    }
    let engine = Engine::new();
    let (mut open, _) = OpenPresentation::open(folder.path(), "Ada").expect("opened");
    open.refresh(&engine);
    for (form, slide, element) in [
        (SourceForm::Decker, "[[slides]]", "[[slides.elements"),
        (SourceForm::Typst, "#slides.slide", "#slides.element("),
    ] {
        let view = open.source_view(&engine, form, None).expect("written");
        let slides: Vec<_> = view.places.iter().filter(|place| place.element.is_none()).collect();
        let shown = open.presentation().slides();
        assert_eq!(
            slides.iter().filter_map(|place| place.slide).collect::<Vec<_>>(),
            shown.iter().map(|slide| slide.id).collect::<Vec<_>>()
        );
        assert!(view.places.len() > slides.len(), "elements too");
        for (place, text) in view.places.iter().zip(cut(&view)) {
            let start = if place.element.is_some() { element } else { slide };
            assert!(text.starts_with(start), "{form:?}: {text}");
        }
    }
}

#[test]
fn a_thesis_in_files_says_which_file_each_stretch_is_kept_in() {
    let text = "Before 🌊.\n\n::: {.chapter file=\"tank.md\"}\n:::\n\n# Tides\n\nSee @sec:tank.\n\n\
                ::: {.chapter file=\"end.md\"}\n:::\n";
    let folder = tempfile::tempdir().expect("a folder");
    let tank = "# The tank {#sec:tank}\n\nDeep 🌊.\n";
    for (name, text) in [("document.md", text), ("tank.md", tank), ("end.md", "# The end\n")] {
        std::fs::write(folder.path().join(name), text).expect("written");
    }
    let engine = Engine::new();
    let (mut open, _) = OpenDocument::open(folder.path(), "Ada").expect("opened");
    open.refresh(&engine);
    let stretches = |form| {
        let view = open.source_view(&engine, form, None).expect("written");
        let units: Vec<u16> = view.text.encode_utf16().collect();
        let text = |start: usize, end: usize| String::from_utf16_lossy(&units[start..end]);
        assert_eq!(
            (&view.files[0].file, view.files[0].start, view.files[0].end),
            (&"document.md".into(), 0, units.len())
        );
        let chapters = view.files[1..].iter().map(|kept| (kept.file.clone(), text(kept.start, kept.end)));
        chapters.collect::<Vec<_>>()
    };
    let expected = |tank: &str, end: &str| vec![("tank.md".into(), tank.into()), ("end.md".into(), end.into())];
    assert_eq!(stretches(SourceForm::Decker), expected("# The tank {#sec:tank}\n\nDeep 🌊.", "# The end"));
    assert_eq!(stretches(SourceForm::Typst), expected("= The tank <sec:tank>\n\nDeep 🌊.", "= The end"));
}
