//! Comments as Word comments: their passages in the text, the part that holds what they
//! say (`word/comments.xml`), and the part that threads the replies and marks the
//! resolved ones (`word/commentsExtended.xml`).
//!
//! In Word a comment and each of its replies is a `<w:comment>` with an id. In the text,
//! its passage lies between `<w:commentRangeStart w:id="…"/>` and
//! `<w:commentRangeEnd w:id="…"/>`, followed by a run holding `<w:commentReference/>`,
//! the mark Word shows. The replies get the same passage, and `commentsExtended.xml`
//! says which comment each answers, through the id of its last paragraph.
//!
//! In a decker document each element of a text carries the ids of the comments its
//! passage holds. [`Marks`] starts a passage at the first element that has its id, and
//! ends it after the last one: it counts beforehand how many elements carry each id, so
//! the order texts are written in does not matter.

use std::collections::HashMap;

use decker_doc::{Comment, Diagnostic, Document, Message, Place};
use decker_text::Text;

use super::markup::{xml, HEAD, NAMESPACES};

/// The passages of the comments while the text is written.
pub(super) struct Marks {
    /// The ids Word gives to each comment of the document that has a passage: the
    /// comment's, then its replies', by the comment's id in the document.
    words: HashMap<u64, Vec<usize>>,
    /// How many elements of the text carrying each comment are still to be written.
    remaining: HashMap<u64, usize>,
    /// The comments whose passage has started and not ended, in the order they started.
    open: Vec<u64>,
}

impl Marks {
    /// The passages of a document's comments, counted. A comment whose passage is no
    /// longer in the text is reported, and left out.
    pub(super) fn new(document: &Document, diagnostics: &mut Vec<Diagnostic>) -> Marks {
        let mut remaining = HashMap::new();
        let mut count = |text: &Text| {
            for inline in text.inlines() {
                for id in &inline.comments {
                    *remaining.entry(*id).or_insert(0) += 1;
                }
            }
        };
        count(&document.meta.title);
        count(&document.meta.summary);
        for block in document.blocks() {
            for part in block.kind.parts() {
                if let Some(text) = block.kind.text(&part) {
                    count(text);
                }
            }
        }
        let mut words = HashMap::new();
        let mut next = 0;
        for comment in &document.comments {
            if !remaining.contains_key(&comment.id.0) {
                let message = format!(
                    "The comment \"{}\" is on words no longer in the text: it was left out.",
                    short(&comment.note.text)
                );
                diagnostics.push(Diagnostic::warning("docx.comment", Place::Document, message));
                continue;
            }
            let ids: Vec<usize> = (next..=next + comment.replies.len()).collect();
            next += ids.len();
            words.insert(comment.id.0, ids);
        }
        // An id carried by the text that names no comment has nothing to mark.
        remaining.retain(|id, _| words.contains_key(id));
        Marks { words, remaining, open: Vec::new() }
    }

    /// How many ids of Word the comments take: the ids of tracked changes and bookmarks
    /// come after them.
    pub(super) fn count(&self) -> usize {
        self.words.values().map(Vec::len).sum()
    }

    /// Whether some comment is written.
    pub(super) fn any(&self) -> bool {
        !self.words.is_empty()
    }

    /// What starts before an element carrying `comments`: the passages not started yet.
    pub(super) fn before(&mut self, comments: &[u64]) -> String {
        let mut out = String::new();
        for id in comments {
            if self.remaining.contains_key(id) && !self.open.contains(id) {
                self.open.push(*id);
                for word in self.words.get(id).into_iter().flatten() {
                    out.push_str(&format!("<w:commentRangeStart w:id=\"{word}\"/>"));
                }
            }
        }
        out
    }

    /// What ends after an element carrying `comments`: the passages it was the last
    /// element of.
    pub(super) fn after(&mut self, comments: &[u64]) -> String {
        let mut out = String::new();
        for id in comments {
            let Some(left) = self.remaining.get_mut(id) else { continue };
            *left = left.saturating_sub(1);
            if *left == 0 {
                out.push_str(&self.end(*id));
            }
        }
        out
    }

    /// The passages still open, ended: for a text that was not written to its end.
    pub(super) fn close_all(&mut self) -> String {
        let open = std::mem::take(&mut self.open);
        open.into_iter().map(|id| self.end(id)).collect()
    }

