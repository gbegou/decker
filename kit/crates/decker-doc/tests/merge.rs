//! Two people change the same document, and their copies are made one: case by case, what each of them finds.
//!
//! The rule is told in `docs/dev/architecture/sharing.md`: nothing either wrote is gone unless one of them is asked.
//! `merge_laws.rs` tries it on documents made at random.

use std::collections::BTreeSet;

use decker_doc::edit::{Decision, Editor, Scope, Stamp};
use decker_doc::{format, merge, review, Document, Merged};

/// A document from its text.
fn read(source: &str) -> Document {
    format::read(source, &BTreeSet::new()).expect("a document")
}

/// The text of a document.
fn write(document: &Document) -> String {
    format::write(document).expect("written")
}

/// Ours with the changes of Ben, who has theirs.
fn received(base: &str, ours: &str, theirs: &str) -> Merged {
    let stamp = Stamp { author: "Ben".into(), date: "2026-12-27T10:00:00Z".into() };
    merge(&read(base), &read(ours), &read(theirs), &stamp)
}

/// The text once every tracked change is decided.
fn decided(merged: &Merged, decision: Decision) -> String {
    let mut document = merged.document.clone();
    Editor::new(&mut document, Stamp::default()).decide(&Scope::All, decision).expect("decided");
    write(&document)
}

/// Checks a merge without a choice to make: what accepting all gives, and that rejecting all gives ours back.
#[track_caller]
fn both_apply(base: &str, ours: &str, theirs: &str, both: &str) -> Merged {
    let merged = received(base, ours, theirs);
    assert_eq!(decided(&merged, Decision::Accept), as_written(both), "\n{}", write(&merged.document));
    assert_eq!(decided(&merged, Decision::Reject), write(&read(ours)));
    assert_eq!(merged.conflicts, 0, "{}", write(&merged.document));
    merged
}

/// Checks a merge with one choice to make: accepting gives `theirs`, rejecting gives ours back.
#[track_caller]
fn a_choice(base: &str, ours: &str, theirs: &str, accepted: &str) -> Merged {
    let merged = received(base, ours, theirs);
    assert_eq!(decided(&merged, Decision::Accept), as_written(accepted), "\n{}", write(&merged.document));
    assert_eq!(decided(&merged, Decision::Reject), write(&read(ours)));
    assert_eq!(merged.conflicts, 1, "{}", write(&merged.document));
    merged
}

#[test]
fn changes_in_two_sentences_of_a_paragraph_both_apply() {
    let base = "The section was tested in September. It was found by camera. All is well.\n";
    let merged = both_apply(
        base,
        "The section was tested in May 2026. It was found by camera. All is well.\n",
        "The section was tested in September. It was found by infrared camera. All is well.\n",
        "The section was tested in May 2026. It was found by infrared camera. All is well.\n",
    );
    assert_eq!(merged.same_sentence, 0);
    // Only what they changed is a change to review.
    let changes = review(&merged.document).changes;
    assert_eq!(changes.len(), 1, "{changes:?}");
    assert_eq!((changes[0].words.trim(), changes[0].revision.author.as_str()), ("infrared", "Ben"));
}

#[test]
fn a_sentence_each_added_at_the_same_place_is_there_twice_and_no_choice() {
    both_apply(
        "The tank is deep.\n",
        "The tank is deep. Ours is new.\n",
        "The tank is deep. Theirs is too.\n",
        "The tank is deep. Ours is new. Theirs is too.\n",
    );
}

#[test]
fn words_apart_in_one_sentence_both_apply_and_the_sentence_is_counted() {
    let merged = both_apply(
        "The old pump of the tank runs well in winter.\n",
        "The new pump of the tank runs well in winter.\n",
        "The old pump of the tank runs well in summer.\n",
        "The new pump of the tank runs well in summer.\n",
    );
    assert_eq!(merged.same_sentence, 1);
}

#[test]
fn the_same_words_changed_by_both_are_a_choice() {
    a_choice(
        "The flow is laminar over half of the chord.\n",
        "The flow is laminar over 0.52 of the chord.\n",
        "The flow is laminar over about 50 % of the chord.\n",
        "The flow is laminar over about 50 % of the chord.\n",
    );
}

