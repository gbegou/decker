//! Tests of the editing commands: each does what a person expects of the key or the menu
//! behind it, and its undo brings the document back exactly.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_doc::edit::{Decision, Direction, EditError, Editor, Scope, Shape, Span, Stamp};
use decker_doc::{
    Align, BlockAttrs, BlockId, BlockKind, Column, Document, Equation, Heading, ListItem, Merge, Paragraph, Part,
    Position, Quote, Table, Theorem,
};
use decker_text::{Change, InlineKind, Note, StyleChange, Text};
use proptest::prelude::*;

fn paragraph(text: &str) -> BlockKind {
    BlockKind::Paragraph(Paragraph { text: Text::plain(text) })
}

fn item(level: u8, text: &str) -> BlockKind {
    BlockKind::ListItem(ListItem { level, text: Text::plain(text), ..ListItem::default() })
}

fn ana() -> Stamp {
    Stamp { author: "Ana".into(), date: "2026-12-07T14:30:00Z".into() }
}

/// A document from kinds; a kind after `true` continues the block before.
fn make(blocks: Vec<(bool, BlockKind)>) -> (Document, Vec<BlockId>) {
    let mut document = Document::new();
    let ids = blocks
        .into_iter()
        .map(|(continues, kind)| document.insert(usize::MAX, BlockAttrs { continues, ..BlockAttrs::default() }, kind))
        .collect();
    (document, ids)
}

/// Each block as a short line: its kind, `+` when it continues, and its text.
fn outline(document: &Document) -> Vec<String> {
    let line = |block: &decker_doc::Block| {
        let name = match &block.kind {
            BlockKind::Paragraph(_) => "p".to_string(),
            BlockKind::Heading(heading) => format!("h{}", heading.level),
            BlockKind::ListItem(item) => format!("li{}", item.level),
            BlockKind::Theorem(_) => "thm".to_string(),
            BlockKind::Quote(_) => "quote".to_string(),
            BlockKind::Equation(_) => "eq".to_string(),
            _ => "other".to_string(),
        };
        let text = block.kind.text(&Part::Body).map(Text::to_plain).unwrap_or_default();
        format!("{name}{} {text}", if block.attrs.continues { "+" } else { "" }).trim().to_string()
    };
    document.blocks().iter().map(line).collect()
}

/// The body of a block with its tracked changes shown: `{+inserted+}`, `{-deleted-}`.
fn tracked(document: &Document, block: BlockId) -> String {
    let mut shown = String::new();
    for inline in document.text(block, &Part::Body).expect("the block has a body").inlines() {
        let InlineKind::Run(run) = &inline.kind else { continue };
        match inline.revision.as_ref().map(|revision| revision.change) {
            Some(Change::Inserted) => shown.push_str(&format!("{{+{}+}}", run.text)),
            Some(Change::Deleted) => shown.push_str(&format!("{{-{}-}}", run.text)),
            None => shown.push_str(&run.text),
        }
    }
    shown
}

#[test]
fn typing_over_a_selection_replaces_it() {
    let (mut document, ids) = make(vec![(false, paragraph("Deep water"))]);
    let before = document.clone();
    let change = Editor::new(&mut document, ana()).replace(&Span::body(ids[0], 0, 4), Text::plain("Shallow")).unwrap();
    assert_eq!(outline(&document), ["p Shallow water"]);
    assert_eq!(change.caret, Some(Position::body(ids[0], 7)));
    assert_eq!(change.undo.name, "Typing");
    document.apply_all(change.undo).unwrap();
    assert_eq!(document, before);
}

#[test]
fn tracked_typing_keeps_what_it_replaces() {
    let (mut document, ids) = make(vec![(false, paragraph("Deep water"))]);
    document.meta.track_changes = true;
    let mut editor = Editor::new(&mut document, ana());
    let change = editor.replace(&Span::body(ids[0], 0, 4), Text::plain("Shallow")).unwrap();
    assert_eq!(change.caret, Some(Position::body(ids[0], 11)), "after the deleted and the inserted text");
    // Deleting one's own pending insertion removes it for good; the rest is marked.
    editor.delete(&Span::body(ids[0], 9, 14)).unwrap();
    assert_eq!(tracked(&document, ids[0]), "{-Deep-}{+Shall+}{- wa-}ter");
}

