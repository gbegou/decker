//! Tests of the echo: it is compared, letter by letter, with the whole document typeset again.
//!
//! An echo cannot know what the end of a page decides: a line that no longer fits goes to the
//! next page only when the whole is typeset. Everywhere else it must put every letter where
//! the whole does.

use std::collections::{BTreeMap, BTreeSet};

use decker_corpus::long::{Filling, Long};
use decker_doc::{Block, BlockAttrs, BlockKind, Document, Heading, Paragraph};
use decker_text::Text;

use super::*;
use crate::typeset;

/// A document from its text.
fn read(text: &str) -> Document {
    decker_doc::format::read(text, &BTreeSet::new()).expect("a document")
}

/// Where every code comes to its end.
struct Elsewhere;

impl crate::Elsewhere for Elsewhere {
    fn rehearse(&self, _: &crate::Rehearsal<'_>, _: &dyn Fn(std::time::Duration) -> bool) -> crate::Rehearsed {
        crate::Rehearsed::Done
    }
}

/// Pages, and what is needed to typeset their document again.
struct Desk {
    engine: Engine,
    files: Files,
    options: Options,
    ground: Ground,
}

impl Desk {
    fn new(text: &str, files: Files, options: Options) -> Desk {
        // As in the apps: code of the document's own is tried elsewhere first, which an echo cannot wait for.
        let engine = Engine::new().rehearsed_by(Box::new(Elsewhere));
        let document = read(text);
        let ground = Ground::new(typeset(&engine, &document, &files, &options).expect("pages"), document);
        Desk { engine, files, options, ground }
    }

    fn plain(text: &str) -> Desk {
        Desk::new(text, Files::none(), Options::default())
    }

    /// A long document with its files, which are kept in the memory.
    fn long(filling: Filling, pages: usize) -> Desk {
        let long = Long { filling, pages };
        let (mut files, mut options) = (Files::none(), Options::default());
        for (name, content) in long.files() {
            if name.ends_with(".bib") {
                options = options.with_bibliography(&content);
            }
            files = files.with(&name, content.into_bytes());
        }
        Desk::new(&long.document(), files, options)
    }

    fn echo(&self, now: &Document) -> Option<Echo> {
        self.ground.echo(&self.engine, now, &self.files, &self.options)
    }

    fn whole(&self, now: &Document) -> Geometry {
        let whole = typeset(&self.engine, now, &self.files, &self.options).expect("pages");
        Geometry::read(&whole.compiled, &whole.written)
    }

    /// The document of the ground with its blocks changed.
    fn with(&self, change: impl FnOnce(&mut Vec<Block>)) -> Document {
        let mut blocks = self.ground.document().blocks().to_vec();
        change(&mut blocks);
        self.ground.document().excerpt(&blocks)
    }

    /// The echo of a change, which must put every letter where the whole does.
    fn exact(&self, now: &Document) -> Echo {
        let echo = self.echo(now).expect("an echo");
        let (elsewhere, wrong) = differing(&echo.geometry, &self.whole(now));
        assert!(
            elsewhere.is_empty() && wrong.is_empty(),
            "{:#?}",
            wrong.iter().chain(&elsewhere).take(4).collect::<Vec<_>>()
        );
        echo
    }
}

