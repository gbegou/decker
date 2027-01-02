//! Drawings in a document: a figure whose picture is a one-slide presentation.
//!
//! A drawing is kept in its own folder of the document (`figures/pump.drawing/`, with
//! its `presentation.toml`; see `decker_doc::Picture::is_drawing`). To put it on the
//! pages, it is typeset as the presentation it is ([`crate::slides::typeset`]), in the
//! fonts of the document's text, and its one page is given to the document as an SVG
//! picture with the name `figures/pump.drawing.svg` ([`decker_doc::drawing_picture`]),
//! found among the files of the document while it is typeset ([`Files`]). An SVG
//! picture stays vector: lines and letters are drawn, not painted in pixels, on the
//! screen and in the PDF.
//!
//! A drawing is typeset again only when its file changes, or a picture in it: what was made is
//! kept by the [`Engine`], under a fingerprint of the file, its folder and the fonts.
//!
//! What goes wrong is said of the figure: a drawing that cannot be read sets its figure
//! aside (a box with the reason, as any block Typst refuses); an element of the drawing
//! Typst refuses is a warning placed at the figure, and the rest of the drawing is drawn.

use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use decker_doc::{drawing_file, drawing_picture, BlockId, BlockKind, Diagnostic, Document, Place};
use typst::foundations::Bytes;

use crate::engine::{Compiled, Engine};
use crate::files::Files;
use crate::files_read::{date_of, FilesRead};
use crate::slides;

/// How many drawings the engine keeps typeset. More are forgotten all at once: a
/// document seldom has this many, and typesetting one again is quick.
const KEPT: usize = 64;

/// A drawing typeset on its own.
#[derive(Debug, Clone)]
pub struct DrawingTypeset {
    /// Its one page.
    pub compiled: Compiled,
    /// What Typst refused in it, one sentence each: those elements are drawn as boxes
    /// that say so.
    pub problems: Vec<String>,
}

/// A drawing as the engine keeps it: the picture made, and what went wrong.
#[derive(Debug, Clone)]
pub(crate) struct Kept {
    /// The picture, as SVG.
    svg: Bytes,
    /// What Typst refused in it.
    problems: Vec<String>,
    /// The files it was made with (its pictures), each with the date it had.
    read: Vec<(PathBuf, Option<SystemTime>)>,
}

/// The drawings the engine keeps typeset, by fingerprint.
pub(crate) type KeptDrawings = HashMap<u64, Kept>;

/// Typesets a drawing on its own: its file is read among `files`, the files it names
/// (its pictures) in its own folder, `folder/source` when `folder` is given. `fonts`
/// are those of the text of the document, tried in order; empty for decker's own.
///
/// # Errors
///
/// A sentence saying why the drawing cannot be shown: its file is missing or cannot
/// be read, or Typst refuses it as a whole.
pub fn typeset_drawing(
    engine: &Engine,
    text: &str,
    folder: Option<&Path>,
    source: &str,
    fonts: &[String],
) -> Result<DrawingTypeset, String> {
    typeset_with(engine, text, folder.map_or_else(Files::none, |folder| Files::folder(&folder.join(source))), fonts)
}

/// Typesets a drawing, whose own files are given.
fn typeset_with(engine: &Engine, text: &str, own: Files, fonts: &[String]) -> Result<DrawingTypeset, String> {
    let presentation = decker_slides::format::read(text, &BTreeSet::new()).map_err(|error| error.to_string())?;
    let options = slides::Options { fonts: crate::fonts::with_as_wide(fonts), ..slides::Options::default() };
    let done = slides::typeset(engine, &presentation, &own, &options).map_err(|error| error.to_string())?;
    if done.compiled.page_count() == 0 {
        return Err(String::from("the drawing has no slide"));
    }
    let said = presentation.put_right.iter().cloned().chain(done.diagnostics(&presentation));
    let problems = said.map(|said| said.message).collect();
    Ok(DrawingTypeset { compiled: done.compiled, problems })
}

