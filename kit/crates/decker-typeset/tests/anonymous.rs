//! What a PDF says of itself: the metadata asked for, and nothing at all when it is anonymous.
//! The bytes are searched, those of the compressed parts too, as somebody curious would do.

use std::collections::BTreeSet;
use std::path::Path;

use decker_doc::{Document, FileDate, WrittenMetadata};
use decker_typeset::{typeset, ByParts, Engine, Files, Moment, Options, PdfError, PdfRequest, Typeset};
use hayro_syntax::object::{Object, ObjectIdentifier};
use hayro_syntax::Pdf;

/// The noon of a day of 2026: the time of the exports here.
const NOW: Option<Moment> = Some(Moment { year: 2026, month: 12, day: 24, hour: 12, minute: 0, second: 0 });

/// A document whose title block and pictures say who made it. No title or name is in the
/// text, where it would rightly be found.
const SOURCE: &str = "+++\n\
    title = \"Tanker Zebulon\"\nkeywords = [\"xylophone\"]\naffiliations = [\"Quimper Institute\"]\n\
    [[authors]]\nname = \"Ana Kervella\"\naffiliations = [1]\n[[authors]]\nname = \"Zoé Müller\"\n\
    [layout.headings]\nchapters = true\n+++\n\n\
    # Waves\n\nSome text.\n\n![One](wave.jpg)\n\n![Two](wave.svg)\n\n![Three](wave.pdf)\n\n# Tides\n\nMore.\n";

/// The words the camera wrote in the picture.
const CAMERA: &str = "Owner Barnabe Camera 48.39N 4.48W";

/// A photograph as a telephone writes it: turned a quarter by its EXIF data, with the name of
/// its owner there, in a comment and after the end.
fn photograph() -> Vec<u8> {
    let plain = include_bytes!("damaged/wave.jpg");
    // The smallest EXIF there is: one entry, the orientation (0x0112), 6 for a quarter turn.
    let exif =
        [&b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0"[..], CAMERA.as_bytes()].concat();
    let segment = |kind: u8, content: &[u8]| {
        let length = u16::try_from(content.len() + 2).expect("short").to_be_bytes();
        [&[0xFF, kind], &length[..], content].concat()
    };
    let (start, rest) = plain.split_at(2);
    [start, &segment(0xE1, &exif), &segment(0xFE, CAMERA.as_bytes()), rest, CAMERA.as_bytes()].concat()
}

/// Bytes as text, for the address of a picture inside an SVG.
fn base64(bytes: &[u8]) -> String {
    let letters = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let number = (0..3).fold(0, |number, rank| number << 8 | u32::from(three.get(rank).copied().unwrap_or(0)));
        for rank in 0..4 {
            let letter = letters[(number >> (18 - 6 * rank) & 63) as usize];
            text.push(if rank <= three.len() { char::from(letter) } else { '=' });
        }
    }
    text
}

/// A document typeset from a folder, whole or by parts.
fn pages(folder: &Path, document: &Document, way: ByParts) -> Typeset {
    let engine = Engine::new();
    let photograph = photograph();
    let files = Files::none().with("wave.jpg", photograph.clone());
    let picture = "#set document(title: \"Inner Zebulon\", author: \"Ana Kervella\")\n#image(\"wave.jpg\", width: 3cm)";
    let picture = engine.compile(picture, &files).expect("a picture").pdf("", NOW).expect("a PDF");
    assert!(everything(&picture).contains(CAMERA), "the picture keeps what the camera wrote");
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"60\" height=\"60\"><title>{CAMERA}</title>\
         <image width=\"50\" height=\"50\" href=\"data:image/jpeg;base64,{}\"/></svg>",
        base64(&photograph)
    );
    for (name, content) in [("wave.jpg", photograph), ("wave.svg", svg.into_bytes()), ("wave.pdf", picture)] {
        std::fs::write(folder.join(name), content).expect("written");
    }
    let options = Options { by_parts: way, ..Options::default() };
    let done = typeset(&engine, document, &Files::folder(folder), &options).expect("pages");
    assert_eq!(done.compiled.is_by_parts(), way == ByParts::Always);
    done
}

