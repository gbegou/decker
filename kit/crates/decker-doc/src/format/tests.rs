//! Tests of the file format as a whole: documents written and read back.

use std::collections::BTreeSet;

use decker_layout::FloatPlace;
use decker_text::markdown::{self, Names};
use decker_text::{Change, InlineKind, Revision, Text};

use super::{read, write, write_block};
use crate::block::{
    BlockAttrs, BlockKind, Code, Equation, Heading, ListItem, Listing, Paragraph, Part, Quote, Raw, Styled, Theorem,
};
use crate::comment::{Comment, CommentId, Message};
use crate::document::Document;
use crate::figure::{Crop, Figure, Picture};
use crate::meta::Author;
use crate::operation::Operation;
use crate::table::{Align, Merge, Table};

/// A text from its Markdown, with no name known.
fn text(source: &str) -> Text {
    markdown::read(source, &Names::default())
}

/// A paragraph.
fn paragraph(source: &str) -> BlockKind {
    BlockKind::Paragraph(Paragraph { text: text(source) })
}

/// A list item.
fn item(level: u8, ordered: bool, start: Option<u32>, source: &str) -> BlockKind {
    BlockKind::ListItem(ListItem { level, ordered, start, text: text(source) })
}

/// Attributes with a label.
fn labelled(label: &str) -> BlockAttrs {
    BlockAttrs { label: Some(label.into()), ..BlockAttrs::default() }
}

/// Attributes of a block that continues the one before.
fn continuing() -> BlockAttrs {
    BlockAttrs { continues: true, ..BlockAttrs::default() }
}

/// A document from blocks.
fn document(blocks: Vec<(BlockAttrs, BlockKind)>) -> Document {
    let mut document = Document::new();
    for (attrs, kind) in blocks {
        document.insert(usize::MAX, attrs, kind);
    }
    document
}

/// What a document is, without the ids of its blocks, which are not saved.
fn content(document: &Document) -> Vec<(BlockAttrs, BlockKind)> {
    document.blocks().iter().map(|block| (block.attrs.clone(), block.kind.clone())).collect()
}

/// Checks that a document is written as `expected`, and that reading it gives it back.
fn check(document: &Document, expected: &str) {
    let written = write(document).expect("the document is written");
    assert_eq!(written, expected, "written:\n{written}");
    let back = read(&written, &BTreeSet::new()).expect("the file is read");
    assert_eq!(content(&back), content(document), "read back from:\n{written}");
    assert_eq!((&back.meta, &back.layout, &back.comments), (&document.meta, &document.layout, &document.comments));
}

/// A class decker does not know may hold a bracket: the picture whose caption has it is a picture still.
#[test]
fn a_bracket_in_the_attributes_of_a_caption_does_not_end_it() {
    let source = "::: {.theorem}\n[]{}\n\n::: {.subfigures}\n![[a]{.[}](tank.png)\n:::\n:::\n\n\
                  ![[By Ana]{.insertion author=\"Ana [Lab\"} at 5 [$]{style=\"Price ]\"}](a.png){#fig:a}\n\n\
                  See [the list](http://a.org/$all) and $x$.\n";
    let document = read(source, &BTreeSet::new()).expect("read");
    let sources: Vec<&str> = document
        .blocks()
        .iter()
        .filter_map(|block| if let BlockKind::Figure(figure) = &block.kind { figure.pictures.first() } else { None })
        .map(|picture| picture.source.as_str())
        .collect();
    assert_eq!(sources, ["tank.png", "a.png"]);
    let last = document.blocks().last().and_then(|block| block.kind.text(&Part::Body)).expect("a text");
    assert!(last.inlines().iter().any(|inline| matches!(&inline.kind, InlineKind::Math(math) if math.source == "x")));
    let written = write(&document).expect("written");
    assert!(written.contains(source.replace("5 [$]", "5 [\\$]").trim_end()), "{written}");
}

