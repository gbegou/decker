//! Property tests of the Markdown form: whatever the text, writing it and reading it back
//! loses nothing.
//!
//! A property test states a rule ("for any text, …") and lets the `proptest` library try
//! it on hundreds of random values. When a value breaks the rule, proptest shrinks it to a
//! small one and prints it; it also saves it in a file `proptest-regressions/` so that the
//! same value is tried first the next time.
#![allow(missing_docs, clippy::missing_docs_in_private_items)]

use std::collections::BTreeSet;

use decker_text::markdown::{self, Names};
use decker_text::{Acronym, AcronymForm, Change, Citation, CitationForm, CitationItem, IndexMark};
use decker_text::{CharStyle, Color, Inline, InlineKind, Reference, ReferenceForm, Revision, Script, Text};
use proptest::prelude::*;

/// The names of the document the random texts live in.
fn names() -> Names {
    Names {
        labels: BTreeSet::from(["fig:tank".to_string(), "eq1".to_string()]),
        acronyms: BTreeSet::from(["dns".to_string()]),
    }
}

/// Random characters, heavy on the ones Markdown gives a meaning to.
fn characters() -> impl Strategy<Value = String> {
    // In a proptest pattern, like in a regular expression, a class in brackets picks its
    // characters; `{1,8}` repeats it one to eight times.
    "[a-zA-Z0-9 .,;:!?*_`$\\[\\](){}^~@#<>|=+\\\\\"'é-]{1,8}"
}

/// Random words without spaces at their ends, for the styles Markdown cannot write with a
/// space at the edge.
fn words() -> impl Strategy<Value = String> {
    "[a-zA-Z*_$\\[\\]^~@.-]{1,4}( [a-z*@]{1,3})?"
}

/// A random character style.
fn style() -> impl Strategy<Value = CharStyle> {
    let switches = (any::<bool>(), any::<bool>(), any::<bool>(), any::<bool>(), any::<bool>(), any::<bool>());
    let script = prop_oneof![4 => Just(Script::Normal), 1 => Just(Script::Superscript), 1 => Just(Script::Subscript)];
    let color = proptest::option::weighted(0.2, any::<(u8, u8, u8)>());
    let named = proptest::option::weighted(0.2, "[A-Z][a-z \"\\[\\](){}$`@]{0,5}");
    let link = proptest::option::weighted(0.2, "https://x\\.org/[a-z()_ \\[\\]{}$`@\\\\]{0,6}");
    let language = proptest::option::weighted(0.2, "[a-z]{2}(-[A-Z]{2})?");
    (switches, script, color, named, link, language).prop_map(|(switches, script, color, named, link, language)| {
        let (bold, italic, underline, strike, small_caps, code) = switches;
        let color = color.map(|(red, green, blue)| Color { red, green, blue });
        CharStyle {
            bold,
            italic,
            underline,
            strike,
            small_caps,
            code,
            script,
            color: color.map(Into::into),
            highlight: color.map(Into::into),
            named,
            link,
            language,
            unread: code.then(|| ".pts .[ level=\"3$\"".to_string()),
        }
    })
}

/// A random key that can be written bare, and is not a name of the document.
fn key() -> impl Strategy<Value = String> {
    // Some look like the label of a figure or an equation.
    let any = prop_oneof![4 => "[a-z][a-z0-9:.-]{0,5}[a-z0-9]", 1 => "(eq|fig|sec):[a-z0-9]{1,2}"];
    any.prop_filter("not a name of the document", |key| {
        !names().labels.contains(key) && !names().acronyms.contains(key)
    })
}

/// A random citation.
fn citation() -> impl Strategy<Value = InlineKind> {
    let words = "([a-z.;\\[\\]@,]{1,3}( [a-z0-9]{1,3})?)?";
    let item = (key(), words, words).prop_map(|(key, prefix, locator)| CitationItem { key, prefix, locator });
    let form =
        prop_oneof![Just(CitationForm::Parenthetical), Just(CitationForm::Narrative), Just(CitationForm::YearOnly)];
    (proptest::collection::vec(item, 1..3), form).prop_map(|(items, form)| {
        // Markdown writes "in the sentence" for one entry without words before it only
        // (see the documentation of the module): the others are generated aside.
        let narrative = items.len() == 1 && items[0].prefix.is_empty();
        let form = if form == CitationForm::Narrative && !narrative { CitationForm::Parenthetical } else { form };
        InlineKind::Citation(Citation { items, form })
    })
}