/// The document.
fn document() -> Document {
    read(SOURCE)
}

/// A document from its text.
fn read(source: &str) -> Document {
    decker_doc::format::read(source, &BTreeSet::new()).expect("a document")
}

/// All a PDF contains, its compressed parts opened, as one text. Letters outside ASCII are looked
/// for in both ways a PDF may write them, so those of UTF-16 are put as plain ones too.
fn everything(pdf: &[u8]) -> String {
    let mut all = String::from_utf8_lossy(pdf).into_owned();
    let read = Pdf::new(std::sync::Arc::new(pdf.to_vec())).expect("a sound PDF");
    let mut add = |bytes: &[u8]| {
        all.push_str(&String::from_utf8_lossy(bytes));
        for from in 0..2 {
            let units =
                bytes.get(from..).unwrap_or(&[]).chunks_exact(2).map(|two| u16::from_be_bytes([two[0], two[1]]));
            all.push_str(&String::from_utf16_lossy(&units.collect::<Vec<u16>>()));
        }
    };
    add(pdf);
    // By their numbers: `Pdf::objects` of hayro 0.4 gives the first one for ever.
    for number in 1..=i32::try_from(read.len()).expect("a small file") {
        if let Some(Object::Stream(stream)) = read.xref().get(ObjectIdentifier::new(number, 0)) {
            add(&stream.raw_data());
            add(&stream.decoded().unwrap_or_default());
        }
    }
    all
}

/// The metadata of the document made anonymous.
fn anonymous() -> WrittenMetadata {
    let mut document = document();
    document.meta.file.anonymous = true;
    document.meta.written()
}

#[test]
fn an_anonymous_pdf_names_nobody() {
    let folder = tempfile::Builder::new().prefix("home-of-ana-").tempdir().expect("a folder");
    let mut secrets: Vec<String> =
        ["Zebulon", "xylophone", "Kervella", "Müller", "Barnabe", "48.39N", "home-of-ana", "2026"]
            .map(String::from)
            .to_vec();
    // Those of whoever runs this test. A short word could be there by chance.
    let mine = ["HOME", "USER", "USERNAME", "HOSTNAME", "COMPUTERNAME"].map(|name| std::env::var(name).ok());
    let host = std::fs::read_to_string("/etc/hostname").ok().map(|name| name.trim().to_owned());
    secrets.extend(mine.into_iter().chain([host]).flatten().filter(|word| word.len() > 5));

    for way in [ByParts::Never, ByParts::Always] {
        let done = pages(folder.path(), &document(), way);
        // PDF/A takes no PDF as a picture.
        let archive = pages(folder.path(), &read(&SOURCE.replace("![Three](wave.pdf)", "")), way);
        let named = everything(&done.compiled.pdf("", NOW).expect("a PDF"));
        for secret in ["Zebulon", "xylophone", "Kervella", "Müller", "Barnabe", "2026"] {
            assert!(named.contains(secret), "{secret} is there when the file is not anonymous");
        }
        for standard in ["", "a-2b", "a-4"] {
            let metadata = anonymous();
            let asked = PdfRequest { standard, metadata: Some(&metadata), now: NOW, ..PdfRequest::default() };
            let done = if standard.is_empty() { &done } else { &archive };
            let pdf = done.compiled.pdf_as(&asked).unwrap_or_else(|why| panic!("{standard}: {why}"));
            let all = everything(&pdf);
            for secret in &secrets {
                assert!(!all.contains(secret.as_str()), "{secret} is in the file ({standard:?}, {way:?})");
            }
            assert_eq!(all.contains("CreationDate") || all.contains("CreateDate"), !standard.is_empty());
        }
    }
}

