//! A chapter in another language than its document: the words that decker adds are in that language.

use decker_doc::format::read;
use decker_doc::{Block, BlockKind, Document};
use decker_science::NotationSet;
use decker_typeset::{typeset, ByParts, ChapterAlone, ChapterPlaces, Engine, Files, Options};

/// A thesis in French with a chapter in English between two others.
const THESIS: &str = "+++\ntitle = \"La mer\"\nlanguage = \"fr\"\n\
    [layout.headings]\nchapters = true\n[layout.running.header]\nleft = \"{numbered chapter}\"\n+++\n\n::: {.contents}\n:::\n\n\
    # Marées {#sec:marees}\n\n| A |\n|---|\n| 1 |\n: Un. {#tbl:un}\n\nVoir [@tbl:deux] et [@sec:waves].\n\n\
    # Waves {#sec:waves section-lang=\"en\"}\n\n| A |\n|---|\n| 1 |\n: Two. {#tbl:deux}\n\n\
    See [@tbl:deux], [@tbl:un] and [@eq:one]. The @rms of $gap$.\n\n$$ a = b $$ {#eq:one}\n\n\
    \\newpage\n\nMore.\n\n::: {.symbols}\n:::\n\n::: {.acronyms}\n:::\n\n\
    # Vents\n\n| A |\n|---|\n| 1 |\n: Trois.\n\nVoir [@tbl:deux].\n";

fn thesis(text: &str) -> Document {
    read(text, &["rms".to_string()].into()).expect("a document")
}

/// All that the pages say, with ordinary spaces.
fn printed(document: &Document, by_parts: ByParts) -> String {
    let set = NotationSet::from_toml(
        "[notations.gap]\nsymbol = 'g'\nlabel = 'gap'\n[acronyms.rms]\nshort = 'RMS'\nlong = 'root mean square'\n",
    );
    let options = Options { by_parts, ..Options::default() }.with_notations(&set.expect("a valid set"), "fr");
    let done = typeset(&Engine::new(), document, &Files::none(), &options).expect("typeset");
    let pages = (0..done.compiled.page_count()).map(|page| done.compiled.page_text(page).unwrap_or_default());
    pages.collect::<Vec<_>>().join("\n").replace('\u{a0}', " ")
}

#[test]
fn a_chapter_has_the_words_of_its_language() {
    for by_parts in [ByParts::Never, ByParts::Always] {
        let text = printed(&thesis(THESIS), by_parts);
        let expected = [
            "Tableau 1. –",
            "Table 2: ",
            "Tableau 3. –",
            "Chapitre 1",
            "Chapter 2\nWaves",
            "Chapter 2. Waves\nMore.",
            "Chapitre 3",
            "See Table 2, Table 1 and Equation (1)",
            "Voir Tableau 2 et Chapitre 2.",
            "Acronyms",
        ];
        for words in expected {
            assert!(text.contains(words), "{words}, {by_parts:?}: {text}");
        }
        assert!(!text.contains("Sigles"), "{text}");
    }
}

#[test]
fn a_chapter_open_alone_keeps_its_words() {
    let whole = thesis(THESIS);
    let is_chapter = |block: &Block| matches!(&block.kind, BlockKind::Heading(heading) if heading.level == 1);
    let starts: Vec<usize> = (0..whole.blocks().len()).filter(|index| is_chapter(&whole.blocks()[*index])).collect();
    let alone = whole.excerpt(&whole.blocks()[starts[1]..starts[2]]);
    let rest =
        ChapterAlone::new(&whole.blocks()[..starts[1]], &alone, &whole.blocks()[starts[2]..], ChapterPlaces::default());
    let options = Options { alone: Some(rest.into()), ..Options::default() };
    let done = typeset(&Engine::new(), &alone, &Files::none(), &options).expect("typeset");
    let text = done.compiled.page_text(0).expect("a page").replace('\u{a0}', " ");
    assert!(text.contains("Chapter 2\nWaves"), "{text}");
    assert!(text.contains("See Table 2, Table 1 and"), "{text}");
}
