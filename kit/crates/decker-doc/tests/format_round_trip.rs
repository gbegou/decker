//! Random documents written to `document.md` and read back: the file must give the same
//! document.
//!
//! The documents are made to avoid the few cases the format documents as coming back
//! different (see `decker_doc::format`): blocks continue only what can be continued, a
//! list item does not continue a list item, texts have no space at their ends.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::edit::{Editor, Stamp};
use decker_doc::format::{join, read, write, write_files, ChapterFault};
use decker_doc::{
    Align, AnswerForm, AnswerSpace, Author, Block, BlockAttrs, BlockKind, Code, Column, Comment, CommentId, Credit,
    CreditPlace, Crop, Document, Edition, Equation, Figure, FileDate, FileMetadata, Heading, ListItem, Listing, Merge,
    Message, Metadata, Operation, Paragraph, Picture, PictureInfo, Quote, Raw, Styled, Table, TagSettings, Theorem,
};
use decker_layout::unread::Unread;
use decker_layout::FloatPlace;
use decker_text::markdown::{self, Names};
use decker_text::{Change, Revision, Text};
use proptest::prelude::*;

/// A text: read from random characters, many of them signs of Markdown, then kept only if
/// it is one that writing and reading give back (the texts that are not are the business
/// of `decker-text`'s own tests).
fn text() -> impl Strategy<Value = Text> {
    // `prop_map` turns what a strategy makes into something else.
    "[ab .!?*_\\[\\](){}$|:>#@`~^\\\\0-9=\"-]{0,24}".prop_map(|source| {
        let names = Names::default();
        let text = markdown::read(source.trim(), &names);
        let on_lines = markdown::read(markdown::write(&text).trim(), &names);
        let on_one = markdown::read(markdown::write_on_one_line(&text).trim(), &names);
        if on_lines == text && on_one == text {
            text
        } else {
            Text::plain("plain")
        }
    })
}

/// One of a few given strings.
fn one_of(choices: &'static [&'static str]) -> impl Strategy<Value = String> {
    proptest::sample::select(choices).prop_map(str::to_string)
}

/// A share of the width, in hundredths.
fn share() -> impl Strategy<Value = Option<f64>> {
    proptest::option::of((1u32..=100).prop_map(|hundredths| f64::from(hundredths) / 100.0))
}

/// The attributes any block may have. Labels start with a capital, which no text has, so
/// that no `@name` of a text becomes a cross-reference.
fn attrs() -> impl Strategy<Value = BlockAttrs> {
    let label = proptest::option::weighted(0.3, (0u8..9).prop_map(|n| format!("L{n}")));
    let revision = proptest::option::weighted(
        0.2,
        (any::<bool>(), one_of(&["", "Ana", "B \"q\" é"]), one_of(&["", "2026-12-07T14:30:00Z"])).prop_map(
            |(inserted, author, date)| Revision {
                change: if inserted { Change::Inserted } else { Change::Deleted },
                author,
                date,
            },
        ),
    );
    let language = proptest::option::weighted(0.2, one_of(&["fr", "en-GB", "zxx"]));
    let place = proptest::option::weighted(0.2, proptest::sample::select(FloatPlace::ALL.to_vec()));
    let only = prop_oneof![4 => Just(""), 2 => Just("teacher"), 1 => Just("client \"q\"é")]
        .prop_map(|tags| tags.split_whitespace().map(String::from).collect::<Vec<_>>());
    // What it is written inside of, for one that has tags.
    let around = one_of(&["", "", "long", "long full|teacher2"]).prop_map(|layers| {
        let layers = layers.split('|').filter(|layer| !layer.is_empty());
        layers.map(|layer| layer.split(' ').map(String::from).collect::<Vec<_>>()).collect::<Vec<_>>()
    });
    let only = (only, around).prop_map(|(only, around)| if only.is_empty() { (only, vec![]) } else { (only, around) });
    (label, proptest::bool::weighted(0.1), proptest::bool::weighted(0.1), place, revision, language, only).prop_map(
        |(label, landscape, wide, place, revision, language, (only, around))| BlockAttrs {
            only,
            around,
            label,
            continues: false,
            deeper: 0,
            landscape,
            wide,
            place,
            unread: language.as_ref().map(|_| "level=\"3 a\"".to_string()),
            revision,
            language,
        },
    )
}