#[test]
fn an_anonymous_picture_is_drawn_as_before() {
    let folder = tempfile::tempdir().expect("a folder");
    let done = pages(folder.path(), &document(), ByParts::Never);
    let drawn = |metadata: Option<&WrittenMetadata>| {
        let pdf = done.compiled.pdf_as(&PdfRequest { metadata, now: NOW, ..PdfRequest::default() }).expect("a PDF");
        let picture = Engine::new()
            .compile("#set page(margin: 0pt)\n#image(\"made.pdf\")", &Files::none().with("made.pdf", pdf))
            .expect("the PDF is read");
        picture.png(0, 1.0).expect("a page")
    };
    assert!(drawn(None) == drawn(Some(&anonymous())), "the same pixels");
}

#[test]
fn the_metadata_asked_for_is_what_is_written() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut document = document();
    document.meta.file.title = Some("Quokka".into());
    document.meta.file.authors = Some(vec!["Okapi".into(), "Numbat".into()]);
    document.meta.file.subject = "Wombat".into();
    document.meta.file.keywords = Some(Vec::new());
    document.meta.file.date = FileDate::On { year: 1987, month: 6, day: 5 };
    let metadata = document.meta.written();
    let done = pages(folder.path(), &document, ByParts::Never);
    let all = everything(
        &done
            .compiled
            .pdf_as(&PdfRequest { metadata: Some(&metadata), now: NOW, ..PdfRequest::default() })
            .expect("a PDF"),
    );
    for word in ["Quokka", "Okapi, Numbat", "Wombat", "19870605", "1987-06-05"] {
        assert!(all.contains(word), "{word}");
    }
    for word in ["Tanker Zebulon", "xylophone", "Müller", "2026"] {
        assert!(!all.contains(word), "{word}");
    }
}

#[test]
fn a_standard_that_needs_metadata_refuses_a_file_without() {
    let done = Engine::new().compile("#set document(title: \"T\")\nText", &Files::none()).expect("pages");
    let ask = |standard, metadata: &WrittenMetadata, tagged| {
        let metadata = Some(metadata);
        done.pdf_as(&PdfRequest { standard, metadata, tagged, now: NOW, ..PdfRequest::default() }).map(|_| ())
    };
    let titled = WrittenMetadata { title: "T".into(), ..WrittenMetadata::default() };
    let undated = WrittenMetadata { date: FileDate::None, ..titled.clone() };
    assert_eq!(ask("ua-1", &anonymous(), true), Err(PdfError::AnonymousTitle));
    assert_eq!(ask("UA-1", &WrittenMetadata::default(), true), Err(PdfError::NoTitle));
    assert_eq!(ask("ua-1", &titled, true), Ok(()));
    assert_eq!(ask("ua-1", &titled, false), Err(PdfError::NoTags));
    assert_eq!(ask("a-2a", &titled, false), Err(PdfError::NoTags));
    assert_eq!(ask("a-2b", &titled, false), Ok(()));
    assert_eq!(ask("a-2b", &undated, true), Err(PdfError::NoDate));
    assert_eq!(ask("", &undated, true), Ok(()));
}

#[test]
fn hidden_authors_are_neither_on_the_pages_nor_in_the_file() {
    let engine = Engine::new();
    let words = |document: &Document| {
        let done = typeset(&engine, document, &Files::none(), &Options::default()).expect("pages");
        let metadata = document.meta.written();
        let pdf = done.compiled.pdf_as(&PdfRequest { metadata: Some(&metadata), ..PdfRequest::default() });
        (done.written.source, everything(&pdf.expect("a PDF")))
    };
    let mut document = read(&SOURCE[..SOURCE.find("![").expect("a picture")]);
    let (source, file) = words(&document);
    assert!(source.contains("Kervella") && source.contains("Quimper") && file.contains("Kervella"));
    document.meta.hide_authors = true;
    let (source, file) = words(&document);
    assert!(!source.contains("Kervella") && !source.contains("Quimper") && !file.contains("Kervella"));
    // The title stays: hiding the authors is not the anonymous file.
    assert!(file.contains("Zebulon"));
}
