//! A document or a presentation as a Typst project: a folder that Typst alone can typeset.
//!
//! decker typesets a document by writing it as Typst source and giving that to Typst
//! (see `decker-typeset`). The export writes a source that gives the same pages, and that a
//! person can read and go on with (`*bold*`, `See @eq:energy`), in a folder with everything it
//! reads beside it:
//!
//! ```text
//! exported/
//!   main.typ         the document
//!   chapters/…       the chapters the document keeps in files, which main.typ includes
//!   decker.typ       decker's template: the functions main.typ calls
//!   slides.typ       those of slides, for a presentation
//!   notations.typ    the notations, when the document has some
//!   fonts/           the fonts decker adds to those of Typst that a page or an SVG picture uses
//!   references.bib   the bibliography, and every picture, at the paths the
//!   figures/…        document names them by
//! ```
//!
//! `typst compile main.typ` (with `--font-path fonts` when there is that folder) then gives the same pages as decker. From there the person
//! owns the source: this is the way out of decker, kept open on purpose.

use std::path::Path;

use decker_doc::{Diagnostic, Document, Place, Printed};
use decker_science::notations::NOTATIONS_MODULE;
use decker_slides::Presentation;
use decker_typeset::{
    added_families, font_files, slides, slides_for_export, slides_template, template, typeset_for_export, Engine,
    Exported, Files, Options, DEFINITIONS_FILE, FONTS_FOLDER, MAIN_FILE, TEMPLATE_FILE,
};

use crate::anonymous::Cleaner;
use crate::ConvertError;

/// The name decker's template of slides has in a project: what the source imports.
const SLIDES_TEMPLATE_FILE: &str = "slides.typ";

/// Writes a document as a Typst project in the folder `to`, which is made if it is not
/// there. `files` and `options` are those the document is typeset with (the files of
/// its folder, its notations and bibliography): the notations and the values must be those of `printed`. Gives the names of the files written,
/// the main one first, and what could not be made anonymous when the document asks for it.
///
/// The files to copy are not guessed from the document: it is typeset once, and what
/// Typst read is what is copied.
///
/// # Errors
///
/// [`ConvertError::Typeset`] when the document cannot be typeset at all;
/// [`ConvertError::Io`] when a file cannot be written.
pub fn export(
    engine: &Engine,
    printed: &Printed<'_, Document>,
    files: &Files,
    options: &Options,
    to: &Path,
) -> Result<(Vec<String>, Vec<Diagnostic>), ConvertError> {
    log::info!("writing a Typst project in {}", to.display());
    let exported = typeset_for_export(engine, printed.with_names(), files, options)?;
    write(exported, &[(TEMPLATE_FILE, template())], options, files, (to, Cleaner::of(printed)))
}

/// Writes a presentation as a Typst project in the folder `to`, as [`export`] does a
/// document. `options` also says which pages are made (one a slide or one a click).
///
/// # Errors
///
/// As [`export`].
pub fn export_presentation(
    engine: &Engine,
    printed: &Printed<'_, Presentation>,
    files: &Files,
    options: &slides::Options,
    to: &Path,
) -> Result<(Vec<String>, Vec<Diagnostic>), ConvertError> {
    let exported = slides_for_export(engine, printed.with_names(), files, options)?;
    let templates = [(TEMPLATE_FILE, template()), (SLIDES_TEMPLATE_FILE, slides_template())];
    write(exported, &templates, &options.texts, files, (to, Cleaner::of(printed)))
}

