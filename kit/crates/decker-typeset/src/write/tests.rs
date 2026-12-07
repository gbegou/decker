//! Tests of the writer: documents are written, and what is written compiles.

use decker_doc::{BlockKind, Document, Heading, Paragraph};
use decker_text::Text;

use super::{write, Options};
use crate::{Engine, Files};

#[test]
fn an_empty_document_compiles() {
    let written = write(&Document::new(), &Options::default());
    Engine::new().compile(&written.source, &Files::none()).unwrap();
}

#[test]
fn headings_and_paragraphs_are_blocks_with_their_texts() {
    let mut document = Document::new();
    let heading = document.push(BlockKind::Heading(Heading { text: Text::plain("Waves"), ..Heading::default() }));
    let paragraph = document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("Deep *water*.") }));
    let written = write(&document, &Options::default());
    let ids: Vec<_> = written.blocks.iter().map(|(_, id)| *id).collect();
    assert_eq!(ids, [heading, paragraph]);
    let (range, _) = &written.blocks[1];
    assert_eq!(&written.source[range.clone()], "Deep \\*water\\*.");
    Engine::new().compile(&written.source, &Files::none()).unwrap();
}
