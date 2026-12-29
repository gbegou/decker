//! The citations of decker's export, gathered with what is printed around them.
//!
//! decker's export writes a citation as text: its brackets, each entry's prefix, a link
//! to the entry in the list (`_Cite3_doe_book`, whose text is the number or the
//! authors and year), its locator, and the separators between entries:
//!
//! ```text
//! [  see   →_Cite1_doe   , p. 3   →", "   →_Cite2_roe   ]   parenthetical, numeric
//! (        →_Cite1_doe            →"; "   →_Cite2_roe   )   parenthetical, author-year
//! Doe [see →_Cite1_doe   , p. 3]                            narrative
//! →"see "  →_Cite1_doe   →" (p. 3)"  →","  →_Cite2_roe      raised numbers, without brackets
//! ```
//!
//! What is between two entries (`, `, `], [`, `], also [`, a dash) is a link to the second, and so are the words
//! before a bracket (`see [`), a place after one (` (p. 3)`) and the authors before a raised number, to the entry
//! they are said of: this tells them from the words of the sentence. Files of earlier versions have the separators
//! as plain text.
//!
//! Each piece is a run of its own. Fields read each link as a citation of one entry, those around with their words
//! as its prefix ([`linked_words`]); [`gather`] puts the pieces around back into the citation, so that what comes
//! back is one citation of its entries, with their prefixes and locators, and no text around.

use decker_text::{CharStyle, Citation, CitationForm, CitationItem, Inline, InlineKind};

/// What starts the prefix of a citation that stands for words printed around one.
const WORDS: char = '\u{1}';

/// The place of a citation of one entry whose link is raised, until it is gathered.
pub(super) const RAISED: &str = "\u{1}";

/// The space before a raised number: what is before it are the authors.
const TIED: char = '\u{a0}';

/// The signs of what is between two entries.
const BETWEEN: [char; 12] = ['[', ']', '(', ')', ',', ';', ' ', TIED, '-', '\u{2010}', '\u{2011}', '–'];

/// The prefix of a citation that stands for words printed around one.
pub(super) fn linked_words(words: &str) -> String {
    format!("{WORDS}{words}")
}

/// Cuts what a link shows into the words around an entry and what names it. Another program may make one link of two
/// that lead to the same place: `see [` and `2`.
pub(super) fn words_and_label(shown: &str) -> (&str, &str) {
    let is_around = shown.ends_with(['[', '(', ' ', TIED]) || shown.starts_with(" (");
    if is_around || shown.chars().all(|sign| BETWEEN.contains(&sign)) {
        return (shown, "");
    }
    let open = shown.rfind(['[', '(']).filter(|at| !shown[*at..].contains([']', ')'])).map(|at| at + 1);
    shown.split_at(open.unwrap_or(shown.len() - shown.trim_start_matches(BETWEEN).len()))
}

/// The elements of a paragraph with the citations of decker's export gathered. `list` has the keys of the list of
/// references in its order.
pub(super) fn gather(inlines: Vec<Inline>, list: &[&str]) -> Vec<Inline> {
    if !inlines.iter().any(|inline| matches!(inline.kind, InlineKind::Citation(_))) {
        return inlines;
    }
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    let mut at = 0;
    while at < inlines.len() {
        // Words before a citation, that nothing says to be of the sentence.
        let before = words(&inlines[at]).filter(|_| inlines.get(at + 1).is_some_and(is_citation));
        let start = at + usize::from(before.is_some());
        if inlines.get(start).is_some_and(is_citation) {
            let first = &inlines[at];
            let found = aside(before, &mut out, &inlines, start, list).or_else(|| match before {
                Some(names) if names.ends_with(TIED) => raised_in_a_sentence(&inlines, start),
                Some(_) => None,
                None => narrative(&mut out, &inlines, start),
            });
            if let Some((citation, end)) = found {
                out.push(Inline { kind: InlineKind::Citation(citation), ..first.clone() });
                at = end;
                continue;
            }
        }
        // Words whose citation is gone are words.
        out.push(words(&inlines[at]).map_or_else(|| inlines[at].clone(), |said| printed_at(&inlines[at], said)));
        at += 1;
    }
    out
}

/// The words around a citation that an element stands for.
fn words(inline: &Inline) -> Option<&str> {
    let InlineKind::Citation(citation) = &inline.kind else { return None };
    citation.items.first()?.prefix.strip_prefix(WORDS)
}

/// Words in the place of an element, in its tracked change and under its comments.
fn printed_at(inline: &Inline, words: &str) -> Inline {
    let run = Inline::run(words, CharStyle::default());
    Inline { kind: run.kind, ..inline.clone() }
}