    /// The end of a comment's passage, and the mark Word shows.
    fn end(&mut self, id: u64) -> String {
        self.open.retain(|open| *open != id);
        self.remaining.remove(&id);
        let mut out = String::new();
        for word in self.words.get(&id).into_iter().flatten() {
            out.push_str(&format!(
                "<w:commentRangeEnd w:id=\"{word}\"/><w:r><w:rPr><w:rStyle w:val=\"CommentReference\"/></w:rPr>\
                 <w:commentReference w:id=\"{word}\"/></w:r>"
            ));
        }
        out
    }

    /// The comments written, each with the ids Word gives it and its replies, in the
    /// order of the document.
    fn written<'a>(&self, document: &'a Document) -> Vec<(&'a Comment, Vec<usize>)> {
        let ids = |comment: &Comment| self.words.get(&comment.id.0).cloned();
        document.comments.iter().filter_map(|comment| Some((comment, ids(comment)?))).collect()
    }

    /// `word/comments.xml`: each comment, then its replies.
    pub(super) fn part(&self, document: &Document) -> String {
        let mut out = format!(
            "{HEAD}<w:comments {NAMESPACES} xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" \
             xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" mc:Ignorable=\"w14\">"
        );
        for (comment, ids) in self.written(document) {
            out.push_str(&one(ids[0], &comment.note));
            for (reply, id) in comment.replies.iter().zip(&ids[1..]) {
                out.push_str(&one(*id, reply));
            }
        }
        out.push_str("</w:comments>");
        out
    }

    /// `word/commentsExtended.xml`: the replies under their comment, and which threads
    /// are resolved ("done" for Word).
    pub(super) fn extended(&self, document: &Document) -> String {
        let mut out = format!(
            "{HEAD}<w15:commentsEx xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\" \
             xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" mc:Ignorable=\"w15\">"
        );
        for (comment, ids) in self.written(document) {
            let done = u8::from(comment.resolved);
            let first = paragraph_id(ids[0]);
            out.push_str(&format!("<w15:commentEx w15:paraId=\"{first}\" w15:done=\"{done}\"/>"));
            for id in &ids[1..] {
                let reply = paragraph_id(*id);
                out.push_str(&format!(
                    "<w15:commentEx w15:paraId=\"{reply}\" w15:paraIdParent=\"{first}\" w15:done=\"{done}\"/>"
                ));
            }
        }
        out.push_str("</w15:commentsEx>");
        out
    }
}

/// One comment or reply: its paragraphs, one per line of what it says.
fn one(id: usize, message: &Message) -> String {
    let author = match message.author.trim() {
        "" => "Unknown",
        author => author,
    };
    let initials: String = author.split_whitespace().filter_map(|word| word.chars().next()).collect();
    let date = if message.date.is_empty() { String::new() } else { format!(" w:date=\"{}\"", xml(&message.date)) };
    let mut out =
        format!("<w:comment w:id=\"{id}\" w:author=\"{}\"{date} w:initials=\"{}\">", xml(author), xml(&initials));
    let lines: Vec<&str> = message.text.lines().collect();
    let lines = if lines.is_empty() { vec![""] } else { lines };
    for (rank, line) in lines.iter().enumerate() {
        // The last paragraph carries the id that threads the replies.
        let last =
            if rank + 1 == lines.len() { format!(" w14:paraId=\"{}\"", paragraph_id(id)) } else { String::new() };
        out.push_str(&format!("<w:p{last}><w:pPr><w:pStyle w:val=\"CommentText\"/></w:pPr>"));
        if rank == 0 {
            out.push_str("<w:r><w:rPr><w:rStyle w:val=\"CommentReference\"/></w:rPr><w:annotationRef/></w:r>");
        }
        if !line.is_empty() {
            out.push_str(&format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>", xml(line)));
        }
        out.push_str("</w:p>");
    }
    out.push_str("</w:comment>");
    out
}

/// The id of the last paragraph of a comment: eight hexadecimal digits, below 0x80000000
/// as Word wants.
fn paragraph_id(id: usize) -> String {
    format!("{:08X}", 0x1000_0000 + id)
}

/// The start of what a comment says, for a message.
fn short(text: &str) -> String {
    let start: String = text.chars().take(40).collect();
    if start.len() < text.len() {
        format!("{start}…")
    } else {
        start
    }
}
