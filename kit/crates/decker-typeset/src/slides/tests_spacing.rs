//! Tests of the space around the lines of a text box, and of dashed lines.

use decker_slides::edit::Position;
use decker_slides::{
    Container, Dash, ElementAttrs, ElementKind, Paragraph, Placeholder, PlaceholderStyle, Presentation, Rect, Shape,
    ShapeKind, SlideAttrs, Stroke, TextBody, TextBox, Theme,
};
use decker_text::{Color, Inline, Text};

use super::tests::sound;
use super::{geometry, Options};

/// The rectangle of the box.
const RECT: Rect = Rect::new(100.0, 80.0, 400.0, 400.0);

/// The tops of some lines: each a paragraph and a letter of it.
type Lines<'a> = &'a [(usize, usize)];

/// How far some letters of a box are from the one before, on the way down.
fn steps(presentation: &mut Presentation, paragraphs: Vec<Paragraph>, lines: Lines) -> Vec<f64> {
    let layout = presentation.themes().first().map(|theme| theme.name.clone());
    let slide = presentation.push_slide(SlideAttrs { layout, ..SlideAttrs::default() });
    let text_box = TextBox {
        placeholder: Some("body".into()),
        body: TextBody { paragraphs, ..TextBody::default() },
        ..TextBox::default()
    };
    let attrs = ElementAttrs { rect: RECT, ..ElementAttrs::default() };
    let id = presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Text(text_box)).expect("pushed");
    let typeset = sound(presentation, &Options::default());
    let found = geometry(&typeset, slide);
    let element = found.element(id).expect("the box");
    let top =
        |&(rank, offset): &(usize, usize)| element.caret(&Position::paragraph(id, rank, offset)).expect("a letter").top;
    let tops: Vec<f64> = lines.iter().map(top).collect();
    tops.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

/// A text of two lines.
fn two_lines() -> Text {
    let run = |words| Inline::run(words, decker_text::CharStyle::default());
    Text::from_inlines(vec![run("one"), Inline::new(decker_text::InlineKind::LineBreak), run("two")])
}

#[test]
fn the_space_between_two_paragraphs_is_the_sum_of_what_both_say() {
    let one = |space_before, space_after| Paragraph { space_before, space_after, ..Paragraph::plain("x") };
    let step = |paragraphs| steps(&mut Presentation::new(), paragraphs, &[(0, 0), (1, 0)])[0];
    let tight = step(vec![one(None, Some(0.0)), one(None, None)]);
    let lines = steps(
        &mut Presentation::new(),
        vec![Paragraph { text: two_lines(), ..Paragraph::default() }],
        &[(0, 0), (0, 5)],
    )[0];
    assert!((tight - lines).abs() < 0.1, "no space is that of two lines: {tight} {lines}");
    let apart = step(vec![one(Some(50.0), Some(10.0)), one(Some(20.0), Some(50.0))]);
    assert!((apart - tight - 30.0).abs() < 0.1, "{apart} {tight}");
}

#[test]
fn the_lines_of_a_paragraph_are_as_far_apart_as_it_says() {
    let step = |line_spacing| {
        let paragraph = Paragraph { text: two_lines(), line_spacing, ..Paragraph::default() };
        steps(&mut Presentation::new(), vec![paragraph], &[(0, 0), (0, 5)])[0]
    };
    let usual = step(None);
    assert!((step(Some(1.0)) - usual).abs() < 0.1);
    assert!((step(Some(2.0)) - 2.0 * usual).abs() < 0.1, "{} {usual}", step(Some(2.0)));
}

#[test]
fn a_placeholder_gives_the_spaces_a_paragraph_does_not_say() {
    let mut presentation = Presentation::new();
    let style = PlaceholderStyle { space_after: Some(40.0), ..PlaceholderStyle::default() };
    let place = Placeholder { name: "body".into(), rect: Some(RECT), style, ..Placeholder::default() };
    presentation.push_theme(Theme { name: "Plain".into(), placeholders: vec![place], ..Theme::default() });
    let paragraphs = vec![
        Paragraph::plain("x"),
        Paragraph { space_after: Some(0.0), ..Paragraph::plain("x") },
        Paragraph::plain("x"),
    ];
    let found = steps(&mut presentation, paragraphs, &[(0, 0), (1, 0), (2, 0)]);
    assert!((found[0] - found[1] - 40.0).abs() < 0.1, "{found:?}");
}

/// How many bands of ink there are on the page, from top to bottom, and the smallest gap between two, in half points.
fn bands(typeset: &super::Typeset) -> (usize, usize) {
    let rows = typeset.compiled.inked_rows(0);
    let runs: Vec<&[bool]> = rows.chunk_by(|one, other| one == other).collect();
    let gaps = runs.iter().enumerate().filter(|(rank, run)| !run[0] && *rank > 0 && rank + 1 < runs.len());
    (runs.iter().filter(|run| run[0]).count(), gaps.map(|(_, run)| run.len()).min().unwrap_or(0))
}

