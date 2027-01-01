//! Tests of the Markdown reader and writer together: what a text is written as, and that
//! it reads back.

use super::*;
use crate::inline::{Acronym, AcronymForm, Change, Citation, CitationForm, CitationItem};
use crate::inline::{IndexMark, Inline, InlineKind, Reference, ReferenceForm, Revision};
use crate::paint::{Paint, Role};
use crate::style::{CharStyle, Color, Script, StyleChange};

/// The names of the document the tests read in: one label, one acronym.
fn names() -> Names {
    Names { labels: BTreeSet::from(["fig:tank".to_string()]), acronyms: BTreeSet::from(["dns".to_string()]) }
}

/// A run in the plain style changed by `changes`.
fn run(text: &str, changes: &[StyleChange]) -> Inline {
    let style = changes.iter().fold(CharStyle::default(), |style, change| style.with(change));
    Inline::run(text, style)
}

/// A plain run.
fn plain(text: &str) -> Inline {
    run(text, &[])
}

/// A citation of one entry.
fn cite(key: &str, prefix: &str, locator: &str, form: CitationForm) -> Inline {
    let item = CitationItem { key: key.into(), prefix: prefix.into(), locator: locator.into() };
    Inline::new(InlineKind::Citation(Citation { items: vec![item], form }))
}

/// Checks that a text is written as `markdown` (on one line) and that this reads back as
/// the same text.
fn check(inlines: Vec<Inline>, markdown: &str) {
    let text = Text::from_inlines(inlines);
    assert_eq!(write_on_one_line(&text), markdown);
    assert_eq!(read(markdown, &names()), text, "reading {markdown}");
}

const BOLD: StyleChange = StyleChange::Bold(true);
const ITALIC: StyleChange = StyleChange::Italic(true);

#[test]
fn emphasis_nests_and_keeps_what_continues_open() {
    check(vec![plain("a "), run("b", &[BOLD]), plain(" c")], "a **b** c");
    check(vec![run("a", &[BOLD, ITALIC])], "***a***");
    check(vec![run("a", &[ITALIC]), run("b", &[BOLD, ITALIC])], "*a**b***");
    check(vec![run("a", &[BOLD]), run("b", &[BOLD, ITALIC]), run("c", &[BOLD])], "**a*b*c**");
    check(vec![run("a", &[BOLD]), run("b", &[ITALIC])], "**a***b*");
}

#[test]
fn a_mark_that_closes_and_opens_again_at_once_is_kept_apart() {
    check(vec![run("a", &[BOLD, ITALIC]), run("b", &[ITALIC])], "***a***[]{}*b*");
}

#[test]
fn spaces_float_out_of_emphasis() {
    let text = Text::from_inlines(vec![run("cold ", &[BOLD]), plain("water")]);
    assert_eq!(write_on_one_line(&text), "**cold** water");
    let text = Text::from_inlines(vec![run("a", &[BOLD]), run(" ", &[BOLD, ITALIC]), run("b", &[BOLD])]);
    assert_eq!(write_on_one_line(&text), "**a b**");
}