/// A picture.
fn picture() -> impl Strategy<Value = Picture> {
    let crop = proptest::option::weighted(
        0.3,
        (0u32..50, 0u32..50, 0u32..50, 0u32..50).prop_map(|(left, bottom, right, top)| Crop {
            left: f64::from(left) / 4.0,
            bottom: f64::from(bottom),
            right: f64::from(right) / 8.0,
            top: f64::from(top),
        }),
    );
    let source = one_of(&["tank.png", "my fig (1).pdf", "dir/é.svg", "", "a>b\\c.png"]);
    let label = proptest::option::weighted(0.3, (0u8..9).prop_map(|n| format!("P{n}")));
    let credit = proptest::sample::select(vec![CreditPlace::Hidden, CreditPlace::Hidden, CreditPlace::Under]);
    (source, text(), label, one_of(&["", "A tank", "say \"hi\" {x}"]), crop, credit, share()).prop_map(
        |(source, caption, label, alt, crop, credit, share)| Picture {
            // A picture alone in its figure has none: they are the figure's.
            unread: label.is_some().then(|| format!(".framed note={alt:?}")),
            width: share.filter(|_| label.is_some()),
            source,
            caption,
            label,
            alt,
            crop,
            credit,
        },
    )
}

/// What is known of a picture.
fn picture_info() -> impl Strategy<Value = PictureInfo> {
    let file = one_of(&["tank.png", "my fig (1).pdf", "a>b\\c.png"]);
    (file, text(), words(), words(), words()).prop_map(|(file, caption, author, license, link)| PictureInfo {
        unread: unread(&license),
        file,
        caption,
        credit: Credit { author, license, link },
    })
}

/// A table, its grid always full.
fn table() -> impl Strategy<Value = Table> {
    (1usize..4, 0usize..4).prop_flat_map(|(columns, rows)| {
        let align = proptest::sample::select(vec![Align::Left, Align::Center, Align::Right]);
        let column = (align, share()).prop_map(|(align, width)| Column { align, width });
        let merge = (0usize..3, 0usize..3, 1usize..3, 1usize..3).prop_map(|(row, column, rows, columns)| Merge {
            row,
            column,
            rows,
            columns,
        });
        (
            proptest::collection::vec(column, columns),
            proptest::collection::vec(proptest::collection::vec(text(), columns), rows),
            0..=rows,
            proptest::collection::vec(merge, 0..3),
            text(),
        )
            .prop_map(|(columns, rows, header_rows, merges, caption)| {
                let (revised_rows, revised_columns) = ((0..header_rows).collect(), vec![columns.len() - 1]);
                Table { columns, rows, header_rows, merges, revised_rows, revised_columns, caption }.settled()
            })
    })
}

