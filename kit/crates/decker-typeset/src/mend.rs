//! A bibliography Typst can read, made from one it cannot.
//!
//! Typst refuses a whole `.bib` file for one entry it does not like: a date written
//! "March 2020", an entry without a key, a brace that is not closed. A person's file
//! collected over years often has one. Rather than print no list of entries at all, decker
//! hands Typst a mended copy and says what it changed; the file on disk is never
//! touched.
//!
//! Written for hayagriva 0.9 and biblatex 0.11, the libraries Typst 0.14 reads
//! bibliographies with: "readable" here means exactly "these libraries accept it".

use biblatex::{Bibliography, Chunk, ChunksExt, Entry, Spanned};

/// A bibliography after mending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mended {
    /// The text to give Typst. The text received, when nothing had to change.
    pub text: String,
    /// What was changed, one sentence per change, for the person to read. Empty when
    /// the file was readable as it was.
    pub changes: Vec<String>,
}

/// How many entries with broken syntax are left out before giving up: each costs a
/// reading of the whole file.
const MOST_BROKEN_ENTRIES: usize = 50;

/// Makes a bibliography Typst reads: fields it refuses are mended (a date reduced to its
/// year) or left out, entries beyond repair are left out.
///
/// ```
/// let mended = decker_typeset::readable_bib("@article{a, title = {T}, year = {March 2020}}");
/// assert_eq!(mended.changes.len(), 1);
/// assert!(mended.text.contains("2020"));
/// ```
pub fn readable_bib(text: &str) -> Mended {
    let mut text = text.to_string();
    let mut changes = vec![];
    // First the syntax: an entry biblatex cannot even read is cut out of the text, and
    // the rest is read again, until the file is read or nothing more can be cut.
    let parsed = loop {
        if accepted_whole(&text) {
            return Mended { text, changes };
        }
        match Bibliography::parse(&text) {
            Ok(parsed) => break parsed,
            Err(error) => match without_entry_at(&text, error.span.start) {
                Some((rest, change)) if rest.len() < text.len() && changes.len() < MOST_BROKEN_ENTRIES => {
                    text = rest;
                    changes.push(change);
                }
                // Nothing to cut: Typst will say what is wrong with the file.
                _ => return Mended { text, changes },
            },
        }
    };
    // Then the meaning: each entry is tried alone, and mended field by field.
    let mut out = Bibliography::new();
    for entry in parsed.iter() {
        if entry.key.trim().is_empty() {
            let title = entry.fields.get("title").map(|value| value.format_verbatim()).unwrap_or_default();
            changes.push(format!("an entry without a key ({title:?}): left out, as Typst cannot cite it"));
        } else if let Some(entry) = mended_entry(entry, &mut changes) {
            out.insert(entry);
        } else {
            changes.push(format!("{}: left out, as Typst cannot read it", entry.key));
        }
    }
    Mended { text: out.to_biblatex_string(), changes }
}

/// Whether Typst reads the whole file as it is. It also refuses an entry without a key
/// (`@article{,`), which the library lets through.
fn accepted_whole(text: &str) -> bool {
    hayagriva::io::from_biblatex_str(text)
        .is_ok_and(|library| library.iter().all(|entry| !entry.key().trim().is_empty()))
}

/// Whether Typst reads this entry, alone in a file.
fn accepted(entry: &Entry) -> bool {
    let mut alone = Bibliography::new();
    alone.insert(entry.clone());
    hayagriva::io::from_biblatex(&alone).is_ok()
}

