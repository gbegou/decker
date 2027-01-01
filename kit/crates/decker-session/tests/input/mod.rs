//! Keys and clicks on an open document: the rules of editing, without a window.

mod bank;
mod editions;
mod labels;
mod pasting;
mod review;
mod shapes;
mod style;
mod values;

use decker_doc::{BlockId, BlockKind, Part, Position};
use decker_session::{Input, Key, OpenDocument, Selection, TitlePart, DOCUMENT_FILE};
use decker_text::{StyleChange, Text};
use decker_typeset::Engine;

/// An open document with this text, typeset, and its folder (removed when dropped).
fn open(text: &str) -> (tempfile::TempDir, OpenDocument) {
    let place = tempfile::tempdir().expect("a folder to write in");
    std::fs::write(place.path().join(DOCUMENT_FILE), text).expect("the document is written");
    let (mut open, _) = OpenDocument::open(place.path(), "Ana").expect("the document opens");
    open.refresh(&Engine::new());
    (place, open)
}

/// The block at a rank.
fn block(open: &OpenDocument, rank: usize) -> BlockId {
    open.document().blocks()[rank].id
}

/// The words of the body of each block, `<kind>` for a block without one.
fn bodies(open: &OpenDocument) -> Vec<String> {
    let body = |block: &decker_doc::Block| match (&block.kind, block.kind.text(&Part::Body)) {
        (_, Some(text)) => text.to_plain(),
        (BlockKind::Equation(_), _) => "<equation>".to_string(),
        _ => "<block>".to_string(),
    };
    open.document().blocks().iter().map(body).collect()
}

/// Puts the caret at an offset of the body of the block at a rank.
fn caret_at(open: &mut OpenDocument, rank: usize, offset: usize) {
    let at = Position::body(block(open, rank), offset);
    open.input(Input::Select(Selection::caret(at))).expect("selected");
}

/// Presses a key, without Shift or the word key.
fn press(open: &mut OpenDocument, key: Key) -> bool {
    open.input(Input::Key { key, extend: false, word: false }).expect("the key is handled")
}

/// Presses a key with Shift.
fn press_shift(open: &mut OpenDocument, key: Key) {
    open.input(Input::Key { key, extend: true, word: false }).expect("the key is handled");
}

/// Types text.
fn type_in(open: &mut OpenDocument, text: &str) {
    assert!(open.input(Input::Type(text.to_string())).expect("typed"));
}

/// Where the caret is: the rank of its block and its offset.
fn caret(open: &OpenDocument) -> Option<(usize, usize)> {
    let focus = open.selection().focus()?;
    Some((open.document().index_of(focus.block)?, focus.offset))
}

#[test]
fn typing_and_erasing_at_the_caret() {
    let (_place, mut open) = open("Deep water.\n");
    caret_at(&mut open, 0, 4);
    type_in(&mut open, " cold");
    assert_eq!((bodies(&open)[0].as_str(), caret(&open)), ("Deep cold water.", Some((0, 9))));

    assert!(press(&mut open, Key::Backspace));
    assert_eq!(bodies(&open)[0], "Deep col water.");
    assert!(press(&mut open, Key::Delete));
    assert_eq!(bodies(&open)[0], "Deep colwater.");
    // With the word key, the rest of the word goes.
    open.input(Input::Key { key: Key::Backspace, extend: false, word: true }).expect("erased");
    assert_eq!((bodies(&open)[0].as_str(), caret(&open)), ("Deep water.", Some((0, 5))));
}

#[test]
fn enter_cuts_a_paragraph_and_backspace_at_its_start_joins_it_back() {
    let (_place, mut open) = open("Deep water.\n");
    caret_at(&mut open, 0, 4);
    assert!(press(&mut open, Key::Enter));
    assert_eq!((bodies(&open), caret(&open)), (vec!["Deep".to_string(), " water.".to_string()], Some((1, 0))));
    assert!(press(&mut open, Key::Backspace));
    assert_eq!((bodies(&open), caret(&open)), (vec!["Deep water.".to_string()], Some((0, 4))));
    // At the very start of the document there is nothing to join with.
    caret_at(&mut open, 0, 0);
    assert!(!press(&mut open, Key::Backspace));
}

#[test]
fn the_arrows_walk_from_a_paragraph_onto_an_equation_which_backspace_removes() {
    let (_place, mut open) = open("One.\n\n$$\nc = 1\n$$\n\nTwo.\n");
    caret_at(&mut open, 0, 3);
    press(&mut open, Key::Right);
    assert_eq!(caret(&open), Some((0, 4)));
    press(&mut open, Key::Right);
    assert_eq!(open.selection(), &Selection::Block(block(&open, 1)));
    press(&mut open, Key::Right);
    assert_eq!(caret(&open), Some((1 + 1, 0)));
    press(&mut open, Key::Left);
    assert!(press(&mut open, Key::Backspace));
    assert_eq!((bodies(&open), caret(&open)), (vec!["One.".to_string(), "Two.".to_string()], Some((0, 4))));
}

#[test]
fn typing_over_a_selection_replaces_it_and_undo_brings_it_back() {
    let (_place, mut open) = open("Deep water.\n");
    caret_at(&mut open, 0, 5);
    open.input(Input::Key { key: Key::Right, extend: true, word: true }).expect("selected");
    type_in(&mut open, "sea");
    assert_eq!(bodies(&open)[0], "Deep sea.");
    assert!(open.input(Input::Undo).expect("undone"));
    assert_eq!(bodies(&open)[0], "Deep water.");
    assert!(open.input(Input::Redo).expect("redone"));
    assert_eq!((bodies(&open)[0].as_str(), caret(&open)), ("Deep sea.", Some((0, 8))));
}