#[test]
fn words_next_to_each_other_are_one_choice_so_that_grammar_holds() {
    a_choice("The wave is high.\n", "The waves are high.\n", "The wave was high.\n", "The wave was high.\n");
}

#[test]
fn a_number_and_its_unit_are_never_half_of_each() {
    a_choice("It is 10 m long.\n", "It is 12 m long.\n", "It is 10 km long.\n", "It is 10 km long.\n");
    a_choice("It is 10.5 m long.\n", "It is 11.5 m long.\n", "It is 10.7 m long.\n", "It is 10.7 m long.\n");
}

#[test]
fn a_sentence_one_removed_and_the_other_changed_is_a_choice() {
    a_choice(
        "The tank is deep. It says little. The end.\n",
        "The tank is deep. It says a lot. The end.\n",
        "The tank is deep. The end.\n",
        "The tank is deep. The end.\n",
    );
}

#[test]
fn a_replacement_tracked_by_them_arrives_as_they_made_it() {
    let tracked = "The tunnel has [three]{.deletion author=\"Cleo\" date=\"2026-12-20T09:00:00Z\"}\
                   [four]{.insertion author=\"Cleo\" date=\"2026-12-20T09:00:00Z\"} screens.\n";
    let merged = received("The tunnel has three screens.\n", "The tunnel has three screens.\n", tracked);
    assert_eq!(write(&merged.document), tracked);
    assert_eq!(merged.conflicts, 0);
}

#[test]
fn what_one_accepted_or_refused_is_decided_for_the_other_too() {
    let waits = "The [very ]{.insertion author=\"Cleo\"}deep [cold ]{.deletion author=\"Cleo\"}tank.\n";
    let accepted = received(waits, waits, "The very deep tank.\n");
    assert_eq!((write(&accepted.document).as_str(), accepted.conflicts), ("The very deep tank.\n", 0));
    let refused = received(waits, waits, "The deep cold tank.\n");
    assert_eq!((write(&refused.document).as_str(), refused.conflicts), ("The deep cold tank.\n", 0));
    // We refused what they accepted: somebody has to choose.
    let merged = received(waits, "The deep cold tank.\n", "The very deep tank.\n");
    assert!(merged.conflicts > 0);
    assert_eq!(decided(&merged, Decision::Reject), "The deep cold tank.\n");
    assert_eq!(decided(&merged, Decision::Accept), "The very deep tank.\n");
}

#[test]
fn what_waits_from_the_last_time_is_not_received_again() {
    // We received "cold" and did not decide yet. Their text has it for good, and the base of the next time is theirs.
    let ours = "The [cold ]{.insertion author=\"Ben\"}tank is deep.\n";
    let merged = received("The cold tank is deep.\n", ours, "The cold tank is very deep.\n");
    let very = "The [cold ]{.insertion author=\"Ben\"}tank is \
                [very ]{.insertion author=\"Ben\" date=\"2026-12-27T10:00:00Z\"}deep.\n";
    assert_eq!(write(&merged.document), very);
    // They change the word that waits: the new one takes its place.
    let merged = received("The cold tank is deep.\n", ours, "The icy tank is deep.\n");
    assert_eq!(decided(&merged, Decision::Accept), "The icy tank is deep.\n");
    assert_eq!(decided(&merged, Decision::Reject), "The tank is deep.\n");
}

/// A table of instruments, with these rows after its header.
fn table(rows: &str) -> String {
    format!("| Quantity | Range | Uncertainty |\n|---|---|---|\n{rows}\n\n: Instruments. {{#tab:inst}}\n")
}

/// The text decker writes for a source.
fn as_written(source: &str) -> String {
    write(&read(source))
}

