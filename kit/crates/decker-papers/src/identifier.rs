//! The identifiers of a paper: a DOI, or the number of a preprint on arXiv.
//!
//! They are found in what a person pastes (a link, a line of a reference list) and in the text
//! of the first pages of a PDF. Nothing is guessed: a text without an identifier gives none.

/// What identifies a paper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Identifier {
    /// A DOI in its plain form: `10.1017/jfm.2020.123`.
    Doi(String),
    /// An arXiv number, without its version: `2101.01234`, `hep-th/9901001`.
    Arxiv(String),
}

impl Identifier {
    /// The DOI that stands for it. arXiv gives every preprint one, so that one question to one
    /// place answers both kinds.
    ///
    /// ```
    /// use decker_papers::identifier::Identifier;
    ///
    /// assert_eq!(Identifier::Arxiv("2101.01234".into()).doi(), "10.48550/arXiv.2101.01234");
    /// ```
    #[must_use]
    pub fn doi(&self) -> String {
        match self {
            Identifier::Doi(doi) => doi.clone(),
            Identifier::Arxiv(number) => format!("10.48550/arXiv.{number}"),
        }
    }
}

/// The first identifier of a text: a DOI when there is one, else an arXiv number.
///
/// ```
/// use decker_papers::identifier::{find, Identifier};
///
/// let doi = |text: &str| find(text);
/// assert_eq!(doi("See https://doi.org/10.1000/xyz(12)3."), Some(Identifier::Doi("10.1000/xyz(12)3".into())));
/// assert_eq!(find("arXiv:2101.01234v2 [physics]"), Some(Identifier::Arxiv("2101.01234".into())));
/// assert_eq!(find("version 10.2 of 2101"), None);
/// ```
#[must_use]
pub fn find(text: &str) -> Option<Identifier> {
    doi_in(text).map(Identifier::Doi).or_else(|| arxiv_in(text).map(Identifier::Arxiv))
}

/// The first DOI of a text: `10.`, four digits or more, a slash, and what follows up to a
/// space.
fn doi_in(text: &str) -> Option<String> {
    let mut from = 0;
    while let Some(at) = text[from..].find("10.").map(|at| at + from) {
        from = at + 3;
        // `110.1234/…` is another number.
        if text[..at].chars().next_back().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            continue;
        }
        let rest = &text[at + 3..];
        let registrant = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').count();
        if registrant < 4 || !rest[registrant..].starts_with('/') {
            continue;
        }
        let ends = |c: char| c.is_whitespace() || c.is_control() || "\"<>{}|\\^`,;".contains(c);
        let suffix = &rest[registrant + 1..];
        let suffix = trimmed(&suffix[..suffix.find(ends).unwrap_or(suffix.len())]);
        if !suffix.is_empty() {
            return Some(format!("10.{}/{suffix}", &rest[..registrant]));
        }
    }
    None
}

/// The end of a DOI without the punctuation of the sentence around it. A closing bracket stays
/// when the DOI opened it.
fn trimmed(suffix: &str) -> &str {
    let mut kept = suffix;
    loop {
        let Some(last) = kept.chars().next_back() else { return kept };
        let opened = |open: char, close: char| kept.matches(open).count() >= kept.matches(close).count();
        let ends = match last {
            '.' | ':' | '\'' | '”' | '’' | '?' | '!' => true,
            ')' => !opened('(', ')'),
            ']' => !opened('[', ']'),
            _ => false,
        };
        if !ends {
            return kept;
        }
        kept = &kept[..kept.len() - last.len_utf8()];
    }
}

/// The first arXiv number of a text: after `arXiv:` or in an address of arxiv.org.
fn arxiv_in(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let marks = ["arxiv:", "arxiv.org/abs/", "arxiv.org/pdf/", "arxiv."];
    let mut found: Vec<usize> =
        marks.iter().flat_map(|mark| lower.match_indices(mark).map(|(at, found)| at + found.len())).collect();
    found.sort_unstable();
    found.into_iter().find_map(|at| arxiv_number(text[at..].trim_start()))
}

/// The arXiv number a text starts with, without its version.
fn arxiv_number(text: &str) -> Option<String> {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    // Since 2007: `2101.01234`.
    let year = digits(text);
    if year == 4 && text[4..].starts_with('.') {
        let rank = digits(&text[5..]);
        if (4..=5).contains(&rank) {
            return Some(text[..5 + rank].to_string());
        }
    }
    // Before: `hep-th/9901001`, `math.GT/0309136`.
    let (archive, rest) = text.split_once('/')?;
    let named = !archive.is_empty() && archive.chars().all(|c| c.is_ascii_alphabetic() || c == '-' || c == '.');
    (named && digits(rest) == 7).then(|| format!("{archive}/{}", &rest[..7]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_doi_is_found_whatever_is_around_it() {
        let found = |text: &str| match find(text) {
            Some(Identifier::Doi(doi)) => doi,
            other => format!("{other:?}"),
        };
        assert_eq!(found("doi:10.1017/S0022112001234567"), "10.1017/S0022112001234567");
        assert_eq!(found("(https://doi.org/10.1000/abc.12)."), "10.1000/abc.12");
        assert_eq!(found("DOI 10.1000.5/a-b_c, and more"), "10.1000.5/a-b_c");
        assert_eq!(found("[10.1000/a(1)b]"), "10.1000/a(1)b");
        assert_eq!(found("“10.1000/x”"), "10.1000/x");
        assert_eq!(found("table 10.3, then 10.12345/é"), "10.12345/é");
    }

    #[test]
    fn numbers_that_are_no_doi_are_left() {
        for text in ["", "10.", "10.1234", "10.12/abc", "110.1234/x", "10.1234/ x", "section 10.1000"] {
            assert_eq!(find(text), None, "{text}");
        }
    }

    #[test]
    fn a_preprint_is_found_by_its_number_or_its_address() {
        let found = |text: &str| match find(text) {
            Some(Identifier::Arxiv(number)) => number,
            other => format!("{other:?}"),
        };
        assert_eq!(found("https://arxiv.org/abs/2101.01234v3"), "2101.01234");
        assert_eq!(found("https://arxiv.org/pdf/0704.0001.pdf"), "0704.0001");
        assert_eq!(found("ARXIV: hep-th/9901001"), "hep-th/9901001");
        assert_eq!(found("arXiv:math.GT/0309136"), "math.GT/0309136");
        assert_eq!(find("arxiv.org/list/physics/new"), None);
        assert_eq!(find("arXiv:210.0123"), None);
    }
}
