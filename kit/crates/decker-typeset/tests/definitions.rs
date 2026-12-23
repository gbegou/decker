//! Typst definitions of a document, bundled packages and fonts of a folder, end to end.

use decker_doc::{BlockKind, Document, Paragraph, Raw, Styled};
use decker_text::{CharStyle, Inline, Text};
use decker_typeset::{missing_fonts, typeset, Engine, Files, Options, DEFINITIONS_FILE};

/// A document of one paragraph in the paragraph style "note", with one word in the
/// character style "term" and a formula.
fn document() -> Document {
    let mut document = Document::new();
    let term = CharStyle { named: Some("term".into()), ..CharStyle::default() };
    let text = Text::from_inlines(vec![Inline::run("A ", CharStyle::default()), Inline::run("word", term)]);
    document.push(BlockKind::Styled(Styled { style: "note".into(), text }));
    document
}

/// Options that carry definitions.
fn with(definitions: &str) -> Options {
    Options { definitions: Some(definitions.to_string()), ..Options::default() }
}

#[test]
fn styles_of_ones_own_change_the_page() {
    let engine = Engine::new();
    let plain = typeset(&engine, &document(), &Files::none(), &Options::default()).unwrap();
    let definitions =
        "#let note(body) = block(fill: red, inset: 20pt, body)\n#let term(body) = text(fill: blue, body)\n";
    let defined = typeset(&engine, &document(), &Files::none(), &with(definitions)).unwrap();
    assert!(defined.file_problems.is_empty() && defined.failed.is_empty());
    assert_ne!(plain.compiled.page_fingerprint(0), defined.compiled.page_fingerprint(0));
    // Definitions without the function of a style leave it as plain as it was.
    let other = typeset(&engine, &document(), &Files::none(), &with("#let unrelated = 1\n")).unwrap();
    assert_ne!(defined.compiled.page_fingerprint(0), other.compiled.page_fingerprint(0));
    assert_eq!(plain.compiled.page_count(), other.compiled.page_count());
}

#[test]
fn a_function_of_the_definitions_is_used_in_a_formula() {
    let mut document = Document::new();
    let formula = Text::from_inlines(vec![Inline::math("double(2) + 1")]);
    document.push(BlockKind::Paragraph(Paragraph { text: formula }));
    let engine = Engine::new();
    let without = typeset(&engine, &document, &Files::none(), &Options::default()).unwrap();
    // Refused alone: the paragraph around it is typeset.
    assert!(without.failed.is_empty() && !without.written.texts[0].wrong.is_empty());
    let with = typeset(&engine, &document, &Files::none(), &with("#let double(x) = 2 * x\n")).unwrap();
    assert!(with.failed.is_empty() && with.written.texts[0].wrong.is_empty(), "{:?}", with.failed);
}

#[test]
fn a_mistake_in_the_definitions_names_the_file_and_the_line() {
    let engine = Engine::new();
    let broken = "#let fine = 1\n#let wrong = unknown-name\n";
    let done = typeset(&engine, &document(), &Files::none(), &with(broken)).unwrap();
    assert_eq!(done.compiled.page_count(), 1, "the document is still typeset");
    let problem = &done.file_problems[0];
    assert_eq!((problem.file.as_str(), problem.line), (DEFINITIONS_FILE, Some(2)));
    assert!(problem.message.contains("unknown-name"), "{problem:?}");
}

#[test]
fn a_cetz_drawing_is_typeset_offline() {
    let engine = Engine::new();
    let typst = "#import \"@preview/cetz:0.5.2\": canvas, draw\n#canvas({ draw.circle((0, 0), radius: 1) })";
    let mut document = Document::new();
    let id = document.push(BlockKind::Raw(Raw { typst: typst.into(), latex: String::new() }));
    let done = typeset(&engine, &document, &Files::none(), &Options::default()).unwrap();
    assert!(!done.failed.contains_key(&id), "{:?}", done.failed);
    // The plotting package too, from a definition.
    let plot = "#import \"@preview/cetz-plot:0.1.4\": plot\n#import \"@preview/cetz:0.5.2\": canvas\n";
    let definitions =
        format!("{plot}#let sketch = canvas(plot.plot(size: (3, 2), plot.add(x => x * x, domain: (0, 2))))\n");
    let mut document = Document::new();
    let text = Raw { typst: "#sketch".into(), latex: String::new() };
    let id = document.push(BlockKind::Raw(text));
    let done = typeset(&engine, &document, &Files::none(), &with(&definitions)).unwrap();
    assert!(
        done.file_problems.is_empty() && !done.failed.contains_key(&id),
        "{:?} {:?}",
        done.file_problems,
        done.failed
    );
}

#[test]
fn a_package_that_is_not_bundled_is_refused_with_a_clear_message() {
    let engine = Engine::new();
    let done = typeset(&engine, &document(), &Files::none(), &with("#import \"@preview/physica:0.9.3\": *\n")).unwrap();
    let problem = &done.file_problems[0];
    assert_eq!((problem.file.as_str(), problem.line), (DEFINITIONS_FILE, Some(1)));
    assert!(
        problem.message.contains("not included in decker") && problem.message.contains("cetz:0.5.2"),
        "{problem:?}"
    );
}

#[test]
fn fonts_of_the_folder_are_found_and_missing_ones_are_named() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join("fonts")).unwrap();
    let bundled = typst_assets::fonts().next().unwrap();
    std::fs::write(folder.path().join("fonts/one.ttf"), bundled).unwrap();
    std::fs::write(folder.path().join("fonts/notes.txt"), "not a font").unwrap();
    let engine = Engine::new();
    let files = Files::folder(folder.path());
    let wanted = vec!["Corporate Sans".to_string(), "DejaVu Sans Mono".to_string()];
    let missing = missing_fonts(&engine, &files, &wanted);
    assert_eq!(
        (missing.len(), missing[0].family.as_str(), missing[0].fallback.as_str()),
        (1, "Corporate Sans", "DejaVu Sans Mono")
    );
    // The document typesets with the folder's fonts added to the list.
    let done = typeset(&engine, &document(), &files, &Options::default()).unwrap();
    assert_eq!(done.compiled.page_count(), 1);
}

#[test]
fn a_template_of_the_folder_typesets_the_document_and_a_broken_one_is_left_out() {
    use decker_typeset::UserTemplate;
    let engine = Engine::new();
    let plain = typeset(&engine, &document(), &Files::none(), &Options::default()).unwrap();
    let template = |text: &str| UserTemplate { file: "journal.typ".into(), text: text.into() };
    let own = "#let template(title: none, ..rest, body) = { set text(fill: red); title; body }\n";
    let options = Options { template: Some(template(own)), ..Options::default() };
    let done = typeset(&engine, &document(), &Files::none(), &options).unwrap();
    assert!(done.file_problems.is_empty(), "{:?}", done.file_problems);
    assert_ne!(plain.compiled.page_fingerprint(0), done.compiled.page_fingerprint(0));

    let options = Options { template: Some(template("#let template(body) = body +\n")), ..Options::default() };
    let done = typeset(&engine, &document(), &Files::none(), &options).unwrap();
    assert_eq!((done.file_problems[0].file.as_str(), done.compiled.page_count()), ("journal.typ", 1));
}
