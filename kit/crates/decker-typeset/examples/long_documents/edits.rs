//! The documents of the trials and what is done to them.

use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use decker_corpus::long::{Filling, Long};
use decker_doc::{Block, BlockAttrs, BlockId, BlockKind, Document, Equation, Figure, Heading, Paragraph, Picture};
use decker_text::{Citation, CitationForm, CitationItem, Inline, InlineKind, Text};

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
    /// A work cited for the first time.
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

/// The blocks of each chapter, from its title to the next; the list of works is in none.
pub fn chapters(document: &Document) -> Vec<Range<usize>> {
    let blocks = document.blocks();
    let title = |block: &Block| matches!(&block.kind, BlockKind::Heading(heading) if heading.level == 1);
    let mut starts: Vec<usize> = (0..blocks.len()).filter(|at| title(&blocks[*at])).collect();
    let list = blocks.iter().rposition(|block| matches!(block.kind, BlockKind::Listing(_))).filter(|at| *at > 0);
    starts.push(list.unwrap_or(blocks.len()));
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

/// A citation of a work the document does not cite yet.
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
    (files, options)
}

/// The document measured everywhere, but for its length.
pub fn thesis(pages: usize) -> Long {
    Long { filling: Filling::Thesis, pages }
}