/// Whether an element is a citation of one entry, not gathered yet.
pub(super) fn is_citation(inline: &Inline) -> bool {
    words(inline).is_none() && matches!(&inline.kind, InlineKind::Citation(citation) if citation.items.len() == 1)
}

/// The characters of a run, or `None` for an atom.
fn text(inline: &Inline) -> Option<&str> {
    match &inline.kind {
        InlineKind::Run(run) => Some(run.text.as_str()),
        _ => None,
    }
}

/// The item of a citation of one entry.
fn item(inline: &Inline) -> Option<CitationItem> {
    let InlineKind::Citation(citation) = &inline.kind else { return None };
    let mut item = citation.items.first()?.clone();
    if item.locator == RAISED {
        item.locator.clear();
    }
    Some(item)
}

/// Whether an element is a raised number, which has no bracket.
fn is_raised(inline: &Inline) -> bool {
    matches!(&inline.kind, InlineKind::Citation(citation) if citation.items.iter().all(|item| item.locator == RAISED))
}

/// How a citation starts.
struct Opening {
    /// Its bracket; `None` for raised numbers.
    bracket: Option<&'static str>,
    /// The words before its first entry.
    prefix: String,
    /// How many elements before the entry it takes.
    taken: usize,
}

/// A citation aside from the sentence, starting with the entry at `at`, after the words `before` it when they are a
/// link. The opening bracket and a prefix that is not a link are at the end of `out`, which loses them. Gives the
/// citation and where the text after it starts; `None` when what is around does not match.
fn aside(
    before: Option<&str>,
    out: &mut Vec<Inline>,
    inlines: &[Inline],
    at: usize,
    list: &[&str],
) -> Option<(Citation, usize)> {
    let opening = match (before, is_raised(&inlines[at])) {
        (None, true) => Opening { bracket: None, prefix: String::new(), taken: 0 },
        (Some(before), true) => {
            let prefix = before.strip_suffix(' ')?.to_string();
            Opening { bracket: None, prefix, taken: 0 }
        }
        _ => opening(before, out)?,
    };
    let open = opening.bracket.unwrap_or_default();
    let close = match open {
        "(" => ")",
        "[" => "]",
        _ => "",
    };
    let mut items: Vec<CitationItem> = Vec::new();
    let mut prefix = opening.prefix;
    let mut is_range = false;
    let mut next = at;
    loop {
        let mut cited = item(inlines.get(next).filter(|inline| is_citation(inline))?)?;
        if is_range {
            items.extend(skipped(list, items.last(), &cited));
        }
        cited.prefix = std::mem::take(&mut prefix);
        next += 1;
        // `, also ` is before the next entry, and ends with a space. After a raised number, this is the sentence.
        let place = inlines.get(next).and_then(text).filter(|_| !close.is_empty());
        let place = place.filter(|after| after.starts_with(", ") && !after.ends_with(' '));
        if let Some(place) = place {
            cited.locator = place[2..].to_string();
            next += 1;
        }
        let closes = !close.is_empty() && inlines.get(next).and_then(text) == Some(close);
        // A place after the bracket, or after a raised number.
        let place = inlines.get(next + usize::from(closes)).and_then(words);
        if let Some(place) = place.and_then(|place| place.strip_prefix(" (")?.strip_suffix(')')) {
            cited.locator = place.to_string();
            next += 1;
        }
        next += usize::from(closes);
        items.push(cited);
        let after = inlines.get(next).filter(|_| inlines.get(next + 1).is_some_and(is_citation));
        let joined = match after.and_then(words) {
            Some(between) => between_two(between, close, open),
            None if closes || close.is_empty() => None,
            None => after.and_then(text).and_then(|between| older_between_two(between, close, open)),
        };
        match joined {
            Some((words, range)) => (prefix, is_range) = (words, range),
            None if closes || close.is_empty() => break,
            None => return None,
        }
        next += 1;
    }
    // A raised number alone, which nothing is around, is a citation already.
    out.truncate(out.len() - opening.taken);
    Some((Citation { items, form: CitationForm::Parenthetical }, next))
}

/// What is between two entries, as a link: the words before the second, and whether those between them in the list
/// are cited too, `[1]–[3]`. `None` when it isn't that.
fn between_two(between: &str, close: &str, open: &str) -> Option<(String, bool)> {
    let inside = between.strip_prefix(close).unwrap_or(between);
    let inside = inside.strip_suffix(open).unwrap_or(inside).trim_start();
    let words = inside.trim_start_matches([',', ';', '-', '\u{2010}', '\u{2011}', '–']);
    let is_range = inside.starts_with(['-', '\u{2010}', '\u{2011}', '–']);
    Some((words.trim().to_string(), is_range))
}

