//! Captions and references as the layout has them: what is printed, kind by kind (`decker_layout::Captions`).

use std::collections::BTreeSet;

use decker_typeset::{typeset, Engine, Files, Options, Typeset};

/// A document with one thing of each kind, and a reference to each.
const PAPER: &str = "# Tides {#sec:a}\n\n\
    See @fig:one, @tab:one, @eq:one, @lem:one and @sec:a.\n\n\
    ![Waves.](a.png){#fig:one}\n\n| A |\n|---|\n| 1 |\n\n: Depths. {#tab:one}\n\n\
    $$ a = b $$ {#eq:one}\n\n::: {.lemma #lem:one}\nTrue.\n:::\n";

fn done(head: &str, text: &str) -> Typeset {
    let document = decker_doc::format::read(&format!("+++\n{head}\n+++\n\n{text}"), &BTreeSet::new());
    let files = ["a.png", "b.png"]
        .into_iter()
        .fold(Files::none(), |files, name| files.with(name, include_bytes!("samples/tank.png").to_vec()));
    let done = typeset(&Engine::new(), &document.expect("a document"), &files, &Options::default());
    let done = done.expect("pages");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    done
}

/// All the pages, in one line with ordinary spaces.
fn said(head: &str, text: &str) -> String {
    let done = done(head, text);
    let pages = (0..done.compiled.page_count()).map(|page| done.compiled.page_text(page).unwrap_or_default());
    let all = pages.collect::<Vec<_>>().join(" ").replace('\u{a0}', " ").replace('\u{2060}', "");
    all.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[track_caller]
fn has(text: &str, expected: &[&str]) {
    for words in expected {
        assert!(text.contains(words), "{words}: {text}");
    }
}

#[test]
fn each_language_has_captions_of_its_own() {
    for (language, figure) in [
        ("en", "Figure 1. Waves."),
        ("fr", "Figure 1 – Waves."),
        ("de", "Abbildung 1: Waves."),
        ("es", "Figura 1. Waves."),
        ("it", "Figura 1. Waves."),
        ("pt", "Figura 1 – Waves."),
    ] {
        has(&said(&format!("language = \"{language}\""), PAPER), &[figure]);
    }
}

#[test]
fn a_person_chooses_what_is_before_the_words_of_a_caption() {
    for (options, figure, table) in [
        ("label = \"short\"", "Fig. 1. Waves.", "Table 1. Depths."),
        ("label = \"number\"\nseparator = \"space\"", "1 Waves.", "1 Depths."),
        ("label = \"none\"", "Lemma 1. True. Waves.", "Depths."),
        ("separator = \"colon\"", "Figure 1: Waves.", "Table 1: Depths."),
        ("separator = \"em-dash\"", "Figure 1 — Waves.", "Table 1 — Depths."),
        ("style = \"capitals\"", "FIGURE 1. Waves.", "TABLE 1. Depths."),
        ("separator = \"colon\"\n[layout.captions.kinds.table]\nseparator = \"en-dash\"", "1: Waves.", "1 – Depths."),
        ("[layout.captions.kinds.figure]\nname = \"Plate\"", "Plate 1. Waves.", "Table 1. Depths."),
    ] {
        let text = said(&format!("[layout.captions]\n{options}"), PAPER);
        if options.contains("none") {
            assert!(!text.contains("Figure 1. ") && !text.contains("Table 1. "), "{text}");
            continue;
        }
        has(&text, &[figure, table]);
    }
}

#[test]
fn a_caption_is_above_or_below_as_the_layout_says() {
    let order = |options: &str| {
        let text = said(options, "| cell |\n|---|\n| 1 |\n\n: Depths.\n\n```python\ncode = 1\n```\n\n: Listed.\n");
        let at = |word: &str| text.find(word).unwrap_or_else(|| panic!("{word}: {text}"));
        (at("Depths") < at("cell"), at("Listed") < at("code"))
    };
    let usual = order("");
    assert!(usual.0, "a caption is above a table");
    assert_eq!(order("[layout.captions]\nposition = \"above\""), (true, true));
    assert_eq!(order("[layout.captions]\nposition = \"below\""), (false, false));
    let apart = "[layout.captions]\nposition = \"above\"\n[layout.captions.kinds.table]\nposition = \"below\"";
    assert_eq!(order(apart), (false, true));
}

#[test]
fn the_size_the_style_and_the_lines_of_a_caption_change_the_page() {
    let drawn =
        |options: &str| done(&format!("[layout.captions]\n{options}"), PAPER).compiled.svg(0).unwrap_or_default();
    let usual = drawn("");
    for options in ["style = \"italic\"", "size = 0.8", "align = \"left\"", "align = \"justified\""] {
        assert_ne!(drawn(options), usual, "{options}");
    }
}

#[test]
fn a_theorem_and_an_equation_follow_their_options() {
    let text = said("[layout.captions.kinds.lemma]\nlabel = \"number\"\nseparator = \"colon\"", PAPER);
    has(&text, &["1: True.", "Lemma 1 and"]);
    let text = said("[layout.captions.kinds.equation]\nlabel = \"short\"", PAPER);
    has(&text, &["Eq. (1)", "Equation (1), Lemma 1"]);
}

#[test]
fn references_have_the_form_of_the_layout() {
    for (options, expected) in [
        ("form = \"short\"", "See Fig. 1, Table 1, Eq. (1), Lemma 1 and Sec. 1."),
        ("form = \"number\"", "See 1, 1, 1, 1 and 1."),
        ("form = \"parens\"", "See (1), (1), (1), (1) and (1)."),
        ("links = false", "See Figure 1, Table 1, Equation (1), Lemma 1 and Section 1."),
        ("[layout.references.kinds.equation]\nform = \"parens\"", "See Figure 1, Table 1, (1), Lemma 1 and Section 1."),
        ("[layout.references.kinds.section]\nform = \"title\"", "Lemma 1 and Tides."),
        ("[layout.references.kinds.figure]\npage = \"yes\"", "See Figure 1 on page 1, Table 1,"),
    ] {
        has(&said(&format!("[layout.references]\n{options}"), PAPER), &[expected]);
    }
}

#[test]
fn one_reference_has_a_form_of_its_own_and_names_several_things() {
    let two = PAPER.replace("See @fig:one,", "See [@fig:one]{.short}, [@fig:one; @fig:two],");
    let text = said("", &(two + "\n![Winds.](b.png){#fig:two}\n"));
    has(&text, &["See Fig. 1, Figures 1 and 2, Table 1"]);
    let many = "Dans [@eq:a; @eq:b; @eq:c].\n\n$$ a $$ {#eq:a}\n\n$$ b $$ {#eq:b}\n\n$$ c $$ {#eq:c}\n";
    has(&said("language = \"fr\"", many), &["Dans équations (1) à (3)."]);
}

#[test]
fn without_links_nothing_on_the_page_leads_anywhere() {
    let links = |options: &str| {
        let pdf = done(options, PAPER).compiled.pdf("", None).expect("a PDF");
        String::from_utf8_lossy(&pdf).matches("/Subtype/Link").count()
            + String::from_utf8_lossy(&pdf).matches("/Subtype /Link").count()
    };
    assert!(links("") > 0, "a reference is a link");
    assert_eq!(links("[layout.references]\nlinks = false"), 0);
}
