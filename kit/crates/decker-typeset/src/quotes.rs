//! The quotation marks a page prints for the straight ones that were typed.
//!
//! A person types `"word"` and `l'eau`; Typst prints “word” in English, „word“ in German, « word » in French, and
//! decides at each mark whether it opens or closes. A file for LaTeX or Word has to hold the marks themselves. They
//! are not chosen again here: the rules are those of Typst (`SmartQuoter`), so that a file says what the PDF says.

use std::borrow::Cow;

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
    let straight = Smart::Auto;
    let (mut quoter, mut before) = (SmartQuoter::new(), None);
    let mut inlines = Vec::with_capacity(text.inlines().len());
    for (inline, own) in text.inlines().iter().zip(text.languages()) {
        let mut inline = inline.clone();
        let removed = inline.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted);
        // What a tracked change removes opens and closes nothing for what stays.
        let (kept, last) = (quoter.clone(), before);
        match &mut inline.kind {
            InlineKind::Run(run) => {
                let (language, region) = split_tag(own.unwrap_or(language)).unwrap_or_else(|| ("en".into(), None));
                let language = language.parse().unwrap_or(Lang::ENGLISH);
                let region = region.and_then(|region| region.parse::<Region>().ok());
                let quotes = SmartQuotes::get(&straight, language, region, false);
                let mut printed = String::with_capacity(run.text.len());
                for letter in run.text.chars() {
                    let start = printed.len();
                    if matches!(letter, '"' | '\'') && !run.style.code {
                        printed.push_str(quoter.quote(before, &quotes, letter == '"'));
                    } else {
                        printed.push(letter);
                    }
                    let last = printed[start..].chars().rfind(|letter| !is_default_ignorable(*letter));
                    before = last.or(before);
                }
                run.text = printed;
            }
            // They print nothing in the line, or a small sign above it.
            InlineKind::Note(_) | InlineKind::IndexMark(_) => {}
            InlineKind::LineBreak => before = Some('\n'),
            _ => before = Some(ATOM),
        }
        if removed {
            (quoter, before) = (kept, last);
        }
        inlines.push(inline);
    }
    Cow::Owned(Text::from_inlines(inlines))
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
    fn the_region_chooses_too() {
        let printed = |language: &str| with_printed_quotes(&Text::plain("\"a\""), language).to_plain();
        assert_eq!((printed("de-CH").as_str(), printed("de-DE").as_str()), ("«a»", "„a“"));
        assert_eq!(printed("nl"), "“a”");
        assert_eq!(printed("not a language"), "“a”");
    }
}
