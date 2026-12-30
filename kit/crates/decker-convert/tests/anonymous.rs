//! What the files made of a document say of who made it: nothing, when the document asks for
//! that. The files are searched, and the parts of a Word file too, as somebody curious would do.

use std::collections::BTreeSet;
use std::io::Read as _;
use std::path::Path;

use decker_convert::{docx, latex, pandoc, pptx, typst_project};
use decker_doc::{Asked, Diagnostic, Document, FileMetadata, Printed};
use decker_slides::SlidesPdf;
use decker_typeset::{typeset_picture, Engine, Files, Moment, Options};

/// A document with names in the title block, in a comment, in a tracked change, in a comment whose
/// passage is gone, in what waits for a choice, and in the metadata typed for ordinary files.
const SOURCE: &str = "+++\n\
    title = \"Tides in a tank\"\nkeywords = [\"tides\"]\naffiliations = [\"Quimper Institute\"]\n\
    bibliography = [\"works.bib\"]\n\
    [[authors]]\nname = \"Ana Kervella\"\naffiliations = [1]\nemail = \"ana@kervella.example\"\n\
    orcid = \"0000-0002-1825-0097\"\ncorresponding = true\n\
    [file]\nsubject = \"Zebulon project\"\n\
    [[comments]]\nid = 3\ntext = \"Is it?\"\nauthor = \"Bertille\"\ndate = \"2026-12-07T14:30:00Z\"\n\
    [[comments.replies]]\ntext = \"Yes.\"\nauthor = \"Corentin\"\n\
    [[comments]]\nid = 4\ntext = \"Ask Dorothee.\"\n\
    [[differences]]\nid = 1\nof = \"title\"\nname = \"title\"\nauthor = \"Herveline\"\ntheirs = \"title = 'Ice'\"\n\
    [[proposals]]\nid = 1\nlabel = \"Wide\"\nauthor = \"Ildut\"\n\
    [[proposals.changes]]\npath = [\"page\", \"width\"]\nto = \"10cm\"\n+++\n\n\
    The [water]{.comment id=\"3\"} is [deep]{.insertion author=\"Enora\" date=\"2026-12-08T09:00:00Z\"} \
    [@tide].\n\n![One](wave.jpg)\n\n![Two](wave.svg)\n\n![Three](wave.pdf)\n";

/// The words of the camera, which are in all three pictures.
const CAMERA: &str = "Owner Barnabe";

/// The bibliography, as a reference manager writes it.
const WORKS: &str = "%% Created for Fanch\n@string{tid = \"Tidal Studies\"}\n\
    @article{tide, author = {Doe, Jane}, title = {Tides}, journal = tid, year = 2020, owner = {fanch},\n\
    file = {/home/fanch/tide.pdf}, comment = {Reviewed by Gwenn}}\n";

/// A folder with the pictures and the bibliography, and the document.
fn paper(file: FileMetadata, hide: bool) -> (tempfile::TempDir, Document) {
    let folder = tempfile::tempdir().expect("a folder");
    let plain = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/damaged/wave.jpg"));
    let mut jpeg = plain.expect("a picture");
    let length = u16::try_from(CAMERA.len() + 2).expect("short").to_be_bytes();
    jpeg.splice(2..2, [&[0xFF, 0xFE], &length[..], CAMERA.as_bytes()].concat());
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><!-- {CAMERA} --><path d=\"M0 0h9v9z\"/></svg>"
    );
    let now = Some(Moment { year: 2026, month: 12, day: 24, hour: 12, minute: 0, second: 0 });
    let pdf = Engine::new()
        .compile(&format!("#set document(author: \"{CAMERA}\")\n#rect()"), &Files::none())
        .map(|page| page.pdf("", now).expect("a PDF"));
    let works = WORKS.as_bytes().to_vec();
    for (name, content) in
        [("wave.jpg", jpeg), ("wave.svg", svg.into_bytes()), ("wave.pdf", pdf.expect("a page")), ("works.bib", works)]
    {
        std::fs::write(folder.path().join(name), content).expect("written");
    }
    let mut document = decker_doc::format::read(SOURCE, &BTreeSet::new()).expect("a document");
    document.meta.file = FileMetadata { subject: document.meta.file.subject.clone(), ..file };
    document.meta.hide_authors = hide;
    (folder, document)
}

/// All the files of a folder as one text, those of an Office file opened.
fn everything(at: &Path) -> String {
    let mut all = String::new();
    if at.is_dir() {
        for entry in std::fs::read_dir(at).expect("a folder") {
            all.push_str(&everything(&entry.expect("a file").path()));
        }
        return all;
    }
    let content = std::fs::read(at).expect("a file");
    if let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(&content)) {
        for rank in 0..archive.len() {
            let mut part = Vec::new();
            archive.by_index(rank).expect("a part").read_to_end(&mut part).expect("read");
            all.push_str(&String::from_utf8_lossy(&part));
        }
    }
    all.push_str(&String::from_utf8_lossy(&content));
    all
}

/// The document written in every format, each with what was said of it.
fn exports(folder: &Path, document: &Document) -> Vec<(&'static str, String, Vec<Diagnostic>)> {
    let to = tempfile::tempdir().expect("a folder");
    let place = |name: &str| to.path().join(name);
    let word = docx::export(&Printed::of(document), folder, &place("paper.docx")).expect("a Word file");
    let (tex, _) = latex::export(&Printed::of(document), folder, &place("latex")).expect("LaTeX");
    let (markdown, _) = pandoc::export(&Printed::of(document), folder, &place("pandoc/main.md")).expect("Markdown");
    let (files, options) = (Files::folder(folder), Options::default());
    let project = typst_project::export(&Engine::new(), &Printed::of(document), &files, &options, &place("typst"))
        .expect("Typst");
    vec![
        ("word", everything(&place("paper.docx")), word),
        ("latex", everything(&place("latex")), tex.diagnostics),
        ("pandoc", everything(&place("pandoc")), markdown.diagnostics),
        ("typst", everything(&place("typst")), project.1),
    ]
}

