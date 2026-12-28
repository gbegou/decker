//! Sections of pages and their running heads and feet.
//!
//! Word keeps the page setup in the properties of a *section* (`<w:sectPr>`): the size
//! and orientation of the sheet, the margins, the columns, the numbering of lines, the
//! head and foot. The last section's properties close the body; each earlier one ends with
//! a paragraph that holds its properties. A section says how it starts: on a new page, or
//! continuous (on the page the one before ends on, which is how a block across two
//! columns is set).
//!
//! The running head and foot are parts of their own (`word/header1.xml`,
//! `word/footer1.xml`), each one paragraph with a centered and a right tab stop: the left,
//! center and right places of the layout are set apart by tabs. Their fields (the page,
//! the number of pages, the current section) are Word fields. Printed on both sides, the pages
//! on the left have parts of their own (`word/header2.xml`), with left and right changed over.

use decker_layout::{HeadPiece, ResolvedHeads};

use super::markup::{plain_run, style, twips, HEAD, NAMESPACES};
use super::Writer;

/// The shape of the pages of a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Shape {
    /// The sheet is turned sideways.
    pub landscape: bool,
    /// The number of columns.
    pub columns: usize,
}

/// Where a section of pages starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Start {
    /// On the page the one before ends on.
    Here,
    /// On the next page.
    Page,
    /// On the next page on the right: Word leaves a blank page before it when it must.
    Right,
}

/// How the pages of a section are numbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PageNumbers {
    /// In figures, from the number of the page before.
    GoOn,
    /// i, ii, iii: before the first numbered section, when the layout asks for it.
    Front,
    /// In figures, from 1: the first section after these.
    StartAgain,
}

