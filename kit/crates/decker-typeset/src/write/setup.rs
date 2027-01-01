//! The layout and the title block as Typst values: what the template's `document`
//! function is called with.
//!
//! The names given here (`captions`, `own-numbers`…) are those `template/decker.typ` reads: Rust and Typst
//! meet in this file, and the compiler checks neither side. An option added to the layout takes a
//! line in [`layout`] and its use in the template; a test of the page is what shows that both agree.

use std::collections::BTreeSet;

use decker_doc::{BlockKind, Metadata, Part};
use decker_layout::{
    Counted, FloatPlace, HeadPiece, Kind, NameStyle, Pattern, ResolvedHeads, ResolvedLayout, HEADING_LEVELS,
};

use super::{Options, Writer, TITLE_BLOCK};
use crate::source::{Call, Content, Value};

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

/// How equations, figures and tables are numbered.
fn numbering(writer: &Writer) -> Value {
    let numbers = &writer.layout.numbering;
    Value::dict([
        ("equations-by-section", numbers.equations_by_section.into()),
        ("figures-by-section", numbers.figures_by_section.into()),
        // Typst starts again the counters of these at each chapter: a kind that an author made up is among them.
        ("theorems", strings(&theorem_kinds(writer))),
        ("roman-tables", numbers.roman_tables.into()),
        ("equations-left", numbers.equations_left.into()),
        ("roman-front-matter", writer.front.into()),
    ])
}

/// The kinds of theorems that are numbered by chapter; none when nothing is, so that a first lemma changes no setup.
fn theorem_kinds(writer: &Writer) -> Vec<String> {
    let numbers = writer.numbers.blocks.values().filter(|number| number.kind == Counted::Theorem);
    let by_chapter = numbers.filter(|_| writer.layout.numbering.figures_by_section);
    by_chapter.map(|number| number.key.clone()).collect::<BTreeSet<String>>().into_iter().collect()
}

/// The resolved layout, group by group, under the names the template reads.
fn layout(writer: &Writer) -> Value {
    let layout = &writer.layout;
    let earlier = writer.options.earlier.as_ref();
    let before = earlier.map(|one| decker_layout::resolve(&one.layout, &one.meta.language));
    let (page, text, headings) = (&layout.page, &layout.text, &layout.headings);
    let page = page_value(page);
    let text = Value::dict([
        ("fonts", strings(&crate::fonts::with_as_wide(&text.fonts))),
        ("math-fonts", strings(&text.math_fonts)),
        ("size", Value::Pt(text.size)),
        ("leading", text.leading.into()),
        ("justify", text.justify.into()),
        ("hyphenate", text.hyphenate.into()),
        ("indent", Value::Pt(text.indent)),
        ("paragraph-spacing", text.paragraph_spacing.into()),
        ("line-numbers", text.line_numbers.into()),
    ]);
    let headings = headings_value(headings);
    let notes = Value::dict([
        ("endnotes", layout.notes.endnotes.into()),
        ("numeral", layout.notes.numeral.to_char().to_string().into()),
    ]);
    Value::dict([
        ("page", page),
        ("text", text),
        ("headings", headings),
        ("numbering", numbering(writer)),
        ("list-numbering", numbers_by(&layout.list_numbering)),
        ("captions", captions(writer, layout)),
        ("references", Value::dict([("links", layout.references.links.into())])),
        ("table-grid", layout.table_grid.into()),
        ("floating", floats_over_the_title(writer).into()),
        ("spanned", writer.spanned.into()),
        ("header", heads(&layout.header, before.as_ref().map(|layout| &layout.header))),
        ("left-header", heads(&layout.left_header, before.as_ref().map(|layout| &layout.left_header))),
        ("header-italic", layout.header_italic.into()),
        ("header-rule", layout.header_rule.into()),
        ("header-on-first", layout.header_on_first.into()),
        ("footer", heads(&layout.footer, before.as_ref().map(|layout| &layout.footer))),
        ("notes", notes),
        ("words", words(layout)),
        ("other-words", other_words(writer)),
    ])
}