#[test]
fn a_selection_over_several_paragraphs_is_erased_and_they_are_joined() {
    let (_place, mut open) = open("One.\n\nTwo.\n\nThree.\n");
    caret_at(&mut open, 0, 2);
    for _ in 0..10 {
        press_shift(&mut open, Key::Right);
    }
    // From "One." after "On", over "Two.", into "Three." after "Th".
    assert_eq!(caret(&open), Some((2, 2)));
    assert_eq!(open.shown().boxes.len(), 3, "one box for each line of the selection");
    type_in(&mut open, "-");
    assert_eq!((bodies(&open), caret(&open)), (vec!["On-ree.".to_string()], Some((0, 3))));
}

#[test]
fn an_arrow_without_shift_leaves_a_selection_by_its_end() {
    let (_place, mut open) = open("Deep water.\n");
    caret_at(&mut open, 0, 2);
    press_shift(&mut open, Key::Right);
    press_shift(&mut open, Key::Right);
    press(&mut open, Key::Left);
    assert_eq!(caret(&open), Some((0, 2)));
    assert!(open.shown().boxes.is_empty());
}

#[test]
fn a_click_puts_the_caret_a_double_click_takes_the_word_and_a_drag_extends() {
    let (_place, mut open) = open("Deep water.\n\nCold.\n");
    // Where the "t" of "water" is drawn.
    let at = Position::body(block(&open, 0), 7);
    let spot = open.view().geometry().and_then(|geometry| geometry.caret(&at)).expect("it is on the page");
    let (x, y) = (spot.x + 0.5, f64::midpoint(spot.top, spot.bottom));

    open.input(Input::Click { page: 0, x, y, extend: false, count: 1 }).expect("clicked");
    assert_eq!(caret(&open), Some((0, 7)));
    let shown = open.shown();
    assert!(shown.caret.is_some_and(|caret| (caret.x - spot.x).abs() < 0.01) && shown.boxes.is_empty());

    open.input(Input::Click { page: 0, x, y, extend: false, count: 2 }).expect("clicked");
    let first = block(&open, 0);
    let word = |from: usize, to: usize| Selection::Text {
        anchor: Position::body(first, from),
        focus: Position::body(first, to),
    };
    assert_eq!(open.selection(), &word(5, 10));
    assert_eq!(open.shown().boxes.len(), 1);
    open.input(Input::Click { page: 0, x, y, extend: false, count: 3 }).expect("clicked");
    assert_eq!(open.selection(), &word(0, 11));

    // A click, then the mouse dragged down to the second paragraph.
    open.input(Input::Click { page: 0, x, y, extend: false, count: 1 }).expect("clicked");
    let below = open.view().geometry().and_then(|geometry| geometry.caret(&Position::body(block(&open, 1), 2)));
    let below = below.expect("it is on the page");
    open.input(Input::Drag { page: 0, x: below.x + 0.5, y: f64::midpoint(below.top, below.bottom) }).expect("dragged");
    assert_eq!(caret(&open), Some((1, 2)));
    assert_eq!(open.shown().boxes.len(), 2);
}

#[test]
fn a_click_on_an_equation_selects_it_as_a_whole() {
    let (_place, mut open) = open("One.\n\n$$\nc = sqrt(g h)\n$$\n\nTwo.\n");
    let formula = block(&open, 1);
    let spot = open.view().geometry().and_then(|geometry| geometry.block(formula)).expect("it is on the page").boxes[0];
    let (x, y) = (f64::midpoint(spot.left, spot.right), f64::midpoint(spot.top, spot.bottom));
    open.input(Input::Click { page: 0, x, y, extend: false, count: 1 }).expect("clicked");
    assert_eq!(open.selection(), &Selection::Block(formula));
    assert_eq!(open.shown().boxes, vec![spot]);
    // Enter on a selected block starts a paragraph after it.
    assert!(press(&mut open, Key::Enter));
    assert_eq!((bodies(&open).len(), caret(&open)), (4, Some((2, 0))));
}

#[test]
fn the_down_arrow_keeps_its_column_through_a_short_line() {
    let (_place, mut open) = open("A long paragraph of many words.\n\nShort.\n\nA long paragraph of many words.\n");
    caret_at(&mut open, 0, 20);
    press(&mut open, Key::Down);
    assert_eq!(caret(&open), Some((1, 6)), "the end of the short line");
    press(&mut open, Key::Down);
    assert_eq!(caret(&open), Some((2, 20)));
    press(&mut open, Key::Up);
    press(&mut open, Key::Up);
    assert_eq!(caret(&open), Some((0, 20)));
    // Home and End go to the ends of the line.
    press(&mut open, Key::LineEnd);
    assert_eq!(caret(&open), Some((0, 31)));
    press(&mut open, Key::LineStart);
    assert_eq!(caret(&open), Some((0, 0)));
}

