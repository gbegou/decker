//! A document as a Typst project: a folder that Typst alone can typeset.
//!
//! decker typesets a document by writing it as Typst source and giving that to Typst
//! (see `decker-typeset`). The export writes the same source in a folder, with
//! everything it reads beside it:
//!
//! ```text
//! exported/
//!   main.typ         the document
//!   decker.typ       decker's template: the functions main.typ calls
//!   notations.typ    the notations, when the document has some
//!   references.bib   the bibliography, and every picture, at the paths the
//!   figures/…        document names them by
//! ```
//!
//! `typst compile main.typ` then gives the same pages as decker. From there the person
//! owns the source: this is the way out of decker, kept open on purpose.

use std::path::{Component, Path};

use decker_doc::Document;
use decker_science::notations::NOTATIONS_MODULE;
use decker_typeset::{template, typeset, Engine, Files, Options, MAIN_FILE, TEMPLATE_FILE};

use crate::ConvertError;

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
    let done = typeset(engine, document, files, options)?;
    let mut written = vec![(MAIN_FILE.to_string(), done.written.source.into_bytes())];
    written.push((TEMPLATE_FILE.to_string(), template().as_bytes().to_vec()));
    // The notations are left out when Typst could not read them: the source then does
    // not import them.
    if let (Some(notations), None) = (&options.notations, &done.notations_problem) {
        written.push((NOTATIONS_MODULE.to_string(), notations.clone().into_bytes()));
    }
    written.extend(files.used());
    for (name, content) in &written {
        write(to, name, content)?;
    }
    Ok(written.into_iter().map(|(name, _)| name).collect())
}

/// Writes one file of the export, making the folders it is in.
fn write(to: &Path, name: &str, content: &[u8]) -> Result<(), ConvertError> {
    // A name with `..` would write outside the folder the person chose.
    if !Path::new(name).components().all(|part| matches!(part, Component::Normal(_))) {
        return Err(ConvertError::Outside(name.to_string()));
    }
    let path = to.join(name);
    let io = |source| ConvertError::Io { path: path.display().to_string(), source };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io)?;
    }
    std::fs::write(&path, content).map_err(io)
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
}
