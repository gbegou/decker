//! Random presentations, for the property tests of the file format and of the
//! operations.
//!
//! They are made to avoid the few cases the format documents as coming back different
//! (see `decker_slides::format`): texts have no spaces at their ends, rows of tables are
//! full, pictures have no label, names of themes and layouts are not repeated.
#![allow(dead_code)]

use decker_doc::{Align, Crop, Merge, Picture, Table};
use decker_layout::unread::Unread;
use decker_slides::{
    Arrowheads, CellFill, Changes, Container, Dash, Easing, Effect, ElementAttrs, ElementKind, Formula, Group, Layout,
    LevelStyle, Mask, Outline, Paragraph, PathNode, PictureBox, Placeholder, PlaceholderStyle, Play, Point,
    Presentation, Rect, References, Reveal, RevealBy, Settings, Shape, ShapeKind, Size, SlideAttrs, Step, Stroke,
    Style, TableBox, TextBody, TextBox, Theme, Transition, Trigger, TypstBox, VerticalAlign, Video, Visibility,
};
use decker_text::markdown::{self, Names};
use decker_text::{Blend, Color, Paint, Stop, Text, Way};
use proptest::prelude::*;

/// A text: read from random characters, many of them signs of Markdown, then kept only if
/// writing and reading give it back (the texts that are not are the business of
/// `decker-text`'s own tests).
pub fn text() -> impl Strategy<Value = Text> {
    // `prop_map` turns what a strategy makes into something else.
    "[ab .!?*_\\[\\](){}$|:#@`~^\\\\0-9-]{0,16}".prop_map(|source| {
        let names = Names::default();
        let text = markdown::read(source.trim(), &names);
        let on_lines = markdown::read(markdown::write(&text).trim(), &names);
        let on_one = markdown::read(markdown::write_on_one_line(&text).trim(), &names);
        if on_lines == text && on_one == text {
            text
        } else {
            Text::plain("plain")
        }
    })
}

/// One of a few given strings.
pub fn one_of(choices: &'static [&'static str]) -> impl Strategy<Value = String> {
    proptest::sample::select(choices).prop_map(str::to_string)
}

/// A number in quarters, as a length or a position.
pub fn number() -> impl Strategy<Value = f64> {
    (-40i32..4000).prop_map(|quarters| f64::from(quarters) / 4.0)
}

/// A color, or none.
pub fn color() -> impl Strategy<Value = Option<Color>> {
    proptest::option::of(any::<(u8, u8, u8)>().prop_map(|(red, green, blue)| Color { red, green, blue }))
}

/// A number in quarters, as a length: never negative.
pub fn length() -> impl Strategy<Value = f64> {
    (0i32..4000).prop_map(|quarters| f64::from(quarters) / 4.0)
}

/// A size of letters.
pub fn letters() -> impl Strategy<Value = f64> {
    (4i32..400).prop_map(|quarters| f64::from(quarters) / 4.0)
}

/// A rectangle.
pub fn rect() -> impl Strategy<Value = Rect> {
    (number(), number(), length(), length()).prop_map(|(x, y, width, height)| Rect { x, y, width, height })
}

/// A line, or none.
fn stroke() -> impl Strategy<Value = Option<Stroke>> {
    let dash = prop_oneof![Just(Dash::Solid), Just(Dash::Dashed), Just(Dash::Dotted), Just(Dash::DashDotted)];
    proptest::option::of((color(), length(), dash)).prop_map(|stroke| {
        let black = Color { red: 0, green: 0, blue: 0 };
        stroke.map(|(color, width, dash)| Stroke { color: color.unwrap_or(black).into(), width, dash })
    })
}

/// An alignment.
fn align() -> impl Strategy<Value = Align> {
    prop_oneof![Just(Align::Left), Just(Align::Center), Just(Align::Right)]
}

