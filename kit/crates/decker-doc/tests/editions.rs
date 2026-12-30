//! The model of the editions, on documents: who reads a block, nested tags in the file, the letters, and the guard that
//! keeps a command from giving words other readers.

use decker_doc::edit::{Command, EditError, Editor, Shape, Stamp};
use decker_doc::format::{read, write};
use decker_doc::{BlockId, BlockKind, Document, Paragraph, Position};
use decker_text::Text;

/// A document read from its text.
fn document(text: &str) -> Document {
    read(text, &Default::default()).expect("a document")
}

/// The words of the blocks that an edition showing these tags has.
fn shown(document: &Document, shows: &str) -> String {
    let hidden = decker_doc::hidden_from(document.blocks(), &decker_doc::tags_in([shows]));
    let blocks = document.blocks().iter().filter(|block| !hidden.contains_key(&block.id));
    blocks
        .map(|block| block.kind.text(&decker_doc::Part::Body).expect("a text").to_plain())
        .collect::<Vec<_>>()
        .join(" ")
}

/// What a command makes of a document, as it is written.
fn after(text: &str, command: impl Fn(&dyn Fn(usize) -> BlockId) -> Command) -> Result<String, EditError> {
    let mut document = document(text);
    let ids: Vec<BlockId> = document.blocks().iter().map(|block| block.id).collect();
    let before = document.clone();
    let made = Editor::new(&mut document, Stamp::default()).run(command(&|rank| ids[rank]));
    if let Err(refused) = made {
        assert_eq!(document.blocks(), before.blocks(), "a command that is refused changes nothing");
        return Err(refused);
    }
    Ok(write(&document).expect("written"))
}

#[test]
fn what_is_inside_needs_the_tags_around_it_and_its_own() {
    let text = "::: {only=\"a b\"}\nOuter.\n\n::: {only=\"b c\"}\nInner.\n:::\n:::\n";
    let document = document(text);
    let each = ["a", "b", "c", "a c", ""].map(|shows| shown(&document, shows));
    assert_eq!(each, ["Outer.", "Outer. Inner.", "", "Outer. Inner.", ""]);
    // The file says what it said, and no tag that nobody wrote.
    assert_eq!(write(&document).expect("written"), text);
    let printed = document.in_edition(Some("all"), document.blocks()).expect("everything").as_printed().into_owned();
    assert!(printed.blocks().iter().all(|block| block.attrs.only == ["a"] && block.attrs.around.is_empty()));
}

#[test]
fn a_solution_is_a_container_with_the_tag_solution() {
    let both = document("::: {.solution only=\"long\"}\nSo.\n:::\n");
    let any = document("::: {only=\"solution long\"}\nSo.\n:::\n");
    assert_eq!(
        (shown(&both, "long"), shown(&both, "solution"), shown(&both, "long solution").as_str()),
        ("".into(), "".into(), "So.")
    );
    assert_eq!((shown(&any, "long"), shown(&any, "solution")), ("So.".into(), "So.".into()));
    // So words do not go from one to the other.
    let text = "::: {only=\"solution long\"}\nOne.\n:::\n\n::: {.solution only=\"long\"}\nTwo.\n:::\n";
    let joined = after(text, |id| Command::JoinBackward { block: id(1) });
    assert!(matches!(joined, Err(EditError::OtherEditions)), "{joined:?}");
}

#[test]
fn the_letter_of_the_solutions_is_in_the_table_of_tags() {
    let numbers = |tags: &str| {
        let text = format!("+++\n{tags}\n+++\n\n$$ a $$ {{#eq:a}}\n\n::: {{.solution}}\nSo:\n\n$$ b $$ {{#eq:b}}\n:::\n\n$$ c $$ {{#eq:c}}\n");
        let document = document(&text);
        let mut parts = decker_doc::ApartParts::of(&document.meta);
        document.blocks().iter().map(|block| parts.next(block).unwrap_or("-").to_string()).collect::<String>()
    };
    assert_eq!(numbers(""), "-SS-");
    assert_eq!(numbers("[tags.solution]\nletter = \"K\""), "-KK-");
    assert_eq!(numbers("[tags.solution]\napart = false"), "----");
}

const PAPER: &str = "Question.\n\n::: {.solution}\nFirst.\n\nSecond.\n:::\n\nEnd.\n";

#[test]
fn no_command_leaves_what_a_solution_holds_to_everybody() {
    let text = Text::plain("New.");
    // A block between the solution and what it holds would take the rest in.
    let beside = after(PAPER, |id| {
        let kind = Box::new(BlockKind::Paragraph(Paragraph { text: text.clone() }));
        Command::InsertBlock { after: Some(id(1)), kind, continues: false, deeper: None }
    });
    assert!(matches!(beside, Err(EditError::OtherEditions)), "{beside:?}");
    let joined =
        after(PAPER, |id| Command::DeleteBetween { from: Position::body(id(0), 3), to: Position::body(id(1), 6) });
    assert!(matches!(joined, Err(EditError::OtherEditions)), "{joined:?}");
    // The solution goes whole, and moves whole.
    assert_eq!(after(PAPER, |id| Command::RemoveBlock { block: id(1) }).expect("removed"), "Question.\n\nEnd.\n");
    for (rank, up) in [(0, false), (1, true), (1, false), (3, true)] {
        let direction = if up { decker_doc::edit::Direction::Up } else { decker_doc::edit::Direction::Down };
        let moved = after(PAPER, |id| Command::MoveBlock { block: id(rank), direction }).expect("moved");
        assert!(moved.contains("::: {.solution}\nFirst.\n\nSecond.\n:::"), "{moved}");
    }
    // What it holds has nowhere to go but in it.
    let out = after(PAPER, |id| Command::MoveBlock { block: id(2), direction: decker_doc::edit::Direction::Up });
    assert!(matches!(out, Err(EditError::CannotMove(_))), "{out:?}");
}

#[test]
fn a_person_changes_the_readers_of_a_block_by_saying_so() {
    let untagged = after("::: {only=\"a\"}\n::: {only=\"b\"}\nOne.\n:::\n:::\n", |id| Command::SetOnly {
        blocks: vec![id(0)],
        only: vec![],
    });
    assert_eq!(untagged.expect("one level out"), "::: {only=\"a\"}\nOne.\n:::\n");
    let remark = after(PAPER, |id| Command::Reshape { block: id(1), shape: Shape::Theorem("remark".into()) });
    assert!(remark.expect("another kind").contains("::: {.remark}"));
}
