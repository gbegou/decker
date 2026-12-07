//! The layout and the title block as Typst values: what the template's `document`
//! function is called with.

use decker_doc::Part;
use decker_layout::{HeadPiece, ResolvedHeads};

use super::Writer;
use crate::source::{Call, Value};

/// The id the texts of the title block are noted under: they belong to no block.
pub(super) const NO_BLOCK: decker_doc::BlockId = decker_doc::BlockId(0);

/// The call of the template's `document` function.
pub(super) fn document_call(writer: &mut Writer) -> Call {
    let acronyms = writer.options.acronyms.iter().map(|(key, (short, long))| {
        (key.clone(), Value::dict([("short", Value::string(short)), ("long", Value::string(long))]))
    });
    Call::new("decker.document")
        .named("layout", layout(writer))
        .named("meta", meta(writer))
        .named("acronyms", Value::Dict(acronyms.collect()))
}

/// A list of strings as a value.
fn strings(list: &[String]) -> Value {
    Value::Array(list.iter().map(|text| Value::string(text)).collect())
}

/// The resolved layout, group by group, under the names the template reads.
fn layout(writer: &Writer) -> Value {
    let layout = &writer.layout;
    let (page, text, headings, numbers) = (&layout.page, &layout.text, &layout.headings, &layout.numbering);
    let page = page_value(page);
    let text = Value::dict([
        ("fonts", strings(&text.fonts)),
        ("size", Value::Pt(text.size)),
        ("leading", text.leading.into()),
        ("justify", text.justify.into()),
        ("hyphenate", text.hyphenate.into()),
        ("indent", Value::Pt(text.indent)),
        ("paragraph-spacing", text.paragraph_spacing.into()),
        ("line-numbers", text.line_numbers.into()),
    ]);
    let headings = Value::dict([
        ("fonts", strings(&headings.fonts)),
        ("sizes", Value::Array(headings.sizes.iter().map(|size| Value::Pt(*size)).collect())),
        ("bold", headings.bold.into()),
        ("above", Value::Pt(headings.above)),
        ("below", Value::Pt(headings.below)),
        ("numbering", headings.numbering.as_ref().map_or(Value::None, |pattern| pattern.to_string().into())),
        ("chapters", headings.chapters.into()),
    ]);
    let numbering = Value::dict([
        ("equations-by-section", numbers.equations_by_section.into()),
        ("figures-by-section", numbers.figures_by_section.into()),
        ("roman-tables", numbers.roman_tables.into()),
        ("equations-left", numbers.equations_left.into()),
    ]);
    let captions = Value::dict([
        ("table-above", layout.captions.table_above.into()),
        ("figure", Value::string(&layout.captions.figure)),
        ("table", Value::string(&layout.captions.table)),
    ]);
    let notes = Value::dict([
        ("endnotes", layout.notes.endnotes.into()),
        ("numeral", layout.notes.numeral.to_char().to_string().into()),
    ]);
    Value::dict([
        ("page", page),
        ("text", text),
        ("headings", headings),
        ("numbering", numbering),
        ("list-numbering", layout.list_numbering.to_string().into()),
        ("captions", captions),
        ("table-grid", layout.table_grid.into()),
        ("header", heads(&layout.header)),
        ("footer", heads(&layout.footer)),
        ("notes", notes),
        ("words", words(writer)),
    ])
}

/// The sheet and the block of text on it.
fn page_value(page: &decker_layout::ResolvedPage) -> Value {
    Value::dict([
        ("width", Value::Pt(page.width)),
        ("height", Value::Pt(page.height)),
        ("top", Value::Pt(page.top)),
        ("bottom", Value::Pt(page.bottom)),
        ("left", Value::Pt(page.left)),
        ("right", Value::Pt(page.right)),
        ("columns", page.columns.into()),
        ("gutter", Value::Pt(page.gutter)),
        ("two-sided", page.two_sided.into()),
        ("watermark", Value::string(&page.watermark)),
        ("title-page", page.title_page.into()),
    ])
}

/// A running head: for each of its three places, its pieces.
fn heads(heads: &ResolvedHeads) -> Value {
    let pieces = |pieces: &[HeadPiece]| Value::Array(pieces.iter().map(head_piece).collect());
    Value::dict([("left", pieces(&heads.left)), ("center", pieces(&heads.center)), ("right", pieces(&heads.right))])
}

/// A piece of a running head: words as a string, a field as `(field: "page")`.
fn head_piece(piece: &HeadPiece) -> Value {
    let field = |name: &str| Value::dict([("field", Value::string(name))]);
    match piece {
        HeadPiece::Words(words) => Value::string(words),
        HeadPiece::Title => field("title"),
        HeadPiece::Authors => field("authors"),
        HeadPiece::Section => field("section"),
        HeadPiece::Page => field("page"),
        HeadPiece::Pages => field("pages"),
    }
}

/// The words of the language the template prints.
fn words(writer: &Writer) -> Value {
    let words = writer.layout.words;
    Value::dict([
        ("equation", Value::string(&words.equation)),
        ("listing", Value::string(&words.listing)),
        ("chapter", Value::string(&words.chapter)),
        ("appendix", Value::string(&words.appendix)),
        ("contents", Value::string(&words.contents)),
        ("figures", Value::string(&words.figures)),
        ("tables", Value::string(&words.tables)),
        ("listings", Value::string(&words.listings)),
        ("index", Value::string(&words.index)),
        ("notes", Value::string(&words.notes)),
        ("abstract", Value::string(&words.summary)),
        ("keywords", Value::string(&words.keywords)),
    ])
}

/// The title block.
fn meta(writer: &mut Writer) -> Value {
    let meta = &writer.document.meta;
    // `then` gives `Some(…)` when the condition holds and `None` otherwise.
    let title = (!meta.title.is_empty()).then(|| {
        let number = writer.text_number(NO_BLOCK, Part::Body);
        Value::Content(writer.text(&meta.title, number))
    });
    let summary = (!meta.summary.is_empty()).then(|| {
        let number = writer.text_number(NO_BLOCK, Part::Caption);
        Value::Content(writer.text(&meta.summary, number))
    });
    let authors = meta.authors.iter().map(|author| {
        // Institutions count from 1 on the page.
        let affiliations = author.affiliations.iter().map(|rank| Value::from(rank + 1)).collect();
        Value::dict([
            ("name", Value::string(&author.name)),
            ("affiliations", Value::Array(affiliations)),
            ("email", Value::string(&author.email)),
            ("orcid", Value::string(&author.orcid)),
            ("corresponding", author.corresponding.into()),
        ])
    });
    // Typst wants a language as two or three letters; `en-GB` is given as `en`.
    let language = meta.language.split(['-', '_']).next().unwrap_or_default().to_ascii_lowercase();
    let known = (2..=3).contains(&language.len()) && language.chars().all(|c| c.is_ascii_lowercase());
    Value::dict([
        ("title", title.unwrap_or(Value::None)),
        ("authors", Value::Array(authors.collect())),
        ("affiliations", strings(&meta.affiliations)),
        ("abstract", summary.unwrap_or(Value::None)),
        ("keywords", strings(&meta.keywords)),
        ("date", Value::string(&meta.date)),
        ("language", Value::string(if known { &language } else { "en" })),
    ])
}