#[test]
fn tab_goes_from_cell_to_cell_in_a_table_and_deeper_in_a_list() {
    let (_place, mut open) = open("| a | b |\n|---|---|\n| c | d |\n\n- one\n- two\n");
    let table = block(&open, 0);
    let cell = |row, column| Part::Cell { row, column };
    open.input(Input::Select(Selection::caret(Position { block: table, part: cell(0, 1), offset: 0 })))
        .expect("selected");
    assert!(!press(&mut open, Key::Tab));
    let whole = Selection::Text {
        anchor: Position { block: table, part: cell(1, 0), offset: 0 },
        focus: Position { block: table, part: cell(1, 0), offset: 1 },
    };
    assert_eq!(open.selection(), &whole, "the next cell, selected");
    // From the last cell, a new row; Shift+Tab goes back, from the caption too.
    press(&mut open, Key::Tab);
    assert!(press(&mut open, Key::Tab));
    let caret_in = |part, offset| Selection::caret(Position { block: table, part, offset });
    assert_eq!(open.selection(), &caret_in(cell(2, 0), 0));
    open.input(Input::Select(caret_in(Part::Caption, 0))).expect("selected");
    open.input(Input::Key { key: Key::Tab, extend: true, word: false }).expect("back");
    assert_eq!(open.selection(), &caret_in(cell(2, 1), 0));
    open.input(Input::Undo).expect("the row goes");

    caret_at(&mut open, 2, 1);
    assert!(press(&mut open, Key::Tab));
    let level = |open: &OpenDocument| match &open.document().blocks()[2].kind {
        BlockKind::ListItem(item) => item.level,
        _ => 99,
    };
    assert_eq!((level(&open), caret(&open)), (1, Some((2, 1))));
    open.input(Input::Key { key: Key::Tab, extend: true, word: false }).expect("back");
    assert_eq!(level(&open), 0);
}

#[test]
fn the_arrows_reach_a_caption_with_nothing_in_it_and_leave_the_table() {
    let (_place, mut open) = open("Before.\n\n| a | b |\n|---|---|\n| c | d |\n\nText.\n");
    let table = block(&open, 1);
    let caret_in = |part| Selection::caret(Position { block: table, part, offset: 0 });
    let cell = |row| Part::Cell { row, column: 1 };
    // Down from the last row: the text after the table.
    open.input(Input::Select(caret_in(cell(1)))).expect("selected");
    press(&mut open, Key::Down);
    assert_eq!(caret(&open).map(|(rank, _)| rank), Some(2));
    // Up from the first row: the caption, above the table though it shows nothing on the page yet;
    // from there, the text before, or the first row again.
    open.input(Input::Select(caret_in(cell(0)))).expect("selected");
    press(&mut open, Key::Up);
    assert_eq!(open.selection(), &caret_in(Part::Caption));
    press(&mut open, Key::Down);
    assert!(matches!(open.selection().focus(), Some(at) if at.part == cell(0)), "{:?}", open.selection());
    press(&mut open, Key::Up);
    press(&mut open, Key::Up);
    assert_eq!(caret(&open).map(|(rank, _)| rank), Some(0));
}

#[test]
fn the_arrows_reach_the_caption_under_a_table_when_the_layout_puts_it_there() {
    let layout = "+++\n[layout.captions.kinds.table]\nposition = \"below\"\n+++\n\n";
    let (_place, mut open) = open(&format!("{layout}Before.\n\n| a | b |\n|---|---|\n| c | d |\n\nText.\n"));
    let table = block(&open, 1);
    let caret_in = |part| Selection::caret(Position { block: table, part, offset: 0 });
    let cell = |row| Part::Cell { row, column: 0 };
    open.input(Input::Select(caret_in(cell(0)))).expect("selected");
    let place = open.shown().caption_place.expect("a place for the caption");
    assert!(open.shown().cells.iter().all(|cell| cell.place.bottom <= place.caret.top + 0.5), "under the cells");
    press(&mut open, Key::Down);
    press(&mut open, Key::Down);
    assert_eq!(open.selection(), &caret_in(Part::Caption));
    assert_eq!(open.shown().caption_place, None, "the caret is there");
    press(&mut open, Key::Up);
    assert_eq!(open.selection(), &caret_in(cell(1)));
    press(&mut open, Key::Down);
    press(&mut open, Key::Down);
    assert_eq!(caret(&open).map(|(rank, _)| rank), Some(2));
    // Up from the first row leaves the table.
    open.input(Input::Select(caret_in(cell(0)))).expect("selected");
    press(&mut open, Key::Up);
    assert_eq!(caret(&open).map(|(rank, _)| rank), Some(0));
}

#[test]
fn down_from_a_table_at_the_end_of_the_document_makes_a_paragraph_after_it() {
    let (_place, mut open) = open("| a | b |\n|---|---|\n| c | d |\n");
    let last = Position { block: block(&open, 0), part: Part::Cell { row: 1, column: 1 }, offset: 1 };
    open.input(Input::Select(Selection::caret(last.clone()))).expect("selected");
    assert!(press(&mut open, Key::Down));
    assert_eq!((open.document().blocks().len(), caret(&open)), (2, Some((1, 0))));
    // Pressed once more, there is a place to be: nothing is added.
    open.refresh(&Engine::new());
    assert!(!press(&mut open, Key::Down));
    open.input(Input::Undo).expect("undone");
    assert_eq!(open.document().blocks().len(), 1);
}

