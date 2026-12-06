//! Word comments, as comments on passages: where each one starts and
//! ends is marked in the text while it is read (a private character per
//! comment), then turned into the words it names once the text is final.

use std::collections::HashMap;

use roxmltree::Document;

use deck_core::paper::edit::Found;
use deck_core::paper::{BlockKind, Comment, Paper, Reply};
use deck_core::Run;

use super::omml::NS_W;
use crate::pptx::package::Package;

const NS_W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
const NS_W15: &str = "http://schemas.microsoft.com/office/word/2012/wordml";

/// The marks: where comment `n` starts, where it ends.
const START: u32 = 0xF0000;
const END: u32 = 0xF8000;
const LAST: u32 = 0xFFFFD;

pub fn start(n: usize) -> Option<char> {
    char::from_u32(START + u32::try_from(n).ok()?).filter(|c| (*c as u32) < END)
}

pub fn end(n: usize) -> Option<char> {
    char::from_u32(END + u32::try_from(n).ok()?).filter(|c| (*c as u32) <= LAST)
}

/// A mark: whether it starts its comment, and the comment's number.
fn mark(c: char) -> Option<(bool, usize)> {
    match c as u32 {
        n @ START..END => Some((true, (n - START) as usize)),
        n @ END..=LAST => Some((false, (n - END) as usize)),
        _ => None,
    }
}

/// Takes the marks out of a text.
pub fn strip(text: &str) -> String {
    text.chars().filter(|c| mark(*c).is_none()).collect()
}

/// A comment of `word/comments.xml`.
#[derive(Debug, Default)]
pub struct WordComment {
    pub id: String,
    pub author: String,
    pub date: String,
    pub text: String,
    /// The id of its last paragraph: replies name it as their parent.
    pub para: String,
    /// The comment it answers (its paragraph id).
    pub parent: Option<String>,
    pub done: bool,
}

/// The comments of a Word document, in their order.
pub fn read(package: &Package) -> Vec<WordComment> {
    let Ok(xml) = package.xml("word/comments.xml") else { return vec![] };
    let Ok(doc) = Document::parse(&xml) else { return vec![] };
    let mut out = vec![];
    for node in doc.root_element().children().filter(|n| n.has_tag_name((NS_W, "comment"))) {
        let attr = |name: &str| node.attribute((NS_W, name)).unwrap_or("").to_string();
        // LibreOffice writes `0-00-00T00:00:00Z` for no date.
        let date = Some(attr("date")).filter(|d| !d.starts_with("0-") && !d.starts_with("0000")).unwrap_or_default();
        let mut comment = WordComment { id: attr("id"), author: attr("author"), date, ..WordComment::default() };
        let mut lines = vec![];
        for p in node.descendants().filter(|n| n.has_tag_name((NS_W, "p"))) {
            let line: String = p
                .descendants()
                .filter_map(|n| match n.tag_name().name() {
                    "t" if n.tag_name().namespace() == Some(NS_W) => n.text(),
                    "tab" if n.tag_name().namespace() == Some(NS_W) => Some("\t"),
                    _ => None,
                })
                .collect();
            lines.push(line);
            if let Some(id) = p.attribute((NS_W14, "paraId")) {
                comment.para = id.to_string();
            }
        }
        comment.text = lines.join("\n").trim().to_string();
        out.push(comment);
    }
    // The threads, and the ones done with.
    if let Ok(xml) = package.xml("word/commentsExtended.xml") {
        if let Ok(doc) = Document::parse(&xml) {
            for node in doc.descendants().filter(|n| n.has_tag_name((NS_W15, "commentEx"))) {
                let Some(para) = node.attribute((NS_W15, "paraId")) else { continue };
                for comment in out.iter_mut().filter(|c| c.para.eq_ignore_ascii_case(para)) {
                    comment.parent = node.attribute((NS_W15, "paraIdParent")).map(str::to_string);
                    comment.done = node.attribute((NS_W15, "done")) == Some("1");
                }
            }
        }
    }
    out
}

/// Where the marks are, by comment number: the block and the offset in
/// its text. Takes them out of the text.
/// Where each comment's marks are: its number → the block and the offset.
type Places = HashMap<usize, (u64, usize)>;

fn take_marks(paper: &mut Paper) -> (Places, Places) {
    let (mut starts, mut ends) = (HashMap::new(), HashMap::new());
    let mut take = |block: u64, base: usize, runs: &mut Vec<Run>| -> usize {
        let mut at = base;
        let mut marked = false;
        for run in runs.iter_mut() {
            if run.math {
                at += run.text.chars().count();
                continue;
            }
            let mut text = String::with_capacity(run.text.len());
            for c in run.text.chars() {
                match mark(c) {
                    Some((true, n)) => {
                        starts.entry(n).or_insert((block, at));
                        marked = true;
                    }
                    Some((false, n)) => {
                        ends.entry(n).or_insert((block, at));
                        marked = true;
                    }
                    None => {
                        text.push(c);
                        at += 1;
                    }
                }
            }
            run.text = text;
        }
        if marked && runs.len() > 1 {
            runs.retain(|r| !r.text.is_empty());
        }
        at - base
    };
    for block in &mut paper.blocks {
        let id = block.id;
        match &mut block.kind {
            BlockKind::Heading { runs, .. } | BlockKind::ListItem { runs, .. } => {
                take(id, 0, runs);
            }
            BlockKind::Paragraph(p) => {
                take(id, 0, &mut p.runs);
            }
            BlockKind::Figure { caption, .. } => {
                take(id, 0, caption);
            }
            // As `Block::text` reads a table: its caption, then each cell
            // after one character.
            BlockKind::Table { rows, caption, .. } => {
                let mut at = take(id, 0, caption);
                for cell in rows.iter_mut().flatten() {
                    at += 1;
                    at += take(id, at, cell);
                }
            }
            _ => {}
        }
    }
    (starts, ends)
}

/// Turns the marks into the comments' passages, and the Word comments
/// into the document's. `numbers` gives the number of each comment's
/// marks, by its Word id. Returns how many comments lost their passage.
pub fn place(paper: &mut Paper, comments: Vec<WordComment>, numbers: &HashMap<String, usize>) -> usize {
    let (starts, ends) = take_marks(paper);
    let mut lost = 0;
    let mut placed: Vec<(String, Comment)> = vec![];
    for word in comments {
        if let Some(parent) = &word.parent {
            if let Some((_, comment)) = placed.iter_mut().find(|(para, _)| para.eq_ignore_ascii_case(parent)) {
                comment.replies.push(Reply { text: word.text, author: word.author, date: word.date });
                continue;
            }
        }
        let number = numbers.get(&word.id);
        let passage = number.and_then(|n| starts.get(n)).and_then(|&(block, from)| {
            let len = paper.block(block)?.text().chars().count();
            let to = match number.and_then(|n| ends.get(n)) {
                Some(&(b, to)) if b == block && to >= from => to,
                _ => len,
            };
            paper.anchor(Found { block, start: from, end: to.min(len) })
        });
        let (quote, occurrence) = passage.unwrap_or_else(|| {
            lost += 1;
            (String::new(), 0)
        });
        let comment = Comment {
            quote,
            occurrence,
            text: word.text,
            author: word.author,
            date: word.date,
            replies: vec![],
            resolved: word.done,
        };
        placed.push((word.para, comment));
    }
    paper.comments = placed.into_iter().map(|(_, c)| c).collect();
    lost
}