#[test]
fn what_one_person_types_in_a_row_is_one_insertion_while_the_clock_moves() {
    let (mut document, ids) = make(vec![(false, paragraph("Deep "))]);
    document.meta.track_changes = true;
    let mut typed = |author: &str, date: &str, letter: &str| {
        let at = Position::body(ids[0], document.text(ids[0], &Part::Body).expect("a body").len());
        let stamp = Stamp { author: author.into(), date: date.into() };
        Editor::new(&mut document, stamp).insert(&at, Text::plain(letter)).unwrap();
    };
    typed("Ana", "2026-12-07T14:30:00Z", "w");
    typed("Ana", "2026-12-07T14:30:01Z", "a");
    typed("Ben", "2026-12-07T14:30:02Z", "v");
    typed("Ana", "2026-12-07T14:30:03Z", "e");
    typed("Ana", "2026-12-08T09:00:00Z", "s");
    assert_eq!(tracked(&document, ids[0]), "Deep {+wa+}{+v+}{+e+}{+s+}", "another person and another day are apart");
}

#[test]
fn accepting_and_rejecting_changes() {
    let (mut document, ids) = make(vec![(false, paragraph("Deep water")), (false, paragraph("Waves"))]);
    document.meta.track_changes = true;
    let mut editor = Editor::new(&mut document, ana());
    editor.replace(&Span::body(ids[0], 0, 4), Text::plain("Shallow")).unwrap();
    editor.insert_block(Some(ids[0]), BlockKind::Equation(Equation::default()), false, None).unwrap();
    editor.remove_block(ids[1]).unwrap();
    let tracked_state = document.clone();
    assert_eq!(outline(&document), ["p DeepShallow water", "eq", "p Waves"]);

    Editor::new(&mut document, ana()).decide(&Scope::All, Decision::Accept).unwrap();
    assert_eq!(outline(&document), ["p Shallow water", "eq"]);
    assert!(document.blocks().iter().all(|block| block.attrs.revision.is_none()));

    let mut document = tracked_state;
    let change = Editor::new(&mut document, ana()).decide(&Scope::All, Decision::Reject).unwrap();
    assert_eq!(outline(&document), ["p Deep water", "p Waves"]);
    assert_eq!(change.undo.name, "Reject changes");
    // One block alone, and one stretch alone.
    let (mut document, ids) = document_with_changes();
    Editor::new(&mut document, ana()).decide(&Scope::Span(Span::body(ids[0], 0, 4)), Decision::Accept).unwrap();
    assert_eq!(tracked(&document, ids[0]), "{+Shallow+} water");
    Editor::new(&mut document, ana()).decide(&Scope::Block(ids[0]), Decision::Reject).unwrap();
    assert_eq!(tracked(&document, ids[0]), " water");
}

/// A paragraph where "Deep" was replaced by "Shallow" with changes tracked.
fn document_with_changes() -> (Document, Vec<BlockId>) {
    let (mut document, ids) = make(vec![(false, paragraph("Deep water"))]);
    document.meta.track_changes = true;
    Editor::new(&mut document, ana())
        .replace(&Span::body(ids[0], 0, 4), Text::plain("Shallow"))
        .expect("the stretch is in the document");
    (document, ids)
}

#[test]
fn changes_inside_a_note_are_decided_with_the_text_around() {
    let note = Text::plain("old").inserted_by("Ben", "");
    let mark = decker_text::Inline {
        kind: InlineKind::Note(Note { content: note }),
        revision: None,
        comments: vec![],
        unread: None,
    };
    let mut text = Text::plain("See");
    text.append(Text::from_inlines(vec![mark]));
    let (mut document, ids) = make(vec![(false, BlockKind::Paragraph(Paragraph { text }))]);
    Editor::new(&mut document, ana()).decide(&Scope::All, Decision::Reject).unwrap();
    let inside = Part::Note { of: Box::new(Part::Body), at: 3 };
    assert_eq!(document.text(ids[0], &inside), Some(&Text::new()));
}