/// The text of a box.
pub fn body() -> impl Strategy<Value = TextBody> {
    let numbers = proptest::option::of(one_of(&["1.", "a)", "(i)"]));
    let start = proptest::option::of(1u32..30);
    let paragraph = (
        text(),
        proptest::option::of(align()),
        proptest::option::of(0u8..3),
        proptest::option::of(letters()),
        numbers,
        start,
        proptest::option::of(0u32..4),
    )
        .prop_map(|(text, align, bullet, size, numbers, start, click)| {
            let paragraph = Paragraph { text, align, bullet, size, ..Paragraph::default() };
            // A spacing goes with a size, whatever it is.
            let (space_before, line_spacing) = (size, size.map(|size| (size / 100.0).max(0.5)));
            Paragraph { numbers, start, click, space_before, space_after: space_before, line_spacing, ..paragraph }
        });
    let vertical = prop_oneof![Just(VerticalAlign::Top), Just(VerticalAlign::Middle), Just(VerticalAlign::Bottom)];
    let vertical = proptest::option::of(vertical);
    (proptest::collection::vec(paragraph, 0..3), vertical, any::<[bool; 3]>()).prop_map(
        |(paragraphs, align, [shrink, no_wrap, not_bold])| TextBody { paragraphs, align, shrink, no_wrap, not_bold },
    )
}

/// A table of up to three rows and columns.
fn table() -> impl Strategy<Value = TableBox> {
    (1usize..4, 1usize..4, text(), text(), any::<bool>(), stroke()).prop_map(
        |(rows, columns, cell, caption, merged, stroke)| {
            let mut table = Table::new(rows, columns);
            table.rows[0][0] = cell;
            table.caption = caption;
            table.columns[0].align = Align::Right;
            table.columns[0].width = Some(0.5);
            if merged && columns > 1 {
                table.merges.push(Merge { row: 0, column: 0, rows: 1, columns: 2 });
            }
            let fills = vec![CellFill { row: 0, column: 0, color: Color { red: 1, green: 2, blue: 3 }.into() }];
            TableBox { table, fills, stroke, size: Some(12.0), heights: Vec::new(), rtl: false }
        },
    )
}

/// A picture placed on a slide.
fn picture() -> impl Strategy<Value = PictureBox> {
    let mask = prop_oneof![
        Just(Mask::Rectangle),
        Just(Mask::Ellipse),
        Just(Mask::Rounded(0.25)),
        Just(Mask::Path(vec![PathNode::default()]))
    ];
    let crop = proptest::option::of(Just(Crop { left: 1.0, bottom: 2.5, right: 0.0, top: 3.0 }));
    (one_of(&["wave.png", "my fig (1).pdf", ""]), text(), mask, crop, any::<bool>()).prop_map(
        |(source, caption, mask, crop, flip)| PictureBox {
            picture: Picture {
                unread: None,
                source,
                caption,
                label: None,
                alt: "A wave".into(),
                crop,
                credit: decker_doc::CreditPlace::Hidden,
                width: None,
            },
            mask,
            flip_horizontal: flip,
            flip_vertical: !flip,
            plate: Some(flip),
            opacity: flip.then_some(0.35),
        },
    )
}

/// A shape.
fn shape() -> impl Strategy<Value = Shape> {
    let kind = prop_oneof![
        Just(ShapeKind::Rectangle),
        Just(ShapeKind::Ellipse),
        Just(ShapeKind::Line),
        Just(ShapeKind::Arrow),
        Just(ShapeKind::Path)
    ];
    let node = (number(), number(), proptest::option::of((number(), number()))).prop_map(|(x, y, handle)| PathNode {
        point: Point { x, y },
        before: handle.map(|(x, y)| Point { x, y }),
        after: None,
    });
    (kind, color(), stroke(), body(), any::<(bool, bool, bool)>(), proptest::collection::vec(node, 0..3)).prop_map(
        |(kind, fill, stroke, body, (flip, reverse, closed), path)| Shape {
            kind,
            fill: fill.map(Into::into),
            stroke,
            body,
            flip,
            reverse,
            path,
            closed,
            heads: if flip { Arrowheads::Both } else { Arrowheads::None },
            area: closed.then(|| Rect::new(0.25, 0.5, 0.5, 0.25)),
        },
    )
}

