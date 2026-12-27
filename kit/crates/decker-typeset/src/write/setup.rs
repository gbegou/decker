//! The layout and the title block as Typst values: what the template's `document`
//! function is called with.
//!
//! The names given here (`table-above`, `own-numbers`…) are those `template/decker.typ` reads: Rust and Typst
//! meet in this file, and the compiler checks neither side. An option added to the layout takes a
//! line in [`layout`] and its use in the template; a test of the page is what shows that both agree.

use decker_doc::Part;
use decker_layout::{HeadPiece, Pattern, ResolvedHeads, HEADING_LEVELS};

use super::{Options, Writer, TITLE_BLOCK};
use crate::source::{Call, Value};

/// The call of the template's `document` function.
pub(super) fn document_call(writer: &mut Writer) -> Call {
    let alone = writer.options.alone.as_ref();
    let call = Call::new("decker.document")
        .named("layout", layout(writer))
        .named("meta", meta(writer))
        .named("acronyms", acronyms(writer.options))
        .named("own-template", writer.options.template.is_some() || alone.is_some());
    match alone {
        Some(alone) => call.named("among", alone.among()),
        None => call,
    }
}

/// The call that applies the document's own template, when the layout names one that is
/// there: it is given the title block as plain values.
pub(super) fn template_call(writer: &Writer) -> Option<Call> {
    writer.options.template.as_ref()?;
    let meta = &writer.document.meta;
    let authors = meta.printed_authors().map(|author| {
        let affiliations = author.affiliations.iter().map(|rank| Value::from(rank + 1)).collect();
        Value::dict([
            ("name", Value::string(&author.name)),
            ("affiliations", Value::Array(affiliations)),
            ("email", Value::string(&author.email)),
            ("corresponding", author.corresponding.into()),
        ])
    });
    Some(
        Call::new(super::TEMPLATE_NAME)
            .named("title", Value::string(&meta.title.to_plain()))
            .named("authors", Value::Array(authors.collect()))
            .named("affiliations", strings(meta.printed_affiliations()))
            .named("abstract", Value::string(&meta.summary.to_plain()))
            .named("keywords", strings(&meta.keywords))
            .named("date", Value::string(&meta.date)),
    )
}

