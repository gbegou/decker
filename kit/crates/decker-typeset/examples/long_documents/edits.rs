//! The documents of the trials and what is done to them.

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use decker_corpus::long::{Filling, Long};
use decker_doc::{
    Block, BlockAttrs, BlockId, BlockKind, Document, Equation, Figure, Heading, Listing, Paragraph, Picture,
};
use decker_text::{Acronym, AcronymForm, Citation, CitationForm, CitationItem, IndexMark, Inline, InlineKind, Text};

use decker_typeset::AcronymForms;

use crate::numbers::cited;

/// What is done to a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// A letter more in a paragraph.
    Letter,
    /// A section title more.
    Heading,
    /// A numbered formula more.
    Formula,
    /// An entry cited for the first time.
    Citation,
    /// A figure more.
    Figure,
    /// A paragraph more, long enough to move a page break.
    Paragraph,
}

impl Edit {
    /// All of them, with their names in the tables.
    pub const ALL: [(&'static str, Edit); 6] = [
        ("letter", Edit::Letter),
        ("heading", Edit::Heading),
        ("formula", Edit::Formula),
        ("citation", Edit::Citation),
        ("figure", Edit::Figure),
        ("paragraph", Edit::Paragraph),
    ];
}

/// Something a thesis may have that the made-up one has not, each a way for a chapter to depend on
/// what is before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extra {
    /// Printed on both sides: the margins depend on whether a page is odd.
    TwoSided,
    /// Running heads with the title of the section, the page and the number of pages.
    Heads,
    /// Front matter with pages numbered i, ii, iii.
    Roman,
    /// Numbers beside the lines.
    Lines,
    /// Notes printed at the end.
    Endnotes,
    /// A list of figures.
    Figures,
    /// An index.
    Index,
    /// Acronyms, spelled out the first time.
    Acronyms,
    /// The last chapter is an appendix.
    Appendix,
    /// Two columns.
    Columns,
    /// Entries cited by author and year.
    AuthorYear,
}

impl Extra {
    /// The extra of a name of the command line.
    pub fn named(name: &str) -> Option<Extra> {
        let all = [
            ("two-sided", Extra::TwoSided),
            ("heads", Extra::Heads),
            ("roman", Extra::Roman),
            ("lines", Extra::Lines),
            ("endnotes", Extra::Endnotes),
            ("figures", Extra::Figures),
            ("index", Extra::Index),
            ("acronyms", Extra::Acronyms),
            ("appendix", Extra::Appendix),
            ("columns", Extra::Columns),
            ("author-year", Extra::AuthorYear),
        ];
        all.iter().find(|(known, _)| *known == name).map(|(_, extra)| *extra)
    }

    /// Adds it to a document.
    pub fn add(self, document: &mut Document) {
        match self {
            Extra::TwoSided => document.layout.page.two_sided = true,
            Extra::Heads => {
                document.layout.running.header.left = "{section}".into();
                document.layout.running.footer.right = "{page} / {pages}".into();
            }
            Extra::Roman => document.layout.numbering.roman_front_matter = true,
            Extra::Lines => document.layout.text.line_numbers = true,
            Extra::Endnotes => document.layout.notes.endnotes = true,
            Extra::Columns => document.layout.page.columns = 2,
            Extra::AuthorYear => document.layout.citations.style = "chicago-author-date".into(),
            Extra::Figures => {
                document.insert(1, BlockAttrs::default(), BlockKind::Listing(Listing::Figures));
            }
            Extra::Index => {
                *document = sprinkled(document, |rank| {
                    let entry = vec![["tank", "wave", "shoal"][rank % 3].to_string()];
                    InlineKind::IndexMark(IndexMark { entry })
                });
                document.push(BlockKind::Listing(Listing::Index));
            }
            Extra::Acronyms => {
                *document = sprinkled(document, |rank| {
                    let key = ["cfd", "piv", "rms", "les"][(rank / 40) % 4].to_string();
                    InlineKind::Acronym(Acronym { key, form: AcronymForm::Auto })
                });
            }
            Extra::Appendix => {
                let last = chapters(document).last().map_or(0, |range| range.start);
                let mut blocks = document.blocks().to_vec();
                if let BlockKind::Heading(heading) = &mut blocks[last].kind {
                    heading.appendix = true;
                }
                *document = document.excerpt(&blocks);
            }
        }
    }
}

/// A document with something put in one paragraph out of three; `what` is told how many it was
/// asked before.
fn sprinkled(document: &Document, what: impl Fn(usize) -> InlineKind) -> Document {
    let mut blocks = document.blocks().to_vec();
    let paragraphs = blocks.iter_mut().filter_map(|block| match &mut block.kind {
        BlockKind::Paragraph(paragraph) => Some(paragraph),
        _ => None,
    });
    for (rank, paragraph) in paragraphs.step_by(3).enumerate() {
        // Place 4 is after the first word, in every paragraph of the generator.
        let _ = paragraph.text.replace(4..4, Text::from_inlines(vec![Inline::new(what(rank))]));
    }
    document.excerpt(&blocks)
}