/// A random atom. `depth` limits notes inside notes.
fn atom(depth: u32) -> BoxedStrategy<InlineKind> {
    let reference = (
        // The last two are labels the document does not have yet.
        prop_oneof![Just("fig:tank"), Just("eq1"), Just("eq:0"), Just("sec:x")],
        proptest::collection::vec(prop_oneof![Just("fig:b"), Just("eq:0"), Just("a key")], 0..3),
        proptest::sample::select(ReferenceForm::ALL.map(|(form, _)| form).to_vec()),
    )
        .prop_map(|(label, more, form)| {
            let more = more.into_iter().map(String::from).collect();
            InlineKind::Reference(Reference { label: label.to_string(), more, form })
        });
    let forms = [AcronymForm::Auto, AcronymForm::Short, AcronymForm::Long, AcronymForm::Plural];
    let acronym = proptest::sample::select(forms.to_vec())
        .prop_map(|form| InlineKind::Acronym(Acronym { key: "dns".to_string(), form }));
    let math = "[a-z(){}\\[\\]][a-z^_ +(){}\\[\\]]{0,5}[a-z)]"
        .prop_map(|source| InlineKind::Math(decker_text::Math { source }));
    let index =
        proptest::collection::vec("[a-z\"]{1,4}", 1..3).prop_map(|entry| InlineKind::IndexMark(IndexMark { entry }));
    let simple = prop_oneof![reference, acronym, math, index, citation(), Just(InlineKind::LineBreak)];
    if depth == 0 {
        return simple.boxed();
    }
    let note = text(depth - 1).prop_map(|content| InlineKind::Note(decker_text::Note { content }));
    prop_oneof![5 => simple, 1 => note].boxed()
}

/// A random tracked change, or none.
fn revision() -> impl Strategy<Value = Option<Revision>> {
    let change = prop_oneof![Just(Change::Inserted), Just(Change::Deleted)];
    proptest::option::weighted(0.2, (change, "[A-Z][a-z \"\\[\\](){}$`@]{0,4}", "(2026-12-07)?"))
        .prop_map(|revision| revision.map(|(change, author, date)| Revision { change, author, date }))
}

/// A random element. A run whose style is written with a sign on each side (bold, italic,
/// struck, raised, lowered) has no space at its ends: see "What comes back different" in
/// the documentation of the module.
fn inline(depth: u32) -> impl Strategy<Value = Inline> {
    let run = (style(), characters(), words()).prop_map(|(style, characters, words)| {
        let hugging = style.bold || style.italic || style.strike || style.script != Script::Normal;
        let text = if hugging { words } else { characters };
        Inline::run(&text, style).kind
    });
    // The comments the element is in the passage of: none, mostly; ids are kept in order.
    let comments = prop_oneof![6 => Just(vec![]), 1 => Just(vec![1]), 1 => Just(vec![2]), 1 => Just(vec![1, 2])];
    (prop_oneof![3 => run, 1 => atom(depth)], revision(), comments).prop_map(|(kind, revision, comments)| Inline {
        unread: matches!(kind, InlineKind::Math(_)).then(|| ".pts".to_string()),
        kind,
        revision,
        comments,
    })
}

/// A random text.
fn text(depth: u32) -> BoxedStrategy<Text> {
    proptest::collection::vec(inline(depth), 0..6).prop_map(Text::from_inlines).boxed()
}

/// A text as a paragraph keeps it: without the ordinary spaces at its ends and after a line break, which no
/// reader of Markdown keeps. Those in a styled, commented or changed passage are inside its signs, and stay;
/// and so do those after the signs of a passage that ends with a line break.
fn without_edge_spaces(text: &Text) -> Text {
    let mut kept: Vec<Inline> = Vec::new();
    for inline in text.inlines() {
        let mut inline = inline.clone();
        let is_bare_break = |before: &Inline| {
            before.kind == InlineKind::LineBreak && before.revision.is_none() && before.comments.is_empty()
        };
        let starts = kept.last().is_none_or(is_bare_break);
        if starts && !trim(&mut inline, |words| words.trim_start_matches(' ')) {
            continue;
        }
        kept.push(inline);
    }
    if kept.last_mut().is_some_and(|last| !trim(last, |words| words.trim_end_matches(' '))) {
        kept.pop();
    }
    Text::from_inlines(kept)
}

/// Trims an element that is ordinary words, and says whether anything is left of it.
fn trim(inline: &mut Inline, trimmed: fn(&str) -> &str) -> bool {
    let ordinary = inline.revision.is_none() && inline.comments.is_empty();
    match &mut inline.kind {
        InlineKind::Run(run) if ordinary && run.style == CharStyle::default() => {
            run.text = trimmed(&run.text).to_string();
            !run.text.is_empty()
        }
        _ => true,
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: std::env::var("PROPTEST_CASES").ok().and_then(|cases| cases.parse().ok()).unwrap_or(3000), ..ProptestConfig::default() })]

    #[test]
    fn a_text_written_on_one_line_reads_back_the_same(text in text(1)) {
        let written = markdown::write_on_one_line(&text);
        prop_assert!(!written.contains('\n'), "one line: {written:?}");
        prop_assert_eq!(markdown::read(&written, &names()), text, "written as {}", written);
    }

    #[test]
    fn a_text_written_in_sentences_reads_back_the_same(text in text(1)) {
        let written = markdown::write(&text);
        prop_assert_eq!(markdown::read(&written, &names()), without_edge_spaces(&text), "written as {}", written);
    }

    #[test]
    fn any_source_settles_after_one_writing(source in "[a-z *_`$\\[\\](){}^~@.\\\\\n-]{0,24}") {
        // Whatever is typed in the source editor reads as some text. Writing it may move
        // spaces out of emphasis (see the documentation of the module), once: what is read
        // from that writing is then written and read back unchanged, for ever.
        let first = markdown::read(&markdown::write(&markdown::read(&source, &names())), &names());
        let second = markdown::read(&markdown::write(&first), &names());
        prop_assert_eq!(second, first);
    }
}
