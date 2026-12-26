//! Tests of a document in several files: cut, joined, and what is wrong in one of them.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::block::BlockKind;
use crate::format::{read, write};

/// `document.md` with two chapters in files.
const MAIN: &str = "+++\ntitle = \"Tides\"\n\n[[comments]]\nid = 4\ntext = \"Main.\"\n+++\n\nBefore [the]{.comment id=\"4\"} chapters.\n\n::: {.chapter file=\"chapters/tank.md\"}\n:::\n\n::: {.chapter file=\"theory.md\"}\n:::\n\n::: {#refs}\n:::\n";

/// The file of a chapter, with a comment.
const TANK: &str = "+++\nmain = \"../document.md\"\n\n[[comments]]\nid = 1\ntext = \"Tank.\"\n+++\n\n# The tank {#sec:tank}\n\nA [deep]{.comment id=\"1\"} tank, as @sec:theory says.\n";

/// The file of the other.
const THEORY: &str = "+++\nmain = \"document.md\"\n\n[[comments]]\nid = 1\ntext = \"Theory.\"\n+++\n\n# Theory {#sec:theory}\n\nSee [@sec:tank]{.comment id=\"1\"} and [@tides].\n";

/// Joins `main` with these files.
fn joined(main: &str, files: &[(&str, &str)]) -> Joined {
    let files: BTreeMap<&str, &str> = files.iter().copied().collect();
    join(main, |name| files.get(name).map(ToString::to_string).ok_or(ChapterFault::NotFound))
}

/// Reads a joined text.
fn document(text: &str) -> Document {
    read(text, &BTreeSet::new()).unwrap_or_else(|error| panic!("{error}\n{text}"))
}

#[test]
fn files_joined_are_one_document_and_are_written_back_to_the_letter() {
    let joined = joined(MAIN, &[("chapters/tank.md", TANK), ("theory.md", THEORY)]);
    assert_eq!(joined.faults, []);
    let whole = document(&joined.text);
    let said: Vec<_> = whole.comments.iter().map(|comment| (comment.id.0, comment.note.text.as_str())).collect();
    assert_eq!(said, [(4, "Main."), (5, "Tank."), (6, "Theory.")]);
    let on: Vec<_> = crate::review(&whole).comments.into_iter().map(|one| (one.comment.id.0, one.quoted)).collect();
    assert_eq!(on[..2], [(4, "the".to_string()), (5, "deep".to_string())]);
    assert_eq!(on[2].0, 6);

    let texts = write_files(&whole).expect("written");
    assert_eq!(texts.main, MAIN);
    assert_eq!(texts.chapters, [("chapters/tank.md".into(), TANK.into()), ("theory.md".into(), THEORY.into())]);
    assert_eq!(write(&whole).expect("written"), joined.text);
}

#[test]
fn a_chapter_that_is_not_there_opens_as_a_title_and_is_never_written() {
    let joined = joined(MAIN, &[("theory.md", THEORY)]);
    assert_eq!(joined.faults, [("chapters/tank.md".to_string(), ChapterFault::NotFound)]);
    let whole = document(&joined.text);
    let BlockKind::Heading(heading) = &whole.blocks()[1].kind else { panic!("a heading") };
    assert_eq!(heading.text.to_plain(), "Chapter not read: chapters/tank.md");
    assert!(whole.chapter_files()[0].unread);
    let texts = write_files(&whole).expect("written");
    assert_eq!(texts.main, MAIN);
    let names: Vec<_> = texts.chapters.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["theory.md"]);
    // The whole text, which a recovery copy holds, has nothing in its place either: read again, that
    // title would be the text of the chapter, and the next save would write it over the file.
    let again = write(&whole).expect("written");
    assert!(!again.contains("not read"), "{again}");
    assert!(document(&again).chapter_files()[0].unread);
}

#[test]
fn what_is_wrong_with_a_chapter_is_told_and_the_rest_opens() {
    let kept = |file: &str| format!("::: {{.chapter file=\"{file}\"}}\n:::\n\n");
    let main = kept("../a.md") + &kept("b.md") + &kept("B.md") + &kept("c.md") + "# End\n";
    let joined = joined(
        &main,
        &[("../a.md", "secret"), ("b.md", "# B\n"), ("B.md", "# B\n"), ("c.md", "+++\ntitle = \"C\"\n+++\n\n# C\n")],
    );
    assert!(!joined.text.contains("secret"));
    let faults: Vec<_> = joined.faults.iter().map(|(name, fault)| (name.as_str(), fault)).collect();
    assert_eq!(faults[..2], [("../a.md", &ChapterFault::Name), ("B.md", &ChapterFault::Twice)]);
    assert!(matches!(faults[2], ("c.md", ChapterFault::Header(why)) if why.contains("title")));
    assert_eq!(document(&joined.text).blocks().len(), 5);
    assert_eq!(write_files(&document(&joined.text)).expect("written").main, main);
}