#[test]
fn a_style_is_put_on_a_stretch() {
    let (mut document, ids) = make(vec![(false, paragraph("Deep water"))]);
    let bold = StyleChange::Bold(true);
    let change = Editor::new(&mut document, ana()).restyle(&Span::body(ids[0], 0, 4), &bold).unwrap();
    let text = document.text(ids[0], &Part::Body).unwrap();
    assert!(text.style_at(2).bold && !text.style_at(7).bold);
    assert_eq!(change.caret, None);
}

#[test]
fn enter_splits_a_block_into_two_of_the_kind_that_suits() {
    let heading = BlockKind::Heading(Heading { text: Text::plain("Waves"), ..Heading::default() });
    let theorem = BlockKind::Theorem(Theorem { text: Text::plain("If so."), ..Theorem::default() });
    let (mut document, ids) =
        make(vec![(false, heading), (false, paragraph("Deep water")), (false, item(1, "first")), (false, theorem)]);
    let before = document.clone();
    let mut editor = Editor::new(&mut document, ana());
    let mut undos = vec![
        editor.split(&Position::body(ids[1], 4)).unwrap(),
        editor.split(&Position::body(ids[0], 5)).unwrap(),
        editor.split(&Position::body(ids[2], 5)).unwrap(),
        editor.split(&Position::body(ids[3], 3)).unwrap(),
        editor.split(&Position::body(ids[0], 0)).unwrap(),
    ];
    assert_eq!(
        outline(&document),
        ["p", "h1 Waves", "p", "p Deep", "p  water", "li1 first", "li1", "thm If", "p+ so."]
    );
    assert_eq!(undos[4].caret, None, "Enter before a heading leaves the caret in it");
    while let Some(change) = undos.pop() {
        document.apply_all(change.undo).unwrap();
    }
    assert_eq!(document, before);
}

#[test]
fn enter_in_an_empty_item_leaves_the_list_one_level_at_a_time() {
    let (mut document, ids) = make(vec![(false, item(1, ""))]);
    let mut editor = Editor::new(&mut document, ana());
    editor.split(&Position::body(ids[0], 0)).unwrap();
    assert_eq!(outline(&document), ["li0"]);
    Editor::new(&mut document, ana()).split(&Position::body(ids[0], 0)).unwrap();
    assert_eq!(outline(&document), ["p"]);
}

#[test]
fn a_caption_does_not_split() {
    let (mut document, ids) = make(vec![(false, BlockKind::Table(Table::new(2, 2)))]);
    let at = Position { block: ids[0], part: Part::Caption, offset: 0 };
    let error = Editor::new(&mut document, ana()).split(&at).unwrap_err();
    assert_eq!(error, EditError::NotBody(Part::Caption));
}

#[test]
fn backspace_at_the_start_of_a_block() {
    let equation = BlockKind::Equation(Equation::default());
    let (mut document, ids) = make(vec![
        (false, paragraph("Deep")),
        (false, paragraph(" water")),
        (false, item(1, "nested")),
        (false, equation),
        (false, paragraph("")),
        (false, paragraph("stays")),
    ]);
    let mut editor = Editor::new(&mut document, ana());
    let joined = editor.join_backward(ids[1]).unwrap();
    assert_eq!(joined.caret, Some(Position::body(ids[0], 4)));
    editor.join_backward(ids[2]).unwrap();
    assert_eq!(outline(&document), ["p Deep water", "li0 nested", "eq", "p", "p stays"]);
    let mut editor = Editor::new(&mut document, ana());
    editor.join_backward(ids[2]).unwrap();
    editor.join_backward(ids[4]).unwrap();
    assert_eq!(outline(&document), ["p Deep water", "p nested", "eq", "p stays"]);
    let mut editor = Editor::new(&mut document, ana());
    assert_eq!(editor.join_backward(ids[5]), Err(EditError::NothingToJoin(ids[5])), "a formula has no text");
    assert_eq!(editor.join_backward(ids[0]), Err(EditError::NothingToJoin(ids[0])), "nothing before the first");
    editor.join_forward(ids[0]).unwrap();
    assert_eq!(outline(&document), ["p Deep waternested", "eq", "p stays"]);
}