#[test]
fn a_row_each_added_to_a_table_are_both_there_and_can_be_refused() {
    let rows = "| Pressure | 2 kPa | 3 Pa |\n| Heat | 300 K | 0.2 K |";
    let merged = received(
        &table(rows),
        &table(&format!("{rows}\n| Angle | 10 deg | 0.02 deg |")),
        &table(&format!("{rows}\n| Shear | 10 kHz | none |")),
    );
    assert_eq!(merged.conflicts, 0);
    let both = format!("{rows}\n| Angle | 10 deg | 0.02 deg |\n| Shear | 10 kHz | none |");
    assert_eq!(decided(&merged, Decision::Accept), as_written(&table(&both)));
    let ours = format!("{rows}\n| Angle | 10 deg | 0.02 deg |");
    assert_eq!(decided(&merged, Decision::Reject), as_written(&table(&ours)), "the row refused leaves no empty one");
}

#[test]
fn a_blank_row_they_filled_is_blank_again_when_it_is_refused() {
    let before = table("| Pressure | 2 kPa | 3 Pa |\n|  |  |  |\n| Heat | 300 K | 0.2 K |");
    let after = table("| Pressure | 2 kPa | 3 Pa |\n| Shear | 10 kHz | none |\n| Heat | 300 K | 0.2 K |");
    let merged = both_apply(&before, &before, &after, &after);
    // The file says which rows are new: the same holds once it was read again.
    let merged = Merged { document: read(&write(&merged.document)), ..merged };
    assert_eq!(decided(&merged, Decision::Reject), as_written(&before));
    let more = table("| Pressure | 2 kPa | 3 Pa |\n|  |  |  |\n| Angle | 10 deg | 1 deg |\n| Heat | 300 K | 0.2 K |");
    let merged = both_apply(&before, &before, &more, &more);
    assert!(write(&merged.document).contains("revised-rows=\"3\""), "{}", write(&merged.document));
    let merged = Merged { document: read(&write(&merged.document)), ..merged };
    assert_eq!(decided(&merged, Decision::Reject), as_written(&before));
    assert!(!decided(&merged, Decision::Accept).contains("revised-rows"), "decided, it is a row like the others");
}

#[test]
fn their_new_row_follows_our_order_of_columns() {
    let rows = "| Pressure | 2 kPa | 3 Pa |\n| Heat | 300 K | 0.2 K |";
    let turned = |more: &str| {
        format!(
            "| Quantity | Uncertainty | Range |\n|---|---|---|\n| Pressure | 3 Pa | 2 kPa |\n\
             | Heat | 0.2 K | 300 K |{more}\n\n: Instruments. {{#tab:inst}}\n"
        )
    };
    let more = table(&format!("{rows}\n| Angle | 10 deg | 0.02 deg |"));
    let merged = received(&table(rows), &turned(""), &more);
    let both = as_written(&turned("\n| Angle | 0.02 deg | 10 deg |"));
    assert_eq!((decided(&merged, Decision::Accept), merged.conflicts), (both.clone(), 0));

    // The other way round, the columns take their order, and the answer says so.
    let merged = received(&table(rows), &more, &turned(""));
    assert_eq!((decided(&merged, Decision::Accept), merged.conflicts), (both, 0));
    assert_eq!(merged.moved, ["The rows or the columns of Table 1 are in another order"]);
}

#[test]
fn two_cells_of_one_row_both_apply_and_one_cell_changed_twice_is_a_choice() {
    let merged = received(
        &table("| Heat | 300 K | 0.2 K |"),
        &table("| Heat | 310 K | 0.2 K |"),
        &table("| Heat | 300 K | 0.5 K |"),
    );
    assert_eq!(decided(&merged, Decision::Accept), as_written(&table("| Heat | 310 K | 0.5 K |")));
    assert_eq!(merged.conflicts, 0);
    let merged = received(
        &table("| Heat | 300 K | 0.2 K |"),
        &table("| Heat | 310 K | 0.2 K |"),
        &table("| Heat | 320 K | 0.2 K |"),
    );
    assert_eq!(decided(&merged, Decision::Accept), as_written(&table("| Heat | 320 K | 0.2 K |")));
    assert_eq!(merged.conflicts, 1);
}