/// The content of an element that is not a group.
pub fn leaf() -> impl Strategy<Value = ElementKind> {
    prop_oneof![
        (proptest::option::of(one_of(&["title", "body2"])), body(), color(), stroke()).prop_map(
            |(placeholder, body, fill, stroke)| ElementKind::Text(TextBox {
                placeholder,
                body,
                fill: fill.map(Into::into),
                stroke
            })
        ),
        picture().prop_map(ElementKind::Picture),
        (one_of(&["clip.mp4", "a b.gif"]), any::<bool>()).prop_map(|(source, looping)| ElementKind::Video(Video {
            source,
            poster: looping.then(|| "poster.png".into()),
            play: if looping { Play::OnClick } else { Play::WhenShown },
            looping,
            duration: Some(2.5),
            sound: !looping,
        })),
        shape().prop_map(ElementKind::Shape),
        table().prop_map(ElementKind::Table),
        (one_of(&["E = m c^2", "", "\"q\" \\ x"]), proptest::option::of(letters()), color()).prop_map(
            |(source, size, color)| ElementKind::Formula(Formula {
                alt: source.clone(),
                source,
                size,
                color: color.map(Into::into)
            })
        ),
        one_of(&["#line()", "#let x = \"\"\"\n#x"]).prop_map(|source| ElementKind::Typst(TypstBox { source })),
        (any::<bool>(), color()).prop_map(|(subsections, highlight)| ElementKind::Outline(Outline {
            size: None,
            color: None,
            highlight: highlight.map(Into::into),
            subsections,
        })),
        proptest::option::of(letters()).prop_map(|size| ElementKind::References(References { size })),
    ]
}

/// Fields decker does not know, or none.
fn unread(some: bool) -> Unread {
    let fields = [("glow", "0.5"), ("\"door sign\"", "[1, 2]")];
    fields.into_iter().filter(|_| some).map(|(name, value)| (name.into(), value.into())).collect()
}

/// A build step.
fn step() -> impl Strategy<Value = Step> {
    (0u32..4, proptest::option::of(rect()), proptest::option::of(0.0..=1.0), color(), any::<bool>()).prop_map(
        |(at, rect, opacity, fill, after)| Step {
            at,
            changes: Changes { rect, rotation: None, opacity, fill: fill.map(Into::into), color: None },
            duration: 0.5,
            delay: 0.0,
            easing: if after { Easing::Linear } else { Easing::EaseInOut },
            trigger: if after { Trigger::After } else { Trigger::With },
            order: at,
            unread: unread(after),
        },
    )
}

/// What any element has.
pub fn attrs() -> impl Strategy<Value = ElementAttrs> {
    let language = proptest::option::of(one_of(&["fr", "en-GB", "zxx"]));
    let by = prop::sample::select(vec![RevealBy::Paragraphs, RevealBy::Rows, RevealBy::Columns, RevealBy::Steps(3)]);
    let reveal = proptest::option::of((by, 0u32..3).prop_map(|(by, from)| Reveal { by, from }));
    let flags = (any::<bool>(), any::<bool>(), reveal);
    (one_of(&["", "Logo", "a \"b\""]), rect(), number(), proptest::collection::vec(step(), 0..2), language, flags)
        .prop_map(|(name, rect, rotation, steps, language, (locked, hidden, reveal))| ElementAttrs {
            name,
            rect,
            rotation,
            steps,
            reveal,
            language,
            locked,
            hidden,
            unread: unread(locked),
        })
}

/// An element, given as what it has and what it is: a group holds others, to a depth of
/// three. Its id is given when it is put in a presentation.
pub fn element() -> impl Strategy<Value = (ElementAttrs, ElementKind)> {
    let leaf = (attrs(), leaf());
    // `prop_recursive` makes values that hold values of the same strategy: here groups of
    // elements, themselves maybe groups.
    leaf.prop_recursive(3, 12, 3, |inner| {
        (attrs(), proptest::collection::vec(inner, 1..3)).prop_map(|(attrs, children)| {
            // The ids are put right by `renumbered` at the end.
            let elements = children
                .into_iter()
                .map(|(attrs, kind)| decker_slides::Element { id: decker_slides::ElementId(0), attrs, kind })
                .collect();
            (attrs, ElementKind::Group(Group { elements }))
        })
    })
}