#[test]
fn a_block_changes_kind_and_keeps_what_the_kinds_share() {
    let heading = BlockKind::Heading(Heading { text: Text::plain("Thanks"), numbered: false, ..Heading::default() });
    let (mut document, ids) = make(vec![(false, heading), (false, item(2, "point"))]);
    let mut editor = Editor::new(&mut document, ana());
    editor.reshape(ids[0], &Shape::Heading(3)).unwrap();
    editor.reshape(ids[1], &Shape::Item { ordered: true }).unwrap();
    let BlockKind::Heading(heading) = &document.blocks()[0].kind else { panic!("a heading") };
    assert_eq!((heading.level, heading.numbered), (3, false));
    let BlockKind::ListItem(item) = &document.blocks()[1].kind else { panic!("an item") };
    assert_eq!((item.level, item.ordered), (2, true));
    let mut editor = Editor::new(&mut document, ana());
    editor.reshape(ids[0], &Shape::Quote).unwrap();
    editor.reshape(ids[1], &Shape::Theorem("lemma".into())).unwrap();
    assert_eq!(outline(&document), ["quote Thanks", "thm point"]);
}

#[test]
fn tab_nests_an_item_and_takes_it_out() {
    let (mut document, ids) = make(vec![(false, item(0, "a")), (false, paragraph("b"))]);
    let mut editor = Editor::new(&mut document, ana());
    editor.indent(ids[0], true).unwrap();
    assert_eq!(editor.indent(ids[1], true), Err(EditError::NotAnItem(ids[1])));
    assert_eq!(outline(&document), ["li1 a", "p b"]);
    let mut editor = Editor::new(&mut document, ana());
    editor.indent(ids[0], false).unwrap();
    editor.indent(ids[0], false).unwrap();
    assert_eq!(outline(&document), ["p a", "p b"]);
}

#[test]
fn a_block_moves_with_what_continues_it() {
    let theorem = BlockKind::Theorem(Theorem { text: Text::plain("T"), ..Theorem::default() });
    let (mut document, ids) = make(vec![
        (false, paragraph("a")),
        (false, theorem),
        (true, paragraph("t1")),
        (true, paragraph("t2")),
        (false, paragraph("b")),
    ]);
    let before = document.clone();
    let mut editor = Editor::new(&mut document, ana());
    let up = editor.move_block(ids[1], Direction::Up).unwrap();
    assert_eq!(outline(&document), ["thm T", "p+ t1", "p+ t2", "p a", "p b"]);
    assert_eq!(Editor::new(&mut document, ana()).move_block(ids[1], Direction::Up), Err(EditError::CannotMove(ids[1])));
    document.apply_all(up.undo).unwrap();
    assert_eq!(document, before);
    let mut editor = Editor::new(&mut document, ana());
    editor.move_block(ids[0], Direction::Down).unwrap();
    assert_eq!(outline(&document), ["thm T", "p+ t1", "p+ t2", "p a", "p b"]);
    // Inside the theorem, a block moves among the blocks inside.
    let mut editor = Editor::new(&mut document, ana());
    editor.move_block(ids[3], Direction::Up).unwrap();
    assert_eq!(editor.move_block(ids[3], Direction::Up), Err(EditError::CannotMove(ids[3])));
    assert_eq!(editor.move_block(ids[2], Direction::Down), Err(EditError::CannotMove(ids[2])));
    assert_eq!(outline(&document), ["thm T", "p+ t2", "p+ t1", "p a", "p b"]);
}