/// A block of any kind but a list item.
fn kind() -> impl Strategy<Value = BlockKind> {
    let equation = one_of(&["a = b", "", "x^2 |y|", "a &= b \\\n  &= c", "sum_(i=1)^n\n- i"]);
    let code = || one_of(&["", "print(1)", "a\n\n  b\n", "```\n:::\n- x", "| a |\n$$"]);
    let listing = proptest::sample::select(vec![
        Listing::Contents,
        Listing::Figures,
        Listing::Tables,
        Listing::Codes,
        Listing::Index,
        Listing::Symbols,
        Listing::Acronyms,
        Listing::Bibliography,
    ]);
    // `prop_oneof!` picks one of the strategies; `boxed` gives them all the same type.
    prop_oneof![
        4 => text().prop_map(|text| BlockKind::Paragraph(Paragraph { text })),
        2 => (1u8..=6, text(), any::<bool>(), any::<bool>())
            .prop_map(|(level, text, numbered, appendix)| BlockKind::Heading(Heading { level, text, numbered, appendix, ..Heading::default() })),
        1 => (equation, any::<bool>()).prop_map(|(source, numbered)| BlockKind::Equation(Equation { source, numbered, ..Equation::default() })),
        1 => (proptest::collection::vec(picture(), 0..3), text(), share())
            .prop_map(|(pictures, caption, width)| BlockKind::Figure(Figure { pictures, caption, width })),
        1 => table().prop_map(BlockKind::Table),
        1 => (code(), one_of(&["", "python", "c++"]), text())
            .prop_map(|(source, language, caption)| BlockKind::Code(Code { source, language, caption })),
        1 => (one_of(&["theorem", "proof", "définition", "toc"]), one_of(&["", "Stokes", "a \"b\""]), text())
            .prop_map(|(kind, name, text)| {
                // `.toc` is a word decker does not know; the others are known, or said to be a kind.
                let undeclared = kind == "toc";
                BlockKind::Theorem(Theorem { kind, name, text, undeclared })
            }),
        1 => text().prop_map(|text| BlockKind::Quote(Quote { text })),
        1 => (one_of(&["Key point", "note"]), text()).prop_map(|(style, text)| BlockKind::Styled(Styled { style, text })),
        1 => Just(BlockKind::PageBreak),
        1 => (0..AnswerForm::ALL.len(), 1u8..60, proptest::option::of(0u8..20)).prop_map(|(form, size, points)| {
            let form = AnswerForm::ALL[form];
            // No space has no size.
            let size = if form == AnswerForm::None { 0.0 } else { f64::from(size) };
            BlockKind::Answer(AnswerSpace { form, size, points: points.map(|points| f64::from(points) / 2.0) })
        }),
        1 => listing.prop_map(BlockKind::Listing),
        1 => (code(), code(), any::<bool>()).prop_map(|(typst, latex, from_here)| BlockKind::Raw(Raw { typst, latex, from_here })),
    ]
    .boxed()
}

/// A list item. A start is only given to a numbered item, and is never the number the
/// item would have anyway (lists here are too short to count up to it).
fn item() -> impl Strategy<Value = BlockKind> {
    let start = prop_oneof![4 => Just(None), 1 => Just(Some(40u32)), 1 => Just(Some(7u32))];
    (0u8..3, any::<bool>(), start, text()).prop_map(|(level, ordered, start, text)| {
        let start = if ordered { start } else { None };
        BlockKind::ListItem(ListItem { level, ordered, start, text })
    })
}

/// Whether a kind of block can be continued by others.
fn is_head(kind: &BlockKind) -> bool {
    matches!(kind, BlockKind::Theorem(_) | BlockKind::Quote(_) | BlockKind::Styled(_) | BlockKind::ListItem(_))
}

/// A block with its attributes, not in a document yet.
type Draft = (BlockAttrs, BlockKind);

/// A block and those that continue it, when its kind can be continued. Some of these hold others too.
fn group() -> impl Strategy<Value = Vec<Draft>> {
    let inner = (attrs(), prop_oneof![5 => kind(), 1 => item().boxed()]).prop_map(|draft| vec![draft]);
    group_of(group_of(inner, 0..3), 0..3)
}

/// A block that holds some of the groups `inner` gives, when its kind can.
fn group_of(
    inner: impl Strategy<Value = Vec<Draft>>,
    count: std::ops::Range<usize>,
) -> impl Strategy<Value = Vec<Draft>> {
    let head = (attrs(), prop_oneof![3 => kind(), 2 => item().boxed()]);
    (head, proptest::collection::vec(inner, count)).prop_map(|(head, inner)| {
        let is_item = |kind: &BlockKind| matches!(kind, BlockKind::ListItem(_));
        let in_item = is_item(&head.1);
        let mut blocks = vec![head];
        if is_head(&blocks[0].1) {
            let fits = |group: &Vec<Draft>| !(in_item && is_item(&group[0].1));
            let continuing = inner.into_iter().filter(fits).flatten().map(|(attrs, kind)| (attrs.within(), kind));
            blocks.extend(continuing);
        }
        blocks
    })
}