#[test]
fn up_from_a_figure_at_the_start_of_the_document_makes_a_paragraph_before_it() {
    for text in ["![A tank.](t.png)\n\nText.\n", "$$ x $$\n\nText.\n"] {
        let (_place, mut open) = open(text);
        press(&mut open, Key::DocumentStart);
        if caret(&open).is_none() {
            // An equation has no text: it is selected whole.
            open.input(Input::Select(Selection::Block(block(&open, 0)))).expect("selected");
        }
        assert!(press(&mut open, Key::Up), "{text}");
        assert_eq!((open.document().blocks().len(), caret(&open)), (3, Some((0, 0))), "{text}");
        open.refresh(&Engine::new());
        assert!(!press(&mut open, Key::Up), "once is enough");
    }
}

#[test]
fn the_caret_goes_to_the_start_with_the_first_pages_unless_it_is_somewhere() {
    let (_place, mut open) = open("One.\n\nTwo.\n");
    open.input(Input::Begin).expect("begun");
    assert_eq!(caret(&open), Some((0, 0)));
    // Typed before the pages were there: the caret stays after the words.
    caret_at(&mut open, 1, 4);
    open.input(Input::Begin).expect("begun");
    assert_eq!(caret(&open), Some((1, 4)));
}

/// Clicks once at a point of the first page.
fn click(open: &mut OpenDocument, x: f64, y: f64) {
    open.input(Input::Click { page: 0, x, y, extend: false, count: 1 }).expect("clicked");
}

#[test]
fn a_click_on_the_title_block_names_its_field_and_leaves_the_caret_where_it_was() {
    let head = "+++\ntitle = \"On tides\"\nabstract = \"A summary.\"\nkeywords = [\"sea\"]\n\n[[authors]]\nname = \"Ana\"\n+++\n\n";
    let (_place, mut open) = open(&format!("{head}Text.\n"));
    caret_at(&mut open, 0, 3);
    let spot = |open: &OpenDocument, block, part| {
        let geometry = open.view().geometry().expect("typeset");
        let text = geometry.texts().iter().find(|text| text.block == block && text.part == part).expect("on the page");
        text.spots.iter().flatten().next().copied().expect("drawn")
    };
    let title = spot(&open, decker_typeset::TITLE_BLOCK, Part::Body);
    let summary = spot(&open, decker_typeset::TITLE_BLOCK, Part::Caption);
    let text = spot(&open, block(&open, 0), Part::Body);
    // The authors are printed between the title and the abstract, the keywords under it.
    let clicks = [
        (f64::midpoint(title.top, title.bottom), TitlePart::Title),
        (f64::midpoint(title.bottom, summary.top), TitlePart::Authors),
        (f64::midpoint(summary.top, summary.bottom), TitlePart::Summary),
        (f64::midpoint(summary.bottom, text.top), TitlePart::Keywords),
    ];
    for (y, part) in clicks {
        click(&mut open, title.left + 1.0, y);
        assert_eq!((open.shown().title_part, caret(&open)), (Some(part), Some((0, 3))));
    }
    // A click in the text puts the caret there, and is not about the title block any more.
    click(&mut open, text.left, text.top + 1.0);
    assert_eq!((open.shown().title_part, caret(&open)), (None, Some((0, 0))));
}

#[test]
fn enter_goes_where_one_writes_next() {
    let (_place, mut open) = open("| a | b |\n|---|---|\n| c | d |\n\nText.\n");
    let table = block(&open, 0);
    let cell = |row| Part::Cell { row, column: 1 };
    let caret_in = |part, offset| Selection::caret(Position { block: table, part, offset });
    // The cell below, whole; from the last row, a paragraph after the table.
    open.input(Input::Select(caret_in(cell(0), 1))).expect("selected");
    assert!(!press(&mut open, Key::Enter));
    let below = |offset| Position { block: table, part: cell(1), offset };
    assert_eq!(open.selection(), &Selection::Text { anchor: below(0), focus: below(1) });
    assert!(press(&mut open, Key::Enter));
    assert_eq!((open.document().blocks().len(), caret(&open)), (3, Some((1, 0))));

    // A figure is put with the caret in its caption (a lone picture has no other); Enter ends it.
    let picture = decker_doc::Picture { source: "tank.svg".into(), ..decker_doc::Picture::default() };
    let figure = decker_doc::Figure { pictures: vec![picture], ..decker_doc::Figure::default() };
    open.input(Input::PutBlock(Box::new(BlockKind::Figure(figure)))).expect("put");
    open.input(Input::Type("The tank.".into())).expect("typed");
    let BlockKind::Figure(figure) = &open.document().blocks()[1].kind else { panic!("a figure") };
    assert_eq!(figure.caption.to_plain(), "The tank.");
    assert!(press(&mut open, Key::Enter));
    assert_eq!(caret(&open), Some((2, 0)));

    // A note: Enter goes back to the text, after the mark.
    caret_at(&mut open, 3, 5);
    open.input(Input::PutNote).expect("put");
    open.input(Input::Type("See there.".into())).expect("typed");
    assert!(!press(&mut open, Key::Enter));
    assert_eq!(caret(&open), Some((3, 6)));
}

#[test]
fn everything_is_selected_and_made_bold_in_one_go() {
    let (_place, mut open) = open("One.\n\nTwo.\n");
    caret_at(&mut open, 0, 1);
    open.input(Input::SelectAll).expect("selected");
    let change = StyleChange::Bold(true);
    assert!(open.input(Input::Style(change)).expect("styled"));
    let bold = |rank: usize| {
        let text: &Text = open.document().text(block(&open, rank), &Part::Body).expect("a body");
        text.style_at(1).bold
    };
    assert!(bold(0) && bold(1));
    assert_eq!(caret(&open), Some((1, 4)), "the selection stays");
}