/// A theme of a name.
fn theme(name: &'static str) -> impl Strategy<Value = Theme> {
    (color(), proptest::option::of(letters()), proptest::option::of(rect())).prop_map(
        move |(background, size, rect)| {
            let level = LevelStyle { size, color: background.map(Paint::Fixed), mark: Some("–".into()) };
            let style = PlaceholderStyle {
                size,
                bold: Some(true),
                space_before: size,
                space_after: size,
                ..PlaceholderStyle::default()
            };
            let style = PlaceholderStyle { mark: Some("▪".into()), levels: vec![level], ..style };
            let behind = |from| {
                let middle = Paint::Fixed(from).seen_at(30);
                let end = Color { red: 9, green: 8, blue: 7 }.into();
                let stops = [Stop::of(Paint::Fixed(from), 0), Stop::of(middle, 20), Stop::of(end, 100)];
                Blend::new(&stops, Way::Around(50, -10)).map(Paint::Blend)
            };
            Theme {
                name: name.into(),
                style: Style {
                    font: Some("Lato".into()),
                    palette: background.into_iter().collect(),
                    ..Style::default()
                },
                background: background.and_then(behind),
                elements: Vec::new(),
                placeholders: vec![Placeholder {
                    name: "title".into(),
                    rect,
                    style,
                    prefix: "{{section}}".into(),
                    ..Placeholder::default()
                }],
                unread: unread(true),
            }
        },
    )
}

/// The four visibilities, to pick one by a number.
pub const VISIBILITIES: [Visibility; 4] =
    [Visibility::Everywhere, Visibility::TalkOnly, Visibility::HandoutOnly, Visibility::Draft];

/// The attributes of a slide.
fn slide_attrs() -> impl Strategy<Value = SlideAttrs> {
    let name = || proptest::option::of(one_of(&["Tides", "Waves"]));
    (one_of(&["", "intro"]), name(), name(), color(), any::<bool>(), 0..4usize).prop_map(
        |(slide_name, layout, section, background, fade, shown)| SlideAttrs {
            name: slide_name,
            layout,
            section,
            subsection: None,
            background: background.map(Into::into),
            transition: if fade { Transition { effect: Effect::Fade, duration: 0.5 } } else { Transition::default() },
            visibility: VISIBILITIES[shown],
            unread: unread(fade),
        },
    )
}

/// A slide: its attributes, its notes, its elements.
type SlideDraft = (SlideAttrs, Text, Vec<(ElementAttrs, ElementKind)>);

/// A presentation of up to four slides, with a theme and a layout, its ids given in the
/// order of the file.
pub fn presentation() -> impl Strategy<Value = Presentation> {
    let slide = (slide_attrs(), text(), proptest::collection::vec(element(), 0..4));
    let slides = proptest::collection::vec(slide, 0..4);
    (text(), theme("Ocean"), proptest::collection::vec(element(), 0..2), slides).prop_map(
        |(title, theme, layout_elements, slides): (Text, Theme, _, Vec<SlideDraft>)| {
            let mut presentation = Presentation::new();
            presentation.meta.title = title;
            presentation.settings =
                Settings { size: Size::default(), preamble: "#let a = 1".into(), ..Settings::default() };
            presentation.push_theme(theme);
            let layout = Layout { name: "Waves".into(), theme: Some("Ocean".into()), ..Layout::default() };
            presentation.push_layout(layout);
            for (attrs, kind) in layout_elements {
                presentation.push_element(&Container::Layout("Waves".into()), attrs, kind);
            }
            for (attrs, notes, elements) in slides {
                let id = presentation.push_slide(attrs);
                for (attrs, kind) in elements {
                    presentation.push_element(&Container::Slide(id), attrs, kind);
                }
                let notes = decker_slides::Operation::ReplaceNotes { slide: id, start: 0, end: 0, with: notes };
                presentation.apply(notes).expect("empty notes take any text");
            }
            presentation.renumbered()
        },
    )
}