/// Writes the files of a project: the source, decker's templates, the person's own Typst
/// files, and what Typst read of the folder. The notations and the files of the person's that
/// Typst refused are left out: the source does not import them.
fn write(
    exported: Exported,
    templates: &[(&str, &str)],
    options: &Options,
    files: &Files,
    out: (&Path, Cleaner),
) -> Result<(Vec<String>, Vec<Diagnostic>), ConvertError> {
    let (to, mut cleaner) = out;
    let Exported { source, without_notations, file_problems, borrowed, chapters, in_one_file, .. } = exported;
    // Typst alone has not the fonts decker adds. A document uses one when its layout, a slide or a picture names it.
    let mut families: Vec<&str> = added_families().filter(|family| source.contains(&format!("\"{family}\""))).collect();
    let mut written = vec![(MAIN_FILE.to_string(), source.into_bytes())];
    written.extend(chapters.into_iter().map(|(name, text)| (name, text.into_bytes())));
    written.extend(templates.iter().map(|(name, text)| ((*name).to_string(), text.as_bytes().to_vec())));
    if let (Some(notations), false) = (&options.notations, without_notations) {
        written.push((NOTATIONS_MODULE.to_string(), notations.clone().into_bytes()));
        written.extend(options.notation_files.iter().map(|(name, text)| (name.clone(), text.clone().into_bytes())));
    }
    let refused = |name: &str| file_problems.iter().any(|problem| problem.file == name);
    if let Some(definitions) = options.definitions.as_ref().filter(|_| !refused(DEFINITIONS_FILE)) {
        written.push((DEFINITIONS_FILE.to_string(), definitions.clone().into_bytes()));
    }
    if let Some(template) = options.template.as_ref().filter(|template| !refused(&template.file)) {
        written.push((template.file.clone(), template.text.clone().into_bytes()));
    }
    let used = files.used();
    // The letters of an SVG picture: decker names its own font after those it asks for.
    for (_, picture) in used.iter().filter(|(name, _)| name.to_lowercase().ends_with(".svg")) {
        families.extend(added_families().filter(|family| has(picture, family)));
    }
    families.sort_unstable();
    families.dedup();
    written.extend(used.into_iter().map(|(name, content)| {
        let content = cleaner.file(&name, content);
        (name, content)
    }));
    let fonts = families.into_iter().flat_map(font_files);
    written.extend(fonts.map(|(name, content)| (format!("{FONTS_FOLDER}/{name}"), content.to_vec())));
    for (name, content) in &written {
        crate::files::write(to, name, content)?;
    }
    let mut said = cleaner.finish();
    if in_one_file {
        let message = "The chapters are all in main.typ: in files of their own, the pages would differ.";
        said.push(Diagnostic::note("typst.one-file", Place::Document, message));
    }
    said.extend(borrowed.iter().map(|family| {
        let message =
            format!("Some letters are printed with {family}, a font of this computer that is not in the project.");
        Diagnostic::note("typst.borrowed-font", Place::Document, message)
            .with_hint("The pages are the same where this font is installed.")
    }));
    Ok((written.into_iter().map(|(name, _)| name).collect(), said))
}

