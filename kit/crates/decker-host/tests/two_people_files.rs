//! Two people change the files beside one document, and exchange it: the bibliography, the notations, the pictures,
//! the title block. Nothing either wrote is gone, and nothing is sent before the choices are made.

use serde_json::json;

use crate::two_people::{Ana, Ben, Two};

const DOE: &str = "@book{doe, title = {Waves}, year = 2001}\n";
const ROE: &str = "@article{roe1981, title = {Approximate Riemann solvers}, year = 1981}\n";
const DEPTH: &str = "[notations.depth]\nsymbol = \"h\"\n";

/// A document with a bibliography and notations.
const TEXT: &str =
    "+++\ntitle = \"The tank\"\nbibliography = [\"refs.bib\"]\n+++\n\nThe water [@doe] is $depth$ deep.\n\n\
                    ![A tank.](tank.svg){#fig:tank}\n\nIt is cold.\n";

/// Ana and Ben with that document.
fn two() -> Two {
    Two::with(
        TEXT,
        &[("refs.bib", DOE), ("notations.toml", DEPTH), ("tank.svg", "<svg/>"), ("data.csv", "1\n2\n3\n4\n")],
    )
}

#[test]
fn entries_and_notations_added_by_both_are_all_there() {
    let two = two();
    two.put(Ana, "refs.bib", &format!("{DOE}\n{ROE}"));
    two.put(Ana, "notations.toml", &format!("{DEPTH}\n[notations.speed]\nsymbol = \"U\"\n"));
    two.edit(Ana, "It is cold.", "It is cold [@roe1981] at $speed$.");
    two.put(Ben, "refs.bib", &format!("{DOE}\n@book{{ito, title = {{Ice}}}}\n"));
    two.put(Ben, "notations.toml", &format!("{DEPTH}\n[notations.width]\nsymbol = \"b\"\n"));
    let received = two.meet();
    assert_eq!((&received["differences"], &received["conflicts"]), (&json!(0), &json!(0)), "{received}");
    two.agree();
    for who in [Ana, Ben] {
        let (entries, notations) = (two.file(who, "refs.bib"), two.file(who, "notations.toml"));
        assert!(["{doe,", "{roe1981,", "{ito,"].iter().all(|key| entries.matches(key).count() == 1), "{entries}");
        assert!(["depth", "speed", "width"].iter().all(|name| notations.contains(&format!(".{name}]"))), "{notations}");
    }
}

#[test]
fn an_entry_changed_by_both_waits_for_a_choice_and_nothing_is_sent_before() {
    let two = two();
    two.put(Ana, "refs.bib", &DOE.replace("2001", "2003"));
    two.put(Ben, "refs.bib", &DOE.replace("2001", "2002"));
    assert_eq!(two.meet()["differences"], 1);
    assert_eq!(two.differences(Ben), [("entry".to_string(), "doe".to_string())]);
    let shown = two.ask(Ben, "Review", json!({}));
    let sides = (&shown["differences"][0]["ours"], &shown["differences"][0]["difference"]["theirs"]);
    assert!(sides.0.to_string().contains("2002") && sides.1.to_string().contains("2003"), "{sides:?}");
    let problems = two.ask(Ben, "Settle", json!({}));
    assert!(problems.to_string().contains("difference.waits"), "{problems}");
    let refusal = two.cannot_send(Ben);
    assert!(refusal.contains("1 received change waits for your decision"), "{refusal}");

    two.choose(Ben, "Theirs");
    assert_eq!((two.file(Ben, "refs.bib"), two.differences(Ben)), (DOE.replace("2001", "2003"), vec![]));
    two.input(Ben, "Undo");
    assert_eq!((two.file(Ben, "refs.bib"), two.differences(Ben).len()), (DOE.replace("2001", "2002"), 1));
    two.choose(Ben, "Both");
    let both = two.file(Ben, "refs.bib");
    assert!(both.contains("{doe,") && both.contains("{doewaves,") && both.contains("2003"), "{both}");
    two.send(Ben);
    two.receive(Ana);
    assert_eq!(two.file(Ana, "refs.bib"), both);
}