#[test]
fn removing_a_block_removes_what_continues_it() {
    let quote = BlockKind::Quote(Quote { text: Text::plain("Q") });
    let (mut document, ids) = make(vec![(false, quote), (true, paragraph("q1")), (false, paragraph("b"))]);
    let before = document.clone();
    let change = Editor::new(&mut document, ana()).remove_block(ids[0]).unwrap();
    assert_eq!(outline(&document), ["p b"]);
    document.apply_all(change.undo).unwrap();
    assert_eq!(document, before);
}

#[test]
fn a_selection_across_blocks_is_deleted_and_its_ends_joined() {
    let blocks = vec![(false, paragraph("Deep water")), (false, paragraph("gone")), (false, paragraph("Tall waves"))];
    let (mut document, ids) = make(blocks.clone());
    let (from, to) = (Position::body(ids[0], 4), Position::body(ids[2], 4));
    let change = Editor::new(&mut document, ana()).delete_between(&from, &to).unwrap();
    assert_eq!(outline(&document), ["p Deep waves"]);
    assert_eq!(change.caret, Some(from.clone()));
    assert_eq!(Editor::new(&mut document, ana()).delete_between(&to, &from), Err(EditError::NoBlock(ids[2])));

    let (mut document, ids) = make(blocks);
    document.meta.track_changes = true;
    let (from, to) = (Position::body(ids[0], 4), Position::body(ids[2], 4));
    assert_eq!(Editor::new(&mut document, ana()).delete_between(&to, &from), Err(EditError::Backwards));
    Editor::new(&mut document, ana()).delete_between(&from, &to).unwrap();
    assert_eq!(tracked(&document, ids[0]), "Deep{- water-}");
    assert_eq!(tracked(&document, ids[2]), "{-Tall-} waves");
    assert_eq!(document.blocks()[1].attrs.revision.as_ref().map(|revision| revision.change), Some(Change::Deleted));
}

#[test]
fn rows_columns_and_merges_of_a_table() {
    let (mut document, ids) = make(vec![(false, BlockKind::Table(Table::new(2, 2))), (false, paragraph("p"))]);
    let before = document.clone();
    let mut editor = Editor::new(&mut document, ana());
    let mut undos = vec![
        editor.insert_row(ids[0], 2).unwrap(),
        editor.insert_column(ids[0], 0).unwrap(),
        editor.merge_cells(ids[0], Merge { row: 1, column: 0, rows: 2, columns: 2 }).unwrap(),
        editor.set_column(ids[0], 2, Column { align: Align::Right, width: Some(0.5) }).unwrap(),
        editor.set_header_rows(ids[0], 2).unwrap(),
        editor.remove_row(ids[0], 0).unwrap(),
    ];
    assert_eq!(editor.insert_row(ids[1], 0), Err(EditError::NotATable(ids[1])));
    assert_eq!(editor.remove_column(ids[0], 3), Err(EditError::OutOfTable(ids[0])));
    assert_eq!(editor.unmerge_cells(ids[0], 2, 2), Err(EditError::OutOfTable(ids[0])));
    let BlockKind::Table(table) = &document.blocks()[0].kind else { panic!("a table") };
    assert_eq!((table.rows.len(), table.columns.len(), table.header_rows), (2, 3, 1));
    assert_eq!(table.merges, [Merge { row: 0, column: 0, rows: 2, columns: 2 }]);
    assert_eq!(table.columns[2], Column { align: Align::Right, width: Some(0.5) });
    while let Some(change) = undos.pop() {
        document.apply_all(change.undo).unwrap();
    }
    assert_eq!(document, before);
}