/// Typesets the drawings of a document, before the document itself, and gives each to
/// `files` as an SVG picture. A drawing that cannot be shown sets its figure aside in
/// `failed`; what Typst refused inside a drawing comes back as warnings at the figure.
pub(crate) fn prepare(
    engine: &Engine,
    document: &Document,
    files: &Files,
    fonts: &[String],
    failed: &mut std::collections::BTreeMap<BlockId, String>,
) -> Vec<Diagnostic> {
    let mut said = Vec::new();
    for block in document.blocks() {
        let BlockKind::Figure(figure) = &block.kind else { continue };
        for picture in figure.pictures.iter().filter(|picture| picture.is_drawing()) {
            match drawn(engine, files, &picture.source, fonts) {
                Ok(kept) => {
                    files.put(&drawing_picture(&picture.source, "svg"), kept.svg);
                    for problem in kept.problems {
                        let message = format!("In the drawing {}: {problem}", picture.source);
                        said.push(Diagnostic::warning("typeset.drawing", Place::Block(block.id), message));
                    }
                }
                Err(why) => {
                    failed.entry(block.id).or_insert_with(|| format!("the drawing {}: {why}", picture.source));
                }
            }
        }
    }
    said
}

/// A drawing as the engine keeps it, typeset now if its file changed since.
fn drawn(engine: &Engine, files: &Files, source: &str, fonts: &[String]) -> Result<Kept, String> {
    let file = drawing_file(source);
    let bytes = files.read(Path::new(&file)).ok_or_else(|| format!("{file} is not in the document folder"))?;
    let text = std::str::from_utf8(&bytes).map_err(|_| format!("{file} is not text"))?;
    let folder: Option<PathBuf> = files.folder_path().map(Path::to_path_buf);
    let mut hasher = DefaultHasher::new();
    (text, &folder, source, fonts).hash(&mut hasher);
    let print = hasher.finish();
    let is_as_read = |kept: &Kept| kept.read.iter().all(|(file, date)| date_of(file) == *date);
    if let Some(kept) = engine.kept_drawing(print).filter(is_as_read) {
        files.note_read(&kept.read);
        return Ok(kept);
    }
    let own = folder.map_or_else(Files::none, |folder| Files::folder(&folder.join(source))).waiting_as(files);
    let read = Arc::new(FilesRead::default());
    let done = typeset_with(engine, text, own.noted_in(Arc::clone(&read)), fonts);
    // Also of one that Typst refuses: a picture that comes may put it right.
    let read = read.all();
    files.note_read(&read);
    let done = done?;
    let svg = done.compiled.svg(0).ok_or("the drawing has no slide")?;
    let kept = Kept { svg: Bytes::new(svg.into_bytes()), problems: done.problems, read };
    if !files.has_stand_ins() {
        engine.keep_drawing(print, kept.clone(), KEPT);
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{typeset, Options};
    use decker_doc::{Figure, Picture};

    use decker_slides::{
        new_drawing, Container, ElementAttrs, ElementKind, Formula, Rect, Shape, ShapeKind, Size, TextBody, TextBox,
    };

    /// A drawing of one rectangle and one text box, with a formula Typst refuses when
    /// `wrong`, as its file.
    fn drawing(wrong: bool) -> String {
        let mut drawing = new_drawing(Size { width: 200.0, height: 100.0 });
        let slide = Container::Slide(drawing.slides()[0].id);
        let at = |x, y| ElementAttrs { rect: Rect::new(x, y, 80.0, 40.0), ..ElementAttrs::default() };
        let shape = ElementKind::Shape(Shape { kind: ShapeKind::Rectangle, ..Shape::default() });
        drawing.push_element(&slide, at(10.0, 10.0), shape);
        let text = ElementKind::Text(TextBox { body: TextBody::plain(&["Pump"]), ..TextBox::default() });
        drawing.push_element(&slide, at(100.0, 10.0), text);
        if wrong {
            let formula = ElementKind::Formula(Formula { source: "speed = 1".into(), ..Formula::default() });
            drawing.push_element(&slide, at(10.0, 55.0), formula);
        }
        decker_slides::format::write(&drawing).unwrap_or_default()
    }

    /// A document of one figure showing a drawing.
    fn document(source: &str) -> (Document, BlockId) {
        let mut document = Document::new();
        let picture = Picture { source: source.into(), ..Picture::default() };
        let id = document.push(BlockKind::Figure(Figure { pictures: vec![picture], ..Figure::default() }));
        (document, id)
    }

    #[test]
    fn a_drawing_is_put_on_the_page_as_a_vector_picture() {
        let (document, _) = document("figures/pump.drawing");
        let files = Files::none().with("figures/pump.drawing/presentation.toml", drawing(false).into_bytes());
        let engine = Engine::new();
        let done = typeset(&engine, &document, &files, &Options::default()).expect("typeset");
        assert!(done.failed.is_empty(), "{:?}", done.failed);
        assert!(done.drawings.is_empty());
        assert!(done.written.source.contains("figures/pump.drawing.svg"), "{}", done.written.source);
        // The picture made of the drawing is among the files the document used: an
        // export as a Typst project copies it.
        let used: Vec<String> = files.used().into_iter().map(|(name, _)| name).collect();
        assert!(used.contains(&"figures/pump.drawing.svg".to_string()), "{used:?}");
        let svg = files.used().into_iter().find(|(name, _)| name.ends_with(".svg")).map(|(_, svg)| svg);
        let svg = String::from_utf8(svg.unwrap_or_default()).unwrap_or_default();
        assert!(svg.contains("<path") && svg.contains("200pt"), "{svg}");
        // Kept: the second run finds it typeset.
        let again = typeset(&engine, &document, &files, &Options::default()).expect("typeset");
        assert!(again.failed.is_empty());
    }

    #[test]
    fn a_drawing_is_drawn_whatever_the_editions_of_its_slide() {
        let text = decker_slides::format::write(&new_drawing(Size { width: 200.0, height: 100.0 })).unwrap_or_default();
        let text = text.replace("[[slides]]", "[[slides]]\nonly = [\"draft\"]");
        assert!(text.contains("draft"), "{text}");
        let done = typeset_drawing(&Engine::new(), &text, None, "figures/pump.drawing", &[]).expect("drawn");
        assert_eq!(done.compiled.page_count(), 1);
    }

    #[test]
    fn a_missing_drawing_sets_its_figure_aside_and_says_why() {
        let (document, id) = document("figures/lost.drawing");
        let done = typeset(&Engine::new(), &document, &Files::none(), &Options::default()).expect("typeset");
        assert!(done.failed[&id].contains("figures/lost.drawing/presentation.toml"), "{}", done.failed[&id]);
    }

    #[test]
    fn what_typst_refuses_in_a_drawing_is_a_warning_at_its_figure() {
        let wrong = drawing(true);
        let (document, id) = document("figures/pump.drawing");
        let files = Files::none().with("figures/pump.drawing/presentation.toml", wrong.into_bytes());
        let done = typeset(&Engine::new(), &document, &files, &Options::default()).expect("typeset");
        assert!(done.failed.is_empty());
        assert_eq!(done.drawings.len(), 1);
        assert_eq!(done.drawings[0].place, Place::Block(id));
        assert!(done.drawings[0].message.contains("unknown variable: speed"), "{}", done.drawings[0].message);
    }

    #[test]
    fn a_drawing_is_typeset_in_the_fonts_of_the_document() {
        let fonts = vec![String::from("DejaVu Sans Mono")];
        let done = typeset_drawing(&Engine::new(), &drawing(false), None, "pump.drawing", &fonts).expect("typeset");
        assert!(done.compiled.source().contains("fonts: (\"DejaVu Sans Mono\",)"), "{}", done.compiled.source());
    }
}
