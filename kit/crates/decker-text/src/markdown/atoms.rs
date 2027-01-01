//! How each atom, and plain characters, are written in Markdown.
//!
//! It promises that what is written reads back the same: a character that Markdown would take for a
//! sign gets a backslash, and only then, so that the file stays pleasant to read.

use crate::inline::{Acronym, AcronymForm, Citation, CitationForm, IndexMark, Reference, ReferenceForm};

use crate::label_kinds::kind_of_label;

use super::attrs::Attrs;
use super::keys;

/// The characters that always take a backslash in ordinary text, because Markdown gives
/// them a meaning: emphasis, code, formulas, brackets, raised and lowered text, tags.
const SPECIAL: [char; 9] = ['\\', '*', '`', '$', '[', ']', '^', '~', '<'];

/// Puts a backslash before each backslash and each of the characters given.
pub(super) fn escape(text: &str, special: &[char]) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\\' || special.contains(&c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// Writes ordinary characters, with a backslash where Markdown would read something else.
/// Also gives where the spaces are in the result, for the writer to choose line breaks
/// among them; inside raised or lowered text (`in_script`) a space is written `\ `, as
/// pandoc asks, and is not listed.
///
/// Two characters are escaped only where they could be misread, to keep e-mail addresses
/// and names such as `snake_case` as they are: `@` unless a letter or digit comes before,
/// and `_` unless it sits between two letters or digits.
pub(super) fn escape_text(text: &str, in_script: bool) -> (String, Vec<usize>) {
    let mut escaped = String::with_capacity(text.len());
    let mut spaces = Vec::new();
    let mut previous: Option<char> = None;
    // `peekable` lets the loop look at the next character without taking it.
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let after_word = previous.is_some_and(char::is_alphanumeric);
        let before_word = chars.peek().is_some_and(|next| next.is_alphanumeric());
        let needs_backslash = match c {
            '@' => !after_word,
            '_' => !(after_word && before_word),
            ' ' => in_script,
            _ => SPECIAL.contains(&c),
        };
        if needs_backslash {
            escaped.push('\\');
        } else if c == ' ' {
            spaces.push(escaped.len());
        }
        escaped.push(c);
        previous = Some(c);
    }
    (escaped, spaces)
}

/// Where a backslash must go in a text that starts a line, so that Markdown does not read
/// the line as a heading, a quotation, a list item, a table or a fence; `None` when the
/// text is safe. For `1. text` the backslash goes before the full stop.
pub(super) fn line_start_guard(text: &str) -> Option<usize> {
    let first = text.chars().next()?;
    if matches!(first, '#' | '>' | '+' | '-' | '|' | ':' | '=') {
        return Some(0);
    }
    // A number, then `.` or `)`, then a space or the end, starts a numbered list.
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let mut after = text[digits..].chars();
    let marker = matches!(after.next(), Some('.' | ')')) && matches!(after.next(), Some(' ') | None);
    (digits > 0 && marker).then_some(digits)
}

/// How an atom that names something with `@` is written.
pub(super) enum Written {
    /// As a bare name in the sentence: `@name`, or `-@name` with `minus`.
    Bare {
        /// Whether a hyphen comes before the `@`.
        minus: bool,
        /// What the `@` names: the key of an entry cited, or the label referred to.
        name: String,
    },
    /// As a bare name followed by its locator in brackets: `@name [p. 3]`.
    BareWithLocator {
        /// The key of the entry cited.
        name: String,
        /// The locator, already escaped.
        locator: String,
    },
    /// As markup that stands by itself.
    Markup(String),
}

/// Writes a formula between dollars. The source is Typst's and is written as it is, on one
/// line and without spaces at its ends (which would make it a displayed formula). An empty
/// formula is written as an empty Typst string, so that the dollars are not read as the
/// start of a displayed one.
pub(super) fn math(source: &str) -> String {
    match math_source(source).as_str() {
        "" => String::from("$\"\"$"),
        trimmed => format!("${trimmed}$"),
    }
}

/// The source of a formula as it stands between dollars: on one line, without spaces at
/// its ends. A space after a backslash at the end is Typst's escaped space and stays, or
/// the backslash would swallow the closing dollar.
pub(super) fn math_source(source: &str) -> String {
    let source = source.replace('\n', " ");
    let trimmed = source.trim();
    let backslashes = trimmed.chars().rev().take_while(|c| *c == '\\').count();
    let cut_space = source.trim_start().len() > trimmed.len();
    if backslashes % 2 == 1 && cut_space {
        format!("{trimmed} ")
    } else {
        trimmed.to_string()
    }
}

/// Escapes the words around a citation key.
fn citation_words(words: &str) -> String {
    escape(&words.replace('\n', " "), &[';', '[', ']', '@'])
}

