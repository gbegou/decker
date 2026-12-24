//! Tests of the HTML reader: pages as browsers, Word and Google Docs write them.

use decker_doc::{Align, BlockKind, Part};
use decker_text::{InlineKind, Script, Text};

use super::{read_blocks, write_blocks};

/// The plain characters of the first text of a block.
fn plain(kind: &BlockKind) -> String {
    kind.text(&Part::Body).map(Text::to_plain).unwrap_or_default()
}

/// The runs of a text as (characters, bold, italic).
fn runs(text: &Text) -> Vec<(String, bool, bool)> {
    text.inlines()
        .iter()
        .filter_map(|inline| inline.as_run())
        .map(|run| (run.text.clone(), run.style.bold, run.style.italic))
        .collect()
}

/// Headings, paragraphs and styles come across; white space is collapsed.
#[test]
fn headings_paragraphs_and_styles() {
    let blocks = read_blocks("<h2>The <i>title</i></h2>\n<p>Some   <b>bold</b>\n and <u>under</u> <code>c</code>.</p>");
    assert!(matches!(&blocks[0], BlockKind::Heading(heading) if heading.level == 2));
    assert_eq!(plain(&blocks[0]), "The title");
    let BlockKind::Paragraph(paragraph) = &blocks[1] else { panic!("a paragraph") };
    assert_eq!(paragraph.text.to_plain(), "Some bold and under c.");
    let kinds: Vec<_> = paragraph.text.inlines().iter().filter_map(|i| i.as_run()).collect();
    assert!(kinds.iter().any(|run| run.text == "bold" && run.style.bold));
    assert!(kinds.iter().any(|run| run.text == "under" && run.style.underline));
    assert!(kinds.iter().any(|run| run.text == "c" && run.style.code));
}

/// Google Docs wraps everything in `<b style="font-weight:normal">`: that is not bold.
#[test]
fn a_bold_element_that_says_normal_is_not_bold() {
    let html = "<b style=\"font-weight:normal\" id=\"docs-internal-guid-1\"><p><span style=\"font-weight:700\">Hi</span> there</p></b>";
    let blocks = read_blocks(html);
    let BlockKind::Paragraph(paragraph) = &blocks[0] else { panic!("a paragraph") };
    assert_eq!(runs(&paragraph.text), [("Hi".to_string(), true, false), (" there".to_string(), false, false)]);
}

/// Sub- and superscripts, by tag or by style; links keep web addresses only.
#[test]
fn scripts_and_links() {
    let html = "<p>H<sub>2</sub>O x<span style=\"vertical-align:super\">2</span> \
                <a href=\"https://example.org/a\">site</a> <a href=\"javascript:alert(1)\">bad</a> <a href=\"#top\">top</a></p>";
    let BlockKind::Paragraph(paragraph) = &read_blocks(html)[0] else { panic!("a paragraph") };
    let runs: Vec<_> = paragraph.text.inlines().iter().filter_map(|i| i.as_run()).collect();
    assert_eq!(runs[1].style.script, Script::Subscript);
    assert!(runs.iter().any(|run| run.text == "2" && run.style.script == Script::Superscript));
    assert!(runs.iter().any(|run| run.text == "site" && run.style.link.as_deref() == Some("https://example.org/a")));
    assert!(runs.iter().filter(|run| run.text == "bad" || run.text == "top").all(|run| run.style.link.is_none()));
}

/// Lists nest, number and start where they say.
#[test]
fn nested_lists() {
    let html = "<ul><li>a<ol start=\"3\"><li>a1</li><li>a2</li></ol></li><li><p>b</p></li></ul>";
    let blocks = read_blocks(html);
    let items: Vec<_> = blocks
        .iter()
        .filter_map(|kind| match kind {
            BlockKind::ListItem(item) => Some((item.level, item.ordered, item.start, item.text.to_plain())),
            _ => None,
        })
        .collect();
    assert_eq!(
        items,
        [
            (0, false, None, "a".to_string()),
            (1, true, Some(3), "a1".to_string()),
            (1, true, None, "a2".to_string()),
            (0, false, None, "b".to_string()),
        ]
    );
}

/// A table keeps its header, its alignment, its merged cells and its caption.
#[test]
fn tables() {
    let html = "<table><caption>Cap</caption><thead><tr><th>A</th><th>B</th></tr></thead>\
                <tbody><tr><td>1</td><td style=\"text-align:right\">2</td></tr>\
                <tr><td colspan=\"2\">wide <b>cell</b></td></tr></tbody></table>";
    let BlockKind::Table(table) = &read_blocks(html)[0] else { panic!("a table") };
    assert_eq!((table.rows.len(), table.columns.len(), table.header_rows), (3, 2, 1));
    assert_eq!(table.caption.to_plain(), "Cap");
    assert_eq!(table.rows[1][1].to_plain(), "2");
    assert_eq!(table.columns[1].align, Align::Right);
    assert_eq!(table.rows[2][0].to_plain(), "wide cell");
    assert_eq!(table.merges.len(), 1);
    assert!(table.is_covered(2, 1));
}

