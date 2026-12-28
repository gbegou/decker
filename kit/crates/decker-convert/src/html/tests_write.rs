//! Tests of the HTML writer: what a selection looks like for Word, a mail or a browser.

use decker_doc::{
    Align, BlockKind, Code, Equation, Figure, Heading, ListItem, Merge, Paragraph, Picture, Quote, Table, Theorem,
};
use decker_text::{CharStyle, Inline, Script, Text};

use super::write::{write_blocks, write_text};

/// A paragraph of plain words.
fn paragraph(words: &str) -> BlockKind {
    BlockKind::Paragraph(Paragraph { text: Text::plain(words) })
}

/// A list item.
fn item(level: u8, ordered: bool, words: &str) -> BlockKind {
    BlockKind::ListItem(ListItem { level, ordered, start: None, text: Text::plain(words) })
}

/// Headings take the tag of their level, and the text is escaped.
#[test]
fn headings_and_escaping() {
    let heading = BlockKind::Heading(Heading { level: 2, text: Text::plain("A & B <c>"), ..Heading::default() });
    assert_eq!(write_blocks(&[heading, paragraph("x")]), "<h2>A &amp; B &lt;c&gt;</h2><p>x</p>");
    let deep = BlockKind::Heading(Heading { level: 9, text: Text::plain("d"), ..Heading::default() });
    assert_eq!(write_blocks(&[deep]), "<h6>d</h6>");
}

/// Every style is an element around its characters; a link is an `<a>`.
#[test]
fn styles_and_links() {
    let style = |change: fn(&mut CharStyle)| {
        let mut style = CharStyle::default();
        change(&mut style);
        style
    };
    let text = Text::from_inlines(vec![
        Inline::run("b", style(|s| s.bold = true)),
        Inline::run("i", style(|s| s.italic = true)),
        Inline::run("c", style(|s| s.code = true)),
        Inline::run("2", style(|s| s.script = Script::Superscript)),
        Inline::run("l", style(|s| s.link = Some("https://example.org/?a=1&b=2".into()))),
    ]);
    assert_eq!(
        write_text(&text),
        "<strong>b</strong><em>i</em><code>c</code><sup>2</sup><a href=\"https://example.org/?a=1&amp;b=2\">l</a>"
    );
}

/// Items of the same list share one `<ul>`; a deeper level is a list inside the item; a
/// change from bullets to numbers starts another list.
#[test]
fn nested_lists() {
    let blocks =
        [item(0, false, "a"), item(1, true, "a1"), item(1, true, "a2"), item(0, false, "b"), item(0, true, "c")];
    assert_eq!(
        write_blocks(&blocks),
        "<ul><li>a<ol><li>a1</li><li>a2</li></ol></li><li>b</li></ul><ol><li>c</li></ol>"
    );
    // A list is closed by the block after it.
    assert_eq!(write_blocks(&[item(0, false, "a"), paragraph("p")]), "<ul><li>a</li></ul><p>p</p>");
}

/// Formulas are LaTeX between dollar signs, with the Typst source for decker to read back.
#[test]
fn formulas_are_latex() {
    let inline = Text::from_inlines(vec![Inline::run("so ", CharStyle::default()), Inline::math("x^2")]);
    let html = write_blocks(&[BlockKind::Paragraph(Paragraph { text: inline })]);
    assert_eq!(html, "<p>so <span class=\"math\" data-typst=\"x^2\">$x^2$</span></p>");
    let equation = BlockKind::Equation(Equation { source: "alpha/2".into(), numbered: true, ..Equation::default() });
    let html = write_blocks(&[equation]);
    assert!(html.contains("$$\\frac{\\alpha}{2}$$") && html.contains("data-typst=\"alpha/2\""), "{html}");
}

/// A table is written with a border, header cells, alignment and merged cells.
#[test]
fn tables() {
    let mut table = Table::new(2, 2);
    table.rows[0][0] = Text::plain("h1");
    table.rows[0][1] = Text::plain("h2");
    table.rows[1][0] = Text::plain("a");
    table.columns[1].align = Align::Right;
    table.merges.push(Merge { row: 1, column: 0, rows: 1, columns: 2 });
    table.caption = Text::plain("Cap");
    let html = write_blocks(&[BlockKind::Table(table)]);
    assert_eq!(
        html,
        "<table border=\"1\" cellspacing=\"0\" cellpadding=\"4\"><caption>Cap</caption>\
         <tr><th>h1</th><th style=\"text-align:right\">h2</th></tr>\
         <tr><td colspan=\"2\">a</td></tr></table>"
    );
}

/// Quotations, code, theorems, figures and notes have a form other programs show.
#[test]
fn other_blocks() {
    let quote = BlockKind::Quote(Quote { text: Text::plain("q") });
    let code = BlockKind::Code(Code { source: "a<b".into(), language: "rust".into(), caption: Text::new() });
    let theorem = BlockKind::Theorem(Theorem {
        kind: "lemma".into(),
        name: "Zorn".into(),
        text: Text::plain("t"),
        ..Theorem::default()
    });
    let picture = Picture { source: "figures/a.png".into(), alt: "A tank".into(), ..Picture::default() };
    let figure = BlockKind::Figure(Figure { pictures: vec![picture], caption: Text::plain("cap"), width: None });
    let html = write_blocks(&[quote, code, theorem, figure]);
    assert_eq!(
        html,
        "<blockquote><p>q</p></blockquote><pre><code class=\"language-rust\">a&lt;b</code></pre>\
         <p><strong>Lemma (Zorn).</strong> t</p>\
         <figure><p>[Picture: A tank]</p><figcaption>cap</figcaption></figure>"
    );
}

/// A note is a numbered mark in the text and a list of notes after it.
#[test]
fn notes() {
    let note = Inline::note(Text::plain("see there"));
    let text = Text::from_inlines(vec![Inline::run("word", CharStyle::default()), note]);
    assert_eq!(write_text(&text), "word<sup>[1]</sup><ol class=\"notes\"><li>see there</li></ol>");
}

/// Words selected inside a paragraph are written with no paragraph around them.
#[test]
fn selected_words_have_no_paragraph() {
    assert_eq!(write_text(&Text::plain("just words")), "just words");
}
