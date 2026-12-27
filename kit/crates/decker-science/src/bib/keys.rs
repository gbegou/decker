//! The keys of a bibliography file: what `@key` in a text may cite.
//!
//! It is asked at each opening and each change of the file, before anything is typeset, so that a key
//! that is nowhere is pointed at in the text rather than refused by Typst.

use super::BibFile;

/// The entry keys of a BibTeX file (`@article{key, ...`), or of a Hayagriva YAML file
/// (top-level `key:` lines), in file order.
///
/// Typst reads both kinds of file, so both can be the bibliography of a document. A text
/// with an `@` and a `{` is taken as BibTeX, and its keys are those [`BibFile::parse`]
/// finds; anything else is read as YAML.
///
/// ```
/// use decker_science::bib::bib_keys;
///
/// assert_eq!(bib_keys("@article{smith2020, title = {A}}\n@book{doe, title = {B}}"), ["smith2020", "doe"]);
/// assert_eq!(bib_keys("smith2020:\n  type: article\ndoe:\n  type: book\n"), ["smith2020", "doe"]);
/// ```
pub fn bib_keys(text: &str) -> Vec<String> {
    if text.contains('@') && text.contains('{') {
        let file = BibFile::parse(text);
        // An entry without a key (`@misc{, title = …}`) cannot be cited.
        return file.entries().map(|entry| entry.key.clone()).filter(|key| !key.is_empty()).collect();
    }
    text.lines().filter_map(yaml_key).map(str::to_string).collect()
}

/// The key a line of a Hayagriva file opens, if it opens one: a line that is not
/// indented, not a comment and not a list item, and that ends with a colon (or has
/// nothing but space after its colon).
fn yaml_key(line: &str) -> Option<&str> {
    // A pattern may be a list of characters: any of them matches.
    if line.starts_with([' ', '\t', '#', '-']) {
        return None;
    }
    let line = line.trim_start();
    let key = match line.strip_suffix(':') {
        Some(key) => key,
        None => line.split_once(':').filter(|(_, value)| value.trim().is_empty())?.0,
    };
    (!key.is_empty()).then_some(key.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys the parser of the bibliography editor lists.
    fn listed(text: &str) -> Vec<String> {
        BibFile::parse(text).entries().map(|entry| entry.key.clone()).collect()
    }

    #[test]
    fn keys_of_bibtex_and_yaml() {
        let bib = "@article{smith2020,\n  title={A},\n}\n@comment{x}\n@Book{doe:book-1, title = {B}}\n";
        assert_eq!(bib_keys(bib), ["smith2020", "doe:book-1"]);
        let yml = "smith2020:\n  type: article\n  title: A\ndoe:\n  type: book\n";
        assert_eq!(bib_keys(yml), ["smith2020", "doe"]);
    }

    /// The keys `@key` cites (this function) are those the bibliography editor lists
    /// (`BibFile`), for a file as a tool writes it.
    #[test]
    fn the_keys_are_those_of_the_bib_parser() {
        let text = "% refs\n@string{jfm = \"J. Fluid Mech.\"}\n@Article{lamport1986,\n  author = {Lamport, L.},\n  note = {mail: l@example.org}\n}\n\n@comment{jabref-meta: x;}\n  @book(knuth1984, title={The {\\TeX}book})\n";
        assert_eq!(listed(text), ["lamport1986", "knuth1984"]);
        assert_eq!(bib_keys(text), listed(text));
        assert!(bib_keys("").is_empty() && bib_keys("no entry here").is_empty());
    }

    /// A file written by hand may have two entries on a line, or an entry over several.
    #[test]
    fn the_keys_of_a_file_written_by_hand_are_those_of_the_bib_parser() {
        for text in [
            "@misc{a, title={A}} @misc{b, title={B}}\n",
            "@article{\n  late,\n  title = {T}\n}\n",
            "@misc{alone}\n",
            "@misc{ spaced , title = {x}}\n",
        ] {
            assert_eq!(bib_keys(text), listed(text), "{text}");
            assert!(!bib_keys(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_yaml_key_is_a_line_at_the_margin_that_ends_with_a_colon() {
        assert_eq!(bib_keys("# comment\n- item:\nkey:   \nother: value\n  nested:\n"), ["key"]);
        assert!(bib_keys(":\n").is_empty());
    }
}