/// A line of text for the header: any printable characters.
fn words() -> impl Strategy<Value = String> {
    "[a-zé \"'\\\\#=\\[\\]]{0,12}"
}

/// Fields decker does not know, made from a text that is there anyway: none when it is empty.
fn unread(text: &str) -> Unread {
    let named = [("room", toml::Value::from(text)), ("\"a b\"", toml::Value::from(vec![1, 2]))];
    named.into_iter().filter(|_| !text.is_empty()).map(|(name, value)| (name.to_string(), value.to_string())).collect()
}

/// What a document asks of the metadata of its files.
fn file_metadata() -> impl Strategy<Value = FileMetadata> {
    let names = || proptest::option::of(proptest::collection::vec(words(), 0..3));
    let on = (0u16..2100, 1u8..13, 1u8..29).prop_map(|(year, month, day)| FileDate::On { year, month, day });
    let date = prop_oneof![Just(FileDate::Automatic), Just(FileDate::None), on];
    (any::<bool>(), proptest::option::of(words()), names(), words(), names(), date).prop_map(
        |(anonymous, title, authors, subject, keywords, date)| FileMetadata {
            unread: unread(&subject),
            anonymous,
            title,
            authors,
            subject,
            keywords,
            date,
        },
    )
}

/// The title block.
fn metadata() -> impl Strategy<Value = Metadata> {
    let author = (words(), proptest::collection::vec(0usize..3, 0..3), words(), words(), any::<bool>()).prop_map(
        |(name, affiliations, email, orcid, corresponding)| Author {
            unread: unread(&orcid),
            name,
            affiliations,
            email,
            orcid,
            corresponding,
        },
    );
    (
        (text(), text(), proptest::collection::vec(author, 0..3)),
        (proptest::collection::vec(words(), 0..3), proptest::collection::vec(words(), 0..3)),
        (
            (words(), words()),
            any::<(bool, bool, bool, bool)>(),
            proptest::collection::vec(words(), 0..2),
            (file_metadata(), proptest::collection::vec(picture_info(), 0..2), editions()),
        ),
    )
        .prop_map(
            |(
                (title, summary, authors),
                (affiliations, keywords),
                (
                    (date, language),
                    (track_changes, numbers_on_demand, hide_authors, shown),
                    bibliography,
                    (file, pictures, (editions, tags)),
                ),
            )| {
                Metadata {
                    unread: unread(&date),
                    title,
                    authors,
                    affiliations,
                    summary,
                    keywords,
                    date,
                    language,
                    bibliography,
                    track_changes,
                    numbers_on_demand,
                    hide_authors,
                    editions: if shown { editions } else { Vec::new() },
                    tags,
                    file,
                    pictures,
                }
            },
        )
}

/// Editions, in any order, and how two tags are numbered.
fn editions() -> impl Strategy<Value = (Vec<Edition>, Vec<TagSettings>)> {
    (words(), any::<bool>(), one_of(&["", "values-B.toml"])).prop_map(|(name, with_the_rest, values)| {
        let edition = |id: &str| Edition { id: id.into(), unread: unread(&name), ..Edition::default() };
        let key = Edition { name: name.clone(), shows: vec!["solution".into()], values, ..edition("the key") };
        let tag = |tag: &str| TagSettings { tag: tag.into(), unread: unread(&name), ..TagSettings::default() };
        let teacher = TagSettings { with_the_rest, letter: "N".into(), ..tag("teacher") };
        (vec![key, edition("client")], vec![teacher, tag("client")])
    })
}

/// Comments, each with its own id.
fn comments() -> impl Strategy<Value = Vec<Comment>> {
    let note = || {
        ("[a-z \"\n]{0,12}", words(), words()).prop_map(|(text, author, date)| Message {
            unread: unread(&date),
            text,
            author,
            date,
        })
    };
    let comment = (note(), proptest::collection::vec(note(), 0..3), any::<bool>());
    proptest::collection::btree_map(1u64..50, comment, 0..3).prop_map(|comments| {
        let comment = |(id, (note, replies, resolved))| Comment { id: CommentId(id), note, replies, resolved };
        comments.into_iter().map(comment).collect()
    })
}