#[test]
fn headings_paragraphs_and_formulas() {
    let unnumbered = Heading { level: 2, text: text("Thanks"), numbered: false, appendix: true, ..Heading::default() };
    let blocks = vec![
        (labelled("sec:tides"), BlockKind::Heading(Heading { text: text("The *tides*"), ..Heading::default() })),
        (BlockAttrs::default(), paragraph("The moon pulls. The sea follows.")),
        (
            labelled("eq:pull"),
            BlockKind::Equation(Equation { source: "F = G m / r^2".into(), numbered: true, ..Equation::default() }),
        ),
        (
            BlockAttrs::default(),
            BlockKind::Equation(Equation {
                source: "a &= b \\\n  &= c".into(),
                numbered: false,
                alt: "a is b, which is c".into(),
                ..Equation::default()
            }),
        ),
        (BlockAttrs::default(), paragraph("")),
        (BlockAttrs::default(), BlockKind::PageBreak),
        (BlockAttrs::default(), BlockKind::Heading(unnumbered)),
    ];
    let expected = "\
# The *tides* {#sec:tides}

The moon pulls.
The sea follows.

$$ F = G m / r^2 $$ {#eq:pull}

$$
a &= b \\
  &= c
$$ {.unnumbered alt=\"a is b, which is c\"}

[]{}

\\newpage

## Thanks {.unnumbered .appendix}
";
    check(&document(blocks), expected);
}

#[test]
fn lists_with_levels_numbers_and_what_continues_an_item() {
    let blocks = vec![
        (BlockAttrs::default(), item(0, true, None, "Weigh the sample. Twice.")),
        (BlockAttrs::default(), item(1, false, None, "on the small scale")),
        (
            continuing(),
            BlockKind::Equation(Equation { source: "m = rho V".into(), numbered: true, ..Equation::default() }),
        ),
        (BlockAttrs::default(), item(0, true, None, "Heat it.")),
        (labelled("step:cool"), item(0, true, None, "Cool it.")),
        (BlockAttrs::default(), item(0, true, Some(7), "Much later.")),
        (BlockAttrs::default(), item(0, true, None, "Then.")),
        (BlockAttrs::default(), paragraph("After the list.")),
        (BlockAttrs::default(), item(0, true, None, "A new list.")),
        (BlockAttrs::default(), item(0, false, None, "")),
    ];
    let expected = "\
1. Weigh the sample.
    Twice.

    - on the small scale

        $$ m = rho V $$

2. Heat it.

::: {#step:cool}
3. Cool it.
:::

7. Much later.
8. Then.

After the list.

1. A new list.
-
";
    check(&document(blocks), expected);
}

#[test]
fn figures_alone_and_in_panels() {
    let crop = Crop { left: 1.5, bottom: 0.0, right: 2.0, top: 10.0 };
    let one = Picture { source: "tank.png".into(), alt: "A tank".into(), crop: Some(crop), ..Picture::default() };
    let side = Picture {
        source: "my side.png".into(),
        caption: text("Side"),
        label: Some("fig:side".into()),
        width: Some(0.4),
        ..Picture::default()
    };
    let above = Picture { source: "above.png".into(), ..Picture::default() };
    let wide = BlockAttrs { wide: true, ..labelled("fig:tank") };
    let blocks = vec![
        (
            wide,
            BlockKind::Figure(Figure {
                pictures: vec![one],
                caption: text("The [tank]{.smallcaps}."),
                width: Some(0.6),
            }),
        ),
        (
            labelled("fig:both"),
            BlockKind::Figure(Figure { pictures: vec![side, above], caption: text("Both."), width: None }),
        ),
    ];
    let expected = "\
![The [tank]{.smallcaps}.](tank.png){#fig:tank .wide width=\"60%\" alt=\"A tank\" trim=\"1.5 0 2 10\"}

::: {#fig:both .subfigures}
![Side](<my side.png>){#fig:side width=\"40%\"}
![](above.png)

Both.
:::
";
    check(&document(blocks), expected);
}

#[test]
fn a_drawing_is_a_figure_that_names_its_folder() {
    let pump = Picture { source: "figures/pump.drawing".into(), alt: "A pump".into(), ..Picture::default() };
    let figure = Figure { pictures: vec![pump], caption: text("The pump."), width: Some(0.5) };
    let blocks = vec![(labelled("fig:pump"), BlockKind::Figure(figure))];
    let expected = "![The pump.](figures/pump.drawing){#fig:pump width=\"50%\" alt=\"A pump\"}\n";
    check(&document(blocks.clone()), expected);
    let back = read(expected, &BTreeSet::new()).expect("read");
    let BlockKind::Figure(figure) = &back.blocks()[0].kind else { panic!("a figure") };
    assert!(figure.pictures[0].is_drawing());
    assert_eq!(crate::drawing_file(&figure.pictures[0].source), "figures/pump.drawing/presentation.toml");
}

#[test]
fn only_a_folder_named_as_a_drawing_is_one() {
    for (source, drawing) in [
        ("figures/pump.drawing", true),
        ("pump.drawing/", true),
        ("figures/.drawing", false),
        ("figures/pump.drawing.svg", false),
        ("figures/drawing", false),
    ] {
        assert_eq!(crate::is_drawing(source), drawing, "{source}");
    }
    assert_eq!(crate::drawing_picture("figures/pump.drawing", "pdf"), "figures/pump.drawing.pdf");
}

#[test]
fn tables_with_their_caption_and_what_else_they_have() {
    let mut runs = Table::new(2, 2);
    runs.rows = vec![vec![text("Run"), text("Depth $|h|$")], vec![text("a | b"), text("")]];
    runs.columns[1].align = Align::Right;
    runs.columns[0].width = Some(0.3);
    runs.merges.push(Merge { row: 1, column: 0, rows: 1, columns: 2 });
    runs.caption = text("The runs.");
    let mut bare = Table::new(1, 2);
    bare.rows = vec![vec![text("x"), text("y")]];
    bare.columns[0].align = Align::Center;
    let blocks = vec![(labelled("tab:runs"), BlockKind::Table(runs)), (BlockAttrs::default(), BlockKind::Table(bare))];
    let expected = "\
| Run | Depth $\\|h\\|$ |
| --- | --: |
| a \\| b |  |

: The runs. {#tab:runs widths=\"30% -\" spans=\"1,0,1,2\"}

|  |  |
| :-: | --- |
| x | y |
";
    check(&document(blocks), expected);
}

#[test]
fn code_and_raw_markup() {
    let code = Code { source: "print(\"tide\")\n```\n".into(), language: "python".into(), caption: text("Printing.") };
    let blocks = vec![
        (labelled("lst:tide"), BlockKind::Code(code)),
        (
            BlockAttrs::default(),
            BlockKind::Raw(Raw { typst: "#v(1cm)".into(), latex: "\\vspace{1cm}".into(), from_here: false }),
        ),
        (BlockAttrs::default(), BlockKind::Raw(Raw { typst: "#pagebreak()".into(), ..Raw::default() })),
        (BlockAttrs::default(), BlockKind::Raw(Raw { typst: "#set par()".into(), from_here: true, ..Raw::default() })),
        (BlockAttrs::default(), BlockKind::Raw(Raw { latex: "\\clearpage".into(), ..Raw::default() })),
    ];
    let expected = "\
````python
print(\"tide\")
```

````

: Printing. {#lst:tide}

```{=typst}
#v(1cm)
```
```{=latex}
\\vspace{1cm}
```

```{=typst}
#pagebreak()
```

```{=typst .from-here}
#set par()
```

```{=latex}
\\clearpage
```
";
    check(&document(blocks), expected);
}

#[test]
fn blocks_that_hold_others() {
    let theorem = Theorem {
        kind: "theorem".into(),
        name: "Stokes".into(),
        text: text("The flux is the circulation."),
        ..Theorem::default()
    };
    let deleted = Revision { change: Change::Deleted, author: "Ana".into(), date: String::new() };
    let blocks = vec![
        (labelled("thm:stokes"), BlockKind::Theorem(theorem)),
        (continuing(), BlockKind::Equation(Equation::default())),
        (continuing(), BlockKind::Quote(Quote { text: text("As was said.") })),
        (continuing(), paragraph("Hence the result.")),
        (BlockAttrs::default(), BlockKind::Quote(Quote { text: Text::new() })),
        (continuing(), item(0, false, None, "quoted item")),
        (
            BlockAttrs { revision: Some(deleted), ..BlockAttrs::default() },
            BlockKind::Quote(Quote { text: text("Gone.") }),
        ),
        (BlockAttrs::default(), BlockKind::Styled(Styled { style: "Key point".into(), text: text("Remember.") })),
        (BlockAttrs::default(), BlockKind::Listing(Listing::Contents)),
        (BlockAttrs::default(), BlockKind::Listing(Listing::Bibliography)),
        (labelled("sec:refs"), BlockKind::Listing(Listing::Bibliography)),
    ];
    let expected = "\
::: {#thm:stokes .theorem name=\"Stokes\"}
The flux is the circulation.

$$  $$

> As was said.

Hence the result.
:::

> []{}
>
> - quoted item

::: {.deletion author=\"Ana\"}
> Gone.
:::

::: {custom-style=\"Key point\"}
Remember.
:::

::: {.contents}
:::

::: {#refs}
:::

::: {#sec:refs .bibliography}
:::
";
    check(&document(blocks), expected);
}

#[test]
fn the_header_holds_the_title_block_and_the_comments() {
    let mut document = document(vec![(BlockAttrs::default(), paragraph("Text."))]);
    document.meta.title = text("Waves in a *shallow* tank");
    document.meta.summary = text("We measure. We conclude.");
    document.meta.affiliations = vec!["University of Brest".into()];
    document.meta.authors =
        vec![Author { name: "Ana Le Gall".into(), affiliations: vec![0], corresponding: true, ..Author::default() }];
    document.meta.track_changes = true;
    let reply = Message { text: "Yes.".into(), author: "Ana".into(), ..Message::default() };
    let (author, date) = ("Ben".into(), "2026-12-07T14:30:00Z".into());
    let note = Message { text: "Is this \"right\"?".into(), author, date, ..Message::default() };
    let comment = Comment { id: CommentId(3), note, replies: vec![reply], resolved: false };
    document.apply(Operation::PutComment { comment }).expect("a comment can always be put");
    let expected = "\
+++
title = \"Waves in a *shallow* tank\"
track_changes = true
affiliations = [\"University of Brest\"]
abstract = \"\"\"
We measure.
We conclude.\"\"\"

[[authors]]
name = \"Ana Le Gall\"
affiliations = [1]
corresponding = true

[[comments]]
id = 3
text = 'Is this \"right\"?'
author = \"Ben\"
date = \"2026-12-07T14:30:00Z\"

[[comments.replies]]
text = \"Yes.\"
author = \"Ana\"
+++

Text.
";
    check(&document, expected);
}

#[test]
fn names_after_an_at_sign_are_told_apart_by_the_labels_and_the_acronyms() {
    let source = "# Tides {#sec:tides}\n\nSee @sec:tides, @dns and @knuth1984.\n";
    let acronyms = BTreeSet::from(["dns".to_string()]);
    let document = read(source, &acronyms).expect("the file is read");
    let BlockKind::Paragraph(paragraph) = &document.blocks()[1].kind else { panic!("a paragraph") };
    let kinds: Vec<&str> = paragraph
        .text
        .inlines()
        .iter()
        .filter_map(|inline| match &inline.kind {
            decker_text::InlineKind::Reference(_) => Some("reference"),
            decker_text::InlineKind::Acronym(_) => Some("acronym"),
            decker_text::InlineKind::Citation(_) => Some("citation"),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, ["reference", "acronym", "citation"]);
    assert_eq!(write(&document).expect("written"), source);
}

#[test]
fn what_is_written_by_hand_is_read_too() {
    let source = "+++\ntitle = \"T\"\n+++\nIntro\ncontinued.\n\n* a\n+ b\n\n    under b\n\n2) c\n\n| h |\n|---|\n| 1 |\n: cap\n\n::: {.proof}\nDone.\n";
    let document = read(source, &BTreeSet::new()).expect("the file is read");
    let expected = vec![
        (BlockAttrs::default(), paragraph("Intro continued.")),
        (BlockAttrs::default(), item(0, false, None, "a")),
        (BlockAttrs::default(), item(0, false, None, "b")),
        (continuing(), paragraph("under b")),
        (BlockAttrs::default(), item(0, true, Some(2), "c")),
        (
            BlockAttrs::default(),
            BlockKind::Table(Table {
                caption: text("cap"),
                rows: vec![vec![text("h")], vec![text("1")]],
                ..Table::new(2, 1)
            }),
        ),
        (
            BlockAttrs::default(),
            BlockKind::Theorem(Theorem { kind: "proof".into(), text: text("Done."), ..Theorem::default() }),
        ),
    ];
    assert_eq!(content(&document), expected);
}

#[test]
fn a_header_that_is_not_valid_is_an_error_that_says_where() {
    let error = read("+++\ntitle = \"T\"\ndate = 3\n+++\n", &BTreeSet::new()).expect_err("a number").to_string();
    assert!(error.contains("date") && error.contains("string"), "{error}");
    let error = read("+++\ntitle = \"T\"\ndate = \n+++\n", &BTreeSet::new()).expect_err("nothing").to_string();
    assert!(error.contains("line 2"), "{error}");
}

#[test]
fn the_layout_is_written_as_what_differs_from_its_base() {
    let mut document = Document::new();
    document.push(paragraph("Text."));
    document.layout = decker_layout::newest_base("JFM").expect("decker has this base").clone();
    document.layout.text.size = decker_layout::Length::points_of(11.0);
    let source = "+++\n[layout]\nbase = \"JFM\"\nbase_version = 1\n\n[layout.text]\nsize = \"11pt\"\n+++\n\nText.\n";
    check(&document, source);
    // A layout that names nothing is the usual one with what is written changed.
    let short = read("+++\n[layout.page]\ncolumns = 2\n+++\n", &BTreeSet::new()).expect("a valid header");
    assert_eq!((short.layout.base.as_str(), short.layout.page.columns), ("A4 article", 2));
}

#[test]
fn a_layout_that_cannot_be_read_is_an_error_that_says_why() {
    let unknown = read("+++\n[layout]\nbase = \"Nature\"\n+++\n", &BTreeSet::new()).expect_err("an unknown base");
    assert!(unknown.to_string().contains("Nature"), "{unknown}");
    let wrong = read("+++\n[layout.page]\ncolumns = \"two\"\n+++\n", &BTreeSet::new()).expect_err("no number");
    assert!(wrong.to_string().contains("page.columns"), "{wrong}");
}

#[test]
fn an_empty_document_is_an_empty_file() {
    check(&Document::new(), "");
}

#[test]
fn languages_are_written_in_pandocs_syntax_and_read_back() {
    let french = BlockAttrs { language: Some("fr".into()), ..BlockAttrs::default() };
    let heading = Heading { level: 2, text: text("Résumé"), numbered: false, ..Heading::default() };
    let mut document = document(vec![
        (BlockAttrs::default(), paragraph("As Poincaré wrote, [la vie]{lang=\"fr\"}.")),
        (french.clone(), paragraph("Nous étudions les vagues.")),
        (BlockAttrs { language: Some("zxx".into()), ..BlockAttrs::default() }, BlockKind::PageBreak),
        (french, BlockKind::Heading(heading)),
    ]);
    document.meta.language = "en-GB".into();
    let expected = "+++\nlanguage = \"en-GB\"\n+++\n\n\
As Poincaré wrote, [la vie]{lang=\"fr\"}.\n\n\
::: {lang=\"fr\"}\nNous étudions les vagues.\n:::\n\n\
::: {lang=\"zxx\"}\n\\newpage\n:::\n\n\
## Résumé {.unnumbered lang=\"fr\"}\n";
    let written = write(&document).expect("the document is written");
    assert!(written.contains("language = \"en-GB\""), "{written}");
    assert!(written.contains(expected.split("+++\n\n").nth(1).unwrap_or_default()), "{written}");
    let back = read(&written, &BTreeSet::new()).expect("the file is read");
    assert_eq!(content(&back), content(&document));
    assert_eq!(back.meta.language, "en-GB");
}

#[test]
fn blocks_and_brackets_nested_without_end_are_read_and_keep_their_text() {
    let deep = 3_000;
    for (open, close) in [("> ", ""), ("^[", "]"), ("[", "](x)"), ("[", "]{.underline}"), ("::: {.a}\n", "\n:::")] {
        let source = format!("{}words{}\n", open.repeat(deep), close.repeat(deep));
        let document = read(&source, &BTreeSet::new()).expect("read");
        let written = write(&document).expect("written");
        assert!(written.contains("words"), "{open}");
        // What was read as characters is written so that it stays characters.
        assert_eq!(read(&written, &BTreeSet::new()).expect("read again"), document, "{open}");
    }
}

#[test]
fn odd_input_does_not_change_when_it_is_saved_a_second_time() {
    for source in [
        ":::} a\n",
        "\\ h\n",
        "a ~ b\n\n~\n",
        "a `` b\nc `` d\n",
        "\u{a0}\n",
        "+++\n\na\n",
        "|\n|-",
        "| a | b\n|---|---\n| c | d\n",
        "a<br>\n",
    ] {
        let once = write(&read(source, &BTreeSet::new()).expect("read")).expect("written");
        let twice = write(&read(&once, &BTreeSet::new()).expect("read again")).expect("written");
        assert_eq!(once, twice, "{source:?}");
    }
}

#[test]
fn a_table_without_its_last_bars_keeps_its_last_column() {
    let document = read("| a | b\n|---|---\n| c | d\n", &BTreeSet::new()).expect("read");
    let BlockKind::Table(table) = &document.blocks()[0].kind else { panic!("a table") };
    assert_eq!(table.columns.len(), 2);
    assert_eq!(table.rows[1][1].to_plain(), "d");
}

#[test]
fn code_that_holds_indented_backticks_ends_where_it_ends() {
    let mut document = Document::new();
    let source = String::from("a\n  ```\nb");
    document.push(BlockKind::Code(Code { source, ..Code::default() }));
    let written = write(&document).expect("written");
    assert_eq!(content(&read(&written, &BTreeSet::new()).expect("read")), content(&document), "{written}");
}

#[test]
fn what_decker_does_not_know_is_kept_where_it_was() {
    let source = "+++\ntitle = \"Tides\"\nroom = 12\n\n[[authors]]\nname = \"Ana\"\nphone = \"98\"\n\n\
                  [file]\nsubject = \"Water\"\nstatus = \"draft\"\n\n[[pictures]]\nfile = \"a.png\"\ntaken = 2026-12-01\n\n\
                  [layout]\nbase = \"A4 article\"\nbase_version = 1\n\n[layout.page]\nbleed = \"1cm\"\n\n\
                  [[comments]]\nid = 1\ntext = \"Why?\"\nmood = \"blue\"\n\n[[comments.replies]]\ntext = \"So.\"\nseen = true\n\n\
                  [venue]\ncity = \"Brest\"\n+++\n\n\
                  # One {#sec:one .boxed level=\"3\"}\n\n[2 points]{.pts}, [**bold** and $x$]{.comment id=\"1\"}.\n\n\
                  [[@sec:one]{.page}]{.pts}, [now]{color=\"nice\"}.\n\n\
                  ::: {level=\"3\"}\nA paragraph.\n:::\n\n::: {.lemma .boxed}\nIt holds.\n:::\n\n\
                  ::: {.subfigures width=\"8cm\"}\n![A](a.png){.framed}\n![B](b.png){#fig:b shadow=\"2\"}\n:::\n\n\
                  ![C](c.png){trim=\"left\"}\n\n| a |\n| --- |\n| b |\n\n: Runs {.striped}\n\n$$ x $$ {.boxed}\n";
    let read = |source: &str| read(source, &BTreeSet::new()).expect("a document");
    let document = read(source);
    let written = write(&document).expect("written");
    let (header, body) = written.split_at(written.rfind("+++").expect("a header"));
    assert_eq!(body, &source[source.rfind("+++").expect("a header")..]);
    // The fields may be in another order: they are compared as what they say.
    let fields = |text: &str| text.trim_start_matches("+++").parse::<toml::Table>().expect("TOML");
    let before = source.split_at(source.rfind("+++").expect("a header")).0;
    assert_eq!(fields(header), fields(before));
    assert_eq!(read(&written), document);
    // A title that becomes a paragraph does not become a block of an unknown kind.
    let mut turned = document.clone();
    let title = turned.blocks()[0].id;
    let kind = BlockKind::Paragraph(Paragraph { text: Text::plain("One") });
    turned.apply(Operation::SetKind { block: title, kind }).expect("turned");
    let written = write(&turned).expect("written");
    assert!(written.contains("::: {#sec:one level=\"3\" class=\"boxed\"}\nOne\n:::"), "{written}");
}

#[test]
fn the_language_of_a_section_is_a_name_decker_knows() {
    let source = "# Results {#sec:results section-lang=\"en\"}\n\nWords.\n";
    let document = read(source, &BTreeSet::new()).expect("a document");
    let block = &document.blocks()[0];
    assert_eq!(block.attrs.unread, None);
    let BlockKind::Heading(heading) = &block.kind else { panic!("a heading") };
    assert_eq!(heading.section_language.as_deref(), Some("en"));
    assert_eq!(write_block(block).trim(), source.lines().next().unwrap_or_default());
}

#[test]
fn a_figure_says_where_it_stands_and_a_place_decker_does_not_know_is_kept() {
    let source = "![A](a.png){place=\"page\"}\n\n| a |\n|---|\n| b |\n\n: T. {#tab:t place=\"bottom\"}\n\n![B](b.png){place=\"attic\"}\n";
    let read = read(source, &BTreeSet::new()).expect("a document");
    let places: Vec<Option<FloatPlace>> = read.blocks().iter().map(|block| block.attrs.place).collect();
    assert_eq!(places, [Some(FloatPlace::Page), Some(FloatPlace::Bottom), None]);
    assert_eq!(read.blocks()[2].attrs.unread.as_deref(), Some("place=\"attic\""));
    assert!(write(&read).expect("written").contains("{place=\"attic\"}"));
}