/// How the headings look and are numbered.
fn headings_value(headings: &decker_layout::ResolvedHeadings) -> Value {
    // One pattern for each level that prints its own number only; none when all are printed.
    let own = headings.numbering.as_ref().filter(|_| headings.own_number_only);
    let own =
        own.map_or(Vec::new(), |pattern| (0..HEADING_LEVELS).map(|level| numbers_by(&pattern.own(level))).collect());
    Value::dict([
        ("fonts", strings(&crate::fonts::with_as_wide(&headings.fonts))),
        ("sizes", Value::Array(headings.sizes.iter().map(|size| Value::Pt(*size)).collect())),
        ("bold", headings.bold.into()),
        ("above", Value::Pt(headings.above)),
        ("below", Value::Pt(headings.below)),
        ("numbering", headings.numbering.as_ref().map_or(Value::None, numbers_by)),
        ("word", headings.numbering.as_ref().and_then(Pattern::word).map_or(Value::None, Value::string)),
        ("own-numbers", Value::Array(own)),
        ("chapters", headings.chapters.into()),
    ])
}

/// Whether a figure may go to the top of the first page: the title then floats there before it.
fn floats_over_the_title(writer: &Writer) -> bool {
    let to_top = |place: Option<FloatPlace>| place.is_some_and(FloatPlace::may_be_at_top);
    let chosen = writer.document.blocks().iter().any(|block| to_top(block.attrs.place));
    !writer.spanned && (chosen || writer.layout.floats.may_be_at_top())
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
        ("letter", page.letter.into()),
    ])
}

/// A running head: for each of its three places, its pieces. Where it differs from what it was `before`, the
/// pieces of both, marked.
fn heads(heads: &ResolvedHeads, before: Option<&ResolvedHeads>) -> Value {
    let list = |pieces: &[HeadPiece]| Value::Array(pieces.iter().map(head_piece).collect());
    let marked = |name: &str, pieces: &[HeadPiece]| Value::dict([(name, list(pieces))]);
    let place = |of: fn(&ResolvedHeads) -> &Vec<HeadPiece>| match before.map(of).filter(|was| *was != of(heads)) {
        Some(was) => {
            let both = [("deleted", was), ("inserted", of(heads))];
            Value::Array(both.iter().filter(|(_, one)| !one.is_empty()).map(|(name, one)| marked(name, one)).collect())
        }
        None => list(of(heads)),
    };
    Value::dict([
        ("left", place(|heads| &heads.left)),
        ("center", place(|heads| &heads.center)),
        ("right", place(|heads| &heads.right)),
    ])
}

/// A line of the title block of a comparison: what it was, struck, and what it is.
fn changed_line(was: &str, is: &str) -> Value {
    let mut line = Content::new();
    for (function, words) in [("decker.deleted", was), ("decker.inserted", is)] {
        if !words.is_empty() {
            let mut one = Content::new();
            one.text(words);
            line.append(one.inside(function));
        }
    }
    Value::Content(line)
}

/// The names, or the keywords, that are printed: strings, and in a comparison those that came or went as marked
/// content, the ones that went last. `None` when they are the same.
fn changed_list(was: &[&str], are: &[&str]) -> Option<Value> {
    if was == are {
        return None;
    }
    let now = are.iter().map(|one| if was.contains(one) { Value::string(one) } else { changed_line("", one) });
    let gone = was.iter().filter(|one| !are.contains(one)).map(|one| changed_line(one, ""));
    Some(Value::Array(now.chain(gone).collect()))
}