/// Writes a citation: `@key` and `@key [p. 3]` in the sentence, `[see @key, p. 3; @other]`
/// aside from it, `[-@key]` without the author.
///
/// Markdown can say "in the sentence" for one entry without words before it only: any
/// other citation is written in brackets.
///
/// A key that starts as a label does (`eq:0`) and stands alone would be read back as a cross-reference: what is
/// written then goes in a span that says it is a citation, `[[@eq:0]]{.cite}`, `[@eq:0]{.cite}` in the sentence.
pub(super) fn citation(citation: &Citation) -> Written {
    let written = plain_citation(citation);
    let [item] = citation.items.as_slice() else {
        // Several labels in brackets are a reference, too.
        let mut items = citation.items.iter();
        let is_plain = items.clone().all(|item| item.prefix.is_empty() && item.locator.is_empty());
        let as_labels = is_plain && items.next().is_some_and(|item| kind_of_label(&item.key).is_some());
        return match written {
            Written::Markup(markup) if as_labels => Written::Markup(format!("[{markup}]{{.cite}}")),
            other => other,
        };
    };
    if !item.prefix.is_empty() || kind_of_label(&item.key).is_none() {
        return written;
    }
    let name = keys::write_name(&item.key);
    match written {
        Written::Bare { .. } => Written::Markup(format!("[{name}]{{.cite}}")),
        Written::BareWithLocator { locator, .. } => Written::Markup(format!("[{name} [{locator}]]{{.cite}}")),
        // With a locator, brackets are a citation whatever the key is.
        Written::Markup(markup) if item.locator.is_empty() => Written::Markup(format!("[{markup}]{{.cite}}")),
        other => other,
    }
}

/// A citation as it is written when nothing else can be meant.
fn plain_citation(citation: &Citation) -> Written {
    if let (CitationForm::Narrative, [item]) = (citation.form, citation.items.as_slice()) {
        if item.prefix.is_empty() && item.locator.is_empty() {
            return Written::Bare { minus: false, name: item.key.clone() };
        }
        if item.prefix.is_empty() {
            return Written::BareWithLocator { name: item.key.clone(), locator: citation_words(&item.locator) };
        }
    }
    let minus = if citation.form == CitationForm::YearOnly { "-" } else { "" };
    let mut items = Vec::new();
    for item in &citation.items {
        let mut written = String::new();
        if !item.prefix.is_empty() {
            written.push_str(&format!("{} ", citation_words(&item.prefix)));
        }
        written.push_str(&format!("{minus}{}", keys::write_name(&item.key)));
        if !item.locator.is_empty() {
            written.push_str(&format!(", {}", citation_words(&item.locator)));
        }
        items.push(written);
    }
    Written::Markup(format!("[{}]", items.join("; ")))
}

/// Writes a cross-reference: `@label` for what the layout says, `-@label` for the number alone, a span with a class
/// for the other forms: `[@label]{.parens}`, `[@label]{.page}`. Several labels are in brackets: `[@fig:a; @fig:b]`.
pub(super) fn reference(reference: &Reference) -> Written {
    let minus = reference.form == ReferenceForm::Number;
    let class = reference.form.class();
    if reference.more.is_empty() && class.is_empty() {
        return Written::Bare { minus, name: reference.label.clone() };
    }
    let sign = if minus { "-" } else { "" };
    let names: Vec<String> = reference.labels().map(|label| format!("{sign}{}", keys::write_name(label))).collect();
    let class = if class.is_empty() { String::new() } else { format!("{{.{class}}}") };
    Written::Markup(format!("[{}]{class}", names.join("; ")))
}

/// Writes an acronym in a form that needs markup, `[@key]{.short}`; `None` for the
/// automatic form, which is the bare `@key`.
pub(super) fn acronym(acronym: &Acronym) -> Option<String> {
    let class = match acronym.form {
        AcronymForm::Auto => return None,
        AcronymForm::Short => "short",
        AcronymForm::Long => "long",
        AcronymForm::Plural => "plural",
    };
    Some(format!("[{}]{{.{class}}}", keys::write_name(&acronym.key)))
}

/// The sign that separates the levels of an index entry, as in LaTeX: `tide!spring`.
pub(super) const INDEX_LEVELS: char = '!';

/// Writes an index mark: an empty span, `[]{.index entry="tide!spring"}`.
pub(super) fn index_mark(mark: &IndexMark) -> String {
    let mut attrs = Attrs::default();
    attrs.class("index");
    attrs.pair("entry", &mark.entry.join(&INDEX_LEVELS.to_string()));
    format!("[]{}", attrs.write())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_of_markdown_take_a_backslash() {
        assert_eq!(
            escape_text(r"2 * 3 [a] $5 a\b <b> x^2 ~1 `c`", false).0,
            r"2 \* 3 \[a\] \$5 a\\b \<b> x\^2 \~1 \`c\`"
        );
    }

    #[test]
    fn addresses_and_underscores_inside_words_stay_as_they_are() {
        assert_eq!(escape_text("ana@x.org snake_case", false).0, "ana@x.org snake_case");
        assert_eq!(escape_text("@home _x_ a_ _b", false).0, r"\@home \_x\_ a\_ \_b");
    }

    #[test]
    fn spaces_are_listed_unless_the_text_is_raised() {
        assert_eq!(escape_text(r"a \ b", false), (r"a \\ b".to_string(), vec![1, 4]));
        assert_eq!(escape_text("a b", true), (r"a\ b".to_string(), vec![]));
    }

    #[test]
    fn a_line_cannot_start_as_a_block() {
        for (text, at) in [
            ("# a", Some(0)),
            ("- a", Some(0)),
            ("12. a", Some(2)),
            ("3) a", Some(1)),
            ("4.", Some(1)),
            ("| a", Some(0)),
        ] {
            assert_eq!(line_start_guard(text), at, "{text}");
        }
        for safe in ["a", "12 a", "1.5 m", "2)x", "", "é"] {
            assert_eq!(line_start_guard(safe), None, "{safe}");
        }
    }
}
