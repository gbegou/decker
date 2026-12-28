//! What decker does not know in a file is kept, and refused where fields are given one by one.

use std::collections::BTreeSet;

use serde_json::json;

use super::*;
use crate::edit::{Command, Editor, Selection, Stamp};

/// A file with a name decker does not know in each of its tables.
const FILE: &str = r##"format = 4
title = "Tides"
width = 960.0
height = 540.0
room = 12
held = 2026-12-28

[file]
shelf = "B"

[[authors]]
name = "Ana"
phone = "12"

[[themes]]
name = "Ocean"
season = "winter"

[themes.style]
size = 24.0
weight = 300

[[themes.placeholders]]
name = "title"
shade = true

[[themes.placeholders.levels]]
size = 20.0

[[themes.placeholders.levels]]
size = 18.0
glow = 1

[[layouts]]
name = "Content"
theme = "Ocean"
grid = [2, 3]

[[slides]]
name = "One"
mood = "calm"

[slides.weather]
wind = "north"

[[slides.elements]]
type = "text"
rect = [10.0, 10.0, 100.0, 50.0]
glow = 0.5
stroke = { color = "#000000", width = 1.0, blur = 2 }
reveal = { by = "paragraphs", from = 1, pace = "slow" }

[[slides.elements.paragraphs]]
text = "First"

[[slides.elements.paragraphs]]
text = "Second"
drop_cap = true

[[slides.elements.steps]]
at = 1
opacity = 1.0
sound = "bell.wav"

[[slides.elements]]
type = "group"
rect = [10.0, 10.0, 100.0, 50.0]

[[slides.elements.elements]]
type = "table"
rect = [0.0, 0.0, 1.0, 1.0]
rows = [["a", "b"]]
columns = [{ width = 0.5 }, { width = 0.5, unit = "m" }]
fills = [{ row = 0, column = 0, color = "#ffffff", hatch = "dots" }]

[[slides.elements.elements]]
type = "shape"
shape = "Path"
rect = [0.0, 0.0, 1.0, 1.0]
path = [{ point = [0.0, 0.0] }, { point = [1.0, 1.0], smooth = true }]

[[comments]]
id = 1
slide = 1
text = "Too dense"
tone = "kind"

[[proposals]]
id = 2
label = "Remove slide 1"
change = "remove"
slide = 1
votes = 3
"##;

/// The presentation a text says.
fn read_text(text: &str) -> Presentation {
    read(text, &BTreeSet::new()).expect("a presentation")
}

/// What was read, in the order TOML gives it, whatever the order of the file.
fn as_table(text: &str) -> toml::Table {
    text.parse().expect("TOML")
}

#[test]
fn a_field_decker_does_not_know_is_written_again_where_it_was() {
    let written = write(&read_text(FILE)).expect("written");
    assert_eq!(as_table(&written), as_table(FILE), "{written}");
    assert_eq!(write(&read_text(&written)).expect("written"), written);
}

#[test]
fn it_goes_with_what_it_is_on() {
    let mut presentation = read_text(FILE);
    let slides = Selection::Slides(vec![presentation.slides()[0].id]);
    Editor::new(&mut presentation, Stamp::default()).run(Command::Duplicate, &slides).expect("a copy");
    let written = write(&presentation).expect("written");
    for name in ["mood = \"calm\"", "glow = 0.5", "drop_cap = true", "unit = \"m\"", "sound = \"bell.wav\""] {
        assert_eq!(written.matches(name).count(), 2, "{name} in {written}");
    }
}

#[test]
fn what_belongs_to_another_kind_of_element_does_not_spoil_the_file() {
    let text = "width = 960.0\nheight = 540.0\n[[slides]]\n[[slides.elements]]\ntype = \"picture\"\n\
                rect = [0, 0, 9, 9]\ncolumns = [{ unit = \"m\" }]\n";
    let written = write(&read_text(text)).expect("written");
    assert_eq!(read_text(&written), read_text(&write(&read_text(&written)).expect("written")));
}

#[test]
fn a_name_not_known_among_fields_given_is_refused_and_those_there_stay() {
    let mut presentation = read_text(FILE);
    let element = presentation.slides()[0].elements[0].clone();
    let none = BTreeSet::new();
    assert_eq!(element_fields(&element)["glow"], 0.5);
    let moved = changed_element(&mut presentation, &element, json!({ "rotation": 20.0 }), &none).expect("changed");
    assert_eq!((moved.attrs.rotation, &moved.attrs.unread), (20.0, &element.attrs.unread));
    let plain = changed_element(&mut presentation, &element, json!({ "glow": null }), &none).expect("changed");
    assert!(!plain.attrs.unread.contains_key("glow"));
    let error = changed_element(&mut presentation, &element, json!({ "rotated": 20.0 }), &none).unwrap_err();
    let said = error.to_string();
    assert!(said.contains("unknown field `rotated`") && said.contains("`rotation`"), "{said}");
    let slide = presentation.slides()[0].clone();
    let slide = changed_slide(&mut presentation, &slide, json!({ "name": "Two" }), &none).expect("changed");
    assert_eq!(slide.attrs.unread.len(), 2);
    assert!(new_slide(&mut presentation, json!({ "mood": "calm" }), &none).is_err());
    let design = changed_design(&mut presentation, "Ocean", json!({ "style": { "size": 30.0 } }), &none);
    let Ok(Some(Design::Theme(theme))) = design else { panic!("{design:?}") };
    assert_eq!(theme.unread, presentation.themes()[0].unread);
    let (meta, _) = changed_head(&presentation, json!({ "title": "Waves" }), &none).expect("changed");
    assert_eq!(meta.unread, presentation.meta.unread);
}
