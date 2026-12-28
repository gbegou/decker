//! The comments: what they say (`word/comments.xml`), and which answers which and which
//! are resolved (`word/commentsExtended.xml`).
//!
//! In Word a comment and each of its replies is a `<w:comment>` with an id; the text
//! marks the passage of each between `<w:commentRangeStart>` and `<w:commentRangeEnd>`
//! (read in `inline.rs`). `commentsExtended.xml` ties a reply to the comment it answers
//! through the id of their last paragraphs (`w14:paraId`), and says when a thread is
//! done. A decker comment is a thread: its note, its replies, whether it is resolved.
//! The comments are numbered from 1 in their order, and a reply's passage counts as its
//! comment's.

use std::collections::HashMap;

use decker_doc::{Comment, CommentId, Message};
use roxmltree::Node;

use super::package::{attr, is, W};
use super::Importer;

/// The namespace of Word 2010's additions, where the ids of paragraphs are.
const W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";

/// The namespace of Word 2012's additions, where `commentsExtended.xml` is.
const W15: &str = "http://schemas.microsoft.com/office/word/2012/wordml";

/// A `<w:comment>` read.
#[derive(Debug, Clone)]
struct Said {
    /// Its id in Word.
    id: String,
    /// What it says, who said it and when.
    message: Message,
    /// The id of its last paragraph, which `commentsExtended.xml` names it by.
    paragraph: Option<String>,
}

/// What `commentsExtended.xml` says of a comment, by the id of its last paragraph.
#[derive(Debug, Clone, Default)]
struct Extended {
    /// The paragraph of the comment it answers.
    parent: Option<String>,
    /// The thread is resolved.
    done: bool,
}

impl Importer<'_> {
    /// Reads the comments of the file into the document, and the id each takes.
    pub(super) fn comments(&mut self) {
        let Some(text) = self.package.text("word/comments.xml") else { return };
        let Ok(tree) = roxmltree::Document::parse(&text) else {
            self.warn("docx.comment", String::from("Could not read the comments of the file: they were left out."));
            return;
        };
        let said: Vec<Said> = tree.root_element().children().filter(|node| is(*node, "comment")).map(said).collect();
        let extended = self.extended();
        // The decker comment each paragraph id is the last paragraph of.
        let mut threads: HashMap<String, usize> = HashMap::new();
        for comment in said {
            let more = comment.paragraph.as_ref().and_then(|paragraph| extended.get(paragraph)).cloned();
            let more = more.unwrap_or_default();
            let parent = more.parent.as_ref().and_then(|parent| threads.get(parent)).copied();
            let rank = match parent {
                Some(rank) => {
                    self.document.comments[rank].replies.push(comment.message);
                    self.document.comments[rank].resolved |= more.done;
                    rank
                }
                None => {
                    let id = CommentId(self.document.comments.len() as u64 + 1);
                    let resolved = more.done;
                    self.document.comments.push(Comment { id, note: comment.message, replies: vec![], resolved });
                    self.document.comments.len() - 1
                }
            };
            if let Some(paragraph) = comment.paragraph {
                threads.insert(paragraph, rank);
            }
            self.comment_ids.insert(comment.id, self.document.comments[rank].id.0);
        }
    }

    /// What `word/commentsExtended.xml` says, by the id of the last paragraph of each
    /// comment.
    fn extended(&self) -> HashMap<String, Extended> {
        let mut found = HashMap::new();
        let Some(text) = self.package.text("word/commentsExtended.xml") else { return found };
        let Ok(tree) = roxmltree::Document::parse(&text) else { return found };
        for node in tree.descendants().filter(|node| node.has_tag_name((W15, "commentEx"))) {
            let Some(paragraph) = node.attribute((W15, "paraId")) else { continue };
            let parent = node.attribute((W15, "paraIdParent")).map(str::to_string);
            let done = matches!(node.attribute((W15, "done")), Some("1" | "true"));
            found.insert(paragraph.to_string(), Extended { parent, done });
        }
        found
    }
}

/// A `<w:comment>`: its id, author, date, its paragraphs as lines, the id of its last
/// paragraph.
fn said(node: Node<'_, '_>) -> Said {
    let paragraphs: Vec<Node<'_, '_>> = node.descendants().filter(|inner| is(*inner, "p")).collect();
    let lines: Vec<String> = paragraphs.iter().map(|paragraph| paragraph_text(*paragraph)).collect();
    let date = attr(node, "date").filter(|date| !date.starts_with("0-") && !date.starts_with("0000"));
    Said {
        id: attr(node, "id").unwrap_or_default().to_string(),
        message: Message {
            text: lines.join("\n").trim().to_string(),
            author: attr(node, "author").unwrap_or_default().to_string(),
            date: date.unwrap_or_default().to_string(),
            ..Message::default()
        },
        paragraph: paragraphs.last().and_then(|paragraph| paragraph.attribute((W14, "paraId"))).map(str::to_string),
    }
}

/// The characters of a paragraph of a comment.
fn paragraph_text(paragraph: Node<'_, '_>) -> String {
    let mut text = String::new();
    for node in paragraph.descendants().filter(|node| node.tag_name().namespace() == Some(W)) {
        match node.tag_name().name() {
            "t" => text.push_str(node.text().unwrap_or_default()),
            "tab" => text.push('\t'),
            "br" => text.push('\n'),
            _ => {}
        }
    }
    text
}