/// The entry with the fields Typst refuses mended or left out; `None` when no such
/// change makes it readable.
fn mended_entry(entry: &Entry, changes: &mut Vec<String>) -> Option<Entry> {
    let mut entry = entry.clone();
    // The names are copied first: the loop changes the fields it walks over.
    let names: Vec<String> = entry.fields.keys().cloned().collect();
    for name in names {
        if accepted(&entry) {
            break;
        }
        let mut without = entry.clone();
        without.fields.remove(&name);
        // Still refused without this field: the fault is not here.
        if !accepted(&without) {
            continue;
        }
        let value = entry.fields.get(&name).map(|value| value.format_verbatim()).unwrap_or_default();
        if let Some(mended) = with_year_alone(&entry, &name, &value) {
            changes.push(format!("{}: {name} {value:?} read as its year", entry.key));
            entry = mended;
        } else {
            changes.push(format!("{}: {name} {value:?} left out, as Typst cannot read it", entry.key));
            entry = without;
        }
    }
    accepted(&entry).then_some(entry)
}

/// The entry with a date that says more than its year ("March 2020") reduced to the
/// year, when Typst then reads it.
fn with_year_alone(entry: &Entry, name: &str, value: &str) -> Option<Entry> {
    if !matches!(name, "year" | "date") {
        return None;
    }
    let mut years = value.split(|c: char| !c.is_ascii_digit()).filter(|digits| digits.len() == 4);
    let (year, None) = (years.next()?, years.next()) else { return None };
    let mut mended = entry.clone();
    // A field of an entry is a list of chunks with their place in the file; a chunk
    // made here has no place, hence the empty range.
    mended.set(name, vec![Spanned::new(Chunk::Normal(year.to_string()), 0..0)]);
    accepted(&mended).then_some(mended)
}

/// The text without the entry around byte `at`, and the sentence that says so.
fn without_entry_at(text: &str, at: usize) -> Option<(String, String)> {
    // A place given by the parser may fall inside a character of several bytes.
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    // An entry starts at an `@` at the start of a line, and runs to the next one.
    let start = text[..at].rfind("\n@").map_or_else(|| text[..at].rfind('@'), |found| Some(found + 1))?;
    let end = text[at..].find("\n@").map_or(text.len(), |found| at + found + 1);
    let entry = &text[start..end];
    let key = entry.split_once('{').and_then(|(_, rest)| rest.split(',').next()).unwrap_or_default().trim();
    Some((format!("{}{}", &text[..start], &text[end..]), format!("{key}: left out, as Typst cannot read it")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_readable_file_is_given_back_untouched() {
        let text = "@article{a,\n  title = {T},\n  year = 2020,\n}\n";
        assert_eq!(readable_bib(text), Mended { text: text.into(), changes: vec![] });
    }

    #[test]
    fn a_date_with_more_than_its_year_is_read_as_the_year() {
        let mended = readable_bib("@article{a, title = {T}, year = {March 2020}}\n@book{b, title = {U}}");
        assert_eq!(mended.changes.len(), 1, "{:?}", mended.changes);
        assert!(mended.changes[0].starts_with("a: year"));
        assert!(accepted_whole(&mended.text));
        assert!(mended.text.contains("2020") && mended.text.contains("@book{b"));
    }

    #[test]
    fn an_entry_without_a_key_is_left_out() {
        let mended = readable_bib("@article{, title = {Lost}}\n@book{b, title = {Kept}}");
        assert_eq!(mended.changes.len(), 1);
        assert!(mended.changes[0].contains("Lost"));
        assert!(mended.text.contains("Kept") && !mended.text.contains("Lost"));
    }

    #[test]
    fn an_entry_with_broken_syntax_is_cut_out_and_the_others_kept() {
        let mended = readable_bib("@article{good, title = {T}}\n@article{bad, title = {T\n@book{b, title = {U}}\n");
        assert!(mended.changes.iter().any(|change| change.starts_with("bad:")), "{:?}", mended.changes);
        assert!(accepted_whole(&mended.text));
        assert!(mended.text.contains("good"));
    }

    #[test]
    fn text_that_is_no_bibliography_does_not_loop() {
        let mended = readable_bib("{{{{ é not a bibliography");
        assert!(mended.changes.len() <= MOST_BROKEN_ENTRIES);
    }
}
