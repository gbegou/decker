//! The layout of a file: a LaTeX document, class or preamble, a Typst
//! template, a Word document or template.

use std::path::Path;

use deck_core::paper::Layout;

/// The layout `path` gives, by its extension (`.typ`: a Typst template;
/// `.docx`, `.dotx`: a Word document or template; anything else read as
/// LaTeX), named after the file, and notes on what was not read.
pub fn layout_from_file(path: &Path) -> Result<(Layout, Vec<String>), String> {
    let extension = path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).unwrap_or_default();
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let read = || std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()));
    let (mut layout, notes) = match extension.as_str() {
        "docx" | "dotx" | "docm" | "dotm" => {
            let import = crate::paper_from_docx::read_docx(path)?;
            (Layout { name: stem.clone(), ..import.paper.layout }, vec![])
        }
        "typ" => {
            #[cfg(feature = "typst")]
            {
                deck_typst::paper::layout::from_template(&read()?)
            }
            #[cfg(not(feature = "typst"))]
            return Err("reading a Typst template needs a build with the typst feature".into());
        }
        _ => crate::latex_layout::from_latex(&read()?).map_err(|e| format!("{}: {e}", path.display()))?,
    };
    if layout.name.trim().is_empty() {
        layout.name = stem;
    }
    Ok((layout, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Word document's page, fonts and options come back as a layout,
    /// named after the file; so do those of a Word template.
    #[test]
    fn a_word_template_gives_its_layout() {
        let dir = std::env::temp_dir().join(format!("decker-layout-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut paper = deck_core::paper::Paper::default();
        paper.layout.width = 612.0;
        paper.layout.height = 792.0;
        paper.layout.size = 12.0;
        paper.layout.two_sided = true;
        paper.layout.footnote_numbering = "*".into();
        for name in ["house.docx", "house.dotx"] {
            let file = dir.join(name);
            crate::paper_docx::export_docx(&paper, &dir, &file).unwrap();
            let (layout, _) = layout_from_file(&file).unwrap();
            assert_eq!(layout.name, "house");
            assert_eq!((layout.width, layout.height, layout.size), (612.0, 792.0, 12.0));
            assert!(layout.two_sided);
            assert_eq!(layout.footnote_numbering, "*");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