/// A piece of a running head: words as a string, a field as `(field: "page")`.
fn head_piece(piece: &HeadPiece) -> Value {
    let field = |name: &str| Value::dict([("field", Value::string(name))]);
    match piece {
        HeadPiece::Words(words) => Value::string(words),
        HeadPiece::Title => field("title"),
        HeadPiece::Authors => field("authors"),
        HeadPiece::Date => field("date"),
        HeadPiece::Heading { level, numbered } => Value::dict([
            ("field", Value::string("heading")),
            ("level", usize::from(*level).into()),
            ("numbered", (*numbered).into()),
        ]),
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
fn words(layout: &ResolvedLayout) -> Value {
    let words = layout.words;
    let name = |kind: Counted| Value::string(&layout.name_of(kind.key()));
    Value::dict([
        ("figure", name(Counted::Figure)),
        ("table", name(Counted::Table)),
        ("equation", name(Counted::Equation)),
        ("listing", name(Counted::Code)),
        ("section", name(Counted::Section)),
        ("chapter", name(Counted::Chapter)),
        ("appendix", name(Counted::Appendix)),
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
        ("subject", Value::string(&words.letter.subject)),
        ("enclosures", Value::string(&words.letter.enclosures)),
        ("at-right", words.letter.at_right.into()),
    ])
}

/// The words of the languages that blocks of the document have besides its own, by language: what a caption is
/// called in an English chapter. Empty, and nothing is looked for in it, for nearly all documents.
fn other_words(writer: &Writer) -> Value {
    let tags = writer.document.blocks().iter().filter_map(|block| block.attrs.language.as_deref());
    let others = tags.filter(|tag| writer.layout.has_other_words(tag)).filter_map(split_tag);
    let others: BTreeSet<String> = others.map(|(language, _)| language).collect();
    let entries = others.into_iter().map(|language| {
        let of = writer.layout.in_language(&language);
        let Value::Dict(mut entries) = words(&of) else { return (language, Value::None) };
        entries.push((String::from("captions"), captions(writer, &of)));
        (language, Value::Dict(entries))
    });
    Value::Dict(entries.collect())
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
    let earlier = writer.options.earlier.as_ref().map(|one| &one.meta);
    let date = match earlier.filter(|before| before.date != meta.date) {
        Some(before) => changed_line(&before.date, &meta.date),
        None => Value::string(&meta.date),
    };
    let mut lines = vec![
        ("title", title.unwrap_or(Value::None)),
        ("authors", Value::Array(authors.collect())),
        ("affiliations", strings(meta.printed_affiliations())),
        ("abstract", summary.unwrap_or(Value::None)),
        ("keywords", strings(&meta.keywords)),
        ("date", date),
        ("language", Value::string(&language(&meta.language))),
        ("region", region(&meta.language)),
    ];
    if let Some(before) = earlier {
        fn names(meta: &Metadata) -> Vec<&str> {
            meta.printed_authors().map(|author| author.name.as_str()).collect()
        }
        fn words(meta: &Metadata) -> Vec<&str> {
            meta.keywords.iter().map(String::as_str).collect()
        }
        lines.extend(changed_list(&names(before), &names(meta)).map(|shown| ("shown-authors", shown)));
        lines.extend(changed_list(&words(before), &words(meta)).map(|shown| ("shown-keywords", shown)));
    }
    Value::dict(lines)
}

/// How the captions of each kind are printed. `other` stands for the kinds of theorems that have nothing of their own:
/// those of the document that do are there by their keys.
fn captions(writer: &Writer, layout: &ResolvedLayout) -> Value {
    let usual = look(layout, "");
    let floats = Kind::all().into_iter().filter(|kind| kind.counted != Counted::Theorem && kind.has().label);
    let mut kinds: BTreeSet<String> = floats.map(|kind| kind.key).collect();
    kinds.extend(writer.document.blocks().iter().filter_map(|block| match &block.kind {
        BlockKind::Theorem(theorem) if look(layout, &theorem.kind) != usual => Some(theorem.kind.clone()),
        _ => None,
    }));
    let looks = kinds.into_iter().map(|key| {
        let look = look(layout, &key);
        (key, look)
    });
    let looks: Vec<(String, Value)> = looks.chain([(String::from("other"), usual)]).collect();
    Value::Dict(looks)
}

/// How the captions of one kind are printed, in the words of the template.
fn look(layout: &ResolvedLayout, key: &str) -> Value {
    let look = layout.caption(key);
    // The whole word comes with the thing, as what Typst calls its supplement.
    let is_whole = !look.word.is_empty() && look.word.to_lowercase() == layout.name_of(key).to_lowercase();
    Value::dict([
        ("word", if is_whole || key.is_empty() { Value::Auto } else { Value::string(&look.word) }),
        ("number", look.number.into()),
        ("separator", Value::string(&look.separator)),
        ("line-break", look.line_break.into()),
        ("style", if look.style == NameStyle::Plain { Value::None } else { Value::string(look.style.name()) }),
        ("size", look.size.into()),
        ("above", look.above.into()),
        ("align", Value::string(look.align.name())),
    ])
}

/// The rule that starts the appendices, or goes on with them: with their numbers when these are not `A.1`.
pub(super) fn numbered_as_appendices(rule: &str, layout: &ResolvedLayout) -> Call {
    let (call, pattern) = (Call::new(rule), layout.headings.appendices.to_string());
    if pattern == "A.1" {
        return call;
    }
    call.named("pattern", pattern)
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
