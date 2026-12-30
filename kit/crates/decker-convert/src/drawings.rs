//! Drawings, and pictures of a kind LaTeX does not read, for the formats that cannot hold them.
//!
//! A drawing of a document (`figures/pump.drawing`, a presentation of one slide) means
//! nothing to LaTeX, pandoc or Word. Before such an export, each drawing is typeset on
//! its own ([`decker_typeset::typeset_drawing`]) and written as a picture the format
//! takes, beside the drawing's folder (`figures/pump.drawing.pdf`); the copy of the
//! document that is exported names that picture instead. A PDF stays vector (LaTeX and
//! pandoc take it); Word takes no PDF, so it gets a PNG.
//!
//! pdfLaTeX stops at an SVG, a GIF or a WebP picture, so each of those goes to LaTeX as a PDF too
//! (`flux.svg.pdf`). pandoc reads them, and Word gets them painted where they are put in its file
//! (`crate::painted`).
//!
//! The Typst project needs none of this: the SVG picture the pages are made with is
//! among the files the typesetter read, and is copied with them.

use std::borrow::Cow;
use std::path::Path;

use decker_doc::{
    drawing_file, drawing_picture, BlockKind, Diagnostic, Document, Operation, Picture, PictureInfo, Place,
};
use decker_typeset::{typeset_drawing, typeset_picture, Engine};

use crate::anonymous::picture_as_pdf;

/// How many pixels a point of a drawing is painted with for a Word file: about 220
/// dots to the inch, sharp in print.
const PIXELS_PER_POINT: f32 = 3.0;

/// The format a document is made ready for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// LaTeX: drawings, and the pictures it does not read, become PDFs.
    Latex,
    /// pandoc: drawings become PDFs.
    Pandoc,
    /// Word: drawings become PNGs.
    Word,
}

impl Kind {
    /// Whether a picture has to be made into another for this format.
    fn converts(self, picture: &Picture) -> bool {
        let extension = extension_of(&picture.source);
        picture.is_drawing() || (self == Kind::Latex && matches!(extension.as_str(), "svg" | "gif" | "webp"))
    }
}

/// The ending of the name of a file, in lower case.
fn extension_of(source: &str) -> String {
    Path::new(source).extension().map(|extension| extension.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// A document ready for a format that cannot hold drawings.
pub(crate) struct Pictured<'a> {
    /// The document, its drawings named by their pictures; the same document when it
    /// has no drawing.
    pub document: Cow<'a, Document>,
    /// The pictures made, each with its path in the folder and its content.
    pub pictures: Vec<(String, Vec<u8>)>,
    /// The drawings that could not be made into pictures, placed at their figures.
    pub diagnostics: Vec<Diagnostic>,
}

/// Makes a picture of each drawing of `document`, whose folder is `from`. `code` is
/// the code of the diagnostic for a drawing that cannot be made (`latex.drawing`…).
pub(crate) fn as_pictures<'a>(document: &'a Document, from: &Path, kind: Kind, code: &'static str) -> Pictured<'a> {
    let mut pictured = Pictured { document: Cow::Borrowed(document), pictures: Vec::new(), diagnostics: Vec::new() };
    // The engine loads its fonts when made: only when there is a drawing.
    let mut engine: Option<Engine> = None;
    let mut renamed = Vec::new();
    for block in document.blocks() {
        let BlockKind::Figure(figure) = &block.kind else { continue };
        if !figure.pictures.iter().any(|picture| kind.converts(picture)) {
            continue;
        }
        let engine = engine.get_or_insert_with(Engine::new);
        let mut changed = figure.clone();
        for picture in changed.pictures.iter_mut().filter(|picture| kind.converts(picture)) {
            let made = if picture.is_drawing() {
                picture_of(engine, document, from, &picture.source, kind)
            } else {
                as_pdf(engine, from, &picture.source, document.meta.file.anonymous)
            };
            match made {
                Ok(bytes) => {
                    let name = drawing_picture(&picture.source, extension(kind));
                    pictured.pictures.push((name.clone(), bytes));
                    renamed.push((std::mem::replace(&mut picture.source, name.clone()), name));
                }
                Err(why) => {
                    let message = if picture.is_drawing() {
                        format!("Could not convert the drawing {} to a picture: {why}.", picture.source)
                    } else {
                        format!("Could not convert the picture {} to PDF for LaTeX: {why}.", picture.source)
                    };
                    pictured.diagnostics.push(Diagnostic::warning(code, Place::Block(block.id), message));
                }
            }
        }
        let set = Operation::SetKind { block: block.id, kind: BlockKind::Figure(changed) };
        // The block is in the document: setting its content cannot fail.
        let _ = pictured.document.to_mut().apply(set);
    }
    known_as(&mut pictured.document, renamed);
    pictured
}

/// Says of pictures under their new names what is known of them under the old ones: their credits.
fn known_as(document: &mut Cow<'_, Document>, renamed: Vec<(String, String)>) {
    for (old, file) in renamed {
        if let Some(info) = document.meta.picture(&old).cloned() {
            document.to_mut().meta.set_picture(PictureInfo { file, ..info });
        }
    }
}

/// The document as [`as_pictures`] gives it, without making the pictures: for a text that names them and is
/// only read. One whose file is not in the folder `from` keeps its name, as there.
pub(crate) fn named<'a>(document: &'a Document, from: &Path, kind: Kind) -> Cow<'a, Document> {
    renamed(document, |picture| {
        let file = if picture.is_drawing() { drawing_file(&picture.source) } else { picture.source.clone() };
        (kind.converts(picture) && from.join(file).is_file()).then(|| drawing_picture(&picture.source, extension(kind)))
    })
}