#[test]
fn everything_goes_to_the_last_text_before_a_list_decker_writes() {
    let (_place, mut open) = open("::: {.contents}\n:::\n\nOne.\n\n![A](a.png)\n\nTwo.\n\n::: {.symbols}\n:::\n");
    caret_at(&mut open, 1, 1);
    open.input(Input::SelectAll).expect("selected");
    assert_eq!(caret(&open), Some((3, 4)));
    assert!(press(&mut open, Key::Delete));
    let texts: Vec<_> = open.document().blocks().iter().filter_map(|block| block.kind.text(&Part::Body)).collect();
    assert_eq!(texts.iter().map(|text| text.to_plain()).collect::<Vec<_>>(), [""]);
    assert_eq!(open.document().blocks().len(), 3, "the two lists stay, with an empty paragraph");
}

#[test]
fn a_link_is_changed_and_removed_from_a_bare_caret_inside_it() {
    let (_place, mut open) = open("See [the site](https://a.org) now.\n");
    let link = |open: &OpenDocument, offset: usize| {
        let text: &Text = open.document().text(block(open, 0), &Part::Body).expect("a body");
        text.style_at(offset).link
    };
    caret_at(&mut open, 0, 6);
    assert!(open.input(Input::Style(StyleChange::Link(Some("https://b.org".to_string())))).expect("changed"));
    // The whole link changed, and only the link.
    assert_eq!((link(&open, 5).as_deref(), link(&open, 12).as_deref()), (Some("https://b.org"), Some("https://b.org")));
    assert_eq!(link(&open, 13), None);
    assert!(open.input(Input::Style(StyleChange::Link(None))).expect("removed"));
    assert_eq!(link(&open, 6), None);
    // Out of a link, nothing changes in the text.
    assert!(!open.input(Input::Style(StyleChange::Link(Some("x".to_string())))).expect("handled"));
}

#[test]
fn the_style_at_the_selection_is_shown() {
    let (_place, mut open) = open("Plain **bold** plain.\n");
    // A bare caret takes the style of the character before it.
    caret_at(&mut open, 0, 3);
    assert!(!open.shown().style.bold);
    caret_at(&mut open, 0, 8);
    assert!(open.shown().style.bold);
    // A selection shows the style of its first character: here the "b" of "bold",
    // though the character before it is plain.
    caret_at(&mut open, 0, 6);
    press_shift(&mut open, Key::Right);
    assert!(open.shown().style.bold);
}

#[test]
fn the_shape_of_the_block_of_the_caret_is_shown() {
    use decker_doc::edit::Shape;
    let (_place, mut open) = open("## Method\n\nWords.\n\n- An item\n\n$$ x $$\n");
    assert_eq!(open.shown().shape, None, "nothing is selected yet");
    caret_at(&mut open, 0, 0);
    assert_eq!(open.shown().shape, Some(Shape::Heading(2)));
    caret_at(&mut open, 1, 0);
    assert_eq!(open.shown().shape, Some(Shape::Paragraph));
    caret_at(&mut open, 2, 0);
    assert_eq!(open.shown().shape, Some(Shape::Item { ordered: false }));
    // An equation is selected as a whole: it has no shape to change.
    let equation = block(&open, 3);
    open.input(Input::Select(Selection::Block(equation))).expect("selected");
    assert_eq!(open.shown().shape, None);
}

#[test]
fn the_selected_blocks_take_another_shape_and_keep_their_text() {
    use decker_doc::edit::Shape;
    let (_place, mut open) = open("One.\n\n$$ x $$\n\nTwo.\n\nThree.\n");
    // From the first paragraph to the third block that has text, over the equation.
    caret_at(&mut open, 0, 1);
    let to = Position::body(block(&open, 2), 2);
    let from = Position::body(block(&open, 0), 1);
    open.input(Input::Select(Selection::Text { anchor: from, focus: to })).expect("selected");
    assert!(open.input(Input::Shape(Shape::Item { ordered: true })).expect("reshaped"));

    let kinds: Vec<_> = open.document().blocks().iter().map(|block| Shape::of(&block.kind)).collect();
    let item = Some(Shape::Item { ordered: true });
    assert_eq!(kinds, [item.clone(), None, item, Some(Shape::Paragraph)]);
    assert_eq!(bodies(&open), ["One.", "<equation>", "Two.", "Three."]);
    // The same shape again changes nothing.
    assert!(!open.input(Input::Shape(Shape::Item { ordered: true })).expect("nothing to do"));
}