#[test]
fn a_comment_is_added_answered_resolved_and_removed() {
    let (mut document, ids) = make(vec![(false, paragraph("Deep water"))]);
    let before = document.clone();
    let mut editor = Editor::new(&mut document, ana());
    let (id, added) = editor.add_comment(&Span::body(ids[0], 5, 10), "Salt or fresh?").unwrap();
    editor.reply(id, "Salt.").unwrap();
    editor.set_resolved(id, true).unwrap();
    let comment = &document.comments[0];
    assert_eq!((comment.note.author.as_str(), comment.replies.len(), comment.resolved), ("Ana", 1, true));
    assert_eq!(document.text(ids[0], &Part::Body).unwrap().comment_ranges(), [(5..10, id.0)]);
    let with_comment = document.clone();

    let removed = Editor::new(&mut document, ana()).remove_comment(id).unwrap();
    assert!(document.comments.is_empty());
    assert!(document.text(ids[0], &Part::Body).unwrap().comment_ranges().is_empty());
    assert_eq!(Editor::new(&mut document, ana()).reply(id, "?"), Err(EditError::NoComment(id)));
    document.apply_all(removed.undo).unwrap();
    assert_eq!(document, with_comment);
    let _ = (added, before);
}

/// A command chosen at random, by numbers that are turned into blocks and offsets of the
/// document as it is when the command comes.
#[derive(Debug, Clone)]
enum Command {
    Type(usize, usize, usize),
    Split(usize, usize),
    JoinBackward(usize),
    Reshape(usize, u8),
    Indent(usize, bool),
    Move(usize, bool),
    Remove(usize),
    DeleteBetween(usize, usize),
    Comment(usize),
    Decide(bool),
    Track(bool),
    Language(usize, bool),
    RunLanguage(usize, usize, usize),
}

fn command() -> impl Strategy<Value = Command> {
    let n = || 0usize..12;
    prop_oneof![
        (n(), n(), n()).prop_map(|(b, s, e)| Command::Type(b, s, e)),
        (n(), n()).prop_map(|(b, o)| Command::Split(b, o)),
        n().prop_map(Command::JoinBackward),
        (n(), 0u8..6).prop_map(|(b, s)| Command::Reshape(b, s)),
        (n(), any::<bool>()).prop_map(|(b, d)| Command::Indent(b, d)),
        (n(), any::<bool>()).prop_map(|(b, u)| Command::Move(b, u)),
        n().prop_map(Command::Remove),
        (n(), n()).prop_map(|(a, b)| Command::DeleteBetween(a, b)),
        n().prop_map(Command::Comment),
        any::<bool>().prop_map(Command::Decide),
        any::<bool>().prop_map(Command::Track),
        (n(), any::<bool>()).prop_map(|(b, on)| Command::Language(b, on)),
        (n(), n(), n()).prop_map(|(b, s, e)| Command::RunLanguage(b, s, e)),
    ]
}

/// The block a number stands for, in the document as it is.
fn pick(document: &Document, n: usize) -> Option<BlockId> {
    document.blocks().get(n % document.blocks().len().max(1)).map(|block| block.id)
}

/// The length of the body of a block, 0 when it has none.
fn length(document: &Document, id: BlockId) -> usize {
    document.text(id, &Part::Body).map_or(0, Text::len)
}

/// Runs the commands that set a language, on block `id` whose body is `end` long.
fn run_language(
    document: &mut Document,
    id: BlockId,
    end: usize,
    command: &Command,
) -> Result<decker_doc::edit::Change, EditError> {
    match command {
        Command::RunLanguage(_, s, e) => {
            let span = Span::body(id, *s.min(e).min(&end), *s.max(e).min(&end));
            Editor::new(document, ana()).restyle(&span, &StyleChange::Language(Some("de".into())))
        }
        other => {
            let on = matches!(other, Command::Language(_, true));
            Editor::new(document, ana()).set_block_language(id, on.then(|| "fr".to_string()))
        }
    }
}

