//! The heads of the pages: what their fields print, on the pages at the left and at the right.

use decker_doc::format::read;
use decker_typeset::{typeset, ByParts, Engine, Files, Options, Typeset};

/// Two chapters, the second with sections, each on some pages.
const TEXT: &str = "Before.\n\n# Tides\n\nIntro.\n\n\\newpage\n\nNo section yet.\n\n\
    \\newpage\n\n## The moon\n\nPulls.\n\n\\newpage\n\n### Its path\n\nTurns.\n\n\
    # Waves {.unnumbered}\n\nBreak.\n\n\\newpage\n\nAgain.\n";

/// A document with chapters and a header, typeset by parts or as one source.
fn pages(running: &str, by_parts: ByParts) -> Typeset {
    let text = format!(
        "+++\ntitle = \"The sea\"\ndate = \"May 2026\"\n[[authors]]\nname = \"Ana Moreau\"\n[layout.headings]\nchapters = true\n\
         {running}+++\n\n{TEXT}"
    );
    let document = read(&text, &std::collections::BTreeSet::new()).expect("a document");
    let options = Options { by_parts, ..Options::default() };
    typeset(&Engine::new(), &document, &Files::none(), &options).expect("typeset")
}

/// The first line of each page.
fn heads(done: &Typeset) -> Vec<String> {
    let line = |page| done.compiled.page_text(page).unwrap_or_default().lines().next().unwrap_or_default().to_string();
    (0..done.compiled.page_count()).map(line).collect()
}

#[test]
fn the_fields_print_the_chapter_and_the_section_of_the_page() {
    let header = "[layout.running.header]\nleft = \"{numbered chapter} | {subsection} | {numbered section} | {date} | {autor}\"\n";
    let done = pages(header, ByParts::Never);
    let printed = heads(&done);
    let has = |words: &str| printed.iter().any(|head| head == words);
    assert!(has("Chapter 1. Tides | Tides | Chapter 1. Tides | May 2026 | {autor}"), "{printed:?}");
    assert!(has("Chapter 1. Tides | The moon | 1.1. The moon | May 2026 | {autor}"), "{printed:?}");
    assert!(has("Chapter 1. Tides | Its path | 1.1. The moon | May 2026 | {autor}"), "{printed:?}");
    assert!(has("Waves | Waves | Waves | May 2026 | {autor}"), "{printed:?}");
}

#[test]
fn a_page_on_the_left_has_its_own_header() {
    let heads_of = "[layout.page]\ntwo_sided = true\n[layout.running]\nheader_italic = true\nheader_rule = true\n\
        header = { left = \"{section}\" }\nleft_header = { right = \"{chapter}\" }\n";
    let (whole, parts) = (pages(heads_of, ByParts::Never), pages(heads_of, ByParts::Always));
    let printed = heads(&whole);
    // The chapters start on pages 3 and 7, where there is no header.
    let shown: Vec<&str> = [3, 4, 5, 7].iter().map(|page| printed[*page].as_str()).collect();
    assert_eq!(shown, ["Tides", "The moon", "Tides", "Waves"], "{printed:?}");
    assert_eq!(heads(&parts), printed, "a chapter typeset alone knows its sections");
}