#[test]
fn a_chapter_written_in_place_stays_there_and_its_file_is_left_alone() {
    let main = "::: {.chapter file=\"a.md\"}\n# Here\n:::\n";
    let joined = joined(main, &[("a.md", "# There\n")]);
    assert_eq!(joined.faults, [("a.md".to_string(), ChapterFault::InPlace)]);
    let texts = write_files(&document(&joined.text)).expect("written");
    assert_eq!((texts.main.as_str(), texts.chapters.len()), ("# Here\n", 0));
}

#[test]
fn a_chapter_that_forgets_to_close_a_block_does_not_take_in_the_next() {
    let main = "::: {.chapter file=\"a.md\"}\n:::\n\n::: {.chapter file=\"b.md\"}\n:::\n";
    for open in ["# A\n\n```\ncode\n", "# A\n\n::: {.proof}\nDone.\n", "# A\n\n:::\n\nMore.\n", "# A\n\n$$\nx\n"] {
        let joined = joined(main, &[("a.md", open), ("b.md", "# B\n")]);
        assert_eq!(joined.faults, [], "{open}");
        let whole = document(&joined.text);
        let ranges: Vec<_> = whole.chapter_files().into_iter().map(|one| (one.file, one.blocks.len() > 1)).collect();
        assert_eq!(ranges, [("a.md", true), ("b.md", false)], "{open}\n{}", joined.text);
    }
}

#[test]
fn a_chapter_without_a_title_keeps_what_it_holds_in_its_file() {
    let whole = document(&joined("::: {.chapter file=\"a.md\"}\n:::\n", &[("a.md", "Words.\n")]).text);
    let texts = write_files(&whole).expect("written");
    assert_eq!(texts.chapters[0].1, "+++\nmain = \"document.md\"\n+++\n\n#\n\nWords.\n");
}

#[test]
fn a_chapter_typed_at_the_end_of_a_file_goes_to_the_main_one() {
    let files = [("a.md", "# A\n\n# New\n\nWords.\n")];
    let whole = document(&joined("::: {.chapter file=\"a.md\"}\n:::\n", &files).text);
    let texts = write_files(&whole).expect("written");
    assert_eq!(texts.main, "::: {.chapter file=\"a.md\"}\n:::\n\n# New\n\nWords.\n");
}

#[test]
fn a_comment_on_two_chapters_goes_with_each_and_one_on_nothing_stays() {
    let source = "+++\n[[comments]]\nid = 2\ntext = \"Both.\"\ndate = \"2026-12-07T14:30:00Z\"\n\n[[comments]]\nid = 7\ntext = \"Lost.\"\n+++\n\n::: {.chapter file=\"a.md\"}\n# [A]{.comment id=\"2\"}\n:::\n\n::: {.chapter file=\"b.md\"}\n# [B]{.comment id=\"2\"}\n:::\n";
    let texts = write_files(&document(source)).expect("written");
    assert!(texts.main.contains("id = 7") && !texts.main.contains("id = 2"), "{}", texts.main);
    let mut files: BTreeMap<_, _> = texts.chapters.iter().cloned().collect();
    let again = |files: &BTreeMap<String, String>| {
        document(&join(&texts.main, |name| files.get(name).cloned().ok_or(ChapterFault::NotFound)).text)
    };
    let notes =
        |whole: &Document| whole.comments.iter().map(|one| (one.id.0, one.note.text.clone())).collect::<Vec<_>>();
    // It is one again, on both passages.
    let whole = again(&files);
    assert_eq!(notes(&whole), [(7, "Lost.".to_string()), (8, "Both.".to_string())]);
    assert_eq!(write_files(&whole).expect("written"), texts);
    // Somebody answered in the file of one chapter, another in the other: both answers are there.
    for (name, said, date) in [("a.md", "Late.", "2026-12-09T08:00:00Z"), ("b.md", "Early.", "2026-12-08T08:00:00Z")] {
        let text = files.get_mut(name).expect("a file");
        let reply = format!("[[comments.replies]]\ntext = \"{said}\"\ndate = \"{date}\"\n+++\n\n");
        *text = text.replacen("+++\n\n", &reply, 1);
    }
    let whole = again(&files);
    let replies: Vec<_> = whole.comments[1].replies.iter().map(|reply| reply.text.as_str()).collect();
    assert_eq!((whole.comments.len(), replies), (2, vec!["Early.", "Late."]));
    // Without a date nobody can say that they are one.
    files.values_mut().for_each(|text| *text = text.replace("date = \"2026-12-07T14:30:00Z\"\n", ""));
    assert_eq!(again(&files).comments.len(), 3);
}

