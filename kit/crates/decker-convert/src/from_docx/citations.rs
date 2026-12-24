//! The citations of decker's export, gathered with what is printed around them.
//!
//! decker's export writes a citation as text: its brackets, each entry's prefix, a link
//! to the entry's entry in the list (`_Cite3_doe_book`, whose text is the number or the
//! authors and year), its locator, and the separators between entries:
//!
//! ```text
//! [  see   →_Cite1_doe   , p. 3   ,   →_Cite2_roe   ]       parenthetical, numeric
//! (        →_Cite1_doe            ;   →_Cite2_roe   )       parenthetical, author-year
//! Doe [see →_Cite1_doe   , p. 3]                            narrative
//! ```
//!
//! Each piece is a run of its own. Fields read each link as a citation of one entry;
//! [`gather`] puts the pieces around back into the citation, so that what comes back is
//! one citation of its entries, with their prefixes and locators, and no text around.

use decker_text::{Citation, CitationForm, CitationItem, Inline, InlineKind};

/// The elements of a paragraph with the citations of decker's export gathered.
pub(super) fn gather(inlines: Vec<Inline>) -> Vec<Inline> {
    if !inlines.iter().any(|inline| matches!(inline.kind, InlineKind::Citation(_))) {
        return inlines;
    }
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    let mut at = 0;
    while at < inlines.len() {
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
        if after.starts_with(", ") && after != ", " {
            cited.locator = after[2..].to_string();
            next += 1;
        }
        items.push(cited);
        match inlines.get(next).and_then(text)? {
            words if words == close => break,
            "; " | ", " => {
                next += 1;
                // A prefix of the next entry, if it has one.
                if let Some(words) = inlines.get(next).and_then(text) {
                    prefix = words.strip_suffix(' ')?.to_string();
                    next += 1;
                }
            }
            _ => return None,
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
    use decker_text::{CharStyle, Text};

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
}
