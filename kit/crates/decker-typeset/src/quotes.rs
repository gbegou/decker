//! The quotation marks a page prints for the straight ones that were typed.
//!
//! A person types `"word"` and `l'eau`; Typst prints “word” in English, „word“ in German, « word » in French, and
//! decides at each mark whether it opens or closes. A file for LaTeX or Word has to hold the marks themselves. They
//! are not chosen again here: the rules are those of Typst (`SmartQuoter`), so that a file says what the PDF says. What
//! is surely an apostrophe is known before Typst is asked, here as on the pages (`decker_text::language::apostrophes`).

use std::borrow::Cow;

use decker_text::language::apostrophes;
use decker_text::{Change, InlineKind, Text};
use typst::foundations::Smart;
use typst::text::{is_default_ignorable, Lang, Region, SmartQuoter, SmartQuotes};

use crate::write::split_tag;

/// What stands for a formula or a citation before a mark, as in Typst.
const ATOM: char = '\u{fffc}';

/// A text with the quotation marks that the pages print for `"` and `'`, in the language of each passage; `language`
/// is that of the others. Code keeps its straight marks, on the pages too.
///
/// ```
/// use decker_text::Text;
/// use decker_typeset::with_printed_quotes;
///
/// let printed = |text: &str, language: &str| with_printed_quotes(&Text::plain(text), language).to_plain();
/// assert_eq!(printed("\"Auto\" und (\"unter\")", "de"), "„Auto“ und („unter“)");
/// assert_eq!(printed("It's a \"word\", 5\" long", "en"), "It’s a “word”, 5″ long");
/// assert_eq!(printed("L'\"eau\"", "fr"), "L’«\u{202f}eau\u{202f}»");
/// ```
pub fn with_printed_quotes<'t>(text: &'t Text, language: &str) -> Cow<'t, Text> {
    let has_marks = |kind: &InlineKind| matches!(kind, InlineKind::Run(run) if run.text.contains(['"', '\'']));
    if !text.inlines().iter().any(|inline| has_marks(&inline.kind)) {
        return Cow::Borrowed(text);
    }
    let words = |rank: usize| Some(text.inlines().get(rank)?.as_run()?.text.as_str());
    let mut marks = Marks { quoter: SmartQuoter::new(), before: None };
    let mut inlines = Vec::with_capacity(text.inlines().len());
    for (rank, (inline, own)) in text.inlines().iter().zip(text.languages()).enumerate() {
        let mut inline = inline.clone();
        let is_removed = inline.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted);
        let kept = marks.clone();
        match &mut inline.kind {
            InlineKind::Run(run) if run.style.code => marks.pass(&run.text),
            InlineKind::Run(run) => {
                let language = own.unwrap_or(language);
                // A word can be cut in two runs, one of them in bold: an apostrophe is known from both.
                let last = rank.checked_sub(1).and_then(words).and_then(|words| words.chars().next_back());
                let next = words(rank + 1).and_then(|words| words.chars().next());
                let typed = apostrophes(&run.text, last, next, language);
                run.text = marks.printed(&typed, language);
            }
            // They print nothing in the line, or a small sign above it.
            InlineKind::Note(_) | InlineKind::IndexMark(_) => {}
            InlineKind::LineBreak => marks.before = Some('\n'),
            _ => marks.before = Some(ATOM),
        }
        // What a tracked change removes opens and closes nothing for what stays.
        if is_removed {
            marks = kept;
        }
        inlines.push(inline);
    }
    Cow::Owned(Text::from_inlines(inlines))
}

/// Where the reading of a text is: what the next mark is chosen from.
#[derive(Debug, Clone)]
struct Marks {
    /// The quotations open so far, as Typst counts them.
    quoter: SmartQuoter,
    /// The last character that prints something; `None` at the start of the text.
    before: Option<char>,
}

impl Marks {
    /// Words with the marks their language prints, which go after all that was read so far.
    fn printed(&mut self, words: &str, language: &str) -> String {
        let (language, region) = split_tag(language).unwrap_or_else(|| ("en".into(), None));
        let language = language.parse().unwrap_or(Lang::ENGLISH);
        let region = region.and_then(|region| region.parse::<Region>().ok());
        let quotes = SmartQuotes::get(&Smart::Auto, language, region, false);
        let mut printed = String::with_capacity(words.len());
        for letter in words.chars() {
            let start = printed.len();
            if matches!(letter, '"' | '\'') {
                printed.push_str(self.quoter.quote(self.before, &quotes, letter == '"'));
            } else {
                printed.push(letter);
            }
            self.pass(&printed[start..]);
        }
        printed
    }

    /// Goes past words that are printed as they are.
    fn pass(&mut self, words: &str) {
        let last = words.chars().rfind(|letter| !is_default_ignorable(*letter));
        self.before = last.or(self.before);
    }
}

/// The same for a text without styles, such as the name of a theorem.
///
/// ```
/// assert_eq!(decker_typeset::printed_quotes("Stokes' \"law\"", "de"), "Stokes’ „law“");
/// ```
pub fn printed_quotes(text: &str, language: &str) -> String {
    with_printed_quotes(&Text::plain(text), language).to_plain()
}