/// A whole document.
fn document() -> impl Strategy<Value = Document> {
    (proptest::collection::vec(group(), 0..6), metadata(), comments()).prop_map(|(groups, meta, comments)| {
        let mut document = Document::new();
        for (attrs, kind) in groups.into_iter().flatten() {
            document.insert(usize::MAX, attrs, kind);
        }
        document.meta = meta;
        for comment in comments {
            document.apply(Operation::PutComment { comment }).expect("a comment can always be put");
        }
        document
    })
}

/// A block without its id, which is not saved.
fn content(block: &Block) -> (&BlockAttrs, &BlockKind) {
    (&block.attrs, &block.kind)
}

/// What the comments on each block say, in the order of the blocks: their numbers may change.
fn said(document: &Document) -> Vec<Vec<String>> {
    let note = |id: u64| {
        let comment = document.comments.iter().find(|comment| comment.id.0 == id);
        comment.map_or(String::from("no such comment"), |comment| comment.note.text.clone())
    };
    let texts = document.blocks().iter().map(|block| block.kind.text(&decker_doc::Part::Body));
    texts.map(|text| text.map(Text::comment_ids).into_iter().flatten().map(note).collect()).collect()
}

/// The documents the other tests and the manual are made from.
const SAMPLES: [&str; 4] = [
    "crates/decker-typeset/tests/samples/science/document.md",
    "tests/outside/paper/document.md",
    "apps/looks/samples/paper/document.md",
    "apps/manual/samples/pendulum/document.md",
];

#[test]
fn a_sample_with_its_chapters_in_files_is_the_same_document() {
    for sample in SAMPLES {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(sample);
        let mut document = read(&std::fs::read_to_string(&path).expect(sample), &BTreeSet::new()).expect(sample);
        Editor::new(&mut document, Stamp::default()).keep_in_files(&[]).expect("kept in files");
        let texts = write_files(&document).expect("written");
        assert!(!texts.chapters.is_empty(), "{sample}");
        let files: BTreeMap<String, String> = texts.chapters.iter().cloned().collect();
        let joined = join(&texts.main, |name| files.get(name).cloned().ok_or(ChapterFault::NotFound));
        assert_eq!(joined.faults, [], "{sample}");
        let back = read(&joined.text, &BTreeSet::new()).expect(sample);
        let without_ids = |document: &Document| write(&document.in_one_file()).expect("written");
        assert_eq!(without_ids(&back), without_ids(&document), "{sample}");
        assert_eq!(write_files(&back).expect("written again"), texts, "{sample}");
    }
}

