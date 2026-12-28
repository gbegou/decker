//! What a label may be made of in a file from elsewhere: whatever it is, the paragraph that
//! refers to it is printed, with the number.

use std::collections::BTreeSet;

use decker_typeset::{typeset, Changes, Engine, Files, Options};

#[test]
fn a_label_typst_could_not_read_between_angle_brackets_is_referred_to_all_the_same() {
    let text =
        "# One {#s/one}\n\n$$ E = m c^2 $$ {#e/q+a}\n\n```c\nx\n```\n\n: C. {#l/a}\n\n| a |\n|---|\n| b |\n\n: T. {#t/a}\n\n\
                Look at @{s/one}, @{e/q+a}, @{l/a} and @{t/a}.\n";
    let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let labels: Vec<String> = document.labels().into_iter().collect();
    assert_eq!(labels, ["e/q+a", "l/a", "s/one", "t/a"]);
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
}

#[test]
fn a_reference_to_a_replaced_figure_finds_the_one_that_is_printed() {
    let mark = |change: &str, block: &str| {
        format!("::: {{.{change} author=\"Ben\" date=\"2026-12-01T10:00:00Z\"}}\n{block}\n:::\n\n")
    };
    let table = |word: &str| format!("| {word} |\n|---|\n| b |\n\n: {word}. {{#tab:a}}");
    let text = mark("deletion", &table("Old")) + &mark("insertion", &table("New")) + "Look at @tab:a.\n";
    let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("a document");
    for (changes, number) in [(Changes::Marked, "1"), (Changes::Final, "1"), (Changes::Original, "1")] {
        let options = Options { changes, ..Options::default() };
        let done = typeset(&Engine::new(), &document, &Files::none(), &options).expect("typeset");
        assert!(done.failed.is_empty(), "{:?}", done.failed);
        let page = done.compiled.page_text(0).unwrap_or_default().replace('\u{a0}', " ");
        assert!(page.contains(&format!("Look at Table {number}.")), "{changes:?}: {page}");
    }
}

#[test]
fn what_a_tracked_change_removes_takes_no_number_on_the_pages() {
    let struck = |block: &str| format!("::: {{.deletion author=\"Ben\"}}\n{block}\n:::\n\n");
    let table = |word: &str| format!("| {word} |\n|---|\n| b |\n\n: {word} table. {{#tab:{word}}}");
    let text = "# First\n\n".to_string()
        + &struck("# Dropped {#sec:dropped}")
        + &struck(&table("old"))
        + &struck("$$ x = 1 $$ {#eq:old}")
        + &struck("::: {.lemma #lem:old}\nFalse.\n:::")
        + "# Second {#sec:second}\n\n"
        + &table("new")
        + "\n\n$$ y = 2 $$ {#eq:new}\n\n::: {.lemma #lem:new}\nTrue.\n:::\n\n\
           Kept: @sec:second, @tab:new, @eq:new, @lem:new. Gone: @sec:dropped, @tab:old, @eq:old, @lem:old.\n";
    let document = decker_doc::format::read(&text, &BTreeSet::new()).expect("a document");
    let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    let page = done.compiled.page_text(0).unwrap_or_default().replace('\u{a0}', " ");
    let page = page.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(page.contains("Kept: Section 2, Table 1, Equation (1), Lemma 1."), "{page}");
    assert!(page.contains("Gone: Section –, Table –, Equation (–), Lemma –."), "{page}");
    assert!(page.contains("Table 1: new table."), "{page}");
}

#[test]
fn a_comparison_marks_the_title_block_and_the_running_heads() {
    let version = |date: &str, author: &str, words: &str, heads: &str| {
        let text = format!(
            "+++\ntitle = \"Tanks\"\ndate = \"{date}\"\nkeywords = [{words}]\nabstract = \"Short.\"\n\n[[authors]]\nname = \"Ana\"\n\n\
             [[authors]]\nname = \"{author}\"\n\n[layout.running]\n{heads}\n+++\n\nDeep.\n"
        );
        decker_doc::format::read(&text, &BTreeSet::new()).expect("a document")
    };
    let before = version("1 May 2026", "Dan", "\"depth\"", "header.left = \"Draft\"\nfooter.right = \"Old foot\"");
    let after = version("3 June 2026", "Ben", "\"depth\", \"water\"", "header.left = \"Final\"");
    let earlier = std::sync::Arc::new(decker_typeset::Earlier { meta: before.meta, layout: before.layout.clone() });
    let page = |earlier| {
        let options = Options { earlier, ..Options::default() };
        let done = typeset(&Engine::new(), &after, &Files::none(), &options).expect("typeset");
        assert!(done.failed.is_empty(), "{:?}", done.failed);
        done.compiled.page_text(0).unwrap_or_default().replace('\u{a0}', " ")
    };
    let (alone, compared) = (page(None), page(Some(earlier)));
    for gone in ["1 May 2026", "Dan"] {
        assert!(compared.contains(gone) && !alone.contains(gone), "{gone}: {compared}");
    }
    for there in ["3 June 2026", "Ben", "Ana", "depth", "water"] {
        assert!(compared.contains(there) && alone.contains(there), "{there}: {compared}");
    }
    // The running heads are not on the first page of every base: what is written says so.
    let options = Options {
        earlier: Some(std::sync::Arc::new(decker_typeset::Earlier {
            meta: after.meta.clone(),
            layout: before.layout.clone(),
        })),
        ..Options::default()
    };
    let written = decker_typeset::write(&after, &options).source;
    assert!(written.contains("deleted") && written.contains("Old foot"), "{}", &written[..800.min(written.len())]);
}