/// Runs a command; `None` when it does not apply to the document as it is.
fn run(document: &mut Document, command: &Command) -> Option<decker_doc::Transaction> {
    // The block a command names, when it names one.
    let id = match command {
        Command::Type(b, ..)
        | Command::Split(b, _)
        | Command::JoinBackward(b)
        | Command::Reshape(b, _)
        | Command::Indent(b, _)
        | Command::Move(b, _)
        | Command::Remove(b)
        | Command::Language(b, _)
        | Command::RunLanguage(b, ..)
        | Command::Comment(b) => pick(document, *b)?,
        _ => BlockId(0),
    };
    let end = length(document, id);
    let done = match command.clone() {
        Command::Track(on) => {
            document.meta.track_changes = on;
            return None;
        }
        Command::Type(_, s, e) => {
            let span = Span::body(id, s.min(e).min(end), s.max(e).min(end));
            Editor::new(document, ana()).replace(&span, Text::plain("xy"))
        }
        Command::Split(_, o) => Editor::new(document, ana()).split(&Position::body(id, o.min(end))),
        Command::JoinBackward(_) => Editor::new(document, ana()).join_backward(id),
        Command::Reshape(_, s) => {
            let shape = match s {
                0 => Shape::Paragraph,
                1 => Shape::Heading(2),
                2 => Shape::Item { ordered: true },
                3 => Shape::Quote,
                4 => Shape::Theorem("lemma".into()),
                _ => Shape::Styled("note".into()),
            };
            Editor::new(document, ana()).reshape(id, &shape)
        }
        Command::Indent(_, deeper) => Editor::new(document, ana()).indent(id, deeper),
        Command::Move(_, up) => {
            let direction = if up { Direction::Up } else { Direction::Down };
            Editor::new(document, ana()).move_block(id, direction)
        }
        Command::Remove(_) => Editor::new(document, ana()).remove_block(id),
        Command::DeleteBetween(a, b) => {
            let (from, to) = (pick(document, a.min(b))?, pick(document, a.max(b))?);
            let from = Position::body(from, length(document, from) / 2);
            let to = Position::body(to, length(document, to) / 2);
            Editor::new(document, ana()).delete_between(&from, &to)
        }
        Command::Comment(_) => {
            Editor::new(document, ana()).add_comment(&Span::body(id, 0, end), "why?").map(|(_, change)| change)
        }
        Command::Language(..) | Command::RunLanguage(..) => run_language(document, id, end, command),
        Command::Decide(accept) => {
            let decision = if accept { Decision::Accept } else { Decision::Reject };
            Editor::new(document, ana()).decide(&Scope::All, decision)
        }
    };
    done.ok().map(|change| change.undo)
}

proptest! {
    #[test]
    fn undoing_every_command_brings_the_document_back(commands in proptest::collection::vec(command(), 0..30)) {
        let theorem = BlockKind::Theorem(Theorem { text: Text::plain("If so."), ..Theorem::default() });
        let (mut document, _) = make(vec![
            (false, paragraph("Deep water. Tall waves.")),
            (false, item(0, "first")),
            (true, paragraph("under the item")),
            (false, theorem),
            (true, BlockKind::Equation(Equation::default())),
            (false, BlockKind::Table(Table::new(2, 2))),
            (false, paragraph("The end.")),
        ]);
        let mut states = Vec::new();
        for command in &commands {
            let before = document.clone();
            if let Some(undo) = run(&mut document, command) {
                states.push((before, undo, document.clone()));
            } else if !matches!(command, Command::Track(_)) {
                prop_assert_eq!(&document, &before, "a command that fails changes nothing");
            }
            // Whatever was done, the document can still be saved and read.
            let written = decker_doc::format::write(&document).unwrap();
            prop_assert!(decker_doc::format::read(&written, &Default::default()).is_ok());
        }
        // Back through every state, and forth again once for each.
        while let Some((before, undo, after)) = states.pop() {
            let tracking = document.meta.track_changes;
            let redo = document.apply_all(undo).unwrap();
            document.meta.track_changes = before.meta.track_changes;
            prop_assert_eq!(&document, &before);
            let undo = document.apply_all(redo).unwrap();
            document.meta.track_changes = after.meta.track_changes;
            prop_assert_eq!(&document, &after);
            document.apply_all(undo).unwrap();
            document.meta.track_changes = before.meta.track_changes;
            let _ = tracking;
        }
    }
}