/// The same as earlier versions wrote it, as plain text: `; also `, or `], also [`.
fn older_between_two(between: &str, close: &str, open: &str) -> Option<(String, bool)> {
    let words = between.strip_prefix(close).and_then(|words| words.strip_suffix(open)).unwrap_or(between);
    let words = words.strip_prefix("; ").or_else(|| words.strip_prefix(", "))?;
    let prefix = if words.is_empty() { String::new() } else { words.strip_suffix(' ')?.to_string() };
    Some((prefix, false))
}

/// The entries a range leaves out, from the one before it to the `next`: those between them in the list.
fn skipped(list: &[&str], last: Option<&CitationItem>, next: &CitationItem) -> Vec<CitationItem> {
    let rank = |key: &str| list.iter().position(|known| *known == key);
    let ends = last.and_then(|last| Some((rank(&last.key)?, rank(&next.key)?)));
    let between = ends.and_then(|(from, to)| list.get(from + 1..to)).unwrap_or_default();
    between.iter().map(|key| CitationItem { key: (*key).to_string(), ..CitationItem::default() }).collect()
}

/// How the citation of the entry after `out` starts, with the words `before` it when they are a link.
fn opening(before: Option<&str>, out: &[Inline]) -> Option<Opening> {
    let bracket = |words: &str| match words {
        "(" => Some("("),
        "[" => Some("["),
        _ => None,
    };
    let last = out.last().and_then(text);
    if let Some(before) = before {
        let cut = before.len().checked_sub(1).and_then(|at| before.split_at_checked(at));
        if let Some((words, open)) = cut.and_then(|(words, open)| Some((words, bracket(open)?))) {
            return Some(Opening { bracket: Some(open), prefix: words.trim_end().to_string(), taken: 0 });
        }
        // `(`, then `see ` as a link; or `see ` alone, before a raised number.
        let prefix = before.strip_suffix(' ')?.to_string();
        let open = last.and_then(bracket);
        return Some(Opening { bracket: open, prefix, taken: usize::from(open.is_some()) });
    }
    if let Some(open) = last.and_then(bracket) {
        return Some(Opening { bracket: Some(open), prefix: String::new(), taken: 1 });
    }
    let first = out.len().checked_sub(2).and_then(|at| out.get(at)).and_then(text).and_then(bracket);
    match (first, last.and_then(|words| words.strip_suffix(' '))) {
        (Some(open), Some(words)) => Some(Opening { bracket: Some(open), prefix: words.to_string(), taken: 2 }),
        // Text with a bracket before the entry is that of a citation in the sentence.
        _ if last.is_some_and(|words| words.trim_end_matches(' ').rfind(['[', '(']) > words.rfind([']', ')'])) => None,
        _ => Some(Opening { bracket: None, prefix: String::new(), taken: 0 }),
    }
}

/// Citations in the sentence by raised numbers, after the link of their authors: `Doe¹ (p. 3); Roe²`.
fn raised_in_a_sentence(inlines: &[Inline], at: usize) -> Option<(Citation, usize)> {
    let mut items = Vec::new();
    let mut next = at;
    loop {
        let mut cited = item(inlines.get(next).filter(|inline| is_citation(inline))?)?;
        next += 1;
        let place = inlines.get(next).and_then(words).and_then(|place| place.strip_prefix(" (")?.strip_suffix(')'));
        if let Some(place) = place {
            cited.locator = place.to_string();
            next += 1;
        }
        items.push(cited);
        let is_next = |words: &str| words.starts_with("; ") && words.ends_with(TIED);
        match inlines.get(next).and_then(words) {
            Some(words) if is_next(words) && inlines.get(next + 1).is_some_and(is_citation) => next += 1,
            _ => break,
        }
    }
    Some((Citation { items, form: CitationForm::Narrative }, next))
}