/// The document made up for a trial: `chapter` is the length asked for a chapter, in pages, 0 for
/// the sections of a paper, which start no page.
pub fn document(long: Long, chapter: usize, by_chapter: bool) -> Result<Document, String> {
    let mut text = String::new();
    for line in long.document().lines() {
        // The generator starts a section every four pages; only some are kept as chapters.
        let page = line.rsplit_once("{#sec:s").and_then(|(_, page)| page.trim_end_matches('}').parse::<usize>().ok());
        match (line.strip_prefix("# "), page) {
            (Some(title), Some(page)) if chapter > 0 && page % chapter != 0 => {
                text.push_str("## ");
                text.push_str(title);
            }
            _ => text.push_str(line),
        }
        text.push('\n');
    }
    let mut document = decker_doc::format::read(&text, &BTreeSet::new()).map_err(|error| error.to_string())?;
    document.layout.headings.chapters = chapter > 0;
    document.layout.numbering.equations_by_section = by_chapter;
    document.layout.numbering.figures_by_section = by_chapter;
    Ok(document)
}

/// The blocks of each chapter, from its title to the next; the list of entries is in none.
pub fn chapters(document: &Document) -> Vec<Range<usize>> {
    let blocks = document.blocks();
    let title = |block: &Block| matches!(&block.kind, BlockKind::Heading(heading) if heading.level == 1);
    let mut starts: Vec<usize> = (0..blocks.len()).filter(|at| title(&blocks[*at])).collect();
    let listing = |block: &Block| matches!(block.kind, BlockKind::Listing(_));
    let first = starts.first().copied().unwrap_or(0);
    let lists = blocks.iter().skip(first).position(listing).map(|at| at + first);
    starts.push(lists.unwrap_or(blocks.len()));
    starts.windows(2).map(|pair| pair[0]..pair[1]).collect()
}

/// The paragraph where edits are made: about the middle of a stretch of blocks.
pub fn place(document: &Document, within: &Range<usize>) -> Option<BlockId> {
    let middle = usize::midpoint(within.start, within.end);
    let paragraph = |block: &&Block| matches!(block.kind, BlockKind::Paragraph(_));
    document.blocks()[middle..within.end].iter().find(paragraph).map(|block| block.id)
}

/// Text from a few words, different for each rank.
fn words(rank: usize) -> String {
    format!("The new measure number {rank} of the depth is close to the one before it. ").repeat(9)
}

/// The document after an edit at a paragraph. `rank` counts the edits made, so that no two are alike.
pub fn edited(document: &Document, at: BlockId, edit: Edit, rank: usize) -> Document {
    let mut blocks = document.blocks().to_vec();
    let Some(index) = blocks.iter().position(|block| block.id == at) else { return document.clone() };
    let new = |kind| Block { id: BlockId(1_000_000 + rank as u64), attrs: BlockAttrs::default(), kind };
    let kind = match edit {
        Edit::Letter | Edit::Citation => {
            let added = if edit == Edit::Letter { Text::plain("e") } else { citation(document) };
            if let BlockKind::Paragraph(paragraph) = &mut blocks[index].kind {
                // A place that does not exist would leave the paragraph as it is.
                let _ = paragraph.text.replace(4..4, added);
            }
            return document.excerpt(&blocks);
        }
        Edit::Heading => {
            BlockKind::Heading(Heading { level: 2, text: Text::plain(&format!("Added {rank}")), ..Heading::default() })
        }
        Edit::Formula => {
            BlockKind::Equation(Equation { source: format!("a_{rank} = b + {rank}"), ..Equation::default() })
        }
        Edit::Figure => BlockKind::Figure(Figure {
            pictures: vec![Picture { source: "tank.svg".into(), ..Picture::default() }],
            caption: Text::plain(&format!("Added {rank}.")),
            width: Some(0.4),
        }),
        Edit::Paragraph => BlockKind::Paragraph(Paragraph { text: Text::plain(words(rank).trim()) }),
    };
    blocks.insert(index, new(kind));
    document.excerpt(&blocks)
}

/// A citation of an entry the document does not cite yet.
fn citation(document: &Document) -> Text {
    let known: HashSet<String> = cited(document.blocks()).0.into_iter().collect();
    let key = (0..).map(|rank| format!("work{rank}")).find(|key| !known.contains(key)).unwrap_or_default();
    let item = CitationItem { key, ..CitationItem::default() };
    let citation = Citation { items: vec![item], form: CitationForm::Parenthetical };
    Text::from_inlines(vec![Inline::new(InlineKind::Citation(citation))])
}

/// The files a document needs, and what the writer is told of them.
pub fn files(long: Long) -> (Vec<(String, Vec<u8>)>, decker_typeset::Options) {
    let mut options = decker_typeset::Options::default();
    let mut files = Vec::new();
    for (name, content) in long.files() {
        if name.ends_with(".bib") {
            options = options.with_bibliography(&content);
        }
        files.push((name.to_string(), content.into_bytes()));
    }
    for (key, long) in [
        ("cfd", "computational fluid dynamics"),
        ("piv", "particle image velocimetry"),
        ("rms", "root mean square"),
        ("les", "large eddy simulation"),
    ] {
        let forms = AcronymForms { short: key.to_uppercase(), long: long.into(), languages: Vec::new() };
        options.acronyms.insert(key.into(), forms);
    }
    (files, options)
}

/// The document measured everywhere, but for its length.
pub fn thesis(pages: usize) -> Long {
    Long { filling: Filling::Thesis, pages }
}
