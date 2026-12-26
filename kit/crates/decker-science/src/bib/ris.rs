//! RIS files, what publishers and Scopus offer beside BibTeX: one field a line, two letters,
//! two spaces, a dash.
//!
//! ```text
//! TY  - JOUR
//! AU  - Roe, Anna
//! TI  - Tides over a ridge
//! PY  - 2019
//! ER  -
//! ```

use super::{BibEntry, BibField};

/// Whether a text is RIS: its first line that is not empty gives a type.
pub(super) fn is_ris(text: &str) -> bool {
    let first = text.trim_start_matches('\u{feff}').lines().find(|line| !line.trim().is_empty());
    first.and_then(tag).is_some_and(|(name, _)| name == "TY")
}

/// The tag and the value of a line; `None` for a line that goes on the one before.
fn tag(line: &str) -> Option<(&str, &str)> {
    let (name, rest) = (line.get(..2)?, line.get(2..)?);
    let known = name.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
    let value = rest.strip_prefix("  -")?;
    known.then(|| (name, value.trim()))
}

/// The BibTeX type of a RIS type, with the field that names where the work appeared.
fn kind(ris: &str) -> (&'static str, &'static str) {
    match ris {
        "JOUR" | "JFULL" | "MGZN" | "EJOUR" | "ABST" | "INPR" => ("article", "journal"),
        "BOOK" | "EBOOK" => ("book", "series"),
        "CHAP" | "ECHAP" => ("incollection", "booktitle"),
        "CONF" | "CPAPER" => ("inproceedings", "booktitle"),
        "THES" => ("phdthesis", "school"),
        "RPRT" => ("techreport", "institution"),
        "ELEC" | "BLOG" => ("online", "organization"),
        "UNPB" => ("unpublished", "note"),
        _ => ("misc", "howpublished"),
    }
}

/// The entries of a RIS text. The keys are left empty when the file gives none.
pub(super) fn entries(text: &str) -> Vec<BibEntry> {
    let mut records: Vec<Vec<(String, String)>> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        match tag(line) {
            Some(("TY", value)) => records.push(vec![("TY".to_string(), value.to_string())]),
            Some(("ER", _)) => {}
            Some((name, value)) => {
                if let Some(record) = records.last_mut() {
                    record.push((name.to_string(), value.to_string()));
                }
            }
            // A long abstract goes on in the next lines.
            None => {
                if let Some((_, value)) = records.last_mut().and_then(|record| record.last_mut()) {
                    if !line.trim().is_empty() {
                        *value = format!("{value} {}", line.trim()).trim().to_string();
                    }
                }
            }
        }
    }
    records.iter().map(|record| entry(record)).collect()
}

/// One record as an entry.
fn entry(record: &[(String, String)]) -> BibEntry {
    let first = |names: &[&str]| {
        let find = |name: &&str| record.iter().find(|(tag, value)| tag == *name && !value.is_empty());
        names.iter().find_map(find).map(|(_, value)| value.clone()).unwrap_or_default()
    };
    let all = |names: &[&str], between: &str| {
        let kept = record.iter().filter(|(tag, value)| names.contains(&tag.as_str()) && !value.is_empty());
        kept.map(|(_, value)| value.as_str()).collect::<Vec<_>>().join(between)
    };
    let (kind, container) = kind(&first(&["TY"]));
    let year: String = first(&["PY", "Y1", "DA"]).chars().take_while(char::is_ascii_digit).take(4).collect();
    let pages = match (first(&["SP"]), first(&["EP"])) {
        (start, end) if start.is_empty() || end.is_empty() || start.contains('-') => {
            start.replace("--", "-").replace('-', "--")
        }
        (start, end) => format!("{start}--{end}"),
    };
    // `SN` is the ISBN of a book and the ISSN of a journal.
    let number = if matches!(kind, "book" | "incollection") { "isbn" } else { "issn" };
    let pairs = [
        ("author", all(&["AU", "A1"], " and ")),
        ("editor", all(&["ED", "A2"], " and ")),
        ("title", first(&["TI", "T1", "CT"])),
        (container, first(&["JO", "JF", "T2", "JA", "BT"])),
        ("year", year),
        ("volume", first(&["VL"])),
        ("number", first(&["IS"])),
        ("pages", pages),
        ("publisher", first(&["PB"])),
        ("address", first(&["CY", "PP"])),
        ("doi", first(&["DO"])),
        ("url", first(&["UR", "L2"])),
        (number, first(&["SN"])),
        ("keywords", all(&["KW"], ", ")),
        ("abstract", first(&["AB", "N2"])),
    ];
    let fields = pairs
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| BibField {
            name: name.to_string(),
            raw: name == "year",
            value: super::rules::balanced(&value),
        })
        .collect();
    let mut entry = BibEntry { kind: kind.to_string(), key: first(&["ID"]), fields };
    if !super::rules::is_usable_key(&entry.key) {
        entry.key = String::new();
    }
    entry
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_of_a_publisher_becomes_an_entry() {
        let text = "\u{feff}TY  - JOUR\r\nAU  - Roe, Anna\r\nAU  - Poe, Bo\r\nTI  - Tides over a ridge\r\nJO  - J. Made Up\r\n\
                    PY  - 2019/03/01\r\nVL  - 7\r\nSP  - 12\r\nEP  - 34\r\nDO  - 10.5555/1\r\nKW  - tides\r\nKW  - ridges\r\n\
                    AB  - One line\r\nand another {\r\nER  - \r\n";
        assert!(is_ris(text));
        let found = entries(text);
        assert_eq!(found.len(), 1);
        let entry = &found[0];
        assert_eq!((entry.kind.as_str(), entry.key.as_str()), ("article", ""));
        assert_eq!(entry.get("author"), Some("Roe, Anna and Poe, Bo"));
        assert_eq!((entry.get("year"), entry.get("pages")), (Some("2019"), Some("12--34")));
        assert_eq!(entry.get("keywords"), Some("tides, ridges"));
        assert_eq!(entry.get("abstract"), Some("One line and another"));
    }

    #[test]
    fn another_text_is_not_ris_and_a_broken_one_does_not_fail() {
        assert!(!is_ris("@misc{a}") && !is_ris("") && !is_ris("TY - x"));
        assert!(entries("AU  - Nobody\nER  - ").is_empty());
        assert_eq!(entries("TY  - ").len(), 1);
    }
}
