//! The style of what is typed: set at a caret, taken from the letters around, switched on and off.

use decker_text::{CharStyle, StyleChange};

use super::*;

/// What the button of a style and its key ask.
fn toggle(open: &mut OpenDocument, change: StyleChange) {
    open.input(Input::Style(StyleChange::Toggle(Box::new(change)))).expect("styled");
}

/// The document as it is written.
fn written(open: &OpenDocument) -> String {
    decker_doc::format::write(open.document()).expect("written").trim_end().to_string()
}

#[test]
fn a_style_set_at_a_caret_is_that_of_the_letters_typed_until_it_is_taken_back() {
    let (_place, mut open) = open("A tide.\n");
    caret_at(&mut open, 0, 2);
    let revision = open.revision();
    toggle(&mut open, StyleChange::Bold(true));
    assert_eq!(open.revision(), revision, "nothing changed in the text");
    assert!(open.shown().style.bold, "the button shows it on");
    type_in(&mut open, "h");
    type_in(&mut open, "i");
    toggle(&mut open, StyleChange::Italic(true));
    type_in(&mut open, "g");
    toggle(&mut open, StyleChange::Italic(true));
    toggle(&mut open, StyleChange::Bold(true));
    assert_eq!(open.shown().style, CharStyle::default());
    type_in(&mut open, "h");
    type_in(&mut open, " ");
    assert_eq!(written(&open), "A **hi*g***h tide.");
}

#[test]
fn a_style_set_at_a_caret_is_forgotten_once_the_caret_moved() {
    let (_place, mut open) = open("A tide.\n");
    caret_at(&mut open, 0, 2);
    toggle(&mut open, StyleChange::Bold(true));
    press(&mut open, Key::Right);
    assert!(!open.shown().style.bold);
    press(&mut open, Key::Left);
    assert!(!open.shown().style.bold, "coming back does not set it again");
    type_in(&mut open, "x");
    assert_eq!(written(&open), "A xtide.");
    // Set, then taken back before anything is typed.
    toggle(&mut open, StyleChange::Bold(true));
    toggle(&mut open, StyleChange::Bold(true));
    type_in(&mut open, "y");
    assert_eq!(written(&open), "A xytide.");
}

#[test]
fn the_style_of_the_letters_around_goes_on_and_a_link_ends_with_its_last_letter() {
    let (_place, mut open) = open("A **big** tide, see [here](https://a.org).\n");
    caret_at(&mut open, 0, 5);
    type_in(&mut open, "g");
    // Before the first bold letter it is that of the plain one before.
    caret_at(&mut open, 0, 2);
    type_in(&mut open, "x");
    // In the link, then after it.
    caret_at(&mut open, 0, 20);
    type_in(&mut open, "e");
    caret_at(&mut open, 0, 23);
    type_in(&mut open, " now");
    assert_eq!(written(&open), "A x**bigg** tide, see [heere](https://a.org) now.");
}

#[test]
fn what_is_typed_over_a_selection_has_the_style_of_its_first_letter() {
    let (_place, mut open) = open("A **big** tide.\n");
    caret_at(&mut open, 0, 2);
    for _ in 0..6 {
        press_shift(&mut open, Key::Right);
    }
    type_in(&mut open, "l");
    type_in(&mut open, "ow");
    assert_eq!(written(&open), "A **low**de.");
}

#[test]
fn a_selection_bold_in_part_becomes_all_bold_or_all_plain_after_its_first_letter() {
    let (_place, mut open) = open("One **two**\n\n**Three** four\n");
    open.input(Input::SelectAll).expect("selected");
    toggle(&mut open, StyleChange::Bold(true));
    assert_eq!(written(&open), "**One two**\n\n**Three four**");
    toggle(&mut open, StyleChange::Bold(true));
    assert_eq!(written(&open), "One two\n\nThree four");
}