impl Writer<'_> {
    /// Whether chapters start on a page on the right: in a document printed on both sides.
    pub(super) fn chapters_on_the_right(&self) -> bool {
        self.layout.headings.chapters && self.layout.page.two_sided
    }

    /// Whether pages have a running head: those on the left may have one alone.
    pub(super) fn has_header(&self) -> bool {
        !self.layout.header.is_empty() || self.layout.page.two_sided && !self.layout.left_header.is_empty()
    }

    /// Whether each chapter is a section of pages: to start on a page on the right, or to have no
    /// running head on its first page. Word can ask for either in no other way.
    pub(super) fn chapters_are_sections(&self) -> bool {
        self.layout.headings.chapters && (self.layout.page.two_sided || self.has_header())
    }

    /// The heads and the feet of a section: for every page or, printed on both sides, one for the
    /// pages on the right and one for those on the left.
    fn references(&self, opens: bool) -> String {
        let mut out = String::new();
        let mut refer = |tag: &str, kind: &str, id: &str| {
            out.push_str(&format!("<w:{tag}Reference w:type=\"{kind}\" r:id=\"{id}\"/>"));
        };
        let both = self.layout.page.two_sided;
        let header = self.has_header();
        if header {
            refer("header", "default", "rIdHeader");
            if both {
                refer("header", "even", "rIdHeaderEven");
            }
        }
        if !self.layout.footer.is_empty() {
            refer("footer", "default", "rIdFooter");
            if both {
                refer("footer", "even", "rIdFooterEven");
            }
            if opens && header {
                // The first page has the foot but not the head.
                refer("footer", "first", "rIdFooter");
            }
        }
        out
    }

    /// The properties of a section of pages of a shape, in the order of Word's schema.
    /// `start` is where it starts. `opens`: it opens the document or a chapter, whose first
    /// page has no running head. `pages` says how its pages are numbered.
    pub(super) fn section(&self, shape: Shape, start: Start, opens: bool, pages: PageNumbers) -> String {
        let page = &self.layout.page;
        let mut out = String::from("<w:sectPr>");
        let header = self.has_header();
        out.push_str(&self.references(opens));
        out.push_str(&self.note_numbering());
        match start {
            Start::Here => out.push_str("<w:type w:val=\"continuous\"/>"),
            Start::Page => {}
            Start::Right => out.push_str("<w:type w:val=\"oddPage\"/>"),
        }
        let (width, height) = if shape.landscape { (page.height, page.width) } else { (page.width, page.height) };
        let orient = if shape.landscape { " w:orient=\"landscape\"" } else { "" };
        out.push_str(&format!("<w:pgSz w:w=\"{}\" w:h=\"{}\"{orient}/>", twips(width), twips(height)));
        // Turned sideways, the margins turn with the sheet.
        let (top, right, bottom, left) = if shape.landscape {
            (page.left, page.top, page.right, page.bottom)
        } else {
            (page.top, page.right, page.bottom, page.left)
        };
        // The head and the foot sit at about a third of their margin from the text.
        let size = self.layout.text.size;
        let (head, foot) = ((0.7 * top - 1.2 * size).max(10.0), (0.7 * bottom - 1.2 * size).max(10.0));
        out.push_str(&format!(
            "<w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" \
             w:header=\"{}\" w:footer=\"{}\" w:gutter=\"0\"/>",
            twips(top),
            twips(right),
            twips(bottom),
            twips(left),
            twips(head),
            twips(foot)
        ));
        if self.layout.text.line_numbers {
            out.push_str("<w:lnNumType w:countBy=\"1\" w:restart=\"continuous\"/>");
        }
        out.push_str(match pages {
            PageNumbers::GoOn => "",
            PageNumbers::Front => "<w:pgNumType w:fmt=\"lowerRoman\"/>",
            PageNumbers::StartAgain => "<w:pgNumType w:start=\"1\"/>",
        });
        if shape.columns > 1 {
            out.push_str(&format!("<w:cols w:num=\"{}\" w:space=\"{}\"/>", shape.columns, twips(page.gutter)));
        } else {
            out.push_str("<w:cols w:space=\"708\"/>");
        }
        if self.layout.notes.endnotes && !self.notes_due {
            // They wait for the end of the section that prints them all.
            out.push_str("<w:noEndnote/>");
        }
        if opens && header {
            out.push_str("<w:titlePg/>");
        }
        out.push_str("</w:sectPr>");
        out
    }

    /// How the notes of a section are numbered, when not in figures: Word reads it from
    /// the settings, LibreOffice from each section.
    fn note_numbering(&self) -> String {
        match note_format(self.layout.notes.numeral) {
            Some(format) if self.layout.notes.endnotes => {
                format!("<w:endnotePr><w:numFmt w:val=\"{format}\"/></w:endnotePr>")
            }
            Some(format) => format!("<w:footnotePr><w:numFmt w:val=\"{format}\"/></w:footnotePr>"),
            None => String::new(),
        }
    }

    /// The part of a running head (`hdr`) or foot (`ftr`).
    pub(super) fn running(&mut self, tag: &str, heads: &ResolvedHeads) -> String {
        let left = self.pieces(&heads.left);
        let center = self.pieces(&heads.center);
        let right = self.pieces(&heads.right);
        let tab = "<w:r><w:tab/></w:r>";
        let name = if tag == "hdr" { "Header" } else { "Footer" };
        let content = format!("<w:p><w:pPr>{}</w:pPr>{left}{tab}{center}{tab}{right}</w:p>", style(name));
        format!("{HEAD}<w:{tag} {NAMESPACES}>{content}</w:{tag}>")
    }

    /// The pieces of one place of a running head, as runs.
    fn pieces(&mut self, pieces: &[HeadPiece]) -> String {
        let mut out = String::new();
        for piece in pieces {
            let written = match piece {
                HeadPiece::Words(words) => plain_run("", words),
                HeadPiece::Title => plain_run("", &crate::words::words(&self.document.meta.title)),
                HeadPiece::Authors => {
                    let names: Vec<&str> =
                        self.document.meta.authors.iter().map(|author| author.name.as_str()).collect();
                    plain_run("", &names.join(", "))
                }
                HeadPiece::Date => plain_run("", &self.document.meta.date),
                HeadPiece::Heading { level, numbered } => {
                    let title = self.field(&format!("STYLEREF \"heading {level}\""), "");
                    // `\n` asks for the number of the heading, with its word ("Chapter 2").
                    let number = numbered.then(|| self.field(&format!("STYLEREF \"heading {level}\" \\n"), ""));
                    number.map_or(title.clone(), |number| number + &plain_run("", ". ") + &title)
                }
                HeadPiece::Page => self.field("PAGE", &plain_run("", "1")),
                HeadPiece::Pages => self.field("NUMPAGES", &plain_run("", "1")),
            };
            out.push_str(&written);
        }
        out
    }
}

/// Word's name for a numeral of notes; `None` for figures, Word's default.
pub(super) fn note_format(numeral: decker_layout::Numeral) -> Option<&'static str> {
    use decker_layout::Numeral;
    match numeral {
        Numeral::Arabic => None,
        Numeral::Symbol => Some("chicago"),
        Numeral::LowerLetter => Some("lowerLetter"),
        Numeral::UpperLetter => Some("upperLetter"),
        Numeral::LowerRoman => Some("lowerRoman"),
        Numeral::UpperRoman => Some("upperRoman"),
    }
}