/// The places an echo puts on another page than the whole does, and those it puts elsewhere on
/// the same page.
fn differing(echo: &Geometry, whole: &Geometry) -> (Vec<String>, Vec<String>) {
    let by_text = |one: &Geometry| -> BTreeSet<String> {
        one.texts().iter().map(|text| format!("{:?} {:?}", text.block, text.part)).collect()
    };
    assert_eq!(by_text(echo), by_text(whole), "the same texts are on the pages");
    let near = |x: f64, y: f64| (x - y).abs() < 0.01;
    let same = |a: &Spot, b: &Spot| {
        near(a.left, b.left) && near(a.right, b.right) && near(a.top, b.top) && near(a.bottom, b.bottom)
    };
    let (mut elsewhere, mut wrong) = (Vec::new(), Vec::new());
    for text in echo.texts() {
        let other = whole.texts().iter().find(|other| (other.block, &other.part) == (text.block, &text.part));
        let other = other.expect("checked above");
        assert_eq!(text.spots.len(), other.spots.len());
        for (at, pair) in text.spots.iter().zip(&other.spots).enumerate() {
            let said = || format!("{:?} {:?} {at}: {:?} for {:?}", text.block, text.part, pair.0, pair.1);
            match pair {
                (None, None) => {}
                (Some(one), Some(other)) if one.page != other.page => elsewhere.push(said()),
                (Some(one), Some(other)) if same(one, other) => {}
                _ => wrong.push(said()),
            }
        }
    }
    (elsewhere, wrong)
}

/// Whether nothing is further than half a point from its place. A formula typed in a paragraph
/// over two pages can make its line a little taller. Where that line ends up is not known, and
/// what it adds is put on the last page.
fn nudged(echo: &Geometry, whole: &Geometry) -> bool {
    let tops = |geometry: &Geometry| -> BTreeMap<String, f64> {
        let spots = |text: &TextGeometry| {
            let name = format!("{:?} {:?}", text.block, text.part);
            let tops = text.spots.iter().enumerate();
            tops.filter_map(|(at, spot)| Some((format!("{name} {at}"), spot.as_ref()?.top))).collect::<Vec<_>>()
        };
        geometry.texts().iter().flat_map(|text| spots(text)).collect()
    };
    let whole = tops(whole);
    tops(echo).iter().all(|(place, top)| whole.get(place).is_some_and(|other| (top - other).abs() < 0.5))
}

/// Whether lines of a paragraph over two pages went from one to the other: there is then more
/// on one and less on the other, where a word typed changes one of them.
fn lines_crossed(before: &Geometry, after: &Geometry, block: BlockId) -> bool {
    let places = |geometry: &Geometry| -> BTreeMap<usize, usize> {
        let mut pages = BTreeMap::new();
        for spot in geometry.texts().iter().filter(|text| text.block == block).flat_map(|text| text.spots.iter()) {
            *pages.entry(spot.map_or(usize::MAX, |spot| spot.page)).or_default() += 1;
        }
        pages.remove(&usize::MAX);
        pages
    };
    let (before, after) = (places(before), places(after));
    before.len() > 1 && before.iter().all(|(page, count)| after.get(page) != Some(count))
}

/// Puts words in the body of a block, at a place.
fn put(block: &mut Block, at: usize, what: &str) {
    let text = block.kind.text_mut(&Part::Body).expect("a body");
    let typed = read(what);
    let typed = typed.blocks()[0].kind.text(&Part::Body).expect("a body");
    text.replace(at..at, typed.clone()).expect("a place in the text");
}

/// A new paragraph with an id of its own.
fn paragraph(id: u64, text: &str) -> Block {
    let kind = BlockKind::Paragraph(Paragraph { text: Text::plain(text) });
    Block { id: BlockId(id), attrs: BlockAttrs::default(), kind }
}

