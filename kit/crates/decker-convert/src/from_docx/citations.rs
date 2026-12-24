//! The citations of decker's export, gathered with what is printed around them.
//!
//! decker's export writes a citation as text: its brackets, each entry's prefix, a link
//! to the entry in the list (`_Cite3_doe_book`, whose text is the number or the
//! authors and year), its locator, and the separators between entries:
//!
//! ```text
//! [  see   →_Cite1_doe   , p. 3   ,   →_Cite2_roe   ]       parenthetical, numeric
//! (        →_Cite1_doe            ;   →_Cite2_roe   )       parenthetical, author-year
//! Doe [see →_Cite1_doe   , p. 3]                            narrative
//! ```
//!
//! In a style that puts its brackets around each entry, the words are before them. `see [` is then one
//! piece, a link to the entry as well, which tells its words from those of the sentence: Fields read it as a
//! citation that has a prefix already. Between two entries, `], also [` is one piece.
//!
//! Each piece is a run of its own. Fields read each link as a citation of one entry;
//! [`gather`] puts the pieces around back into the citation, so that what comes back is
//! one citation of its entries, with their prefixes and locators, and no text around.

use decker_text::{CharStyle, Citation, CitationForm, CitationItem, Inline, InlineKind};

/// The elements of a paragraph with the citations of decker's export gathered.
pub(super) fn gather(inlines: Vec<Inline>) -> Vec<Inline> {
    if !inlines.iter().any(|inline| matches!(inline.kind, InlineKind::Citation(_))) {
        return inlines;
    }
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    let mut at = 0;
    while at < inlines.len() {
        if let Some((words, open)) = words_before(&inlines[at]) {
            let [words, open] = [format!("{words} "), open.to_string()].map(|words| printed_at(&inlines[at], &words));
            // In the order of the styles that have the words inside.
            let mut opened = vec![open.clone(), words.clone()];
            match parenthetical(&mut opened, &inlines, at + 1) {
                Some((citation, end)) => {
                    out.push(citation);
                    at = end;
                }
                None => {
                    out.extend([words, open]);
                    at += 1;
                }
            }
            continue;
        }
        if is_citation(&inlines[at]) {
            if let Some((citation, end)) = parenthetical(&mut out, &inlines, at) {
                out.push(citation);
                at = end;
                continue;
            }
            if let Some((citation, end)) = narrative(&mut out, &inlines, at) {
                out.push(citation);
                at = end;
                continue;
            }
        }
        out.push(inlines[at].clone());
        at += 1;
    }
    out
}

/// The words of a link that is only the start of a citation, `see [`, and its bracket.
fn words_before(inline: &Inline) -> Option<(&str, &str)> {
    let InlineKind::Citation(citation) = &inline.kind else { return None };
    let words = citation.items.first()?.prefix.as_str();
    let (words, open) = words.split_at_checked(words.len().checked_sub(1)?)?;
    Some((words.trim_end(), open)).filter(|(_, open)| ["[", "("].contains(open))
}

/// Words in the place of an element, in its tracked change and under its comments.
fn printed_at(inline: &Inline, words: &str) -> Inline {
    let run = Inline::run(words, CharStyle::default());
    Inline { kind: run.kind, ..inline.clone() }
}

/// Whether an element is a citation of one entry, not gathered yet.
fn is_citation(inline: &Inline) -> bool {
    matches!(&inline.kind, InlineKind::Citation(citation) if citation.items.len() == 1)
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
    match &inline.kind {
        InlineKind::Citation(citation) => citation.items.first().cloned(),
        _ => None,
    }
}

/// A citation in brackets, starting with the entry at `at`: the opening bracket (and a
/// prefix) is at the end of `out`, which loses them. Gives the citation and where the
/// text after it starts; `None` when what is around does not match.
fn parenthetical(out: &mut Vec<Inline>, inlines: &[Inline], at: usize) -> Option<(Inline, usize)> {
    let (open, prefix) = opening(out)?;
    let close = if open == "(" { ")" } else { "]" };
    let mut items = Vec::new();
    let mut prefix = prefix;
    let mut next = at;
    loop {
        let mut cited = item(inlines.get(next).filter(|inline| is_citation(inline))?)?;
        cited.prefix = std::mem::take(&mut prefix);
        next += 1;
        let after = inlines.get(next).and_then(text)?;
        // `, also ` is before the next entry, and ends with a space.
        if after.starts_with(", ") && !after.ends_with(' ') {
            cited.locator = after[2..].to_string();
            next += 1;
        }
        items.push(cited);
        match inlines.get(next).and_then(text)? {
            words if words == close => break,
            // `; also `, or `], also [`: brackets of its own for the next entry, and its words before them.
            words => {
                let words = words.strip_prefix(close).and_then(|words| words.strip_suffix(open)).unwrap_or(words);
                let words = words.strip_prefix("; ").or_else(|| words.strip_prefix(", "))?;
                prefix = if words.is_empty() { String::new() } else { words.strip_suffix(' ')?.to_string() };
                next += 1;
            }
        }
    }
    let dropped = if items[0].prefix.is_empty() { 1 } else { 2 };
    out.truncate(out.len() - dropped);
    let mut citation = inlines[at].clone();
    citation.kind = InlineKind::Citation(Citation { items, form: CitationForm::Parenthetical });
    Some((citation, next + 1))
}

/// The opening bracket at the end of `out`, and the prefix of the first entry after it.
fn opening(out: &[Inline]) -> Option<(&'static str, String)> {
    let last = out.last().and_then(text)?;
    let bracket = |words: &str| match words {
        "(" => Some("("),
        "[" => Some("["),
        _ => None,
    };
    if let Some(open) = bracket(last) {
        return Some((open, String::new()));
    }
    let before = out.get(out.len().checked_sub(2)?).and_then(text)?;
    Some((bracket(before)?, last.strip_suffix(' ')?.to_string()))
}

/// A narrative citation of the entry at `at`: "Doe [see" at the end of the run before,
/// ", p. 3]" after; entries set apart by "; " make one citation. `out` loses the bracket
/// and the prefix, and keeps the authors' names.
fn narrative(out: &mut Vec<Inline>, inlines: &[Inline], at: usize) -> Option<(Inline, usize)> {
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
        items.push(cited);
        next += 2;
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
    let mut citation = inlines[at].clone();
    citation.kind = InlineKind::Citation(Citation { items, form: CitationForm::Narrative });
    Some((citation, next))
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
        let text = Text::from_inlines(gather(inlines));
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
        let text = Text::from_inlines(gather(inlines));
        let InlineKind::Citation(citation) = &text.inlines()[0].kind else { panic!("a citation") };
        let [first, second] = citation.items.as_slice() else { panic!("two entries") };
        assert_eq!((first.locator.as_str(), second.prefix.as_str(), second.locator.as_str()), ("", "also", "p. 3"));
    }

    #[test]
    fn words_between_two_brackets_are_those_of_the_second_entry() {
        let mut before = cited("doe");
        let InlineKind::Citation(citation) = &mut before.kind else { panic!("a citation") };
        citation.items[0].prefix = "see [".into();
        let inlines = vec![before, cited("doe"), words("], also ["), cited("roe"), words("]")];
        let text = Text::from_inlines(gather(inlines));
        let InlineKind::Citation(citation) = &text.inlines()[0].kind else { panic!("a citation") };
        let words: Vec<&str> = citation.items.iter().map(|item| item.prefix.as_str()).collect();
        assert_eq!((text.inlines().len(), words), (1, vec!["see", "also"]));
    }
}
