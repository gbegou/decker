//! What a slide and its ready-made parts look like: the points of the shapes, where the
//! placeholders of a layout are, the title a slide has in the lists. Written from what changes to
//! the code no test noticed (mutation testing, December 2026).

use decker_doc::Align;
use decker_slides::{
    Container, ElementAttrs, ElementKind, Layout, Paragraph, Polygon, Presentation, Preset, Rect, Size, SlideAttrs,
    Step, TextBody, TextBox, Theme,
};

/// Whether two numbers are the same but for the last digits.
fn near(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-9
}

#[test]
fn the_ready_made_shapes_stand_straight_in_their_box() {
    let all = [
        (Polygon::Triangle, 3),
        (Polygon::Diamond, 4),
        (Polygon::Pentagon, 5),
        (Polygon::Hexagon, 6),
        (Polygon::Star, 10),
        (Polygon::Callout, 7),
        (Polygon::BlockArrow, 7),
    ];
    for (polygon, count) in all {
        let corners = polygon.corners();
        assert_eq!(corners.len(), count, "{polygon:?}");
        let inside = |value: f64| (-1e-9..=1.0 + 1e-9).contains(&value);
        assert!(corners.iter().all(|(x, y)| inside(*x) && inside(*y)), "{polygon:?}: {corners:?}");
    }
}

#[test]
fn a_pentagon_and_a_star_are_regular_with_a_point_at_the_top() {
    let far = |(x, y): (f64, f64)| (x - 0.5).hypot(y - 0.5);
    for (polygon, inner) in [(Polygon::Pentagon, 0.5), (Polygon::Star, 0.2)] {
        let corners = polygon.corners();
        assert!(near(corners[0].0, 0.5) && near(corners[0].1, 0.0), "{polygon:?}: {corners:?}");
        // The second corner is on the right: the outline rotates as a clock does.
        assert!(corners[1].0 > 0.5, "{polygon:?}: {corners:?}");
        for (rank, corner) in corners.iter().enumerate() {
            let expected = if polygon == Polygon::Star && rank % 2 == 1 { inner } else { 0.5 };
            assert!(near(far(*corner), expected), "{polygon:?}, corner {rank}: {corners:?}");
        }
        // Every side has the same length.
        let side = |rank: usize| {
            let (one, other) = (corners[rank], corners[(rank + 1) % corners.len()]);
            (one.0 - other.0).hypot(one.1 - other.1)
        };
        assert!((0..corners.len()).all(|rank| near(side(rank), side(0))), "{polygon:?}: {corners:?}");
    }
}

#[test]
fn the_placeholders_of_every_layout_are_on_the_slide_and_apart() {
    for size in [Size::default(), Size { width: 720.0, height: 540.0 }] {
        for preset in [Preset::Title, Preset::Content, Preset::Section, Preset::TwoContents, Preset::Comparison] {
            let layout = Layout::preset("One", preset, size);
            let rects: Vec<Rect> = layout.placeholders.iter().filter_map(|one| one.rect).collect();
            assert!(rects.len() >= 2, "{preset:?}");
            for (rank, rect) in rects.iter().enumerate() {
                let on = rect.x >= 0.0 && rect.y >= 0.0;
                let within = rect.x + rect.width <= size.width && rect.y + rect.height <= size.height;
                assert!(on && within, "{preset:?}: {rect:?}");
                // As large as text needs: a tenth of the slide across, a line high.
                assert!(rect.width > size.width / 10.0 && rect.height > 20.0, "{preset:?}: {rect:?}");
                for other in &rects[rank + 1..] {
                    let across = rect.x < other.x + other.width && other.x < rect.x + rect.width;
                    let down = rect.y < other.y + other.height && other.y < rect.y + rect.height;
                    assert!(!(across && down), "{preset:?}: {rect:?} on {other:?}");
                }
            }
        }
    }
}

#[test]
fn a_title_page_is_centred_and_its_title_stands_out() {
    let layout = Layout::preset("Title", Preset::Title, Size::default());
    let styles: Vec<_> = layout.placeholders.iter().map(|one| &one.style).collect();
    assert!(styles.iter().all(|style| style.align == Some(Align::Center)), "{styles:?}");
    assert_eq!((styles[0].bold, styles[1].bold), (Some(true), Some(false)));
    assert!(styles[0].size > styles[1].size && styles[1].size.is_some_and(|size| size >= 18.0), "{styles:?}");
}

#[test]
fn a_theme_edited_as_a_layout_keeps_its_name() {
    let layout = Theme::standard("Ocean", Size::default()).as_layout();
    assert_eq!((layout.name.as_str(), layout.theme.as_deref()), ("Ocean", Some("Ocean")));
}

#[test]
fn a_slide_is_listed_by_its_name_else_its_title_else_its_first_words() {
    let mut presentation = Presentation::new();
    let slide = presentation.push_slide(SlideAttrs::default());
    let mut add = |placeholder: Option<&str>, lines: &[&str]| {
        let paragraphs = lines.iter().map(|line| Paragraph::plain(line)).collect();
        let body = TextBody { paragraphs, ..TextBody::default() };
        let kind = TextBox { body, placeholder: placeholder.map(str::to_string), ..TextBox::default() };
        let attrs = ElementAttrs { rect: Rect::new(0.0, 0.0, 100.0, 50.0), ..ElementAttrs::default() };
        presentation.push_element(&Container::Slide(slide), attrs, ElementKind::Text(kind));
        presentation.slides()[0].title()
    };
    assert_eq!(add(None, &["", " ", "  Tides "]), "Tides", "the first line with something in it");
    assert_eq!(add(Some("body"), &["The moon"]), "Tides");
    assert_eq!(add(Some("title"), &["Why the sea rises"]), "Why the sea rises", "the title, wherever it is");
}

#[test]
fn what_appears_ends_seen_and_what_disappears_ends_unseen_after_a_short_fade() {
    let (seen, gone) = (Step::appear(2), Step::disappear(3));
    assert_eq!((seen.at, seen.changes.opacity), (2, Some(1.0)));
    assert_eq!((gone.at, gone.changes.opacity), (3, Some(0.0)));
    assert!(seen.duration > 0.0 && near(seen.duration, gone.duration));
}
