//! A picture damaged anywhere, whatever its format, never stops the document: it is typeset,
//! drawn for the screen and made into a PDF, with or without the picture.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use decker_doc::{BlockKind, Document, Figure, Paragraph, Picture};
use decker_text::Text;
use decker_typeset::{typeset, Engine, Files, Moment, Options};

/// A document with a picture between two paragraphs.
fn with_picture(name: &str) -> Document {
    let mut document = Document::new();
    let paragraph = |text: &str| BlockKind::Paragraph(Paragraph { text: Text::plain(text) });
    document.push(paragraph("Before."));
    let pictures = vec![Picture { source: name.into(), ..Picture::default() }];
    document.push(BlockKind::Figure(Figure { pictures, ..Figure::default() }));
    document.push(paragraph("After."));
    document
}

/// A sound PDF of one page, made by decker.
fn sound_pdf(engine: &Engine) -> Vec<u8> {
    let mut document = Document::new();
    document.push(BlockKind::Paragraph(Paragraph { text: Text::plain("A page that is a picture.") }));
    let done = typeset(engine, &document, &Files::none(), &Options::default()).expect("typeset");
    done.compiled.pdf("", Moment::from_unix(1_700_000_000)).expect("a PDF")
}

#[test]
fn a_picture_damaged_anywhere_never_stops_the_document_nor_its_pdf() {
    let engine = Engine::new();
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='40' height='30'><image width='9' height='9' \
                href='data:image/png;base64,iVBORw0KGgo='/><path d='M0 0 L9 9'/><text x='1' y='9'>a</text></svg>";
    let sound: [(&str, Vec<u8>); 4] = [
        ("wave.pdf", sound_pdf(&engine)),
        ("wave.svg", svg.to_vec()),
        ("wave.png", include_bytes!("damaged/wave.png").to_vec()),
        ("wave.jpg", include_bytes!("damaged/wave.jpg").to_vec()),
    ];
    for (name, bytes) in sound {
        let document = with_picture(name);
        // The file as it is, then cut, then with a stretch overwritten, at places along it.
        let mut tried = vec![("sound".to_string(), bytes.clone())];
        for step in 1..12 {
            let at = bytes.len() * step / 12;
            tried.push((format!("cut at {at}"), bytes[..at].to_vec()));
            let mut scrambled = bytes.clone();
            let until = (at + 1 + bytes.len() / 40).min(bytes.len());
            scrambled[at..until].iter_mut().for_each(|byte| *byte = byte.wrapping_mul(31).wrapping_add(7));
            tried.push((format!("scrambled at {at}"), scrambled));
        }
        for (what, content) in tried {
            let files = Files::none().with(name, content);
            let done = typeset(&engine, &document, &files, &Options::default());
            let done = done.unwrap_or_else(|error| panic!("{name}, {what}: {error}"));
            assert!(what != "sound" || done.failed.is_empty(), "{name}: {:?}", done.failed);
            let pdf = done.compiled.pdf("", Moment::from_unix(1_700_000_000));
            pdf.unwrap_or_else(|error| panic!("{name}, {what}: no PDF: {error}"));
        }
    }
}