/// The acronyms that can be used, each with its short and its long form, and the forms of
/// the other languages (by tag in small letters): what the template's `acronym` function
/// looks them up in, choosing by the language where the acronym is printed.
pub(super) fn acronyms(options: &Options) -> Value {
    let forms = |short: &str, long: &str| Value::dict([("short", Value::string(short)), ("long", Value::string(long))]);
    let acronyms = options.acronyms.iter().map(|(key, acronym)| {
        let mut entry = vec![
            (String::from("short"), Value::string(&acronym.short)),
            (String::from("long"), Value::string(&acronym.long)),
        ];
        if !acronym.languages.is_empty() {
            let languages = acronym.languages.iter().map(|(tag, short, long)| (tag.to_lowercase(), forms(short, long)));
            entry.push((String::from("languages"), Value::Dict(languages.collect())));
        }
        (key.clone(), Value::Dict(entry))
    });
    Value::Dict(acronyms.collect())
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
    // One pattern for each level that prints its own number only; none when all are printed.
    let own = headings.numbering.as_ref().filter(|_| headings.own_number_only);
    let own =
        own.map_or(Vec::new(), |pattern| (0..HEADING_LEVELS).map(|level| numbers_by(&pattern.own(level))).collect());
    let headings = Value::dict([
        ("fonts", strings(&headings.fonts)),
        ("sizes", Value::Array(headings.sizes.iter().map(|size| Value::Pt(*size)).collect())),
        ("bold", headings.bold.into()),
        ("above", Value::Pt(headings.above)),
        ("below", Value::Pt(headings.below)),
        ("numbering", headings.numbering.as_ref().map_or(Value::None, numbers_by)),
        ("word", headings.numbering.as_ref().and_then(Pattern::word).map_or(Value::None, Value::string)),
        ("own-numbers", Value::Array(own)),
        ("chapters", headings.chapters.into()),
    ]);
    let numbering = Value::dict([
        ("equations-by-section", numbers.equations_by_section.into()),
        ("figures-by-section", numbers.figures_by_section.into()),
        ("roman-tables", numbers.roman_tables.into()),
        ("equations-left", numbers.equations_left.into()),
        ("roman-front-matter", writer.front.into()),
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
        ("list-numbering", numbers_by(&layout.list_numbering)),
        ("captions", captions),
        ("table-grid", layout.table_grid.into()),
        ("floating", layout.figures_top.into()),
        ("spanned", writer.spanned.into()),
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

/// Cuts a language tag (`en-GB`, `fr`, `sr-Latn-RS`) into the language, two or three
/// lowercase letters, and the region, two capitals or three digits, if there is one. `None`
/// when the tag does not start with a language. A script part (`Latn`) is dropped: Typst
/// chooses it from the language.
pub(crate) fn split_tag(code: &str) -> Option<(String, Option<String>)> {
    let mut parts = code.split(['-', '_']);
    let language = parts.next().unwrap_or_default().to_ascii_lowercase();
    if !(2..=3).contains(&language.len()) || !language.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let region = parts
        .find(|part| {
            (part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()))
                || part.len() == 3 && part.chars().all(|c| c.is_ascii_digit())
        })
        .map(str::to_ascii_uppercase);
    Some((language, region))
}

/// A language as Typst wants it: two or three lowercase letters (`en-GB` is given as
/// `en`, its region is [`region`]); English for what is not a language code.
pub(crate) fn language(code: &str) -> String {
    split_tag(code).map(|(language, _)| language).unwrap_or_else(|| String::from("en"))
}

/// The region of a language tag as Typst wants it (`GB` of `en-GB`), or `none`.
pub(crate) fn region(code: &str) -> Value {
    match split_tag(code) {
        Some((_, Some(region))) => Value::string(&region),
        _ => Value::None,
    }
}

/// The call `text(lang:, region:)` that sets a language for what it wraps; `None` when
/// the tag is not a language. The region is always given, so that a passage in `fr`
/// inside a document in `en-GB` does not keep the document's region.
pub(crate) fn language_call(code: &str) -> Option<Call> {
    let (language, _) = split_tag(code)?;
    Some(Call::new("text").named("lang", Value::string(&language)).named("region", region(code)))
}

/// The words of the language the template prints.
fn words(writer: &Writer) -> Value {
    let words = writer.layout.words;
    Value::dict([
        ("equation", Value::string(&words.equation)),
        ("listing", Value::string(&words.listing)),
        ("section", Value::string(&words.section)),
        ("chapter", Value::string(&words.chapter)),
        ("appendix", Value::string(&words.appendix)),
        ("contents", Value::string(&words.contents)),
        ("figures", Value::string(&words.figures)),
        ("tables", Value::string(&words.tables)),
        ("listings", Value::string(&words.listings)),
        ("index", Value::string(&words.index)),
        ("credits", Value::string(&words.credits)),
        ("notes", Value::string(&words.notes)),
        ("abstract", Value::string(&words.summary)),
        ("keywords", Value::string(&words.keywords)),
        ("and", Value::string(&words.and)),
    ])
}

/// The title block.
fn meta(writer: &mut Writer) -> Value {
    let meta = &writer.document.meta;
    // `then` gives `Some(…)` when the condition holds and `None` otherwise.
    let title = (!meta.title.is_empty()).then(|| {
        let number = writer.text_number(TITLE_BLOCK, Part::Body);
        Value::Content(writer.text(&meta.title, number))
    });
    let summary = (!meta.summary.is_empty()).then(|| {
        let number = writer.text_number(TITLE_BLOCK, Part::Caption);
        Value::Content(writer.text(&meta.summary, number))
    });
    let authors = meta.printed_authors().map(|author| {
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
    Value::dict([
        ("title", title.unwrap_or(Value::None)),
        ("authors", Value::Array(authors.collect())),
        ("affiliations", strings(meta.printed_affiliations())),
        ("abstract", summary.unwrap_or(Value::None)),
        ("keywords", strings(&meta.keywords)),
        ("date", Value::string(&meta.date)),
        ("language", Value::string(&language(&meta.language))),
        ("region", region(&meta.language)),
    ])
}

/// A numbering pattern for the template: the pattern as text where Typst reads it the same, else taken apart
/// (`numbers-by` in `decker.typ`).
fn numbers_by(pattern: &Pattern) -> Value {
    if pattern.typst_reads() {
        return pattern.to_string().into();
    }
    let level = |(before, numeral): &(String, decker_layout::Numeral)| {
        Value::Array(vec![Value::string(before), Value::string(&numeral.to_char().to_string())])
    };
    Value::dict([
        ("levels", Value::Array(pattern.levels.iter().map(level).collect())),
        ("joint", Value::string(pattern.joint())),
        ("suffix", Value::string(&pattern.suffix)),
    ])
}