#[test]
fn a_formula_is_put_at_the_caret_selected_by_a_double_click_and_edited_in_place() {
    use decker_text::{Inline, InlineKind, Math};
    let (_place, mut open) = open("Energy is  here.\n");
    caret_at(&mut open, 0, 10);
    let formula = Text::from_inlines(vec![Inline::math("E")]);
    assert!(open.input(Input::Put(formula)).expect("put"));
    assert_eq!(open.source().expect("source"), "Energy is $E$ here.\n");
    assert_eq!(open.shown().atom, None, "the caret is after the formula, which is not selected");

    // Selected (here with Shift and the arrow; a double click does the same), the
    // formula is what a window shows a panel for.
    press_shift(&mut open, Key::Left);
    let math = |source: &str| InlineKind::Math(Math { source: source.to_string() });
    assert_eq!(open.shown().atom, Some(math("E")));

    // Its panel changes it, twice: it stays selected.
    assert!(open.input(Input::SetAtom(Box::new(math("E = m")))).expect("set"));
    assert!(open.input(Input::SetAtom(Box::new(math("E = m c^2")))).expect("set"));
    assert_eq!(open.source().expect("source"), "Energy is $E = m c^2$ here.\n");
    assert_eq!(open.shown().atom, Some(math("E = m c^2")));
    // The same content again is no change.
    assert!(!open.input(Input::SetAtom(Box::new(math("E = m c^2")))).expect("nothing"));
}

#[test]
fn a_block_is_put_after_the_caret_and_an_empty_paragraph_becomes_it() {
    use decker_doc::Equation;
    let equation = |source: &str| {
        Box::new(BlockKind::Equation(Equation { source: source.into(), numbered: true, ..Equation::default() }))
    };
    let (_place, mut open) = open("One.\n\nTwo.\n");
    caret_at(&mut open, 0, 2);
    assert!(open.input(Input::PutBlock(equation("a = b"))).expect("put"));
    assert_eq!(bodies(&open), ["One.", "<equation>", "Two."]);
    // The equation has no text for a caret: it is selected as a whole.
    assert_eq!(open.selection(), &Selection::Block(block(&open, 1)));

    // Enter after the last paragraph makes an empty one, which the next block takes.
    caret_at(&mut open, 2, 4);
    press(&mut open, Key::Enter);
    assert_eq!(open.document().blocks().len(), 4);
    assert!(open.input(Input::PutBlock(equation("c = d"))).expect("put"));
    assert_eq!(bodies(&open), ["One.", "<equation>", "Two.", "<equation>"]);
    assert_eq!(open.selection(), &Selection::Block(block(&open, 3)));
}

#[test]
fn a_figure_of_a_picture_that_has_a_caption_starts_with_it() {
    let head = "+++\n[[pictures]]\nfile = \"tank.svg\"\ncaption = \"The *tank*.\"\n+++\n\n";
    let (_place, mut open) = open(&format!("{head}One.\n"));
    for (source, caption) in [("wave.svg", ""), ("tank.svg", "The tank.")] {
        caret_at(&mut open, 0, 4);
        let picture = decker_doc::Picture { source: source.into(), ..decker_doc::Picture::default() };
        let figure = decker_doc::Figure { pictures: vec![picture], ..decker_doc::Figure::default() };
        open.input(Input::PutBlock(Box::new(BlockKind::Figure(figure)))).expect("put");
        let BlockKind::Figure(figure) = &open.document().blocks()[1].kind else { panic!("a figure") };
        assert_eq!(figure.caption.to_plain(), caption);
    }
}

#[test]
fn at_the_start_of_a_heading_a_block_is_put_before_it() {
    let contents = || Input::PutBlock(Box::new(BlockKind::Listing(decker_doc::Listing::Contents)));
    let (_place, mut open) = open("# One\n\nText.\n");
    caret_at(&mut open, 0, 0);
    assert!(open.input(contents()).expect("put"));
    let is_contents = |open: &OpenDocument, rank: usize| {
        matches!(open.document().blocks()[rank].kind, BlockKind::Listing(decker_doc::Listing::Contents))
    };
    assert!(is_contents(&open, 0));
    // At the start of the paragraph, between the heading and it; inside its words, after it.
    caret_at(&mut open, 2, 0);
    assert!(open.input(contents()).expect("put"));
    assert!(is_contents(&open, 2));
    caret_at(&mut open, 3, 2);
    assert!(open.input(contents()).expect("put"));
    assert!(is_contents(&open, 4));
}

#[test]
fn an_offer_of_the_completion_replaces_what_was_typed_after_the_at_sign() {
    use decker_science::Candidate;
    use decker_session::{Offer, Offered};
    let offer = |kind, name: &str| {
        let candidate = Candidate { insert: name.to_string(), label: name.to_string(), detail: String::new() };
        Offer { kind, candidate, summary: String::new() }
    };
    let (_place, mut open) = open("See  and .\n\n$$ x $$ {#eq:one}\n");
    // "@eq" was typed after "See ", then the label was chosen.
    caret_at(&mut open, 0, 4);
    type_in(&mut open, "@eq");
    assert!(open.input(Input::Complete { back: 3, offer: offer(Offered::Label, "eq:one") }).expect("completed"));
    // The caret is after the reference: typing goes on from there.
    type_in(&mut open, " first");
    // An entry, before the full stop: the text is "See ", the reference (one place),
    // " first", " and ", then the stop.
    caret_at(&mut open, 0, 16);
    type_in(&mut open, "@kn");
    assert!(open.input(Input::Complete { back: 3, offer: offer(Offered::Entry, "knuth1984") }).expect("completed"));
    assert_eq!(open.source().expect("source"), "See @eq:one first and [@knuth1984].\n\n$$ x $$ {#eq:one}\n");
}