/// Cells with `rowspan` push the next cells of the rows below to the right.
#[test]
fn rowspans_take_places_below() {
    let html = "<table><tr><td rowspan=\"2\">a</td><td>b</td></tr><tr><td>c</td></tr></table>";
    let BlockKind::Table(table) = &read_blocks(html)[0] else { panic!("a table") };
    assert_eq!(table.rows[1][1].to_plain(), "c");
    assert_eq!(table.header_rows, 0);
}

/// Quotations and code blocks; the language of the code comes from its class.
#[test]
fn quotes_and_code() {
    let blocks = read_blocks(
        "<blockquote><p>One</p><p>Two</p></blockquote><pre><code class=\"language-rust\">fn a() {}\n  b</code></pre>",
    );
    assert!(matches!(&blocks[0], BlockKind::Quote(_)) && matches!(&blocks[1], BlockKind::Quote(_)));
    let BlockKind::Code(code) = &blocks[2] else { panic!("code") };
    assert_eq!((code.source.as_str(), code.language.as_str()), ("fn a() {}\n  b", "rust"));
}

/// Scripts, styles, comments, pictures and Word's markup leave no trace in the text.
#[test]
fn junk_is_dropped() {
    let html = "<html><head><style>p {color:red}</style><title>t</title></head><body>\
                <!--StartFragment--><script>alert(1)</script>\
                <p class=MsoNormal style='mso-margin-top-alt:auto;font-size:12.0pt'>Text<o:p></o:p><span style='display:none'>hidden</span>\
                <img src=\"x.png\" alt=\"alt\"></p><!--[if gte mso 9]><xml>junk</xml><![endif]--><!--EndFragment--></body></html>";
    let blocks = read_blocks(html);
    assert_eq!(blocks.len(), 1);
    assert_eq!(plain(&blocks[0]), "Text");
}

/// Word's lists are paragraphs with `mso-list`: bullets and numbers, by level.
#[test]
fn word_lists() {
    let html = "<p class=MsoListParagraph style='mso-list:l0 level1 lfo1'><![if !supportLists]>\
                <span style='mso-list:Ignore'>1.<span>&nbsp;&nbsp;</span></span><![endif]>First</p>\
                <p class=MsoListParagraph style='mso-list:l1 level2 lfo2'><![if !supportLists]>\
                <span style='font-family:Symbol;mso-list:Ignore'>&middot;<span>&nbsp;</span></span><![endif]>Inner</p>";
    let blocks = read_blocks(html);
    let BlockKind::ListItem(first) = &blocks[0] else { panic!("an item") };
    let BlockKind::ListItem(second) = &blocks[1] else { panic!("an item") };
    assert_eq!((first.level, first.ordered, first.text.to_plain().as_str()), (0, true, "First"));
    assert_eq!((second.level, second.ordered, second.text.to_plain().as_str()), (1, false, "Inner"));
}

/// Formulas: the LaTeX of KaTeX's MathML becomes Typst, and decker's own HTML round-trips.
#[test]
fn formulas() {
    let katex = "<p>Take <span class=\"katex\"><span class=\"katex-mathml\"><math><semantics><mrow><mi>x</mi></mrow>\
                 <annotation encoding=\"application/x-tex\">\\frac{a}{2}</annotation></semantics></math></span>\
                 <span class=\"katex-html\" aria-hidden=\"true\">xx</span></span> now</p>";
    let BlockKind::Paragraph(paragraph) = &read_blocks(katex)[0] else { panic!("a paragraph") };
    assert!(paragraph.text.inlines().iter().any(|i| matches!(&i.kind, InlineKind::Math(m) if m.source == "a/2")));
    assert_eq!(paragraph.text.to_plain().replace('\u{fffc}', "_"), "Take _ now");
}

/// What decker writes, it reads back: styles, lists, tables, formulas.
#[test]
fn decker_html_comes_back() {
    let html = "<h1>T</h1><p>a <strong>b</strong> <span class=\"math\" data-typst=\"x^2\">$x^{2}$</span></p>\
                <p class=\"equation\" data-typst=\"alpha\"><span class=\"math\" data-typst=\"alpha\">$$\\alpha$$</span></p>\
                <ul><li>i</li></ul>";
    let blocks = read_blocks(html);
    assert_eq!(blocks.len(), 4);
    assert!(matches!(&blocks[2], BlockKind::Equation(equation) if equation.source == "alpha"));
    assert_eq!(read_blocks(&write_blocks(&blocks)), blocks);
}

/// Text outside any block is a paragraph; a page with no text gives no block.
#[test]
fn bare_text_and_nothing() {
    let blocks = read_blocks("plain <b>words</b><br>after");
    assert_eq!(blocks.len(), 1);
    assert_eq!(plain(&blocks[0]).replace('\u{fffc}', "\n"), "plain words\nafter");
    assert!(read_blocks("<div> <!-- c --> <img src=\"a\"> </div>").is_empty());
    assert!(read_blocks("").is_empty());
}