#[test]
fn a_row_one_removed_and_the_other_changed_is_a_choice() {
    let rows = "| Pressure | 2 kPa | 3 Pa |\n| Heat | 300 K | 0.2 K |\n| Angle | 10 deg | 0.02 deg |";
    let changed = rows.replace("300 K", "310 K");
    let without = "| Pressure | 2 kPa | 3 Pa |\n| Angle | 10 deg | 0.02 deg |";
    let here = received(&table(rows), &table(&changed), &table(without));
    let there = received(&table(rows), &table(without), &table(&changed));
    assert_eq!((here.conflicts, there.conflicts), (1, 1));
    assert_eq!(decided(&here, Decision::Accept), as_written(&table(without)));
    assert_eq!(decided(&here, Decision::Reject), as_written(&table(&changed)));
    assert_eq!(decided(&there, Decision::Accept), as_written(&table(&changed)));
    assert_eq!(decided(&there, Decision::Reject), as_written(&table(without)));
}

#[test]
fn a_column_they_added_reaches_the_row_we_added() {
    let with = |head: &str, rows: &str| {
        format!("| Quantity | Range |{head}\n|---|---|{}\n{rows}\n", if head.is_empty() { "" } else { "---|" })
    };
    let merged = received(
        &with("", "| Heat | 300 K |"),
        &with("", "| Heat | 300 K |\n| Angle | 10 deg |"),
        &with(" Error |", "| Heat | 300 K | 0.2 K |"),
    );
    let both = with(" Error |", "| Heat | 300 K | 0.2 K |\n| Angle | 10 deg | |");
    assert_eq!((decided(&merged, Decision::Accept), merged.conflicts), (as_written(&both), 0));
    assert_eq!(decided(&merged, Decision::Reject), as_written(&with("", "| Heat | 300 K |\n| Angle | 10 deg |")));
}

const SECTIONS: &str = "# Setup\n\nThe tunnel is short and wide.\n\n# Matrix\n\nThe runs cover four speeds.\n\n\
                        The order was free.\n\n# Results\n\nThe speed is high.\n";

#[test]
fn a_section_they_moved_moves_with_what_we_wrote_in_it() {
    let moved = "# Setup\n\nThe tunnel is short and wide.\n\n# Results\n\nThe speed is high.\n\n# Matrix\n\n\
                 The runs cover four speeds.\n\nThe order was free.\n";
    let ours = SECTIONS.replace("four speeds.", "four speeds and five angles.").replace("free.\n", "free.\n\nOurs.\n");
    let merged = received(SECTIONS, &ours, moved);
    let both = moved.replace("four speeds.", "four speeds and five angles.").replace("free.\n", "free.\n\nOurs.\n");
    assert_eq!((write(&merged.document), merged.conflicts), (both.clone(), 0));
    assert_eq!(merged.moved.len(), 1, "{:?}", merged.moved);

    // We moved it, and they wrote in it: their words are where the section is now.
    let theirs = SECTIONS.replace("four speeds.", "four speeds and five angles.");
    let merged = received(SECTIONS, moved, &theirs);
    let both = moved.replace("four speeds.", "four speeds and five angles.");
    assert_eq!((decided(&merged, Decision::Accept), merged.conflicts, merged.moved), (both, 0, Vec::new()));
}

#[test]
fn a_move_is_told_with_the_numbers_the_pages_had() {
    let text =
        "# A\n\nWords of the first.\n\n# B\n\nWords of the second.\n\n# C\n\nWords of the third.\n\nMore of it.\n";
    let moved =
        "# B\n\nWords of the second.\n\n# C\n\nWords of the third.\n\nMore of it.\n\n# A\n\nWords of the first.\n";
    assert_eq!(received(text, text, moved).moved, ["Section 1 moved after Section 3"]);
    let first =
        "# C\n\nWords of the third.\n\nMore of it.\n\n# A\n\nWords of the first.\n\n# B\n\nWords of the second.\n";
    let told = received(text, text, first).moved;
    assert!(told == ["Section 3 moved to the start"] || told == ["Section 1 moved after Section 3"], "{told:?}");
}