#[test]
fn a_number_written_twice_costs_no_word() {
    let twice = "+++\nmain = \"document.md\"\n\n[[comments]]\nid = 3\ntext = \"One.\"\n\n[[comments]]\nid = 3\ntext = \"Two.\"\n+++\n\n# [Here]{.comment id=\"3\"}\n\nAnd [there]{.comment id=\"3\"}.\n";
    let whole = document(&joined("::: {.chapter file=\"a.md\"}\n:::\n", &[("a.md", twice)]).text);
    let notes: Vec<_> = whole.comments.iter().map(|one| (one.id.0, one.note.text.as_str())).collect();
    assert_eq!(notes, [(1, "One."), (2, "Two.")]);
    let texts = write_files(&whole).expect("written");
    assert!(texts.main.contains("Two.") && texts.chapters[0].1.contains("One."), "{texts:?}");
    assert!(
        texts.chapters[0].1.ends_with("# [Here]{.comment id=\"1\"} {}\n\nAnd [there]{.comment id=\"1\"}.\n"),
        "{}",
        texts.chapters[0].1
    );
}

#[test]
fn a_mark_whose_comment_is_lost_does_not_become_the_mark_of_a_comment_of_a_chapter() {
    let main = "The [tank]{.comment id=\"1\"} is deep.\n\n::: {.chapter file=\"theory.md\"}\n:::\n";
    let whole = document(&joined(main, &[("theory.md", THEORY)]).text);
    let notes: Vec<_> = whole.comments.iter().map(|one| (one.id.0, one.note.text.as_str())).collect();
    assert_eq!(notes, [(2, "Theory.")]);
}

#[test]
fn a_chapter_read_again_leaves_the_others_and_their_comments_as_they_are() {
    let whole = document(&joined(MAIN, &[("chapters/tank.md", TANK), ("theory.md", THEORY)]).text);
    let files = BTreeSet::from(["theory.md".to_string()]);
    let theirs = THEORY.replace("See", "Look at");
    let mut asked = Vec::new();
    let again = read_again(&whole, &files, |name| {
        asked.push(name.to_string());
        Ok(theirs.clone())
    });
    let again = again.expect("written");
    assert_eq!((asked, again.faults), (vec!["theory.md".to_string()], vec![]));
    let texts = write_files(&document(&again.text)).expect("written");
    assert_eq!(texts.main, MAIN);
    assert_eq!(texts.chapters, [("chapters/tank.md".into(), TANK.into()), ("theory.md".into(), theirs)]);
    // The comments of the others keep their numbers: what can be undone names them.
    let numbers = |text: &str| document(text).comments.iter().map(|one| one.id.0).collect::<Vec<_>>();
    assert_eq!(numbers(&again.text)[..2], [4, 5]);
}

#[test]
fn the_title_of_a_chapter_not_read_may_be_marked_as_removed_and_its_file_is_still_not_written() {
    let mut whole = document(&joined(MAIN, &[("theory.md", THEORY)]).text);
    whole.meta.track_changes = true;
    let ranks = whole.chapter_files()[0].blocks.clone();
    let id = whole.blocks()[ranks.start].id;
    let stamp = crate::edit::Stamp { author: "Ana".into(), date: String::new() };
    crate::edit::Editor::new(&mut whole, stamp).remove_block(id).expect("marked");
    assert!(whole.chapter_files()[0].unread);
    whole.meta.track_changes = false;
    let texts = write_files(&whole).expect("written");
    assert_eq!((texts.main.as_str(), texts.chapters.len()), (MAIN, 1));
}

#[test]
fn a_comment_on_the_title_of_a_chapter_not_read_is_kept_with_the_text_of_the_document() {
    let mut whole = document(&joined(MAIN, &[("theory.md", THEORY)]).text);
    let title = whole.blocks()[whole.chapter_files()[0].blocks.start].id;
    let span = crate::edit::Span::body(title, 0, 7);
    let stamp = crate::edit::Stamp { author: "Ana".into(), date: String::new() };
    crate::edit::Editor::new(&mut whole, stamp).add_comment(&span, "Where is it?").expect("added");
    assert!(write_files(&whole).expect("written").main.contains("Where is it?"));
}

#[test]
fn a_block_of_a_chapter_file_has_its_place_in_the_joined_text() {
    let source =
        "Before.\n\n::: {.chapter file=\"chapters/tank.md\"}\n# The tank\n\nLong.\n:::\n\n# The end\n\nAfter.\n";
    let document = crate::format::read(source, &BTreeSet::new()).expect("a readable document");
    let (text, places) = crate::format::write_placed(&document).expect("a writable document");
    assert_eq!(text, source);
    assert_eq!(
        places.iter().map(|(block, _)| *block).collect::<Vec<_>>(),
        document.blocks().iter().map(|block| block.id).collect::<Vec<_>>()
    );
    let shown: Vec<&str> = places.iter().map(|(_, place)| &text[place.clone()]).collect();
    assert_eq!(shown, ["Before.", "# The tank", "Long.", "# The end", "After."]);
}
