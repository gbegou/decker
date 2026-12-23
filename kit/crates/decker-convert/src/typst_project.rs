//! A document or a presentation as a Typst project: a folder that Typst alone can typeset.
//!
//! decker typesets a document by writing it as Typst source and giving that to Typst
//! (see `decker-typeset`). The export writes the same source in a folder, with
//! everything it reads beside it:
//!
//! ```text
//! exported/
//!   main.typ         the document
//!   decker.typ       decker's template: the functions main.typ calls
//!   slides.typ       those of slides, for a presentation
//!   notations.typ    the notations, when the document has some
//!   fonts/           Fira Sans and Fira Math, for a presentation that uses them
//!   references.bib   the bibliography, and every picture, at the paths the
//!   figures/…        document names them by
//! ```
//!
//! `typst compile main.typ` (with `--font-path fonts` when there is that folder) then gives the same pages as decker. From there the person
//! owns the source: this is the way out of decker, kept open on purpose.

use std::path::Path;

use decker_doc::Document;
use decker_science::notations::NOTATIONS_MODULE;
use decker_slides::Presentation;
use decker_typeset::{
    slide_font_files, slides, slides_template, template, typeset, Engine, FileProblem, Files, Options,
    DEFINITIONS_FILE, FONTS_FOLDER, MAIN_FILE, SLIDE_FONT, TEMPLATE_FILE,
};

use crate::ConvertError;

/// The name decker's template of slides has in a project: what the source imports.
const SLIDES_TEMPLATE_FILE: &str = "slides.typ";

/// Writes `document` as a Typst project in the folder `to`, which is made if it is not
/// there. `files` and `options` are those the document is typeset with (the files of
/// its folder, its notations and bibliography). Gives the names of the files written,
/// the main one first.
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
    document: &Document,
    files: &Files,
    options: &Options,
    to: &Path,
) -> Result<Vec<String>, ConvertError> {
    log::info!("writing a Typst project in {}", to.display());
    let done = typeset(engine, document, files, options)?;
    let templates = [(TEMPLATE_FILE, template())];
    let refused = (done.notations_problem.is_some(), done.file_problems);
    write(done.written.source, &templates, options, &refused, files, to)
}

/// Writes `presentation` as a Typst project in the folder `to`, as [`export`] does a
/// document. `options` also says which pages are made (one a slide or one a click) and of
/// which slides.
///
/// # Errors
///
/// As [`export`].
pub fn export_presentation(
    engine: &Engine,
    presentation: &Presentation,
    files: &Files,
    options: &slides::Options,
    to: &Path,
) -> Result<Vec<String>, ConvertError> {
    let done = slides::typeset(engine, presentation, files, options)?;
    let templates = [(TEMPLATE_FILE, template()), (SLIDES_TEMPLATE_FILE, slides_template())];
    let refused = (done.notations_problem.is_some(), done.file_problems);
    write(done.written.source, &templates, &options.texts, &refused, files, to)
}

/// Writes the files of a project: the source, decker's templates, the person's own Typst
/// files, and what Typst read of the folder. `refused` says whether Typst could not read the
/// notations, and which of the person's files it refused: the source then does not import
/// them, and they are left out.
fn write(
    source: String,
    templates: &[(&str, &str)],
    options: &Options,
    refused: &(bool, Vec<FileProblem>),
    files: &Files,
    to: &Path,
) -> Result<Vec<String>, ConvertError> {
    let source_names_slide_font = source.contains(&format!("\"{SLIDE_FONT}\""));
    let mut written = vec![(MAIN_FILE.to_string(), source.into_bytes())];
    written.extend(templates.iter().map(|(name, text)| ((*name).to_string(), text.as_bytes().to_vec())));
    if let (Some(notations), false) = (&options.notations, refused.0) {
        written.push((NOTATIONS_MODULE.to_string(), notations.clone().into_bytes()));
    }
    let refused = |name: &str| refused.1.iter().any(|problem| problem.file == name);
    if let Some(definitions) = options.definitions.as_ref().filter(|_| !refused(DEFINITIONS_FILE)) {
        written.push((DEFINITIONS_FILE.to_string(), definitions.clone().into_bytes()));
    }
    if let Some(template) = options.template.as_ref().filter(|template| !refused(&template.file)) {
        written.push((template.file.clone(), template.text.clone().into_bytes()));
    }
    written.extend(files.used());
    // Typst alone has not the font of new presentations. A document uses it when its layout
    // or a slide names it, and the source then holds its name.
    if source_names_slide_font {
        let fonts = slide_font_files().map(|(name, content)| (format!("{FONTS_FOLDER}/{name}"), content.to_vec()));
        written.extend(fonts);
    }
    for (name, content) in &written {
        crate::files::write(to, name, content)?;
    }
    Ok(written.into_iter().map(|(name, _)| name).collect())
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

        let files = export(&engine, &document, &Files::folder(&from), &Options::default(), &to).expect("exported");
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
    fn the_definitions_travel_with_a_typst_project_and_the_other_formats_remark_on_them() {
        let place = tempfile::tempdir().expect("a folder");
        let (from, to) = (place.path().join("paper"), place.path().join("exported"));
        std::fs::create_dir_all(&from).expect("made");
        let definitions = "#let double(x) = 2 * x\n";
        std::fs::write(from.join("definitions.typ"), definitions).expect("written");
        let document = decker_doc::format::read("Value $double(3)$.\n", &BTreeSet::new()).expect("a document");
        let options = Options { definitions: Some(definitions.into()), ..Options::default() };
        let engine = Engine::new();
        let files = export(&engine, &document, &Files::folder(&from), &options, &to).expect("exported");
        assert_eq!(files, ["main.typ", "decker.typ", "definitions.typ"]);
        let main = std::fs::read_to_string(to.join("main.typ")).expect("read");
        engine.compile(&main, &Files::folder(&to)).expect("typeset from the export alone");

        let (written, _) = crate::latex::export(&document, None, &from, &place.path().join("tex")).expect("exported");
        let codes: Vec<&str> = written.diagnostics.iter().map(|one| one.code).collect();
        assert_eq!(codes.iter().filter(|code| **code == "latex.definitions").count(), 1, "{codes:?}");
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
        super::export_presentation(&engine, &presentation, &files, &options, place.path()).expect("exported");
        let main = std::fs::read_to_string(place.path().join("main.typ")).expect("read");
        let alone = engine.compile(&main, &Files::folder(place.path())).expect("typeset from the export alone");
        assert_eq!(alone.page_count(), 5);
        assert!(!place.path().join("fonts").exists(), "the sample does not use decker's font of slides");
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
        super::export_presentation(&Engine::new(), &presentation, &Files::none(), &options, place.path())
            .expect("exported");
        for name in ["FiraSans-Regular.ttf", "FiraMath-Regular.otf", "FiraSans-OFL.txt"] {
            assert!(place.path().join("fonts").join(name).exists(), "{name}");
        }
    }
}