#[test]
fn the_language_of_a_block_and_of_some_words_is_set_cleared_and_undone() {
    let (mut document, ids) = make(vec![(false, paragraph("Deep water."))]);
    let before = document.clone();
    let block = ids[0];
    let set = Editor::new(&mut document, ana()).set_block_language(block, Some("fr".into())).unwrap();
    assert_eq!(document.block(block).unwrap().attrs.language.as_deref(), Some("fr"));
    document.apply_all(set.undo).unwrap();
    assert_eq!(document, before);

    let span = Span::body(block, 0, 4);
    let change = Editor::new(&mut document, ana()).restyle(&span, &StyleChange::Language(Some("de".into()))).unwrap();
    let text = document.text(block, &Part::Body).unwrap();
    assert_eq!(text.style_at(1).language.as_deref(), Some("de"));
    assert_eq!(text.style_at(8).language, None);
    // Clearing the formatting keeps the language; clearing the language removes it.
    Editor::new(&mut document, ana()).restyle(&span, &StyleChange::Clear).unwrap();
    assert_eq!(document.text(block, &Part::Body).unwrap().style_at(1).language.as_deref(), Some("de"));
    Editor::new(&mut document, ana()).restyle(&span, &StyleChange::Language(None)).unwrap();
    assert_eq!(document.text(block, &Part::Body).unwrap().style_at(1).language, None);
    let _ = change;
}

#[test]
fn a_block_given_anew_is_tracked_word_by_word_and_a_formula_whole() {
    let text = "+++\ntrack_changes = true\n+++\n\nThe **deep** water.\n\n| a | b |\n|---|---|\n| 12 m | c |\n\n: Two tests.\n\n$$ x = 1 $$ {#eq:x}\n";
    let mut document = decker_doc::format::read(text, &std::collections::BTreeSet::new()).expect("a document");
    let ids: Vec<BlockId> = document.blocks().iter().map(|block| block.id).collect();
    let stamp = || Stamp { author: "Ana".into(), date: String::new() };
    let mut change = |id: BlockId, to: &dyn Fn(&mut BlockKind)| {
        let mut kind = document.block(id).expect("there").kind.clone();
        to(&mut kind);
        Editor::new(&mut document, stamp()).change_block(id, kind).expect("changed")
    };
    let words = |words: &'static str, part: Part| {
        move |kind: &mut BlockKind| *kind.text_mut(&part).expect("a text") = Text::plain(words)
    };
    change(ids[0], &words("The deep cold water.", Part::Body));
    change(ids[1], &words("13 m", Part::Cell { row: 1, column: 0 }));
    change(ids[1], &words("Three tests.", Part::Caption));
    // Twice: the second time, the equation is what Ana just put in.
    for source in ["x = 2", "x = 3"] {
        change(ids[2], &|kind| {
            let BlockKind::Equation(equation) = kind else { panic!("an equation") };
            equation.source = source.into();
        });
    }
    let written = decker_doc::format::write(&document).expect("written").replace(" author=\"Ana\"", "");
    for wanted in [
        "The **deep** [cold ]{.insertion}water.",
        "[12]{.deletion}[13]{.insertion} m",
        "[Two]{.deletion}[Three]{.insertion} tests.",
        "$$ x = 1 $$ {#eq:x .deletion}\n\n$$ x = 3 $$ {#eq:x .insertion}",
    ] {
        assert!(written.contains(wanted), "{wanted}\n{written}");
    }
    assert_eq!(document.blocks().len(), 4);
    Editor::new(&mut document, stamp())
        .run(decker_doc::edit::Command::Decide { scope: Scope::All, decision: Decision::Reject })
        .expect("rejected");
    assert_eq!(
        decker_doc::format::write(&document).ok(),
        decker_doc::format::read(text, &std::collections::BTreeSet::new())
            .ok()
            .and_then(|before| decker_doc::format::write(&before).ok())
    );
}