/// The document with the pictures whose PDF is missing named by their PostScript, when it is in the folder `from`: an
/// import names the PDF Typst needs, which nobody may have made, and LaTeX takes the PostScript.
pub(crate) fn by_postscript<'a>(document: &'a Document, from: &Path) -> Cow<'a, Document> {
    renamed(document, |picture| {
        let stem = picture.source.strip_suffix(".pdf")?;
        let own = [format!("{stem}.eps"), format!("{stem}.EPS")].into_iter().find(|name| from.join(name).is_file())?;
        (!from.join(&picture.source).exists()).then_some(own)
    })
}

/// A document whose pictures have the names `name` gives them; `None` for one that keeps its own.
fn renamed(document: &Document, name: impl Fn(&Picture) -> Option<String>) -> Cow<'_, Document> {
    let mut renamed = Cow::Borrowed(document);
    let mut names = Vec::new();
    for block in document.blocks() {
        let BlockKind::Figure(figure) = &block.kind else { continue };
        let mut changed = figure.clone();
        for picture in &mut changed.pictures {
            if let Some(name) = name(picture) {
                names.push((std::mem::replace(&mut picture.source, name.clone()), name));
            }
        }
        if changed != *figure {
            let set = Operation::SetKind { block: block.id, kind: BlockKind::Figure(changed) };
            // The block is in the document: setting its content cannot fail.
            let _ = renamed.to_mut().apply(set);
        }
    }
    known_as(&mut renamed, names);
    renamed
}

/// The ending of the name of a picture of a kind.
fn extension(kind: Kind) -> &'static str {
    match kind {
        Kind::Latex | Kind::Pandoc => "pdf",
        Kind::Word => "png",
    }
}

/// One drawing typeset and written as a picture of a kind.
fn picture_of(engine: &Engine, document: &Document, from: &Path, source: &str, kind: Kind) -> Result<Vec<u8>, String> {
    let file = drawing_file(source);
    let text = crate::files::own_text(from, &file).map_err(|error| decker_disk::why(&file, &error))?;
    let fonts = decker_layout::resolve(&document.layout, &document.meta.language).text.fonts;
    let done = typeset_drawing(engine, &text, Some(from), source, &fonts)?;
    match kind {
        Kind::Latex | Kind::Pandoc => picture_as_pdf(&done.compiled, document.meta.file.anonymous),
        Kind::Word => {
            let png = done.compiled.png(0, PIXELS_PER_POINT).ok_or("it could not be drawn")?;
            Ok(crate::painted::with_resolution(png, PIXELS_PER_POINT))
        }
    }
}

