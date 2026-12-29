//! Documents with chapters, and what is printed at their end: the lists and the notes.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_corpus::long::{Filling, Long};
use decker_doc::{BlockAttrs, Document, Position};
use decker_text::{Change, Revision};
use decker_typeset::{typeset, Engine, Files, Geometry, Options, Typeset};

/// An entry.
const ENTRIES: &str = "@book{knuth1984, author = {Knuth, Donald}, title = {The Book}, publisher = {P}, year = 1984}\n";

/// Reads a document whose layout has chapters.
fn read(header: &str, body: &str) -> Document {
    let text = format!("+++\ntitle = \"T\"\nbibliography = [\"refs.bib\"]\n{header}+++\n\n{body}");
    decker_doc::format::read(&text, &BTreeSet::new()).expect("a document")
}

/// Typesets a document; nothing of it may be set aside.
fn made(document: &Document) -> Typeset {
    let files = Files::none().with("refs.bib", ENTRIES.as_bytes().to_vec());
    let options = Options::default().with_bibliography(ENTRIES);
    let done = typeset(&Engine::new(), document, &files, &options).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    done
}

/// The words of each page.
fn pages(done: &Typeset) -> Vec<String> {
    (0..done.compiled.page_count()).map(|page| done.compiled.page_text(page).expect("a page")).collect()
}

const CHAPTERS: &str = "[layout.headings]\nchapters = true\n";

#[test]
fn a_document_with_chapters_and_every_list_is_typeset_each_on_its_page() {
    let body = "::: {.contents}\n:::\n\n# One {#sec:one}\n\nWords [@knuth1984].\n\n# Two\n\nMore, see @sec:one.\n\n::: {#refs}\n:::\n";
    let pages = pages(&made(&read(CHAPTERS, body)));
    let starts = ["Contents", "One", "Two", "References"];
    let found: Vec<usize> =
        starts.iter().map(|title| pages.iter().rposition(|page| page.contains(title)).expect("printed")).collect();
    // The title has the first page.
    assert_eq!(found, [1, 2, 3, 4], "{pages:#?}");
    assert!(pages[3].contains("see Chapter 1."), "{pages:#?}");
    assert_eq!(pages.len(), 5, "{pages:#?}");
}

#[test]
fn a_chapter_someone_added_or_put_in_a_quotation_does_not_stop_the_document() {
    let written = read(CHAPTERS, "# One\n\nWords.\n\n::: {.contents}\n:::\n\n# Two\n\nMore.\n");
    let mut document = read(CHAPTERS, "> A quotation.\n");
    for (index, block) in written.blocks().iter().enumerate() {
        let who = Revision { change: Change::Inserted, author: "Ann".into(), date: String::new() };
        // The first ones are inside the quotation; the last are blocks someone added.
        let inside = index < 2;
        let attrs = BlockAttrs { continues: inside, revision: (!inside).then_some(who), ..BlockAttrs::default() };
        document.insert(index + 1, attrs, block.kind.clone());
    }
    made(&document);
}

#[test]
fn the_notes_of_the_end_come_before_the_entries_and_each_starts_a_page_like_chapters() {
    let header = format!("{CHAPTERS}[layout.notes]\nendnotes = true\n");
    let pages = pages(&made(&read(&header, "# One\n\nWords [@knuth1984]^[Said at the end.].\n")));
    assert_eq!(pages.len(), 4, "{pages:#?}");
    assert!(pages[2].contains("Said at the end.") && pages[3].contains("References"), "{pages:#?}");
}

#[test]
fn the_notes_come_before_a_list_of_entries_the_document_places_itself_those_of_what_follows_too() {
    let header = "[layout.notes]\nendnotes = true\n";
    let body = "Words [@knuth1984].\n\n::: {#refs}\n:::\n\nAfterword^[Of the afterword.].\n";
    let text = pages(&made(&read(header, body))).join("\n");
    let places = ["Notes", "Of the afterword.", "References", "Afterword"].map(|words| text.find(words));
    assert!(places.iter().all(Option::is_some) && places.is_sorted(), "{text}");
    assert_eq!(text.matches("Of the afterword.").count(), 1, "{text}");
}