/// The other way: a text with the straight marks a person would type for the marks it has, for a file that comes back
/// from PowerPoint. What the pages print does not change: a text whose marks are not those its language prints is given
/// back as it is (a quotation in the marks of another language, a straight mark that was meant).
///
/// ```
/// use decker_text::Text;
/// use decker_typeset::with_typed_quotes;
///
/// let typed = |text: &str, language: &str| with_typed_quotes(&Text::plain(text), language).to_plain();
/// assert_eq!(typed("„Auto“, it’s", "de"), "\"Auto\", it's");
/// assert_eq!(typed("“Auto”", "de"), "“Auto”");
/// ```
pub fn with_typed_quotes<'t>(text: &'t Text, language: &str) -> Cow<'t, Text> {
    let words = |text: &Text, rank: usize| text.inlines()[rank].as_run().map(|run| run.text.clone());
    // “ and ” are the first marks of some languages, and those inside « » in others: `"` or `'`, for each run, since
    // a paragraph can have both languages.
    let mut marks = vec!['"'; text.inlines().len()];
    for rank in 0..marks.len() {
        if !words(text, rank).is_some_and(|words| words.contains(['“', '”', '„'])) {
            continue;
        }
        let printed = with_printed_quotes(&typed_text(text, &marks), language).into_owned();
        if words(&printed, rank) != words(text, rank) {
            marks[rank] = '\'';
        }
    }
    let typed = typed_text(text, &marks);
    let is_same = *with_printed_quotes(&typed, language) == *text;
    if is_same {
        Cow::Owned(typed)
    } else {
        Cow::Borrowed(text)
    }
}

/// A text with straight marks, and the one that “ and ” become in each of its elements.
fn typed_text(text: &Text, marks: &[char]) -> Text {
    let inlines = text.inlines().iter().zip(marks).map(|(inline, mark)| {
        let mut inline = inline.clone();
        if let InlineKind::Run(run) = &mut inline.kind {
            run.text = typed(&run.text, *mark);
        }
        inline
    });
    Text::from_inlines(inlines.collect())
}

/// The characters with a straight mark for each mark of any language, `curved` for “ and ”. In French a narrow space
/// goes with the mark.
fn typed(text: &str, curved: char) -> String {
    let marks = text.replace("«\u{202f}", "\"").replace("\u{202f}»", "\"");
    let typed = marks.chars().map(|letter| match letter {
        '“' | '”' | '„' => curved,
        '‟' | '«' | '»' | '″' => '"',
        '‘' | '’' | '‚' | '‛' | '‹' | '›' | '′' => '\'',
        other => other,
    });
    typed.collect()
}

#[cfg(test)]
mod tests {
    use decker_text::{CharStyle, Inline};

    use super::*;

    #[test]
    fn a_mark_sees_what_is_before_it_in_the_sentence() {
        let bold = CharStyle { bold: true, ..CharStyle::default() };
        let code = CharStyle { code: true, ..CharStyle::default() };
        let german = CharStyle { language: Some("de".into()), ..CharStyle::default() };
        let text = Text::from_inlines(vec![
            Inline::run("\"the ", CharStyle::default()),
            Inline::run("tank", bold),
            Inline::run("\", ", CharStyle::default()),
            Inline::run("a = \"b\"", code),
            Inline::run(" and \"", CharStyle::default()),
            Inline::math("x"),
            Inline::run("\" or ", CharStyle::default()),
            Inline::run("\"Auto\"", german),
        ]);
        let printed = with_printed_quotes(&text, "en-GB").to_plain();
        assert_eq!(printed, "“the tank”, a = \"b\" and “\u{fffc}” or „Auto“");
    }

    #[test]
    fn the_marks_printed_go_back_to_those_typed() {
        let languages = ["en", "de", "de-CH", "fr", "nl", "es", "sv", "ru", "it"];
        for (language, words) in languages
            .iter()
            .flat_map(|one| ["It's \"the 'deep' tank\"", "l'\"eau\" (\"a\")", "5\" x"].map(|words| (one, words)))
        {
            let text = Text::plain(words);
            let printed = with_printed_quotes(&text, language).into_owned();
            assert_eq!(with_typed_quotes(&printed, language).to_plain(), words, "{language}");
        }
        // Meant straight in a file made elsewhere: it stays.
        let mixed = Text::plain("\"a\" and “b”");
        assert_eq!(with_typed_quotes(&mixed, "en").to_plain(), "\"a\" and “b”");
    }

    #[test]
    fn a_year_cut_short_opens_no_quotation() {
        for (language, typed, printed) in [
            (
                "it",
                "Gli anni '90 e l'arte di un po' d'acqua, \"l'oro\".",
                "Gli anni ’90 e l’arte di un po’ d’acqua, «l’oro».",
            ),
            ("fr", "L'été '90 et l'eau, \"l'or '68\".", "L’été ’90 et l’eau, «\u{202f}l’or ’68\u{202f}»."),
            ("es", "Los '80 y \"los '90\"", "Los ’80 y «los ’90»"),
            ("de", "Die '90er, \"wie geht's\" und 'so'", "Die ’90er, „wie geht’s“ und ‚so‘"),
            ("en", "The '90s, 'the tank's 80's' and \"it's '99\"", "The ’90s, ‘the tank’s 80’s’ and “it’s ’99”"),
            ("nl", "'s Avonds in '90, 'zo is 't hier', 't", "’s Avonds in ’90, ‘zo is ’t hier’, ’t"),
        ] {
            assert_eq!(printed_quotes(typed, language), printed, "{language}");
        }
    }

    #[test]
    fn the_region_chooses_too() {
        let printed = |language: &str| with_printed_quotes(&Text::plain("\"a\""), language).to_plain();
        assert_eq!((printed("de-CH").as_str(), printed("de-DE").as_str()), ("«a»", "„a“"));
        assert_eq!(printed("nl"), "“a”");
        assert_eq!(printed("not a language"), "“a”");
    }
}
