//! What is copied, and what pasting does where the caret is: words, blocks, cells of a table.

use super::*;

/// Selects from an offset of one block to an offset of another.
fn select(open: &mut OpenDocument, from: (usize, usize), to: (usize, usize)) {
    let anchor = Position::body(block(open, from.0), from.1);
    let focus = Position::body(block(open, to.0), to.1);
    open.input(Input::Select(Selection::Text { anchor, focus })).expect("selected");
}

/// Pastes text; `source` says it was copied from a decker document.
fn paste(open: &mut OpenDocument, text: &str, source: bool) {
    assert!(open.input(Input::Paste { text: text.to_string(), source }).expect("pasted"));
}

#[test]
fn words_are_copied_with_their_style_and_pasted_into_a_line() {
    let (_place, mut open) = open("Deep *cold* water.\n\nEnd.\n");
    assert_eq!(open.copied(), None, "nothing is selected");
    select(&mut open, (0, 5), (0, 10));
    assert_eq!(open.copied().as_deref(), Some("*cold* "));

    caret_at(&mut open, 1, 0);
    paste(&mut open, "*cold* ", true);
    assert_eq!(open.source().expect("written"), "Deep *cold* water.\n\n*cold* End.\n");
    // A space before the words is copied as well.
    select(&mut open, (0, 4), (0, 9));
    assert_eq!(open.copied().as_deref(), Some(" *cold*"));
    caret_at(&mut open, 1, 0);
    // The same text from another program is not source: its stars are stars.
    paste(&mut open, "*not italic*", false);
    assert!(open.source().expect("written").contains("\\*not italic\\*"));
}

#[test]
fn a_selection_over_blocks_is_copied_as_blocks_cut_at_its_ends() {
    let (_place, mut open) = open("# Title\n\nDeep water.\n\n$$ x $$\n\nThe end.\n");
    select(&mut open, (1, 5), (3, 3));
    assert_eq!(open.copied().as_deref(), Some("water.\n\n$$ x $$\n\nThe\n"));
}

#[test]
fn blocks_are_pasted_between_the_halves_of_a_paragraph_in_one_step() {
    let (_place, mut open) = open("Deep water.\n");
    caret_at(&mut open, 0, 5);
    paste(&mut open, "## Shallow\n\n$$ x $$\n", true);
    assert_eq!(bodies(&open), ["Deep ", "Shallow", "<equation>", "water."]);
    assert!(matches!(open.selection(), Selection::Block(_)), "the equation pasted last is selected");

    // One undo takes the whole paste back.
    open.input(Input::Undo).expect("undone");
    assert_eq!(bodies(&open), ["Deep water."]);
}

#[test]
fn lines_of_plain_text_are_paragraphs_and_take_the_place_of_an_empty_one() {
    let (_place, mut open) = open("One.\n\nTwo.\n");
    caret_at(&mut open, 0, 4);
    press(&mut open, Key::Enter);
    paste(&mut open, "first line\n\n  second line  \n", false);
    assert_eq!(bodies(&open), ["One.", "first line", "second line", "Two."]);
    assert_eq!(caret(&open), Some((2, 11)));

    // At the start of a paragraph, the blocks go before it.
    caret_at(&mut open, 0, 0);
    paste(&mut open, "a\nb", false);
    assert_eq!(bodies(&open)[..3], ["a", "b", "One."]);
}

#[test]
fn blocks_pasted_in_a_cell_go_in_as_their_words() {
    let (_place, mut open) = open("| a | b |\n|---|---|\n| c | d |\n");
    let cell = Part::Cell { row: 1, column: 0 };
    let at = Position { block: block(&open, 0), part: cell.clone(), offset: 1 };
    open.input(Input::Select(Selection::caret(at))).expect("selected");
    paste(&mut open, "one\ntwo", false);
    let text = open.document().text(block(&open, 0), &cell).expect("the cell").to_plain();
    assert_eq!(text, "cone two");
    assert_eq!(open.document().blocks().len(), 1);
}

/// Puts the caret in a cell of the table that is the first block.
fn caret_in_cell(open: &mut OpenDocument, row: usize, column: usize) {
    let at = Position { block: block(open, 0), part: Part::Cell { row, column }, offset: 0 };
    open.input(Input::Select(Selection::caret(at))).expect("selected");
}

/// The words of every cell of the first block, row by row.
fn cells(open: &OpenDocument) -> Vec<Vec<String>> {
    match &open.document().blocks()[0].kind {
        BlockKind::Table(table) => table.rows.iter().map(|row| row.iter().map(Text::to_plain).collect()).collect(),
        other => panic!("not a table: {other:?}"),
    }
}

#[test]
fn tab_separated_cells_are_written_over_the_cells_and_the_table_grows_in_one_step() {
    let (_place, mut open) = open("| a | b |\n|---|---|\n| c | d |\n");
    caret_in_cell(&mut open, 1, 1);
    // A spreadsheet's rows end in a line break; one field is quoted and holds a tab.
    paste(&mut open, "1\t2\n3\t\"x\ty\"\n", false);
    assert_eq!(cells(&open), [["a", "b", ""], ["c", "1", "2"], ["", "3", "x\ty"]]);

    // One undo takes the whole paste back, the rows and columns it added as well.
    open.input(Input::Undo).expect("undone");
    assert_eq!(cells(&open), [["a", "b"], ["c", "d"]]);
    // Without a tab it is not a spreadsheet's: the words go into the cell as before.
    paste(&mut open, "one\ntwo", false);
    assert_eq!(cells(&open)[1], ["c", "one twod"]);
}

#[test]
fn a_pasted_table_goes_over_the_cells_from_the_caret() {
    let (_place, mut open) = open("| a | b |\n|---|---|\n| c | d |\n");
    caret_in_cell(&mut open, 0, 0);
    let mut table = decker_doc::Table::new(1, 2);
    table.rows[0] = vec![Text::plain("x"), Text::plain("y")];
    open.input(Input::PasteBlocks { blocks: vec![BlockKind::Table(table)] }).expect("pasted");
    assert_eq!(cells(&open), [["x", "y"], ["c", "d"]]);
}

#[test]
fn blocks_read_from_html_are_pasted_in_one_step() {
    let (_place, mut open) = open("Deep water.\n");
    caret_at(&mut open, 0, 5);
    let heading = BlockKind::Heading(decker_doc::Heading { text: Text::plain("Shallow"), ..Default::default() });
    let item = BlockKind::ListItem(decker_doc::ListItem { text: Text::plain("point"), ..Default::default() });
    open.input(Input::PasteBlocks { blocks: vec![heading, item] }).expect("pasted");
    assert_eq!(bodies(&open), ["Deep ", "Shallow", "point", "water."]);
    open.input(Input::Undo).expect("undone");
    assert_eq!(bodies(&open), ["Deep water."]);
}