#[test]
fn chapters_printed_on_both_sides_start_on_the_right_after_a_page_with_nothing_on_it() {
    let layout = "[layout.running.header]\nleft = \"{title}\"\n[layout.page]\ntwo_sided = true\n";
    let body = "# One\n\nWords.\n\n# Two\n\nMore.\n\n# Three\n\nLast.\n";
    let found = pages(&made(&read(&format!("{layout}{CHAPTERS}"), body)));
    let on = |words: &str| found.iter().position(|page| page.contains(words));
    assert_eq!(["Words.", "More.", "Last."].map(on), [Some(2), Some(4), Some(6)], "{found:#?}");
    for page in [1, 3, 5] {
        assert_eq!(found[page], "", "{found:#?}");
    }
    // The blank pages are counted: the second chapter is on page 5.
    assert!(found[4].trim_end().ends_with('5'), "{found:#?}");
    // Without chapters, or on one side, there is no such page.
    assert_eq!(pages(&made(&read(CHAPTERS, body))).len(), 4);
    assert_eq!(pages(&made(&read(layout, body))).len(), 1);
}

#[test]
fn the_blank_page_before_the_main_matter_is_not_its_first() {
    let layout = "[layout.page]\ntwo_sided = true\n[layout.numbering]\nroman_front_matter = true\n";
    let body = "# Preface {-}\n\nBefore.\n\n# One\n\nWords.\n";
    let done = made(&read(&format!("{layout}{CHAPTERS}"), body));
    let found = pages(&done);
    let first = found.iter().position(|page| page.contains("Words.")).expect("printed");
    assert_eq!((first % 2, found[first - 1].as_str()), (0, ""), "{found:#?}");
    assert_eq!(done.compiled.page_label(first).as_deref(), Some("1"), "{found:#?}");
}

#[test]
fn notes_kept_for_the_end_are_printed_there_and_a_click_finds_them() {
    let body = "Words^[The *first* note.] and^[The second.] more.\n\nThen^[The third.].\n";
    let done = made(&read("[layout.notes]\nendnotes = true\n", body));
    let text = pages(&done).join("\n");
    let places = ["Then", "The first note.", "The second.", "The third."].map(|words| text.find(words));
    assert!(places.iter().all(Option::is_some) && places.is_sorted(), "{text}");
    assert_eq!(text.matches("The third.").count(), 1, "{text}");
    // Each note is a text of its own on the page.
    let geometry = Geometry::read(&done.compiled, &done.written);
    let notes = geometry.texts().iter().filter(|text| matches!(text.part, decker_doc::Part::Note { .. }));
    let mut found = 0;
    for note in notes {
        let spot = note.spots[2].expect("a letter of the note");
        let (x, y) = (spot.left + 0.2, f64::midpoint(spot.top, spot.bottom));
        let expected = Position { block: note.block, part: note.part.clone(), offset: 2 };
        assert_eq!(geometry.hit(spot.page, x, y), Some(expected));
        found += 1;
    }
    assert_eq!(found, 3);
}

#[test]
fn a_reference_to_a_formula_has_the_brackets_the_page_has_and_its_number_alone_has_none() {
    let body = "# One\n\n$$ a = b $$ {#eq:a}\n\nSee @eq:a ; alone -@eq:a ;\n";
    for (header, number) in [("", "1"), ("[layout.numbering]\nequations_by_section = true\n", "1.1")] {
        let document = read(header, body);
        let text = pages(&made(&document)).join(" ").replace('\u{a0}', " ");
        assert!(text.contains(&format!("See Equation ({number}) ; alone {number} ;")), "{text}");
    }
}

#[test]
fn a_thesis_with_chapters_is_typeset_whole() {
    let long = Long { filling: Filling::Thesis, pages: 20 };
    let mut document = decker_doc::format::read(&long.document(), &BTreeSet::new()).expect("a document");
    document.layout.headings.chapters = true;
    let (mut files, mut options) = (Files::none(), Options::default());
    for (name, content) in long.files() {
        if name.ends_with(".bib") {
            options = options.with_bibliography(&content);
        }
        files = files.with(&name, content.into_bytes());
    }
    let done = typeset(&Engine::new(), &document, &files, &options).expect("typeset");
    assert!(done.failed.is_empty(), "{:?}", done.failed);
    assert!(pages(&done).iter().any(|page| page.starts_with("Contents")));
    assert!(!done.compiled.pdf("", None).expect("a PDF").is_empty());
}