#[test]
fn a_picture_they_replaced_takes_the_caption_we_wrote() {
    let figure = |caption: &str, file: &str| format!("![{caption}](figures/{file}){{#fig:setup}}\n\nSee @fig:setup.\n");
    let merged = both_apply(
        &figure("The model.", "a.png"),
        &figure("The model, with the probe.", "a.png"),
        &figure("The model.", "b.png"),
        &figure("The model, with the probe.", "b.png"),
    );
    assert_eq!(merged.document.blocks().len(), 3, "the old figure struck, the new one inserted");
}

#[test]
fn a_paragraph_one_removed_and_the_other_changed_or_commented_is_a_choice() {
    let base = "One here.\n\nIt says little, and nobody reads it.\n\nEnd.\n";
    let without = "One here.\n\nEnd.\n";
    let changed = base.replace("nobody", "everybody");
    a_choice(base, &changed, without, without);
    a_choice(base, without, &changed, &changed);

    let commented = format!(
        "+++\n[[comments]]\nid = 1\nauthor = \"Ben\"\ndate = \"2026-12-27T09:00:00Z\"\ntext = \"Keep this.\"\n+++\n\n{}",
        base.replace("It says little", "[It says little]{.comment id=\"1\"}")
    );
    let merged = received(base, without, &commented);
    assert_eq!(merged.conflicts, 1);
    let found = review(&merged.document).comments;
    assert_eq!(found[0].quoted, "It says little", "the comment has its place");
    let merged = received(base, &commented, without);
    assert_eq!((merged.conflicts, review(&merged.document).comments[0].quoted.as_str()), (1, "It says little"));
}

#[test]
fn a_comment_on_words_we_removed_brings_them_back() {
    let base = "The tank is deep and cold. The end.\n";
    let commented = "+++\n[[comments]]\nid = 1\nauthor = \"Ben\"\ntext = \"How cold?\"\n+++\n\n\
                     The tank is deep [and cold]{.comment id=\"1\"}. The end.\n";
    let merged = received(base, "The tank is deep. The end.\n", commented);
    assert_eq!(merged.conflicts, 1);
    assert_eq!(review(&merged.document).comments[0].quoted, "and cold");
}

#[test]
fn a_reference_follows_the_label_the_other_renamed() {
    let figure = |label: &str, more: &str| format!("![The model.](a.png){{#{label}}}\n\nThe order was free{more}.\n");
    for (ours, theirs) in [
        (figure("fig:tunnel", ""), figure("fig:setup", ", see @fig:setup")),
        (figure("fig:setup", ", see @fig:setup"), figure("fig:tunnel", "")),
    ] {
        let merged = received(&figure("fig:setup", ""), &ours, &theirs);
        assert_eq!(decided(&merged, Decision::Accept), figure("fig:tunnel", ", see @fig:tunnel"));
        assert_eq!(merged.conflicts, 0);
    }
}

/// A document with a comment on its first word.
fn with_comment(resolved: bool, replies: &[(&str, &str)]) -> String {
    let replies: String = replies
        .iter()
        .map(|(date, text)| format!("[[comments.replies]]\nauthor = \"A\"\ndate = \"{date}\"\ntext = \"{text}\"\n"))
        .collect();
    let resolved = if resolved { "resolved = true\n" } else { "" };
    format!(
        "+++\n[[comments]]\nid = 1\nauthor = \"Ben\"\ndate = \"2026-12-01T09:00:00Z\"\ntext = \"Which one?\"\n\
         {resolved}{replies}+++\n\n[Wind]{{.comment id=\"1\"}} tunnel.\n"
    )
}