/// Whether a file holds these words.
fn has(content: &[u8], words: &str) -> bool {
    content.windows(words.len()).any(|here| here == words.as_bytes())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use decker_typeset::{Engine, Files, Options};

    use super::export;

    /// A tiny picture: an SVG square.
    const PICTURE: &str =
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;

    #[test]
    fn the_exported_project_is_typeset_by_typst_alone_to_the_same_pages() {
        let place = tempfile::tempdir().expect("a folder");
        let (from, to) = (place.path().join("paper"), place.path().join("exported"));
        std::fs::create_dir_all(from.join("figures")).expect("made");
        std::fs::write(from.join("figures/square.svg"), PICTURE).expect("written");
        std::fs::write(from.join("unused.txt"), "not part of the document").expect("written");
        let text = "# Waves\n\nDeep water, $x^2$.\n\n![A square.](figures/square.svg)\n";
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let engine = Engine::new();

        let (files, _) =
            export(&engine, &decker_doc::Printed::of(&document), &Files::folder(&from), &Options::default(), &to)
                .expect("exported");
        assert_eq!(files, ["main.typ", "decker.typ", "figures/square.svg"]);
        assert!(!to.join("unused.txt").exists());

        // The exported source is typeset from the exported folder alone. (The engine
        // still answers for `decker.typ` itself; the copy in the folder is the same
        // text, there for Typst used without decker.)
        let main = std::fs::read_to_string(to.join("main.typ")).expect("read");
        let alone = engine.compile(&main, &Files::folder(&to)).expect("typeset from the export");
        let here = decker_typeset::typeset(&engine, &document, &Files::folder(&from), &Options::default());
        assert_eq!(alone.page_count(), here.expect("typeset").compiled.page_count());
        assert_eq!(std::fs::read_to_string(to.join("decker.typ")).expect("read"), decker_typeset::template());
    }

    #[test]
    fn the_letters_of_a_picture_have_the_font_of_the_pages() {
        let svg =
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><text font-family="Arial">a</text></svg>"#;
        let place = tempfile::tempdir().expect("a folder");
        let document = decker_doc::format::read("![A letter.](a.svg)\n", &BTreeSet::new()).expect("a document");
        let files = Files::none().with("a.svg", svg.as_bytes().to_vec());
        let done =
            export(&Engine::new(), &decker_doc::Printed::of(&document), &files, &Options::default(), place.path())
                .expect("exported");
        let written = std::fs::read_to_string(place.path().join("a.svg")).expect("read");
        assert!(done.0.iter().any(|name| name.starts_with("fonts/")), "Typst alone has not this font: {:?}", done.0);
        assert!(written.contains(r#"font-family="Arial, Liberation Sans""#), "{written}");
    }

    #[test]
    fn the_definitions_travel_with_a_typst_project_and_the_other_formats_report_them() {
        let place = tempfile::tempdir().expect("a folder");
        let (from, to) = (place.path().join("paper"), place.path().join("exported"));
        std::fs::create_dir_all(&from).expect("made");
        let definitions = "#let double(x) = 2 * x\n";
        std::fs::write(from.join("definitions.typ"), definitions).expect("written");
        let document = decker_doc::format::read("Value $double(3)$.\n", &BTreeSet::new()).expect("a document");
        let options = Options { definitions: Some(definitions.into()), ..Options::default() };
        let engine = Engine::new();
        let (files, _) = export(&engine, &decker_doc::Printed::of(&document), &Files::folder(&from), &options, &to)
            .expect("exported");
        assert_eq!(files, ["main.typ", "decker.typ", "definitions.typ"]);
        let main = std::fs::read_to_string(to.join("main.typ")).expect("read");
        engine.compile(&main, &Files::folder(&to)).expect("typeset from the export alone");

        let (written, _) = crate::latex::export(&decker_doc::Printed::of(&document), &from, &place.path().join("tex"))
            .expect("exported");
        let codes: Vec<&str> = written.diagnostics.iter().map(|one| one.code).collect();
        assert_eq!(codes.iter().filter(|code| **code == "latex.definitions").count(), 1, "{codes:?}");
    }

    #[test]
    fn a_notation_with_a_prefix_is_in_every_export() {
        let place = tempfile::tempdir().expect("a folder");
        let set = decker_science::NotationSet::from_toml(
            "[notations.blq.thickness]\nsymbol = 'delta'\n[notations.blq.re]\nsymbol = 'R_(#1)'\narguments = 1\n",
        )
        .expect("a valid set");
        let text = "Deep $blq.thickness + blq.re(x)$.\n";
        let document = decker_doc::format::read(text, &BTreeSet::new()).expect("a document");
        let (engine, to) = (Engine::new(), place.path().join("typst"));
        let options = Options::default().with_notations(&set, "en");
        let (files, _) =
            export(&engine, &decker_doc::Printed::of(&document), &Files::none(), &options, &to).expect("exported");
        let modules = ["notations.typ", "notations-one-word.typ", "notations-blq.typ"];
        assert_eq!(files, [&["main.typ", "decker.typ"], &modules[..]].concat());
        let main = std::fs::read_to_string(to.join("main.typ")).expect("read");
        assert!(main.contains("$blq.thickness + blq.re(x)$"), "{main}");
        engine.compile(&main, &Files::folder(&to)).expect("typeset from the export alone");

        let (written, _) = crate::latex::export(
            &decker_doc::Printed::beside(&document, &set),
            place.path(),
            &place.path().join("tex"),
        )
        .expect("exported");
        assert!(written.tex.contains(r"\blqthickness") && written.tex.contains(r"\blqre{x}"), "{}", written.tex);
        let markdown = crate::pandoc::write(&decker_doc::Printed::beside(&document, &set)).markdown;
        assert!(markdown.contains(r"\newcommand{\blqthickness}") && markdown.contains(r"\blqre{x}"), "{markdown}");
        let word = crate::docx::write(&decker_doc::Printed::beside(&document, &set), place.path()).expect("written");
        let body = crate::docx::tests::part(&crate::docx::tests::parts(&word.bytes), "word/document.xml");
        assert!(body.contains('δ') && body.contains("<m:sSub>") && !body.contains("blq"), "{body}");
        for diagnostics in [&written.diagnostics, &word.diagnostics] {
            assert!(diagnostics.iter().all(|one| one.severity != decker_doc::Severity::Error), "{diagnostics:?}");
        }
    }

    #[test]
    fn a_presentation_is_a_project_too() {
        let place = tempfile::tempdir().expect("a folder");
        let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../decker-typeset/tests/samples/talk");
        let text = std::fs::read_to_string(sample.join("presentation.toml")).expect("the sample");
        let presentation = decker_slides::format::read(&text, &BTreeSet::new()).expect("a presentation");
        let options = super::slides::Options { pages: super::slides::Pages::Clicks, ..Default::default() };
        let engine = Engine::new();
        let files = Files::folder(&sample);
        super::export_presentation(&engine, &presentation.every_slide(), &files, &options, place.path())
            .expect("exported");
        let main = std::fs::read_to_string(place.path().join("main.typ")).expect("read");
        let alone = engine.compile(&main, &Files::folder(place.path())).expect("typeset from the export alone");
        assert_eq!(alone.page_count(), 5);
        assert!(!place.path().join("fonts").exists(), "the sample does not use decker's font of slides");
    }

    #[test]
    fn a_document_with_arabic_takes_its_font_along() {
        let read = |text: &str| decker_doc::format::read(text, &Default::default()).expect("a document");
        for (text, wanted) in [("Hello مرحبا.\n", true), ("Hello.\n", false)] {
            let place = tempfile::tempdir().expect("a folder");
            let document = read(text);
            let printed = decker_doc::Printed::of(&document);
            super::export(&Engine::new(), &printed, &Files::none(), &super::Options::default(), place.path())
                .expect("exported");
            for name in ["NotoNaskhArabic-Regular.ttf", "NotoNaskhArabic-Bold.ttf", "NotoNaskhArabic-OFL.txt"] {
                assert_eq!(place.path().join("fonts").join(name).exists(), wanted, "{name}");
            }
            assert!(!place.path().join("fonts/FiraSans-Regular.ttf").exists());
        }
    }

    #[test]
    fn a_presentation_in_fira_sans_takes_the_font_along() {
        let place = tempfile::tempdir().expect("a folder");
        let mut presentation = decker_slides::Presentation::new();
        let mut theme = decker_slides::Theme { name: "Plain".into(), ..decker_slides::Theme::default() };
        theme.style.font = Some(decker_typeset::SLIDE_FONT.into());
        presentation.push_theme(theme);
        let look = decker_slides::SlideAttrs { layout: Some("Plain".into()), ..decker_slides::SlideAttrs::default() };
        presentation.push_slide(look);
        let options = super::slides::Options::default();
        super::export_presentation(&Engine::new(), &presentation.every_slide(), &Files::none(), &options, place.path())
            .expect("exported");
        for name in ["FiraSans-Regular.ttf", "FiraMath-Regular.otf", "FiraSans-OFL.txt"] {
            assert!(place.path().join("fonts").join(name).exists(), "{name}");
        }
    }
}