/// A narrative citation of the entry at `at`: "Doe [see" at the end of the run before,
/// ", p. 3]" after; entries set apart by "; " make one citation. `out` loses the bracket
/// and the prefix, and keeps the authors' names.
fn narrative(out: &mut Vec<Inline>, inlines: &[Inline], at: usize) -> Option<(Citation, usize)> {
    let mut items = Vec::new();
    let mut next = at;
    let mut cut_before: Vec<String> = Vec::new();
    loop {
        let before = if next == at { out.last().and_then(text)? } else { inlines.get(next - 1).and_then(text)? };
        let (names, prefix) = split_narrative(before)?;
        cut_before.push(names);
        let mut cited = item(inlines.get(next).filter(|inline| is_citation(inline))?)?;
        cited.prefix = prefix;
        let after = inlines.get(next + 1).and_then(text)?;
        let close = after.strip_suffix(']').or_else(|| after.strip_suffix(')'))?;
        cited.locator = close.strip_prefix(", ").unwrap_or(close).to_string();
        next += 2;
        // `Doe [1] (p. 3)`: the place is after the bracket, a link.
        let place = inlines.get(next).and_then(words).and_then(|place| place.strip_prefix(" (")?.strip_suffix(')'));
        if let Some(place) = place {
            cited.locator = place.to_string();
            next += 1;
        }
        items.push(cited);
        // Another entry: "; " then "Roe [" in one run.
        match inlines.get(next).and_then(text) {
            Some("; ") if inlines.get(next + 2).is_some_and(is_citation) => next += 2,
            _ => break,
        }
    }
    // Only the names of the first entry stay in the text, before the citation.
    if let (Some(last), Some(names)) = (out.last_mut(), cut_before.first()) {
        if let InlineKind::Run(run) = &mut last.kind {
            run.text = names.clone();
        }
    }
    if out.last().and_then(text).is_some_and(str::is_empty) {
        out.pop();
    }
    Some((Citation { items, form: CitationForm::Narrative }, next))
}

/// The prefix after a narrative citation's bracket: "Doe [see " has the prefix "see".
/// The authors' names before the bracket are left out: decker prints them.
fn split_narrative(words: &str) -> Option<(String, String)> {
    let at = words.rfind(" [").or_else(|| words.rfind(" ("))?;
    let prefix = words[at + 2..].trim_end().to_string();
    Some((String::new(), prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use decker_text::Text;

    /// A run of words.
    fn words(text: &str) -> Inline {
        Inline::run(text, CharStyle::default())
    }

    /// A citation of one entry, as fields read it.
    fn cited(key: &str) -> Inline {
        let item = CitationItem { key: key.to_string(), prefix: String::new(), locator: String::new() };
        Inline::new(InlineKind::Citation(Citation { items: vec![item], form: CitationForm::Parenthetical }))
    }

    #[test]
    fn brackets_prefixes_and_locators_come_back_in_the_citation() {
        let inlines = vec![
            words("As shown "),
            words("["),
            words("see "),
            cited("doe"),
            words(", p. 3"),
            words(", "),
            cited("roe"),
        ];
        let mut inlines = inlines;
        inlines.push(words("]"));
        inlines.push(words("."));
        let text = Text::from_inlines(gather(inlines, &[]));
        let atoms: Vec<&Inline> = text.inlines().iter().collect();
        assert_eq!(text.to_plain(), "As shown \u{fffc}.");
        let InlineKind::Citation(citation) = &atoms[1].kind else { panic!("a citation") };
        assert_eq!(citation.items.len(), 2);
        assert_eq!((citation.items[0].prefix.as_str(), citation.items[0].locator.as_str()), ("see", "p. 3"));
        assert_eq!(citation.items[1].key, "roe");
    }

    #[test]
    fn words_inside_the_brackets_go_to_the_entry_after_them() {
        let inlines = vec![words("("), cited("doe"), words(", also "), cited("roe"), words(", p. 3"), words(")")];
        let text = Text::from_inlines(gather(inlines, &[]));
        let InlineKind::Citation(citation) = &text.inlines()[0].kind else { panic!("a citation") };
        let [first, second] = citation.items.as_slice() else { panic!("two entries") };
        assert_eq!((first.locator.as_str(), second.prefix.as_str(), second.locator.as_str()), ("", "also", "p. 3"));
    }

    #[test]
    fn words_between_two_brackets_are_those_of_the_second_entry() {
        let mut before = cited("doe");
        let InlineKind::Citation(citation) = &mut before.kind else { panic!("a citation") };
        citation.items[0].prefix = linked_words("see [");
        let inlines = vec![before, cited("doe"), words("], also ["), cited("roe"), words("]")];
        let text = Text::from_inlines(gather(inlines, &[]));
        let InlineKind::Citation(citation) = &text.inlines()[0].kind else { panic!("a citation") };
        let words: Vec<&str> = citation.items.iter().map(|item| item.prefix.as_str()).collect();
        assert_eq!((text.inlines().len(), words), (1, vec!["see", "also"]));
    }
}