proptest! {
    #[test]
    fn a_document_written_and_read_is_the_same(document in document()) {
        let written = write(&document).expect("the document is written");
        let back = read(&written, &BTreeSet::new()).expect("the file is read");
        let (before, after): (Vec<_>, Vec<_>) = (document.blocks().iter().map(content).collect(), back.blocks().iter().map(content).collect());
        prop_assert_eq!(after, before, "the file:\n{}", written);
        prop_assert_eq!(&back.meta, &document.meta, "the file:\n{}", written);
        prop_assert_eq!(&back.comments, &document.comments, "the file:\n{}", written);
        // Written again, the file is the same to the letter.
        prop_assert_eq!(write(&back).expect("written again"), written);
    }

    #[test]
    fn chapters_cut_into_files_and_joined_are_the_same_document(document in document(), which in any::<u8>()) {
        let mut document = document;
        // Some chapters in files, some not.
        let blocks = document.blocks();
        let headings: Vec<_> = document.chapters().iter().map(|chapter| blocks[chapter.start].id).collect();
        for (rank, heading) in headings.into_iter().enumerate() {
            if which >> (rank % 8) & 1 == 1 {
                Editor::new(&mut document, Stamp::default()).keep_in_files(&[heading]).expect("kept in a file");
            }
        }
        let texts = write_files(&document).expect("written");
        prop_assert_eq!(texts.chapters.len(), document.chapter_files().len());
        let files: BTreeMap<String, String> = texts.chapters.iter().cloned().collect();
        let joined = join(&texts.main, |name| files.get(name).cloned().ok_or(ChapterFault::NotFound));
        prop_assert_eq!(&joined.faults, &[], "the files:\n{:#?}", texts);
        prop_assert_eq!(&joined.text, &write(&document).expect("written"), "the files:\n{:#?}", texts);
        let back = read(&joined.text, &BTreeSet::new()).expect("read");
        let (before, after): (Vec<_>, Vec<_>) = (document.blocks().iter().map(content).collect(), back.blocks().iter().map(content).collect());
        prop_assert_eq!(after, before, "the file:\n{}", joined.text);
        prop_assert_eq!(write_files(&back).expect("written again"), texts);
        // In one file, it is the document without the names.
        prop_assert_eq!(document.in_one_file().chapter_files().len(), 0);
    }

    #[test]
    fn comments_stay_on_their_words_when_chapters_are_cut_into_files(
        chapters in proptest::collection::vec((any::<bool>(), proptest::collection::vec(0u64..6, 0..4)), 1..5),
    ) {
        // Each paragraph has the comment of its number; 0 is none. The same one can be in two chapters.
        let mut source = String::new();
        for (chapter, (in_file, marked)) in chapters.iter().enumerate() {
            let paragraph = |(at, id): (usize, &u64)| match id {
                0 => format!("\nWords {at}.\n"),
                id => format!("\n[Words {at}]{{.comment id=\"{id}\"}}.\n"),
            };
            let text = format!("# C{chapter}\n{}", marked.iter().enumerate().map(paragraph).collect::<String>());
            let kept = format!("::: {{.chapter file=\"c{chapter}.md\"}}\n{text}:::\n");
            source.push_str(&format!("{}\n", if *in_file { kept } else { text }));
        }
        let mut document = read(&source, &BTreeSet::new()).expect("read");
        for id in 1..6 {
            let note = Message { text: format!("Note {id}"), author: "Ana".into(), ..Message::default() };
            let comment = Comment { id: CommentId(id), note, replies: Vec::new(), resolved: false };
            document.apply(Operation::PutComment { comment }).expect("put");
        }
        let texts = write_files(&document).expect("written");
        let files: BTreeMap<String, String> = texts.chapters.iter().cloned().collect();
        let joined = join(&texts.main, |name| files.get(name).cloned().ok_or(ChapterFault::NotFound));
        prop_assert_eq!(&joined.faults, &[], "the files:\n{:#?}", texts);
        let back = read(&joined.text, &BTreeSet::new()).expect("read");
        prop_assert_eq!(said(&back), said(&document), "the files:\n{:#?}", texts);
        prop_assert_eq!(write_files(&back).expect("written again"), texts);
    }

    #[test]
    fn joining_never_mixes_two_chapters(first in "[ab \n>|:`$#*{}.-]{0,60}") {
        let main = "::: {.chapter file=\"a.md\"}\n:::\n\n::: {.chapter file=\"b.md\"}\n:::\n";
        let joined = join(main, |name| Ok(if name == "a.md" { format!("# A\n{first}") } else { "# Last\n".into() }));
        let document = read(&joined.text, &BTreeSet::new()).expect("read");
        let files: Vec<_> = document.chapter_files().into_iter().map(|one| (one.file, one.blocks.len())).collect();
        prop_assert_eq!(files.len(), 2, "{}", joined.text);
        prop_assert_eq!(files[1], ("b.md", 1), "{}", joined.text);
    }

    #[test]
    fn reading_never_fails_on_the_body(body in "[ab \n>|:`$#*\\[\\](){}!.0-9-]{0,80}") {
        // The body starts with a letter, so that it has no header.
        let document = read(&format!("a{body}"), &BTreeSet::new()).expect("a body is always read");
        let written = write(&document).expect("written");
        prop_assert!(read(&written, &BTreeSet::new()).is_ok());
    }
}
