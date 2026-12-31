//! The captions and the credits of the pictures, for the formats of other programs.
//!
//! What a page shows is written as text: the credit under a picture, the list of all of them. What it
//! does not show goes where the format describes a picture, when it has such a place.

use decker_doc::{picture_credits, CreditPlace, Metadata, Picture};
use decker_layout::ResolvedLayout;
use decker_text::Text;

/// The credit printed beside a picture of a document, a link when it has an address; `None` for one that is not
/// printed.
pub(crate) fn shown(meta: &Metadata, picture: &Picture) -> Option<Text> {
    let credit = meta.credit(&picture.source).filter(|_| picture.credit != CreditPlace::Hidden)?;
    Some(credit.text())
}

/// The lines of the list of the credits of a document.
pub(crate) fn listed(document: &decker_doc::Document, layout: &ResolvedLayout) -> Vec<Text> {
    let numbers = decker_doc::numbers(document, layout);
    picture_credits(document, &numbers).iter().map(decker_doc::Credited::text).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use decker_doc::{BlockKind, Document, Listing};
    use decker_slides::{Container, Element, ElementAttrs, ElementKind, PictureBox, Presentation, Rect, SlideAttrs};

    use super::*;

    /// A picture that every format takes.
    const DOT: &[u8] = include_bytes!("../../decker-typeset/tests/samples/talk/tank.png");

    /// Two pictures with a credit, the first one shown under its figure, and the list of them.
    const TANKS: &str = "+++\n[[authors]]\nname = \"Ana Le Gall\"\n\n[[pictures]]\nfile = \"tank.png\"\n\
        caption = \"The tank.\"\ncredit = \"A. Le Gall\"\nlicense = \"CC BY 4.0\"\nlink = \"https://example.org/a\"\n\n\
        [[pictures]]\nfile = \"wave.png\"\ncredit = \"Ben Ito\"\n+++\n\n\
        ![The tank.](tank.png){credit=\"under\"}\n\n![A wave.](wave.png)\n\n::: {.credits}\n:::\n";

    /// A folder with the two pictures, and the document.
    fn tanks() -> (tempfile::TempDir, Document) {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join("tank.png"), DOT).expect("written");
        // Another picture: a Word file has the same one once.
        std::fs::write(folder.path().join("wave.png"), [DOT, b"."].concat()).expect("written");
        (folder, decker_doc::format::read(TANKS, &BTreeSet::new()).expect("a document"))
    }

    #[test]
    fn latex_and_pandoc_have_the_credits_as_text() {
        let (_folder, mut document) = tanks();
        let tex = crate::latex::write(&decker_doc::Printed::of(&document)).tex;
        let line = "\\par{\\footnotesize \\href{https://example.org/a}{A. Le Gall, CC BY 4.0}\\par}";
        assert_eq!(tex.matches(line).count(), 1, "{tex}");
        assert!(tex.contains("\\section*{Picture Credits}"), "{tex}");
        assert!(tex.contains("Figure 2. Ben Ito\\par"), "{tex}");
        let markdown = crate::pandoc::write(&decker_doc::Printed::of(&document)).markdown;
        assert!(
            markdown.contains("![The tank. ([A. Le Gall, CC BY 4.0](https://example.org/a))](tank.png)"),
            "{markdown}"
        );
        assert!(markdown.contains("Figure 2.\nBen Ito"), "{markdown}");
        // The name of an author who is hidden is not told by the credit of a picture.
        document.meta.hide_authors = true;
        for written in [
            crate::latex::write(&decker_doc::Printed::of(&document)).tex,
            crate::pandoc::write(&decker_doc::Printed::of(&document)).markdown,
        ] {
            assert!(!written.contains("Le Gall") && written.contains("Ben Ito"), "{written}");
        }
    }

    #[test]
    fn a_word_file_gives_the_credits_back() {
        let (folder, document) = tanks();
        let written = crate::docx::write(&decker_doc::Printed::of(&document), folder.path()).expect("a Word file");
        let back = crate::from_docx::read(&written.bytes).expect("read").document;
        assert_eq!(back.meta.pictures[0], document.meta.pictures[0]);
        let kinds: Vec<&BlockKind> = back.blocks().iter().map(|block| &block.kind).collect();
        let [BlockKind::Figure(tank), BlockKind::Figure(wave), BlockKind::Listing(Listing::Credits)] = kinds[..] else {
            panic!("{kinds:?}")
        };
        assert_eq!((tank.pictures[0].credit, wave.pictures[0].credit), (CreditPlace::Under, CreditPlace::Hidden));
        assert_eq!(tank.caption.to_plain(), "The tank.");
    }

    #[test]
    fn in_word_the_credit_is_on_the_right_as_on_the_pages() {
        let (folder, document) = tanks();
        let written = crate::docx::write(&decker_doc::Printed::of(&document), folder.path()).expect("a Word file");
        let mut file = zip::ZipArchive::new(std::io::Cursor::new(&written.bytes)).expect("a zip");
        let mut styles = String::new();
        let mut part = file.by_name("word/styles.xml").expect("the styles");
        std::io::Read::read_to_string(&mut part, &mut styles).expect("text");
        let style = styles.split("<w:style ").find(|one| one.contains("w:styleId=\"PictureCredit\"")).expect("it");
        assert!(style.contains("<w:jc w:val=\"right\"/>"), "{style}");
    }

    #[test]
    fn a_typst_source_gives_them_back() {
        let (_folder, document) = tanks();
        let source = decker_typeset::write_readable(&document, &decker_typeset::Options::default());
        let back = crate::from_typst::read(&source, "main.typ").document;
        assert_eq!(back.meta.pictures[0].credit, document.meta.pictures[0].credit);
        assert!(back.blocks().iter().any(|block| block.kind == BlockKind::Listing(Listing::Credits)));
    }

    /// The texts of the slides of a PowerPoint file read back, and its pictures.
    fn read_back(presentation: &Presentation, folder: &Path) -> (Vec<String>, Vec<Picture>) {
        /// Adds those of some elements.
        fn gather(elements: &[Element], texts: &mut Vec<String>, pictures: &mut Vec<Picture>) {
            for element in elements {
                match &element.kind {
                    ElementKind::Text(text) => texts.push(text.body.to_plain()),
                    ElementKind::Picture(picture) => pictures.push(picture.picture.clone()),
                    kind => gather(kind.children(), texts, pictures),
                }
            }
        }
        let written = crate::pptx::write(&presentation.every_slide(), folder).expect("a PowerPoint file");
        let back = crate::from_pptx::read(&written.bytes).expect("read").presentation;
        assert_eq!(back.meta.pictures.first().map(|info| info.caption.to_plain()), Some("The tank.".into()));
        let (mut texts, mut pictures) = (Vec::new(), Vec::new());
        back.slides().iter().for_each(|slide| gather(&slide.elements, &mut texts, &mut pictures));
        (texts, pictures)
    }

    #[test]
    fn a_slide_has_them_as_texts_in_powerpoint() {
        let (folder, document) = tanks();
        let mut presentation = Presentation::new();
        presentation.meta.pictures = document.meta.pictures.clone();
        let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
        let attrs = |x| ElementAttrs { rect: Rect::new(x, 100.0, 300.0, 200.0), ..ElementAttrs::default() };
        let picture = |credit, caption: &str| {
            let picture =
                Picture { source: "tank.png".into(), caption: Text::plain(caption), credit, ..Picture::default() };
            ElementKind::Picture(PictureBox { picture, ..PictureBox::default() })
        };
        for (rank, (credit, caption)) in
            [(CreditPlace::Under, "A tank"), (CreditPlace::Corner, ""), (CreditPlace::Hidden, "")]
                .into_iter()
                .enumerate()
        {
            presentation.push_element(&slide, attrs(rank as f64 * 310.0), picture(credit, caption));
        }
        let list = ElementKind::Credits(decker_slides::Credits::default());
        presentation.push_element(&slide, attrs(500.0), list);
        let (texts, pictures) = read_back(&presentation, folder.path());
        let line = "A. Le Gall, CC BY 4.0";
        let list = "Slide 1. A. Le Gall, CC BY 4.0, example.org/a";
        assert_eq!(texts, [line, "A tank", list, line]);
        // The one that no slide prints is told in the description.
        let described: Vec<&str> = pictures.iter().map(|picture| picture.alt.as_str()).collect();
        assert_eq!(described, ["The tank.", "The tank.", "The tank. (A. Le Gall, CC BY 4.0)"]);
    }
}