#[test]
fn tall_formulas_do_not_touch_the_lines_around_them() {
    // The bars of a determinant are one band of ink from its top to its foot.
    let tall = || Paragraph {
        text: Text::from_inlines(vec![Inline::math("mat(delim: \"|\", 1; 2; 3)")]),
        ..Paragraph::default()
    };
    let mut presentation = Presentation::new();
    steps(&mut presentation, vec![tall(), tall(), Paragraph::plain("Text"), tall()], &[(0, 0), (1, 0)]);
    let (count, gap) = bands(&sound(&presentation, &Options::default()));
    assert_eq!(count, 4, "one band for each paragraph");
    assert!(gap >= 6, "at least 3 points between two: {gap} half points");
}

#[test]
fn a_line_is_dashed_as_it_says() {
    let page = |dash| {
        let mut presentation = Presentation::new();
        let slide = presentation.push_slide(SlideAttrs::default());
        let black = Color { red: 0, green: 0, blue: 0 };
        let stroke = Some(Stroke { dash, ..Stroke::new(black, 4.0) });
        let line = Shape { kind: ShapeKind::Line, stroke, ..Shape::default() };
        let attrs = ElementAttrs { rect: Rect::new(100.0, 100.0, 0.0, 280.0), ..ElementAttrs::default() };
        presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Shape(line));
        bands(&sound(&presentation, &Options::default())).0
    };
    assert_eq!(page(Dash::Solid), 1);
    // A dash of four widths and a gap of three: 28 points.
    assert_eq!(page(Dash::Dashed), 10);
    // A dot every two widths.
    assert_eq!(page(Dash::Dotted), 35);
    // 4 + 3 + 1 + 3 widths: 44 points, six times and a dash.
    assert_eq!(page(Dash::DashDotted), 13);
}

#[test]
fn a_tall_formula_stands_on_its_line() {
    // Two bars as high as each other above and below the axis: with a letter beside them, the ink ends where
    // the formula does, and a line of letters is within it, not under it.
    let rows = |text: Vec<Inline>| {
        let mut presentation = Presentation::new();
        let paragraph = Paragraph { text: Text::from_inlines(text), ..Paragraph::default() };
        steps(&mut presentation, vec![paragraph], &[(0, 0)]);
        let rows = sound(&presentation, &Options::default()).compiled.inked_rows(0);
        let first = rows.iter().position(|inked| *inked).expect("some ink");
        rows.iter().rposition(|inked| *inked).expect("some ink") - first
    };
    let formula = || Inline::math("mat(delim: \"|\", 1; 2; 3)");
    let words = Inline::run("ppp ", decker_text::CharStyle::default());
    assert_eq!(rows(vec![words, formula()]), rows(vec![formula()]));
}

/// The size of a text of some lines in a box that shrinks it, as a share of its own.
fn share_of(lines: usize) -> Option<f64> {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let paragraphs =
        vec![Paragraph { font: Some("Fira Sans".into()), size: Some(20.0), ..Paragraph::plain("tide") }; lines];
    let body = TextBody { paragraphs, shrink: true, ..TextBody::default() };
    let attrs = ElementAttrs { rect: RECT, ..ElementAttrs::default() };
    let kind = ElementKind::Text(TextBox { body, ..TextBox::default() });
    let id = presentation.push_element(&Container::Slide(slide), attrs, kind).expect("pushed");
    super::scales(&sound(&presentation, &Options::default())).get(&id).copied()
}

#[test]
fn a_text_too_long_takes_the_first_of_the_sizes_of_powerpoint_that_fits() {
    // The lines are 24 points apart, and the box holds 392.8 points.
    assert_eq!(share_of(14), None);
    assert_eq!(share_of(17), Some(0.925));
    // Lines closer by a fifth, and smaller by two steps.
    assert_eq!(share_of(26), Some(0.775));
    let least = share_of(120).expect("smaller");
    assert!(least < 0.25 && least > 0.1, "{least}");
}

#[test]
fn a_font_sets_its_lines_as_far_apart_as_it_wants() {
    let step = |font: Option<&str>| {
        let paragraph =
            Paragraph { text: two_lines(), font: font.map(String::from), size: Some(100.0), ..Paragraph::default() };
        steps(&mut Presentation::new(), vec![paragraph], &[(0, 0), (0, 5)])[0]
    };
    // What the files say: ascender, descender and gap, 935 + 265 + 0 thousandths for Fira Sans.
    assert!((step(Some("Fira Sans")) - 120.0).abs() < 0.1, "{}", step(Some("Fira Sans")));
    let serif = step(Some("Libertinus Serif"));
    assert!((serif - 120.0).abs() > 1.0, "{serif}");
    assert!((serif - step(None)).abs() < 0.1, "a text without a font is in the same one");
}