#[test]
fn the_heads_and_the_feet_are_mirrored_on_the_pages_on_the_left() {
    let heads = "[layout.running.header]\nleft = \"Head in\"\nright = \"Head out\"\n\
                 [layout.running.footer]\nleft = \"Foot in\"\nright = \"Foot out\"\n";
    let body = "One.\n\n\\newpage\n\nTwo.\n\n\\newpage\n\nThree.\n";
    // Whether what is for the inner edge is the first thing from the left.
    let inner_first = |sides: bool, page: usize| {
        let done = made(&read(&format!("{heads}[layout.page]\ntwo_sided = {sides}\n"), body));
        let text = done.compiled.page_text(page).expect("a page");
        ["Head", "Foot"].map(|what| text.find(&format!("{what} in")) < text.find(&format!("{what} out")))
    };
    // The second page is on the left of the open book, the third on the right.
    assert_eq!((inner_first(true, 1), inner_first(true, 2)), ([false; 2], [true; 2]));
    assert_eq!((inner_first(false, 1), inner_first(false, 2)), ([true; 2], [true; 2]));
}

#[test]
fn a_thesis_and_a_book_have_a_page_for_the_title_and_heads_only_where_no_chapter_starts() {
    let words = "Long waves travel at a speed that depends on the depth alone. ".repeat(120);
    let body = format!("::: {{.contents}}\n:::\n\n# One\n\n{words}\n\n# Two\n\n{words}\n");
    for base in ["Thesis", "Book"] {
        let mut document = read("", &body);
        document.layout = decker_layout::newest_base(base).expect("decker has this layout").clone();
        let done = made(&document);
        let pages = pages(&done);
        // The title alone, without a number; nothing on the page behind it.
        assert_eq!((pages[0].trim(), pages[1].as_str()), ("T", ""), "{base}: {pages:#?}");
        assert!(pages[2].contains("Contents") && pages[2].trim_end().ends_with("iii"), "{base}: {pages:#?}");
        let first = pages.iter().position(|page| page.contains("Chapter 1")).expect("printed");
        assert_eq!((first % 2, done.compiled.page_label(first).as_deref()), (0, Some("1")), "{base}");
        // The title of the chapter is printed once on its page, and at the head of the next.
        assert_eq!(pages[first].matches("One").count(), 1, "{base}: {}", pages[first]);
        assert!(pages[first + 1].contains("One"), "{base}: {}", pages[first + 1]);
    }
}

#[test]
fn a_reference_to_a_chapter_says_so_in_the_readable_export_too() {
    // `= Two` is read by Typst another way than `#heading(level: 1)[Two]`, which decker writes for itself.
    let document =
        read("[layout.headings]\nchapters = true\n", "# One {#one}\n\nSee @two.\n\n# Two {#two}\n\nAnd @one.\n");
    let exported = decker_typeset::typeset_for_export(&Engine::new(), &document, &Files::none(), &Options::default())
        .expect("typeset");
    assert!(exported.readable && exported.source.contains("= Two <two>"), "{}", exported.source);
    let pages = pages(&made(&document));
    assert!(pages.iter().any(|page| page.contains("See Chapter 2")), "{pages:#?}");
}

#[test]
fn the_first_page_has_a_header_when_asked_and_the_number_stays_beside_words_at_the_foot() {
    let first = |asked: &str| {
        let layout = format!("[layout.running]\nheader.left = \"Midterm\"\nfooter.left = \"Set A\"\n{asked}");
        pages(&made(&read(&layout, "Words.\n"))).remove(0)
    };
    let usual = first("");
    assert!(!usual.contains("Midterm") && usual.contains("Set A") && usual.trim_end().ends_with('1'), "{usual}");
    assert!(first("first_page_header = true\n").contains("Midterm"));
    assert!(!first("page_numbers = false\n").contains('1'));
}
