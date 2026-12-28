//! Two people change the title block, the pictures or the layout of the same document: what both changed differently
//! waits for a choice, and the rest is there from both. The text is in `merge.rs`.

use std::collections::BTreeSet;

use decker_doc::edit::{Decision, Editor, Scope, Stamp};
use decker_doc::{format, merge, review, DifferenceOf, Document, Merged};

/// A document from its header.
fn read(header: &str) -> Document {
    format::read(&format!("+++\n{header}+++\n\nWater.\n"), &BTreeSet::new()).expect("a document")
}

/// Ours with the changes of Ben, who has theirs.
fn received(base: &str, ours: &str, theirs: &str) -> Merged {
    let stamp = Stamp { author: "Ben".into(), date: "2026-12-27T10:00:00Z".into() };
    merge(&read(base), &read(ours), &read(theirs), &stamp)
}

/// The document a merge gives must be the one of this header, with nothing to choose.
#[track_caller]
fn both_apply(base: &str, ours: &str, theirs: &str, both: &str) {
    for (ours, theirs) in [(ours, theirs), (theirs, ours)] {
        let merged = received(base, ours, theirs);
        let (got, wanted) = (format::write(&merged.document), format::write(&read(both)));
        assert_eq!((got.expect("written"), merged.differences), (wanted.expect("written"), 0));
    }
}

#[test]
fn fields_changed_by_one_and_things_added_by_both_are_all_there() {
    both_apply(
        "title = \"Waves\"\n",
        "title = \"Waves\"\ndate = \"May\"\n",
        "title = \"Shocks\"\n",
        "title = \"Shocks\"\ndate = \"May\"\n",
    );
    let merged = received(
        "keywords = [\"ice\", \"water\"]\nbibliography = [\"a.bib\"]\n",
        "keywords = [\"ice\", \"water\", \"tank\"]\nbibliography = [\"a.bib\", \"ours.bib\"]\n",
        "keywords = [\"water\", \"shock\"]\nbibliography = [\"a.bib\", \"theirs.bib\"]\n",
    );
    assert_eq!(merged.document.meta.keywords, ["water", "tank", "shock"]);
    assert_eq!(merged.document.meta.bibliography, ["a.bib", "ours.bib", "theirs.bib"]);
    assert_eq!(merged.differences, 0);
}

#[test]
fn a_line_both_changed_stays_ours_and_theirs_can_be_taken_after() {
    let base = "date = \"May\"\n\n[[authors]]\nname = \"Ana\"\n";
    let ours = "date = \"June\"\n\n[[authors]]\nname = \"Ana Le Gall\"\n";
    let theirs = "date = \"July\"\n\n[[authors]]\nname = \"Ana\"\n\n[[authors]]\nname = \"Ben\"\n";
    let merged = received(base, ours, theirs);
    assert_eq!((merged.differences, merged.conflicts), (2, 0));
    let mut document = merged.document;
    assert_eq!((document.meta.date.as_str(), document.meta.authors.len()), ("June", 1));
    // They are kept in the file, and shown with ours beside.
    document = format::read(&format::write(&document).expect("written"), &BTreeSet::new()).expect("read");
    let shown = review(&document).differences;
    assert_eq!(shown.iter().map(|one| one.difference.name.as_str()).collect::<Vec<_>>(), ["date", "authors"]);
    assert_eq!(shown[0].ours.as_deref(), Some("date = \"June\"\n"));
    assert_eq!(
        (shown[0].difference.theirs.as_deref(), shown[0].difference.author.as_str()),
        (Some("date = \"July\"\n"), "Ben")
    );
    let taken = document.meta_with_theirs(&shown[1].difference, &BTreeSet::new()).expect("it is read");
    assert_eq!((taken.authors.len(), taken.date.as_str()), (2, "June"));
    // The same thing changed once more takes the place of what waited.
    document.add_differences(vec![shown[0].difference.clone()]);
    assert_eq!(document.differences.len(), 2);
}

#[test]
fn a_caption_and_a_credit_of_one_picture_are_joined_and_two_captions_are_a_choice() {
    let of = |caption: &str, credit: &str| {
        format!("[[pictures]]\nfile = \"a.png\"\ncaption = \"{caption}\"\ncredit = \"{credit}\"\n")
    };
    both_apply(&of("A tank", ""), &of("A tank", "Ifremer"), &of("The tank", ""), &of("The tank", "Ifremer"));
    both_apply("", "", &of("A tank", ""), &of("A tank", ""));
    let merged = received(&of("A tank", ""), &of("Our tank", ""), &of("The tank", ""));
    assert_eq!(merged.document.meta.pictures[0].caption.to_plain(), "Our tank");
    let difference = &merged.document.differences[0];
    assert_eq!((difference.of, difference.name.as_str()), (DifferenceOf::Picture, "a.png"));
    assert!(difference.theirs.as_deref().is_some_and(|text| text.contains("The tank")));
}

#[test]
fn options_of_the_layout_both_changed_wait_as_a_proposal_and_the_others_are_joined() {
    let layout = |rest: &str| format!("[layout]\nbase = \"JFM\"\n{rest}");
    let base = layout("");
    both_apply(
        &base,
        &layout("\n[layout.text]\nsize = \"12pt\"\n"),
        &layout("\n[layout.page]\ncolumns = 2\n"),
        &layout("\n[layout.text]\nsize = \"12pt\"\n\n[layout.page]\ncolumns = 2\n"),
    );
    let theirs = layout("\n[layout.text]\nsize = \"9pt\"\n\n[layout.page]\ncolumns = 2\n");
    let merged = received(&base, &layout("\n[layout.text]\nsize = \"12pt\"\n"), &theirs);
    assert_eq!((merged.differences, merged.document.proposals.len()), (1, 1));
    let size = |document: &Document| document.layout.to_table().expect("written")["text"]["size"].to_string();
    assert_eq!(size(&merged.document), "\"12pt\"");
    let mut document = merged.document;
    let id = document.proposals[0].id;
    Editor::new(&mut document, Stamp::default()).decide(&Scope::Layout(id), Decision::Accept).expect("it applies");
    assert_eq!(document.layout, read(&theirs).layout);
}

#[test]
fn what_one_of_them_chose_does_not_come_back_from_the_other_copy() {
    let waits = "title = \"Waves\"\n\n[[differences]]\nid = 1\nof = \"title\"\nname = \"title\"\nauthor = \"Eve\"\n\
                 theirs = \"title = \\\"Ice\\\"\"\n\n[[proposals]]\nid = 1\nlabel = \"Wide\"\n\n\
                 [[proposals.changes]]\npath = [\"page\", \"width\"]\nto = \"10cm\"\n";
    let waiting = |document: &Document| (document.differences.len(), document.proposals.len());
    assert_eq!(waiting(&read(waits)), (1, 1), "the header is read");
    let chosen = "title = \"Waves\"\n";
    assert_eq!(waiting(&received(waits, chosen, waits).document), (0, 0));
    assert_eq!(waiting(&received(waits, waits, waits).document), (1, 1));
    assert_eq!(waiting(&received(chosen, chosen, waits).document), (1, 1));
    // A proposal they decided is decided here. A choice between two files is made in each folder.
    assert_eq!(waiting(&received(waits, waits, chosen).document), (1, 0));
}