#[test]
fn the_other_character_styles() {
    check(vec![run("a", &[StyleChange::Strike(true)])], "~~a~~");
    check(vec![plain("x"), run("2", &[StyleChange::Script(Script::Superscript)])], "x^2^");
    check(vec![plain("H"), run("2", &[StyleChange::Script(Script::Subscript)]), plain("O")], "H~2~O");
    check(vec![run("a b", &[StyleChange::Script(Script::Superscript)])], r"^a\ b^");
    check(vec![run("a", &[StyleChange::Strike(true), StyleChange::Script(Script::Subscript)])], "~~~a~~~");
    check(vec![run("f(x) ", &[StyleChange::Code(true)])], "`f(x) `");
    check(vec![run("a`b", &[StyleChange::Code(true)])], r"[a\`b]{.code}");
    let red = Some(Color { red: 0xc0, green: 0, blue: 0 }.into());
    check(
        vec![run("a b", &[StyleChange::Underline(true), StyleChange::SmallCaps(true), StyleChange::Color(red)])],
        r##"[a b]{.underline .smallcaps color="#c00000"}"##,
    );
    check(vec![run("a", &[StyleChange::Named(Some("Key word".into())), BOLD])], r#"[**a**]{style="Key word"}"#);
    check(vec![plain("as "), run("la vie", &[StyleChange::Language(Some("fr".into()))])], r#"as [la vie]{lang="fr"}"#);
    check(vec![run("x", &[StyleChange::Language(Some("zxx".into())), BOLD])], r#"[**x**]{lang="zxx"}"#);
    check(
        vec![run("a", &[StyleChange::Highlight(Some(Color { red: 255, green: 255, blue: 0 }.into()))])],
        r##"[a]{highlight="#ffff00"}"##,
    );
}

#[test]
fn a_link_is_a_style_that_can_hold_others() {
    let link = || StyleChange::Link(Some("https://x.org/a_(b)".into()));
    check(vec![run("the ", &[link()]), run("guide", &[link(), ITALIC])], r"[the *guide*](https://x.org/a_\(b\))");
}

#[test]
fn signs_of_markdown_in_the_text_take_a_backslash() {
    check(vec![plain("2 * 3 [a] costs $5, ana@x.org, @home, a_b")], r"2 \* 3 \[a\] costs \$5, ana@x.org, \@home, a_b");
    check(vec![plain("# not a heading")], r"\# not a heading");
    check(vec![plain("1. not a list")], r"1\. not a list");
}

#[test]
fn atoms() {
    check(vec![plain("so "), Inline::math("a^2 + \"$\""), plain(".")], "so $a^2 + \"$\"$.");
    check(
        vec![plain("a"), Inline::note(Text::from_inlines(vec![plain("See "), run("b", &[BOLD]), plain("].")]))],
        r"a^[See **b**\].]",
    );
    check(vec![plain("a"), Inline::new(InlineKind::LineBreak), plain("- b")], r"a<br>- b");
    let mark = InlineKind::IndexMark(IndexMark { entry: vec!["tide".into(), "spring".into()] });
    check(vec![plain("tide"), Inline::new(mark)], r#"tide[]{.index entry="tide!spring"}"#);
}

#[test]
fn citations() {
    check(vec![cite("knuth1984", "", "", CitationForm::Parenthetical)], "[@knuth1984]");
    check(vec![cite("knuth1984", "see", "p. 3; [4]", CitationForm::Parenthetical)], r"[see @knuth1984, p. 3\; \[4\]]");
    check(vec![cite("knuth1984", "", "", CitationForm::Narrative), plain(" showed")], "@knuth1984 showed");
    check(vec![cite("knuth1984", "", "p. 3", CitationForm::Narrative), plain(".")], "@knuth1984 [p. 3].");
    check(vec![cite("knuth1984", "", "p. 3", CitationForm::YearOnly)], "[-@knuth1984, p. 3]");
    check(vec![cite("a key", "", "", CitationForm::Narrative)], "@{a key}");
    let two = Citation {
        items: vec![
            CitationItem { key: "a".into(), ..CitationItem::default() },
            CitationItem { key: "b".into(), ..CitationItem::default() },
        ],
        form: CitationForm::Parenthetical,
    };
    check(vec![Inline::new(InlineKind::Citation(two))], "[@a; @b]");
}

#[test]
fn an_entry_whose_key_looks_like_a_label_stays_an_entry() {
    use CitationForm::{Narrative, Parenthetical, YearOnly};
    check(vec![cite("eq:0", "", "", Parenthetical)], "[[@eq:0]]{.cite}");
    check(vec![cite("eq:0", "", "", Narrative), plain("s")], "[@eq:0]{.cite}s");
    check(vec![cite("eq:0", "", "p. [3]", Narrative)], r"[@eq:0 [p. \[3\]]]{.cite}");
    check(vec![cite("eq:0", "", "", YearOnly)], "[[-@eq:0]]{.cite}");
    // These cannot be anything else.
    check(vec![cite("eq:0", "", "p. 3", Parenthetical)], "[@eq:0, p. 3]");
    check(vec![cite("eq:0", "see", "", Parenthetical)], "[see @eq:0]");
    // A reference to a label that is not there yet, with a letter after it.
    let awaited = Inline::new(InlineKind::Reference(Reference::to("eq:0", ReferenceForm::Auto)));
    check(vec![awaited, plain("s")], "@{eq:0}s");
    // Around anything else the class is one decker does not know, and stays.
    let other = "[some words]{.cite}";
    assert_eq!(write_on_one_line(&read(other, &names())), other);
}

#[test]
fn a_name_written_bare_is_kept_apart_from_what_follows_and_precedes() {
    check(vec![cite("knuth", "", "", CitationForm::Narrative), plain("s.")], "@{knuth}s.");
    check(vec![cite("knuth", "", "", CitationForm::Narrative), plain(". Then")], "@knuth. Then");
    check(vec![cite("knuth", "", "", CitationForm::Narrative), plain(".a")], "@{knuth}.a");
    check(vec![plain("see"), cite("knuth", "", "", CitationForm::Narrative)], "see[]{}@knuth");
    check(vec![plain("pre-"), cite("knuth", "", "", CitationForm::Narrative)], r"pre\-@knuth");
}

#[test]
fn references_and_acronyms_are_names_of_the_document() {
    let reference = |form| Inline::new(InlineKind::Reference(Reference::to("fig:tank", form)));
    let acronym = |form| Inline::new(InlineKind::Acronym(Acronym { key: "dns".into(), form }));
    check(vec![plain("See "), reference(ReferenceForm::Auto), plain(".")], "See @fig:tank.");
    check(vec![plain("("), reference(ReferenceForm::Number), plain(")")], "(-@fig:tank)");
    check(vec![reference(ReferenceForm::Page)], "[@fig:tank]{.page}");
    check(vec![reference(ReferenceForm::Parens)], "[@fig:tank]{.parens}");
    check(vec![reference(ReferenceForm::Full)], "[@fig:tank]{.word}");
    check(vec![reference(ReferenceForm::Short)], "[@fig:tank]{.short}");
    check(vec![reference(ReferenceForm::Title)], "[@fig:tank]{.title}");
    check(vec![reference(ReferenceForm::WithPage)], "[@fig:tank]{.with-page}");
    let several = |form| {
        let more = vec!["eq:b".into(), "fig:c".into()];
        Inline::new(InlineKind::Reference(Reference { label: "fig:tank".into(), more, form }))
    };
    check(vec![several(ReferenceForm::Auto)], "[@fig:tank; @eq:b; @fig:c]");
    check(vec![several(ReferenceForm::Number)], "[-@fig:tank; -@eq:b; -@fig:c]");
    check(vec![several(ReferenceForm::Short)], "[@fig:tank; @eq:b; @fig:c]{.short}");
    check(vec![acronym(AcronymForm::Auto), plain(" and "), acronym(AcronymForm::Long)], "@dns and [@dns]{.long}");
    // In brackets by hand, a label is still a cross-reference.
    assert_eq!(read("[@fig:tank]", &names()), Text::from_inlines(vec![reference(ReferenceForm::Auto)]));
    // `fig:` says what is meant, before the figure is there. Any other name the document does not know is an entry of
    // the bibliography.
    let awaited = Reference::to("fig:other", ReferenceForm::Auto);
    assert_eq!(read("@fig:other", &names()), Text::from_inlines(vec![Inline::new(InlineKind::Reference(awaited))]));
    assert_eq!(read("@other", &names()), Text::from_inlines(vec![cite("other", "", "", CitationForm::Narrative)]));
}

#[test]
fn tracked_changes_wrap_what_they_cover() {
    let ana = Revision { change: Change::Inserted, author: "Ana".into(), date: "2026-12-07T10:00:00Z".into() };
    let cold = Text::from_inlines(vec![run("cold ", &[BOLD]), Inline::math("x")]).inserted_by(&ana.author, &ana.date);
    let mut inlines = vec![plain("Deep ")];
    inlines.extend(cold.into_inlines());
    inlines.extend(Text::plain("warm").deleted_by("Ben", "").into_inlines());
    let text = Text::from_inlines(inlines);
    let markdown =
        r#"Deep [**cold** $x$]{.insertion author="Ana" date="2026-12-07T10:00:00Z"}[warm]{.deletion author="Ben"}"#;
    assert_eq!(write_on_one_line(&text), markdown);
    assert_eq!(write_on_one_line(&read(markdown, &names())), markdown);
}

#[test]
fn one_sentence_per_line() {
    let source = "Waves break. They *do*. See J. Smith (e.g. here) and Fig. 3! \"Really?\" Yes.";
    let text = read(source, &names());
    let written = write(&text);
    assert_eq!(written, "Waves break.\nThey *do*.\nSee J. Smith (e.g. here) and Fig. 3!\n\"Really?\"\nYes.");
    assert_eq!(read(&written, &names()), text);
    // Inside a mark, a sentence end stays on its line: the mark must not be cut.
    assert_eq!(write(&read("**One. Two.** Three.", &names())), "**One. Two.**\nThree.");
}

#[test]
fn a_line_break_ends_the_line_with_a_backslash() {
    let text = Text::plain("a\n- b");
    assert_eq!(write(&text), "a\\\n\\- b");
    assert_eq!(read("a\\\n\\- b", &names()), text);
    // The last of a text has no line after it.
    for source in ["a\n", "\n", "a\n\n"] {
        let text = Text::plain(source);
        assert_eq!(read(write(&text).trim(), &names()), text, "{source:?}");
    }
}

#[test]
fn what_is_not_markup_is_kept() {
    for source in ["2 * 3 * 4", "a ** b", "[a] and [b", "5 $ only", "x^", "~", "`open", "a @ b", "[a](b", "[a]{b"] {
        assert_eq!(read(source, &names()).to_plain(), source, "{source}");
    }
    assert_eq!(read("*open", &names()).to_plain(), "*open");
    assert_eq!(read(r"\*a\* \\ \q", &names()).to_plain(), r"*a* \ \q");
}

#[test]
fn forms_written_by_hand_or_by_older_files_are_read() {
    let underlined = read("[a]{underline} [b]{.mark} ``c`d``", &names());
    assert!(underlined.inlines()[0].as_run().unwrap().style.underline);
    assert_eq!(underlined.inlines()[2].as_run().unwrap().style.highlight, Paint::parse("#ffff00"));
    assert_eq!(underlined.inlines()[4].as_run().unwrap().text, "c`d");
    // An index mark around the word it lists.
    let marked = read("[waves]{.index}", &names());
    assert_eq!(marked.to_plain(), format!("waves{}", crate::ATOM));
    assert_eq!(write_on_one_line(&marked), r#"waves[]{.index entry="waves"}"#);
}

#[test]
fn a_language_written_without_quotes_is_read_as_pandoc_writes_it() {
    let text = read("[la vie]{lang=fr-CA}", &Names::default());
    let Some(Inline { kind: InlineKind::Run(run), .. }) = text.inlines().first() else { panic!("no run") };
    assert_eq!(run.style.language.as_deref(), Some("fr-CA"));
}

#[test]
fn spaces_at_the_edges_are_dropped_unless_they_do_not_break() {
    // A reader drops them: a file that kept them would change when it is saved again.
    assert_eq!(write(&Text::plain(" a ")), "a");
    let text = Text::plain("\u{a0}a\n\u{a0}b\u{a0}");
    assert_eq!(write(&text), "[\u{a0}]{}a\\\n[\u{a0}]{}b[\u{a0}]{}");
    assert_eq!(read(&write(&text), &names()), text);
}

#[test]
fn a_word_painted_with_a_color_of_the_theme_names_it() {
    let accent = StyleChange::Color(Some(Paint::Theme(Role::Accent)));
    let quiet = StyleChange::Highlight(Some(Paint::Theme(Role::Quiet)));
    check(vec![run("tide", &[accent, quiet])], r#"[tide]{color="accent" highlight="quiet"}"#);
}

/// What the attributes of a span and the address of a link hold is not looked at to find the bracket that closes the
/// one around them: in a note, in a link, in a tracked change, in the caption of a figure.
#[test]
fn signs_in_attributes_and_addresses_close_nothing_around_them() {
    let names = Names::default();
    let mut lost = Vec::new();
    for sign in ["[", "]", "(", ")", "{", "}", "$", "`", "@{", "\\", "\"", "![", "[a", "a]", "http://a.org/$x"] {
        let styles = [
            CharStyle { named: Some(format!("Key{sign}")), ..CharStyle::default() },
            CharStyle { link: Some(format!("http://a.org/{sign}")), ..CharStyle::default() },
            CharStyle { link: Some(format!("http://a.org/{sign}")), named: Some(sign.into()), ..CharStyle::default() },
        ];
        let changed = Revision { change: Change::Inserted, author: format!("Ana {sign}"), date: String::new() };
        let runs = styles.map(|style| Inline::run("a", style));
        let by_ana = Inline { revision: Some(changed.clone()), ..Inline::run("a", CharStyle::default()) };
        let both = Inline { revision: Some(changed), ..runs[1].clone() };
        for run in runs.into_iter().chain([by_ana, both]) {
            let inside = vec![run, plain(" and "), Inline::math("x"), plain(" (b).")];
            for text in [
                Text::from_inlines(inside.clone()),
                Text::from_inlines(vec![plain("See"), Inline::note(Text::from_inlines(inside))]),
            ] {
                let written = write_on_one_line(&text);
                let around = format!("[{written}](tank.png)");
                if read(&written, &names) != text || closing_bracket(&around) != Some(written.len() + 1) {
                    lost.push(written);
                }
            }
        }
    }
    assert!(lost.is_empty(), "{} are read otherwise:\n{}", lost.len(), lost.join("\n"));
}