/// A picture file of the document's folder as a PDF of its size.
fn as_pdf(engine: &Engine, from: &Path, source: &str, anonymous: bool) -> Result<Vec<u8>, String> {
    let content = crate::files::own(from, source).map_err(|error| decker_disk::why(source, &error))?;
    picture_as_pdf(&typeset_picture(engine, &extension_of(source), content)?, anonymous)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use decker_slides::{new_drawing, Container, ElementAttrs, ElementKind, Rect, Shape, ShapeKind, Size};

    use super::*;

    /// A document folder with a figure showing a drawing of a rectangle and a figure
    /// whose drawing is lost, and the document; all is removed when the first value is
    /// dropped.
    fn folder() -> (tempfile::TempDir, PathBuf, Document) {
        let place = tempfile::tempdir().expect("a folder");
        let from = place.path().join("paper");
        let mut drawing = new_drawing(Size { width: 120.0, height: 60.0 });
        let slide = Container::Slide(drawing.slides()[0].id);
        let attrs = ElementAttrs { rect: Rect::new(10.0, 10.0, 100.0, 40.0), ..ElementAttrs::default() };
        let shape = ElementKind::Shape(Shape { kind: ShapeKind::Rectangle, ..Shape::default() });
        drawing.push_element(&slide, attrs, shape);
        std::fs::create_dir_all(from.join("figures/pump.drawing")).expect("made");
        let text = decker_slides::format::write(&drawing).expect("written");
        std::fs::write(from.join("figures/pump.drawing/presentation.toml"), text).expect("written");
        let markdown = "# Pumps\n\n![The pump.](figures/pump.drawing){#fig:pump}\n\n![Lost.](figures/lost.drawing)\n";
        let document = decker_doc::format::read(markdown, &BTreeSet::new()).expect("read");
        (place, from, document)
    }

    /// The codes of the diagnostics given.
    fn codes(diagnostics: &[Diagnostic]) -> Vec<&'static str> {
        diagnostics.iter().map(|said| said.code).collect()
    }

    #[test]
    fn latex_gets_each_drawing_as_a_pdf_beside_its_folder() {
        let (place, from, document) = folder();
        let to = place.path().join("latex");
        let (written, files) = crate::latex::export(&decker_doc::Printed::of(&document), &from, &to).expect("exported");
        assert!(written.tex.contains("figures/pump.drawing.pdf"), "{}", written.tex);
        assert!(files.contains(&"figures/pump.drawing.pdf".to_string()), "{files:?}");
        let pdf = std::fs::read(to.join("figures/pump.drawing.pdf")).expect("the picture is there");
        assert!(pdf.starts_with(b"%PDF"));
        // The drawing that is not there is said, at its figure.
        assert_eq!(codes(&written.diagnostics), ["latex.drawing", "latex.missing-file"]);
    }

    #[test]
    fn latex_gets_a_picture_it_does_not_read_as_a_pdf() {
        let (place, from, _) = folder();
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\"><path d=\"M0 0h9v9z\"/></svg>";
        std::fs::write(from.join("flux.svg"), svg).expect("written");
        let document = decker_doc::format::read("![Flux.](flux.svg)\n", &BTreeSet::new()).expect("read");
        let to = place.path().join("latex");
        let (written, files) = crate::latex::export(&decker_doc::Printed::of(&document), &from, &to).expect("exported");
        assert!(written.tex.contains("{flux.svg.pdf}"), "{}", written.tex);
        assert_eq!(files, ["main.tex", "flux.svg.pdf"]);
        assert!(std::fs::read(to.join("flux.svg.pdf")).expect("there").starts_with(b"%PDF"));
        assert!(written.diagnostics.is_empty(), "{:?}", written.diagnostics);
    }

    #[test]
    fn latex_gets_the_postscript_of_a_picture_whose_pdf_nobody_made() {
        let (place, from, _) = folder();
        std::fs::write(from.join("tank.eps"), "%!PS-Adobe-3.0 EPSF-3.0\n").expect("written");
        let document = decker_doc::format::read("![Tank.](tank.pdf)\n", &BTreeSet::new()).expect("read");
        let to = place.path().join("latex");
        let (written, files) = crate::latex::export(&decker_doc::Printed::of(&document), &from, &to).expect("exported");
        assert!(written.tex.contains("{tank.eps}"), "{}", written.tex);
        assert_eq!(files, ["main.tex", "tank.eps"]);
        assert!(crate::latex::source_to_show(&decker_doc::Printed::of(&document), &from).0.contains("{tank.eps}"));
        // Once the PDF is made, it is the picture.
        std::fs::write(from.join("tank.pdf"), "%PDF-1.7\n").expect("written");
        assert!(crate::latex::source_to_show(&decker_doc::Printed::of(&document), &from).0.contains("{tank.pdf}"));
    }

    #[test]
    fn latex_gets_the_pdf_of_a_drawing_in_its_own_words_or_says_why_not() {
        let (place, from, _) = folder();
        std::fs::create_dir(from.join("drawings")).expect("made");
        let source = "\\documentclass{article}\n\\begin{document}\nA line.\n\\end{document}\n";
        std::fs::write(from.join("drawings/drawing-1.tex"), source).expect("written");
        let document =
            decker_doc::format::read("![A line.](drawings/drawing-1.pdf)\n", &BTreeSet::new()).expect("read");
        let to = place.path().join("latex");
        let (written, files) = crate::latex::export(&decker_doc::Printed::of(&document), &from, &to).expect("exported");
        assert!(written.tex.contains("{drawings/drawing-1.pdf}"), "{}", written.tex);
        if to.join("drawings/drawing-1.pdf").exists() {
            assert!(files.contains(&"drawings/drawing-1.pdf".to_string()), "{files:?}");
            assert_eq!(codes(&written.diagnostics), Vec::<&str>::new());
        } else {
            assert_eq!(codes(&written.diagnostics), ["latex.drawing-source"], "said once");
        }
        // The document's own folder is as it was.
        assert!(!from.join("drawings/drawing-1.pdf").exists());
    }

    #[test]
    fn pandoc_gets_each_drawing_as_a_pdf() {
        let (place, from, document) = folder();
        let to = place.path().join("pandoc/paper.md");
        let (written, files) =
            crate::pandoc::export(&decker_doc::Printed::of(&document), &from, &to).expect("exported");
        assert!(written.markdown.contains("](figures/pump.drawing.pdf)"), "{}", written.markdown);
        assert!(files.contains(&"figures/pump.drawing.pdf".to_string()), "{files:?}");
        assert!(place.path().join("pandoc/figures/pump.drawing.pdf").exists());
    }

    #[test]
    fn word_gets_each_drawing_as_a_png() {
        let (place, from, document) = folder();
        let to = place.path().join("paper.docx");
        let said = crate::docx::export(&decker_doc::Printed::of(&document), &from, &to).expect("exported");
        let bytes = std::fs::read(&to).expect("the file is there");
        let holds = |name: &[u8]| bytes.windows(name.len()).any(|window| window == name);
        assert!(holds(b"word/media/image1.png"), "the drawing is a picture of the file");
        assert!(codes(&said).contains(&"word.drawing"), "the lost drawing is said: {said:?}");
    }

    #[test]
    fn a_typst_project_carries_the_svg_picture_of_each_drawing() {
        let (place, from, document) = folder();
        let to = place.path().join("typst");
        let files = decker_typeset::Files::folder(&from);
        let options = decker_typeset::Options::default();
        let (written, _) =
            crate::typst_project::export(&Engine::new(), &decker_doc::Printed::of(&document), &files, &options, &to)
                .expect("exported");
        assert!(written.contains(&"figures/pump.drawing.svg".to_string()), "{written:?}");
        assert!(to.join("figures/pump.drawing.svg").exists());
    }
}