#[test]
fn two_works_under_one_key_are_told_apart_and_each_citation_leads_to_its_own() {
    let two = two();
    two.put(Ana, "refs.bib", &format!("{DOE}\n@book{{ito2001, title = {{Ice}}}}\n"));
    two.edit(Ana, "It is cold.", "It is cold [@ito2001].");
    two.put(Ben, "refs.bib", &format!("{DOE}\n@book{{ito2001, title = {{Steam}}}}\n"));
    two.edit(Ben, "The water [@doe]", "The water [@doe; @ito2001]");
    let received = two.meet();
    assert_eq!(received["told_apart"], json!([["ito2001", "ito2001ice"]]), "{received}");
    let agreed = two.agree();
    assert!(agreed.contains("[@doe; @ito2001]") && agreed.contains("cold [@ito2001ice]."), "{agreed}");
}

#[test]
fn a_notation_deleted_there_and_changed_here_waits() {
    let two = two();
    two.put(Ana, "notations.toml", "");
    two.put(Ben, "notations.toml", &DEPTH.replace("\"h\"", "\"d\""));
    assert_eq!(two.meet()["differences"], 1);
    assert_eq!(two.differences(Ben), [("notation".to_string(), "depth".to_string())]);
    two.choose(Ben, "Mine");
    assert_eq!(two.file(Ben, "notations.toml"), DEPTH.replace("\"h\"", "\"d\""));
    assert!(two.differences(Ben).is_empty());
}

#[test]
fn a_picture_changed_by_both_is_kept_twice_until_the_choice() {
    let two = two();
    two.put(Ana, "tank.svg", "<svg>Ana</svg>");
    two.put(Ben, "tank.svg", "<svg>Ben</svg>");
    assert_eq!(two.meet()["differences"], 1);
    assert_eq!(
        (two.file(Ben, "tank.svg"), two.file(Ben, "tank-ana.svg")),
        ("<svg>Ben</svg>".into(), "<svg>Ana</svg>".into())
    );
    two.choose(Ben, "Theirs");
    assert_eq!((two.file(Ben, "tank.svg"), two.file(Ben, "tank-ana.svg")), ("<svg>Ana</svg>".into(), String::new()));
    two.send(Ben);
}

#[test]
fn two_pictures_added_under_one_name_are_both_shown() {
    let two = two();
    let figure = |words: &str| format!("It is cold.\n\n![{words}](figures/plot.svg)");
    two.put(Ana, "figures/plot.svg", "<svg>Ana</svg>");
    two.edit(Ana, "It is cold.", &figure("Of Ana."));
    two.put(Ben, "figures/plot.svg", "<svg>Ben</svg>");
    two.edit(Ben, "It is cold.", &figure("Of Ben."));
    assert_eq!(two.meet()["told_apart"], json!([["figures/plot.svg", "figures/plot-ana.svg"]]));
    let agreed = two.agree();
    assert!(agreed.contains("(figures/plot.svg)") && agreed.contains("(figures/plot-ana.svg)"), "{agreed}");
    for who in [Ana, Ben] {
        assert_eq!(two.file(who, "figures/plot-ana.svg"), "<svg>Ana</svg>");
        assert_eq!(two.file(who, "figures/plot.svg"), "<svg>Ben</svg>");
    }
}

#[test]
fn undo_takes_back_the_files_received_too_and_redo_brings_them() {
    let two = two();
    two.put(Ana, "refs.bib", &format!("{DOE}\n{ROE}"));
    two.put(Ana, "tank.svg", "<svg>Ana</svg>");
    two.put(Ana, "photo.svg", "<svg>new</svg>");
    two.put(Ana, "data.csv", "1\n2\n3\n5\n");
    two.edit(Ana, "It is cold.", "It is warm.");
    two.put(Ben, "data.csv", "0\n2\n3\n4\n");
    let ours = two.text(Ben);
    let files = |who| ["refs.bib", "tank.svg", "photo.svg", "data.csv"].map(|name| two.file(who, name));
    let before = files(Ben);
    two.meet();
    let after = files(Ben);
    assert_eq!(after[3], "0\n2\n3\n5\n", "the lines of both");
    assert_eq!(after[1], "<svg>Ana</svg>");
    two.input(Ben, "Undo");
    assert_eq!((files(Ben), two.text(Ben)), (before, ours));
    two.input(Ben, "Redo");
    assert_eq!(files(Ben), after);
}

#[test]
fn nothing_is_sent_while_words_received_wait_and_a_proposal_of_ones_own_goes() {
    let two = two();
    two.edit(Ana, "It is cold.", "It is warm.");
    two.meet();
    assert!(two.cannot_send(Ben).contains("wait"), "{}", two.cannot_send(Ben));
    two.decide(Ben, "Accept");
    // What Ben proposes himself is for Ana to decide.
    let proposal = "It is [very ]{.insertion author=\"Ben\" date=\"2026-12-01T10:00:00Z\"}warm.";
    two.edit(Ben, "It is warm.", proposal);
    two.send(Ben);
    two.receive(Ana);
    assert!(two.text(Ana).contains(".insertion author=\"Ben\""), "{}", two.text(Ana));
    // And Ana may send it on as it is.
    two.edit(Ana, "deep.", "wide.");
    two.send(Ana);
}