/// The documents tried: without optimization Typst is some ten times slower, and only the one that
/// has a little of everything is, on fewer pages. With `--release`, all of them.
fn tried() -> (Vec<(&'static str, Filling)>, usize) {
    if cfg!(debug_assertions) {
        (vec![("thesis", Filling::Thesis)], 3)
    } else {
        (Filling::ALL.to_vec(), 6)
    }
}

#[test]
fn letters_lines_and_formulas_typed_anywhere_land_where_the_whole_puts_them() {
    let (documents, pages) = tried();
    for (name, filling) in documents {
        let desk = Desk::long(filling, pages);
        let blocks = desk.ground.document().blocks();
        let bodies: Vec<usize> = (0..blocks.len())
            .filter(|at| blocks[*at].kind.text(&Part::Body).is_some_and(|text| text.len() > 5))
            .collect();
        let (mut exact, mut all) = (0, 0);
        for at in bodies.iter().step_by((bodies.len() / 5).max(1)) {
            let length = blocks[*at].kind.text(&Part::Body).map_or(0, Text::len);
            for what in
                ["s", "enough words to make a line more or nearly so, whatever the width of a page is", "$x_1 = 3$"]
            {
                // The title of a section is also in the table of contents, where a formula
                // makes its line taller: that is for the whole to show.
                if matches!(blocks[*at].kind, BlockKind::Heading(_)) && what != "s" {
                    continue;
                }
                let now = desk.with(|blocks| put(&mut blocks[*at], length / 2, what));
                let echo = desk.echo(&now).unwrap_or_else(|| panic!("{name}: an echo in block {at}"));
                assert!((1..=2).contains(&echo.pages.len()), "only the pages of the paragraph are touched");
                let whole = desk.whole(&now);
                let (elsewhere, wrong) = differing(&echo.geometry, &whole);
                all += 1;
                exact += usize::from(elsewhere.is_empty() && wrong.is_empty());
                // Once a line went to the next page, everything after it is elsewhere; one of the
                // paragraph itself is shown there, a little off when it is taller than the one
                // that was first on that page.
                let crossed = lines_crossed(desk.ground.geometry(), &whole, blocks[*at].id);
                let nudged = echo.pages.len() > 1 && nudged(&echo.geometry, &whole);
                assert!(
                    crossed || nudged || !elsewhere.is_empty() || wrong.is_empty(),
                    "{name}, block {at}: {:#?}",
                    &wrong[..wrong.len().min(4)]
                );
            }
        }
        assert!(exact * 2 > all, "{name}: {exact} of {all}");
    }
}

#[test]
fn a_key_is_shown_next_to_anything_decker_writes() {
    // Next to a figure, a table, a formula: what stands for it in the echo is known to end.
    let kinds = "# One\n\nText.\n\n![A.](a.svg){#fig:a}\n\nText.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nTable: B. {#tab:b}\n\n\
                 Text.\n\n$$ x $$ {#eq:c}\n\nText.\n\n- One.\n\nText.\n\n> Said.\n\nText.\n\n```rust\nlet a;\n```\n\nText.\n";
    let documents = [(String::from("kinds"), read(kinds))];
    let (mut blocks, mut shown) = (0, 0);
    // One of each kind between two others, not all.
    let mut seen = BTreeSet::new();
    for (name, document) in crate::geometry::tests::all_documents().into_iter().chain(documents) {
        let options = Options::default();
        let source = crate::write(&document, &options).source;
        // Those with Typst of their own may be waited for.
        if !crate::own_code::pieces(&typst::syntax::Source::detached(source), &[]).is_empty() {
            continue;
        }
        let kinds: Vec<_> = document.blocks().iter().map(|block| std::mem::discriminant(&block.kind)).collect();
        let around = |at: usize| format!("{:?}", &kinds[at.saturating_sub(1)..(at + 2).min(kinds.len())]);
        let is_text = |at: &usize| document.blocks()[*at].kind.text(&Part::Body).is_some();
        let new: Vec<usize> = (0..kinds.len()).filter(is_text).filter(|at| seen.insert(around(*at))).collect();
        if new.is_empty() {
            continue;
        }
        let engine = Engine::new().rehearsed_by(Box::new(Elsewhere));
        let Ok(done) = typeset(&engine, &document, &Files::none(), &options) else { continue };
        let mut desk = Desk { engine, files: Files::none(), options, ground: Ground::new(done, document) };
        let known: Vec<(usize, Document)> =
            new.into_iter().map(|at| (at, desk.with(|blocks| put(&mut blocks[at], 0, "s")))).collect();
        let echoed: Vec<bool> = known.iter().map(|(_, now)| desk.echo(now).is_some()).collect();
        desk.engine = Engine::new();
        for ((at, now), echoed) in known.iter().zip(echoed) {
            assert_eq!(echoed, desk.echo(now).is_some(), "{name}, block {at}");
            blocks += 1;
            shown += usize::from(echoed);
        }
    }
    assert!(blocks > 30 && shown * 3 > blocks * 2, "{shown} of {blocks}");
}

#[test]
fn what_is_typeset_for_a_key_does_not_grow_with_the_document() {
    // No clock: the source typeset and the pages drawn are the measure.
    let work = |pages: usize| {
        let desk = Desk::long(Filling::Plain, pages);
        let at =
            desk.ground.document().blocks().iter().rposition(|block| matches!(block.kind, BlockKind::Paragraph(_)));
        let at = at.expect("a paragraph");
        let mut now = desk.with(|blocks| blocks[at] = paragraph(blocks[at].id.0, "The same words."));
        let echo = desk.echo(&now).expect("an echo");
        let drawn: usize = echo.pages.iter().flat_map(|page| &page.strips).map(|strip| strip.svg.len()).sum();
        now = desk.with(|blocks| blocks[at] = paragraph(blocks[at].id.0, "The same words"));
        desk.echo(&now).expect("an echo");
        let last = desk.ground.last.lock().expect("not poisoned");
        let source = last.as_ref().expect("kept").new.written.source.len();
        (source, drawn, echo.pages.len())
    };
    let (short, long) = (work(2), work(12));
    // The number of the section is a digit longer.
    assert!(long.0 <= short.0 + 8 && long.1 <= short.1 + 400, "{short:?} {long:?}");
    assert_eq!(short.2, long.2);
}

#[test]
fn a_block_added_split_or_removed_moves_what_is_under_it() {
    let desk = Desk::plain("# One\n\nFirst words here.\n\n$$ a = b $$ {#eq:a}\n\nThen @eq:a.\n\n# Two\n\nLast.\n");
    // Enter in the middle of a paragraph.
    desk.exact(&desk.with(|blocks| {
        blocks[1] = paragraph(blocks[1].id.0, "First");
        blocks.insert(2, paragraph(90, "words here."));
    }));
    // Enter at its end: the new paragraph is empty, and the caret stands in it.
    let echo = desk.exact(&desk.with(|blocks| blocks.insert(2, paragraph(90, ""))));
    let caret = echo.geometry.caret(&decker_doc::Position::body(BlockId(90), 0)).expect("a caret");
    assert!(caret.top > desk.ground.geometry().block(BlockId(2)).expect("a box").boxes[0].top);
    // A block taken out.
    desk.exact(&desk.with(|blocks| {
        blocks.remove(1);
    }));
    // A section between two others: its number is right.
    desk.exact(&desk.with(|blocks| {
        let kind = BlockKind::Heading(Heading { text: Text::plain("New"), ..Heading::default() });
        blocks.insert(4, Block { id: BlockId(91), attrs: BlockAttrs::default(), kind });
    }));
}

#[test]
fn a_paragraph_over_two_columns_is_echoed_in_both() {
    let words = "many words that fill a column of the page and go on in the next one ".repeat(16);
    let text = format!("+++\n[layout.page]\ncolumns = 2\n+++\n\n{0}\n\n{0}\n\n{0}\n\n{0}\n\nLast.\n", words.trim());
    let desk = Desk::plain(&text);
    let boxes = |at: usize| {
        let spots = desk.ground.geometry().texts()[at].spots.clone();
        let lefts: BTreeSet<bool> = spots.iter().flatten().map(|spot| spot.left > 300.0).collect();
        lefts.len()
    };
    let over = (0..4).find(|at| boxes(*at) == 2).expect("a paragraph in both columns");
    let echo = desk.echo(&desk.with(|blocks| put(&mut blocks[over], 3, "s"))).expect("an echo");
    let strips: usize = echo.pages.iter().map(|page| page.strips.len()).sum();
    assert_eq!(strips, 2);
}

#[test]
fn a_formula_being_typed_is_shown_as_its_source() {
    let desk = Desk::plain("Words $a + b$ and more.\n");
    let echo = desk.exact(&read("Words $a + speed$ and more.\n"));
    assert_eq!(echo.pages.len(), 1);
}

#[test]
fn what_an_echo_cannot_show_has_none() {
    let desk = Desk::plain("One.\n\nTwo^[A note.] words.\n\n\\newpage\n\nThree.\n");
    let now = desk.ground.document().clone();
    assert_eq!(desk.echo(&now).map(|echo| echo.pages.len()), Some(0), "nothing changed");
    assert!(desk.echo(&desk.with(|blocks| drop(blocks.remove(2)))).is_none(), "a page break");
    let text = read("One.\n\nTwo^[Another note.] words.\n\n\\newpage\n\nThree.\n");
    assert!(desk.echo(&text).is_none(), "the text of a note is at the foot of the page");
    let mut now = desk.ground.document().clone();
    now.meta.title = Text::plain("A title");
    assert!(desk.echo(&now).is_none(), "the title block");
    // Words beside the note are echoed, and the note stays where it was.
    desk.exact(&read("One.\n\nTwo^[A note.] more words.\n\n\\newpage\n\nThree.\n"));
}

#[test]
fn an_echo_in_a_section_of_another_language_has_the_words_of_that_language() {
    let desk = Desk::plain(
        "+++\nlanguage = \"fr\"\n+++\n\n# Un\n\nMots.\n\n# Two {section-lang=\"en\"}\n\n| A |\n|---|\n| 1 |\n: Waves. {#tbl:one}\n\n\
         See [@tbl:one] for the waves.\n",
    );
    let blocks = desk.ground.document().blocks().to_vec();
    let table = blocks.iter().position(|block| matches!(block.kind, BlockKind::Table(_))).expect("a table");
    for (at, part) in [(table, Part::Caption), (table + 1, Part::Body)] {
        let now = desk.with(|blocks| {
            blocks[at].kind.text_mut(&part).expect("a text").replace(2..2, Text::plain("s")).expect("a place");
        });
        desk.exact(&now);
    }
}

#[test]
fn an_echo_after_a_heading_is_pushed_in_as_the_paragraph_is() {
    let desk = Desk::plain(
        "+++\nlanguage = \"fr\"\n[layout.text]\nindent = \"20pt\"\n+++\n\n# Un\n\nMots.\n\nAutres mots.\n\nEncore.\n",
    );
    for at in [1, 2] {
        let now = desk.with(|blocks| put(&mut blocks[at], 2, "s"));
        desk.exact(&now);
    }
}

#[test]
fn an_acronym_spelled_out_is_cut_at_the_end_of_a_line_and_echoed_so() {
    const NOTATIONS: &str = "[acronyms.lfr]\nshort = 'LFR'\nlong = 'laser focused reflectometry of thin layers'\n";
    let set = decker_science::NotationSet::from_toml(NOTATIONS).expect("notations");
    let options = Options::default().with_notations(&set, "en");
    let names = BTreeSet::from(["lfr".to_string()]);
    // Words before it, one more each time: it ends up across the end of the line.
    let mut cut = 0;
    for count in 4..16 {
        let text = format!("First.\n\nWe {}use @lfr there, and @lfr after.\n", "also ".repeat(count));
        let document = decker_doc::format::read(&text, &names).expect("a document");
        let engine = Engine::new();
        let done = typeset(&engine, &document, &Files::none(), &options).expect("pages");
        let page = done.compiled.page_text(0).expect("a page");
        let words = page.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            words.contains("use laser focused reflectometry of thin layers (LFR) there, and LFR after."),
            "{words}"
        );
        cut += usize::from(page.lines().any(|line| line.contains("laser") && !line.contains("(LFR)")));
        let desk = Desk { engine, files: Files::none(), options: options.clone(), ground: Ground::new(done, document) };
        // A letter typed before it moves it in the line, or to the next.
        let now = desk.with(|blocks| put(&mut blocks[1], 3, "x"));
        desk.exact(&now);
    }
    assert!(cut > 2, "cut {cut} times");
}