#[test]
fn an_anonymous_export_names_nobody_in_any_format() {
    let (folder, document) = paper(FileMetadata { anonymous: true, ..FileMetadata::default() }, true);
    for (format, all, said) in exports(folder.path(), &document) {
        let all_small = all.to_lowercase();
        for secret in [
            "Kervella",
            "Quimper",
            "0002-1825",
            "Zebulon",
            "Bertille",
            "Corentin",
            "Dorothee",
            "Enora",
            "2026-12",
            "Barnabe",
            "fanch",
            "Gwenn",
            "Herveline",
            "Ildut",
        ] {
            assert!(!all_small.contains(&secret.to_lowercase()), "{format} says {secret}");
        }
        // The typesetter is given no bibliography here.
        assert!(all.contains("Tides in a tank") && (all.contains("Doe") || format == "typst"), "{format}");
        let codes: Vec<&str> = said.iter().map(|one| one.code).collect();
        assert!(codes.contains(&"export.anonymous") && !codes.contains(&"export.not-anonymous"), "{format}: {said:?}");
    }
}

#[test]
fn an_ordinary_export_says_what_it_did_before() {
    let (folder, document) = paper(FileMetadata::default(), false);
    for (format, all, said) in exports(folder.path(), &document) {
        assert!(all.contains("Kervella") && all.contains("Barnabe"), "{format}");
        assert!(!said.iter().any(|one| one.code.starts_with("export.")), "{said:?}");
        assert_eq!(all.contains("Bertille"), format == "word", "{format}");
    }
}

#[test]
fn authors_are_hidden_from_the_pages_alone_when_that_is_what_is_asked() {
    let (folder, document) = paper(FileMetadata::default(), true);
    for (format, all, _) in exports(folder.path(), &document) {
        assert!(!all.contains("Kervella") && !all.contains("Quimper"), "{format}");
        assert_eq!(all.contains("Zebulon"), matches!(format, "word" | "latex"), "{format} has the subject typed");
    }
}

#[test]
fn a_file_that_cannot_be_cleaned_is_named() {
    let (folder, document) = paper(FileMetadata { anonymous: true, ..FileMetadata::default() }, true);
    std::fs::write(folder.path().join("wave.jpg"), "not a photograph").expect("written");
    std::fs::write(folder.path().join("wave.pdf"), "%PDF not really").expect("written");
    let said =
        pandoc::export(&Printed::of(&document), folder.path(), &folder.path().join("out/main.md")).expect("exported").0;
    let named: Vec<&Diagnostic> = said.diagnostics.iter().filter(|one| one.code == "export.not-anonymous").collect();
    assert_eq!(named.len(), 2, "{named:?}");
    assert!(named.iter().any(|one| one.message.contains("wave.pdf")), "{named:?}");
}

#[test]
fn a_co_author_s_changes_come_back_into_an_anonymous_document() {
    let (folder, document) = paper(FileMetadata { anonymous: true, ..FileMetadata::default() }, true);
    let bytes = docx::write(&Printed::of(&document), folder.path()).expect("written").bytes;
    let back = decker_convert::from_docx::back(&bytes, None, folder.path()).expect("read");
    let read = |text: &str| decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
    let merged =
        decker_doc::merge(&read(&back.base.expect("a base")), &document, &read(&back.theirs), &Default::default());
    assert_eq!(merged.document.meta, document.meta, "nothing was changed, so the authors are still there");
}

#[test]
fn a_presentation_says_its_metadata_or_nothing() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut presentation = decker_slides::Presentation::new();
    presentation.meta.authors.push(decker_doc::Author { name: "Ana Kervella".into(), ..decker_doc::Author::default() });
    presentation.meta.file.subject = "Zebulon".into();
    presentation.meta.file.date = decker_doc::FileDate::On { year: 2026, month: 12, day: 24 };
    presentation.push_slide(decker_slides::SlideAttrs::default());
    let to = folder.path().join("talk.pptx");
    pptx::export(&presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"), folder.path(), &to)
        .expect("written");
    let all = everything(&to);
    for said in ["<dc:creator>Ana Kervella<", "<dc:subject>Zebulon<", ">2026-12-24T00:00:00Z</dcterms:created>"] {
        assert!(all.contains(said), "{said}");
    }
    presentation.meta.file.anonymous = true;
    let said = pptx::export(
        &presentation.printed(SlidesPdf::Everything, Asked::default()).expect("slides"),
        folder.path(),
        &to,
    )
    .expect("written");
    let all = everything(&to);
    assert!(!all.contains("Kervella") && !all.contains("Zebulon") && !all.contains("2026"), "{said:?}");
}

#[test]
fn a_pdf_drawing_keeps_its_size_when_it_is_cleaned() {
    let (folder, document) = paper(FileMetadata { anonymous: true, ..FileMetadata::default() }, true);
    let to = folder.path().join("latex");
    latex::export(&Printed::of(&document), folder.path(), &to).expect("LaTeX");
    let size = |at: &Path| {
        let page = typeset_picture(&Engine::new(), "pdf", std::fs::read(at).expect("there")).expect("a picture");
        page.page_size(0).expect("a page")
    };
    let (before, after) = (size(&folder.path().join("wave.pdf")), size(&to.join("wave.pdf")));
    assert!((before.0 - after.0).abs() < 0.1 && (before.1 - after.1).abs() < 0.1, "{before:?} {after:?}");
}