#[test]
fn a_title_and_an_option_of_the_layout_changed_by_both_wait() {
    let two = two();
    two.edit(Ana, "title = \"The tank\"\n", "title = \"Ana's tank\"\ndate = \"May\"\n");
    two.edit(Ben, "title = \"The tank\"\n", "title = \"Ben's basin\"\n");
    let received = two.meet();
    assert_eq!(received["differences"], 1, "{received}");
    assert_eq!(received["moved"], json!(["The title block has changed"]), "the date is hers");
    assert_eq!(two.differences(Ben), [("title".to_string(), "title".to_string())]);
    two.choose(Ben, "Theirs");
    let source = two.ask(Ben, "Source", json!({})).to_string();
    assert!(source.contains("Ana's tank") && source.contains("May"), "{source}");
}

#[test]
fn formulas_written_with_the_old_name_of_a_notation_follow_the_new_one() {
    // One of them renames it, and the other writes with the old name; then the other way round.
    for (renames, writes) in [(Ana, Ben), (Ben, Ana)] {
        let two = two();
        two.put(renames, "notations.toml", &DEPTH.replace("depth", "level"));
        two.edit(renames, "$depth$", "$level$");
        two.edit(writes, "It is cold.", "It is cold at $depth + 1$.");
        let received = two.meet();
        assert_eq!((&received["differences"], &received["conflicts"]), (&json!(0), &json!(0)), "{received}");
        let text = two.agree();
        assert!(text.contains("is $level$ deep") && text.contains("cold at $level + 1$"), "{text}");
        assert_eq!(two.file(writes, "notations.toml"), DEPTH.replace("depth", "level"));
    }
}

#[test]
fn a_notation_renamed_by_both_leaves_a_line_that_says_which_name_has_none() {
    let two = two();
    two.put(Ana, "notations.toml", &DEPTH.replace("depth", "level"));
    two.edit(Ana, "$depth$", "$level$");
    // Ben changed the file, and not his formula.
    two.put(Ben, "notations.toml", &DEPTH.replace("depth", "height"));
    two.meet();
    two.edit(Ben, "It is cold.", "It is cold at $depth$.");
    let problems = two.ask(Ben, "Settle", json!({})).to_string();
    assert!(problems.contains("No notation is named depth."), "{problems}");
}

#[test]
fn what_decker_does_not_know_goes_from_one_to_the_other_and_stays() {
    let two = two();
    two.put(Ana, "notations.toml", &format!("{DEPTH}color = \"blue\"\n"));
    two.edit(Ana, "title = \"The tank\"", "title = \"The tank\"\nroom = 12");
    two.edit(Ana, "It is cold.", "It is [cold]{.pts}.");
    two.edit(Ben, "The water", "The clear water");
    two.meet();
    two.agree();
    for who in [Ana, Ben] {
        let text = two.file(who, "document.md");
        assert!(text.contains("room = 12") && text.contains("[cold]{.pts}"), "{text}");
        assert!(two.file(who, "notations.toml").contains("color = \"blue\""));
    }
}

#[test]
fn values_are_merged_one_by_one_and_one_both_changed_keeps_both_files() {
    let value = |name: &str, value: u8| format!("[values.{name}]\nvalue = {value}\n");
    let two = Two::with(TEXT, &[("values.toml", &value("a", 1))]);
    two.put(Ana, "values.toml", &format!("{}\n{}", value("a", 1), value("b", 2)));
    two.put(Ben, "values.toml", &format!("{}\n{}", value("a", 3), value("c", 4)));
    assert_eq!(two.meet()["differences"], 0);
    two.agree();
    for who in [Ana, Ben] {
        let file = two.file(who, "values.toml");
        assert!([value("a", 3), value("b", 2), value("c", 4)].iter().all(|one| file.contains(one)), "{file}");
    }
    two.put(Ana, "values.toml", &value("a", 5));
    two.put(Ben, "values.toml", &value("a", 6));
    assert_eq!(two.meet()["differences"], 1);
    assert_eq!((two.file(Ben, "values.toml"), two.file(Ben, "values-ana.toml")), (value("a", 6), value("a", 5)));
}