#[test]
fn an_entry_chosen_after_the_at_sign_is_cited_even_when_its_key_looks_like_a_label() {
    use decker_session::Offered;
    let (_place, mut open) = open("As  says.\n");
    std::fs::write(open.folder().path().join("refs.bib"), "@book{eq:0, title = {Tides}}\n").expect("written");
    open.set_source("+++\nbibliography = [\"refs.bib\"]\n+++\n\nAs  says.\n").expect("read");
    caret_at(&mut open, 0, 3);
    type_in(&mut open, "@eq:0");
    // What the window does: it takes the offer from the list, and sends it back.
    let offers = open.names().after_at("eq:0", 5);
    let entry = offers.into_iter().find(|offer| offer.kind == Offered::Entry).expect("the entry is offered");
    assert!(open.input(Input::Complete { back: 5, offer: entry }).expect("completed"));
    let source = open.source().expect("source");
    assert!(source.contains("As [[@eq:0]]{.cite} says."), "{source}");
    // It is still that citation once the file is read again.
    open.set_source(&source).expect("read");
    assert_eq!(open.source().expect("source"), source);
}

#[test]
fn words_typed_before_any_click_go_to_the_start_of_the_document() {
    let (_place, mut fresh) = open("One.\n");
    type_in(&mut fresh, "Hello ");
    assert_eq!(bodies(&fresh), ["Hello One."]);
    // A new document, with nothing in it yet.
    let (_place, mut empty) = open("");
    type_in(&mut empty, "Hello");
    assert_eq!(bodies(&empty), ["Hello"]);
}

#[test]
fn a_document_just_created_is_typed_in() {
    let place = tempfile::tempdir().expect("a folder to write in");
    let path = place.path().join("Essay");
    decker_session::Folder::create(&path, "Essay").expect("created");
    let (mut new, _) = OpenDocument::open(&path, "Ana").expect("the document opens");
    new.refresh(&Engine::new());
    // What the window sends when it shows the document: the caret must have a place.
    press(&mut new, Key::DocumentStart);
    assert!(new.shown().caret.is_some(), "a caret shows: {:?}", new.selection());
    type_in(&mut new, "Hello");
    assert_eq!(bodies(&new), ["Hello"]);
}

#[test]
fn a_selection_whose_block_is_gone_is_dropped() {
    let (_place, mut open) = open("One.\n");
    caret_at(&mut open, 0, 4);
    press(&mut open, Key::Enter);
    type_in(&mut open, "Two.");
    // Undoing the typing and the new paragraph takes away the block the caret was in.
    open.input(Input::Undo).expect("undone");
    open.input(Input::Undo).expect("undone");
    assert_eq!(bodies(&open), ["One."]);
    assert!(caret(&open).is_some_and(|(rank, _)| rank == 0) || open.selection() == &Selection::Nothing);
    press(&mut open, Key::Right);
}

#[test]
fn a_note_is_put_at_the_caret_and_typed_in_at_once() {
    let (_place, mut open) = open("Deep water.\n");
    caret_at(&mut open, 0, 4);
    assert!(open.input(Input::PutNote).expect("the note is put"));
    type_in(&mut open, "How deep?");
    assert_eq!(open.source().expect("written"), "Deep^[How deep?] water.\n");

    // The caret is in the note, and the page shows it there (at the foot of the page).
    let focus = open.selection().focus().cloned().expect("a caret");
    assert_eq!((focus.part, focus.offset), (Part::Note { of: Box::new(Part::Body), at: 4 }, 9));
    open.refresh(&Engine::new());
    assert!(open.shown().caret.is_some(), "the caret is drawn in the note");

    // A note is not put inside a note.
    assert!(!open.input(Input::PutNote).expect("handled"));
}

#[test]
fn the_selection_and_the_section_are_counted() {
    let (_place, mut open) = open("# One\n\nAlpha beta gamma.\n\n## Sub\n\nDelta epsilon.\n\n# Two\n\nZeta.\n");
    let (first, second) = (block(&open, 1), block(&open, 3));
    // "Alpha beta gamma." is the first paragraph, "Delta epsilon." the one under "Sub".
    // A caret in the first paragraph: no selection, the section holds its subsection.
    open.input(Input::Select(Selection::caret(Position::body(first, 0)))).expect("selected");
    let shown = open.shown();
    assert_eq!(shown.selected, None);
    assert_eq!(shown.section.map(|counts| counts.words), Some(1 + 3 + 1 + 2));
    // Two words selected.
    let selection = Selection::Text { anchor: Position::body(first, 0), focus: Position::body(first, 10) };
    open.input(Input::Select(selection)).expect("selected");
    assert_eq!(open.shown().selected.map(|counts| counts.words), Some(2));
    // The caret in the subsection: the section is the subsection alone.
    open.input(Input::Select(Selection::caret(Position::body(second, 0)))).expect("selected");
    assert_eq!(open.shown().section.map(|counts| counts.words), Some(1 + 2));
}

#[test]
fn words_typed_with_a_block_selected_go_after_it() {
    use decker_doc::Equation;
    let equation =
        Box::new(BlockKind::Equation(Equation { source: "a = b".into(), numbered: true, ..Equation::default() }));
    let (_place, mut open) = open("One.\n");
    caret_at(&mut open, 0, 4);
    open.input(Input::PutBlock(equation)).expect("put");
    type_in(&mut open, "Then two.");
    assert_eq!(bodies(&open), ["One.", "<equation>", "Then two."]);
    open.input(Input::Undo).expect("undone");
    assert_eq!(bodies(&open), ["One.", "<equation>"], "the paragraph and its words are one step");
}