#[test]
fn replies_of_both_and_what_one_resolved_arrive() {
    let (first, second) = (("2026-12-02T09:00:00Z", "The fast one."), ("2026-12-03T09:00:00Z", "The slow one."));
    let merged = received(&with_comment(false, &[]), &with_comment(false, &[second]), &with_comment(true, &[first]));
    let comments = &merged.document.comments;
    let said: Vec<&str> = comments[0].replies.iter().map(|reply| reply.text.as_str()).collect();
    assert_eq!((comments.len(), said, comments[0].resolved), (1, vec!["The fast one.", "The slow one."], true));
    assert_eq!(merged.conflicts, 0);

    // One opened it again; the other did nothing to it.
    let merged = received(&with_comment(true, &[]), &with_comment(false, &[]), &with_comment(true, &[]));
    assert!(!merged.document.comments[0].resolved);
}

#[test]
fn a_comment_one_deleted_is_gone_unless_the_other_answered_it() {
    let reply = [("2026-12-02T09:00:00Z", "The fast one.")];
    let without = "Wind tunnel.\n";
    let gone = received(&with_comment(false, &[]), &with_comment(false, &[]), without);
    assert_eq!(write(&gone.document), without);
    for (ours, theirs) in
        [(with_comment(false, &reply), without.to_string()), (without.to_string(), with_comment(false, &reply))]
    {
        let kept = received(&with_comment(false, &[]), &ours, &theirs);
        let comments = review(&kept.document).comments;
        assert_eq!((comments.len(), comments[0].quoted.as_str()), (1, "Wind"));
    }
}

#[test]
fn a_footnote_both_changed_has_the_words_of_both() {
    both_apply(
        "Deep water^[Measured in May. By hand.].\n",
        "Deep water^[Measured in June. By hand.].\n",
        "Deep water^[Measured in May. By machine.].\n",
        "Deep water^[Measured in June. By machine.].\n",
    );
}

#[test]
fn a_formula_both_changed_is_a_choice_shown_as_two() {
    let formula = |source: &str| format!("Before.\n\n$$ {source} $$ {{#eq:energy}}\n\nAfter.\n");
    a_choice(&formula("E = m"), &formula("E = m c"), &formula("E = m c^2"), &as_written(&formula("E = m c^2")));
}

#[test]
fn a_style_each_gave_to_a_word_is_there_twice() {
    let merged = received("The deep tank.\n", "The **deep** tank.\n", "The *deep* tank.\n");
    assert_eq!(write(&merged.document), "The ***deep*** tank.\n");
}

#[test]
fn one_block_put_in_two_editions_is_a_choice_and_never_in_both() {
    let of = |only: &str| format!("One.\n\n::: {{only=\"{only}\"}}\nThe cost.\n:::\n\nTwo.\n");
    let merged = a_choice("One.\n\nThe cost.\n\nTwo.\n", &of("internal"), &of("client"), &of("client"));
    let blocks = merged.document.blocks();
    assert!(blocks.iter().all(|block| block.attrs.only.len() < 2), "{}", write(&merged.document));
    // One of the two alone is taken without a question, and stays with the words the other changed.
    let theirs = "One.\n\nThe cost is high.\n\nTwo.\n";
    let both = of("internal").replace("cost", "cost is high");
    both_apply("One.\n\nThe cost.\n\nTwo.\n", &of("internal"), theirs, &both);
}

#[test]
fn a_paragraph_joined_by_one_and_given_a_tag_by_the_other_is_a_choice() {
    let base = "One tank stands.\n\nThe cost is high.\n\nTwo.\n";
    let joined = "One tank stands. The cost is high.\n\nTwo.\n";
    let tagged = "One tank stands.\n\n::: {only=\"internal\"}\nThe cost is high.\n:::\n\nTwo.\n";
    for (ours, theirs) in [(joined, tagged), (tagged, joined)] {
        let merged = received(base, ours, theirs);
        assert_eq!(merged.conflicts, 1, "{}", write(&merged.document));
    }
}

#[test]
fn a_sentence_both_took_out_is_no_choice_where_one_of_them_added_another() {
    let merged = both_apply(
        "It b1.\n\nIt b2 m. It b3 the.\n",
        "It b1.\n\nIt b2 m.\n",
        "It b1.\n\nIt their2 falls. It b2 m.\n",
        "It b1.\n\nIt their2 falls. It b2 m.\n",
    );
    assert_eq!(merged.same_sentence, 0);
}
