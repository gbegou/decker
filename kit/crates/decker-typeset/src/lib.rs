//! Typesetting with Typst: from a document or a presentation to pages.
//!
//! The crate builds Typst source as a tree ([`source`], no string pasting), compiles it
//! ([`Engine`]), and returns pages, the place of every block and caret position on them,
//! and PDF. It is the only crate that uses Typst's internals.
//!
//! The path of a document, module by module:
//!
//! 1. `write`: the document as Typst source, which says what it holds;
//! 2. `template/decker.typ`: how it looks, in Typst;
//! 3. `engine`: the compiler, in a closed world;
//! 4. `typeset`: a block Typst refuses is set aside and the rest is typeset;
//! 5. `geometry`: where every character is on the pages;
//! 6. `output`: pages as pictures, the document as PDF.
//!
//! While a person types, `echo` shows each key on the pages before all this is done again, and
//! `parts` typesets a long document chapter by chapter.
//!
//! A presentation goes the same way, through the module [`slides`]: its own writer and
//! template (`template/slides.typ`), the same engine, setting aside and output.
//!
//! A drawing in a document (a figure whose picture is a presentation of one slide) is
//! typeset as a presentation and put on the page as an SVG picture (`drawing.rs`).

mod alike;
mod blame;
mod borrowed;
mod bundled;
mod compile;
mod computer_fonts;
mod damaged;
mod drawing;
mod echo;
mod engine;
mod exported;
mod files;
mod files_read;
mod fonts;
mod formatted;
mod formulas;
mod geometry;
mod included;
mod leadings;
mod line_numbers;
mod memory;
mod mend;
mod notations;
mod output;
mod own_code;
mod packages;
mod parts;
pub mod pdf_pages;
mod picture;
mod pictures_clean;
mod printed;
mod quotes;
mod rehearsal;
mod said;
pub use said::says_missing_value;
pub mod slides;
pub mod small;
pub mod source;
mod spoken;
mod svg_letters;
mod symbol_links;
mod timing;
mod too_wide;
mod typeset;
mod works;
mod write;

pub use borrowed::LettersApart;
pub use bundled::{added_families, font_files, is_arabic, ARABIC_FONT, ARABIC_REGULAR, SLIDE_FONT};
pub use computer_fonts::{computer_math_font, computer_math_fonts, ComputerFont};
pub use drawing::{typeset_drawing, DrawingTypeset};
pub use echo::{Echo, EchoPage, Ground, PagePiece, PageStrip};
pub use engine::{
    slides_template, template, CompileError, Compiled, Diagnostic, Engine, FileProblem, MAIN_FILE, TEMPLATE_FILE,
};
pub use exported::{slides_for_export, slides_source_to_show, source_to_show, typeset_for_export, Exported};
pub use files::{Files, FONTS_FOLDER};
pub use files_read::FilesRead;
pub use fonts::{
    as_wide, bundled_as_wide, families_for_formulas, families_for_text, missing_document_fonts, missing_fonts,
    missing_presentation_fonts, stand_in, MathFonts, MissingFont,
};
pub use formatted::{citation_brackets, cites_by_author, formatted};
pub use formulas::draw_formulas;
pub use geometry::{BlockGeometry, Caret, CellPlace, Geometry, Spot, TextGeometry};
pub use leadings::Leadings;
pub use memory::InUse;
pub use mend::{readable_bib, Mended};
pub use notations::{readable_notations, BrokenNotation};
pub use output::{Moment, PdfError, PdfRequest};
#[doc(hidden)]
pub use own_code::surely_ends;
pub use packages::bundled as bundled_packages;
pub use picture::typeset_picture;
pub use pictures_clean::clean_photograph;
pub use quotes::{printed_quotes, with_printed_quotes, with_typed_quotes};
pub use rehearsal::{left_out, Elsewhere, Patience, Rehearsal, Rehearsed};
pub use spoken::say_formula;
pub use symbol_links::SymbolLinks;
pub use timing::{timings, typst_version, Timings};
pub use too_wide::too_wide;
pub use typeset::{typeset, typeset_after, typeset_showing, Typeset};
pub use works::{works, Citing, Printed, PrintedAs, PrintedWork, Works, WorksStyle};
pub use write::{
    decimal_commas, formula_as_typed, formula_problem, hint_for_name, is_long, only_sets, raw_as_typed, write,
    write_readable, write_readable_placed, AcronymForms, ByParts, Changes, ChapterAlone, ChapterPlaces, Earlier, Held,
    Options, UserTemplate, Written, WrittenText, WrongFormula, DEFINITIONS_FILE, TITLE_BLOCK,
};