#[test]
fn escape_leaves_a_note_and_selects_the_block_of_a_caption() {
    let (_place, mut open) = open("Waves.\n\n![Tank](t.png)\n");
    caret_at(&mut open, 0, 5);
    open.input(Input::PutNote).expect("a note");
    type_in(&mut open, "Long ones");
    press(&mut open, Key::Escape);
    type_in(&mut open, " rise");
    assert!(open.source().expect("source").contains("^[Long ones] rise."), "{}", open.source().expect("source"));
    let figure = block(&open, 1);
    let caption = Position { block: figure, part: Part::Caption, offset: 4 };
    open.input(Input::Select(Selection::caret(caption))).expect("selected");
    press(&mut open, Key::Escape);
    assert_eq!(open.selection(), &Selection::Block(figure));
}

#[test]
fn undoing_and_redoing_a_style_give_the_selected_words_back() {
    let (_place, mut open) = open("One two.\n\nThree four.\n");
    let (first, second) = (block(&open, 0), block(&open, 1));
    let words = Selection::Text { anchor: Position::body(first, 4), focus: Position::body(second, 5) };
    open.input(Input::Select(words.clone())).expect("selected");
    open.input(Input::Style(StyleChange::Bold(true))).expect("styled");
    caret_at(&mut open, 1, 9);
    // One press of the button, over two paragraphs, is one step.
    open.input(Input::Undo).expect("undone");
    assert_eq!(open.selection(), &words);
    assert!(open.undo_name().is_none());
    open.input(Input::Redo).expect("done again");
    assert_eq!(caret(&open), Some((1, 9)), "redoing selects what was selected when it was undone");
}

#[test]
fn undoing_what_was_typed_over_a_selection_selects_the_words_again() {
    let (_place, mut open) = open("One two.\n");
    let at = |offset| Position::body(block(&open, 0), offset);
    // Selected backwards: the end that moves is before the other.
    let words = Selection::Text { anchor: at(7), focus: at(4) };
    open.input(Input::Select(words.clone())).expect("selected");
    type_in(&mut open, "2");
    assert_eq!(bodies(&open), ["One 2."]);
    open.input(Input::Undo).expect("undone");
    assert_eq!((bodies(&open), open.selection()), (vec!["One two.".to_string()], &words));
}

#[test]
fn an_answer_space_is_selected_by_a_click_and_by_the_arrows() {
    for space in ["", " box=\"3\"", " height=\"3 cm\"", " squares=\"3\" points=\"2\"", " space=\"none\" points=\"2\""] {
        let (_place, mut open) = open(&format!("1. Why?\n\n    ::: {{.answer{space}}}\n    :::\n\n2. How?\n"));
        let answer = Selection::Block(block(&open, 1));
        let spot =
            open.view().geometry().and_then(|geometry| geometry.block(block(&open, 1))).expect("on the page").boxes[0];
        caret_at(&mut open, 0, 1);
        press(&mut open, Key::Down);
        assert_eq!(*open.selection(), answer, "down{space}");
        press(&mut open, Key::Down);
        assert_eq!(open.selection().focus().map(|at| at.block), Some(block(&open, 2)));
        press(&mut open, Key::Up);
        assert_eq!(*open.selection(), answer, "up{space}");
        caret_at(&mut open, 0, 1);
        let (x, y) = (f64::midpoint(spot.left, spot.right), f64::midpoint(spot.top, spot.bottom));
        open.input(Input::Click { page: 0, x, y, extend: false, count: 1 }).expect("clicked");
        assert_eq!(*open.selection(), answer, "click{space}");
    }
}

#[test]
fn the_arrows_stop_on_a_listing_even_when_it_ends_the_document() {
    let listing = "```python\nprint(1)\n```\n";
    let (_place, mut open) = open(&format!("One.\n\n{listing}\nTwo.\n\n{listing}"));
    let on = |open: &OpenDocument, rank: usize| Selection::Block(block(open, rank));
    for (down, up) in [(Key::Down, Key::Up), (Key::Right, Key::Left)] {
        caret_at(&mut open, 0, 4);
        press(&mut open, down);
        assert_eq!(*open.selection(), on(&open, 1), "{down:?}");
        press(&mut open, down);
        assert_eq!(open.selection().focus().map(|at| at.block), Some(block(&open, 2)), "{down:?}");
        press(&mut open, up);
        assert_eq!(*open.selection(), on(&open, 1), "{up:?}");
        caret_at(&mut open, 2, 4);
        press(&mut open, down);
        assert_eq!(*open.selection(), on(&open, 3), "{down:?} at the end");
    }
    // Under it, a paragraph to write in.
    press(&mut open, Key::Down);
    assert_eq!(open.document().blocks().len(), 5);
}

#[test]
fn a_click_under_all_the_text_puts_the_caret_at_its_end() {
    let (_place, mut open) = open("One line.\n\nThe surface is still.\n");
    let last =
        open.view().geometry().and_then(|geometry| geometry.block(block(&open, 1))).expect("on the page").boxes[0];
    let x = f64::midpoint(last.left, last.right);
    open.input(Input::Click { page: 0, x, y: last.bottom + 200.0, extend: false, count: 1 }).expect("clicked");
    assert_eq!(open.selection().focus(), Some(&Position::body(block(&open, 1), 21)));
}
