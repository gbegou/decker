//! The citations of a Word document made with a reference manager:
//! Zotero and Mendeley store each citation in a field with the data of
//! its works (CSL JSON), which become BibTeX entries.

use serde_json::Value;

/// A work cited, as a BibTeX entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    pub key: String,
    pub bibtex: String,
}

/// The works of a citation field's instruction (`ADDIN ZOTERO_ITEM
/// CSL_CITATION {…}`, `ADDIN CSL_CITATION {…}`), in their order; `None`
/// when the instruction holds none.
pub fn csl_citation(instruction: &str) -> Option<Vec<Value>> {
    let at = instruction.find('{')?;
    let end = instruction.rfind('}')?;
    let json: Value = serde_json::from_str(&instruction[at..=end]).ok()?;
    let items = json.get("citationItems")?.as_array()?;
    let data: Vec<Value> = items.iter().filter_map(|i| i.get("itemData").cloned()).collect();
    (!data.is_empty()).then_some(data)
}

fn text(item: &Value, name: &str) -> String {
    match item.get(name) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// The year of a CSL date (`{"date-parts": [[2020, 5]]}`, or a raw date).
fn year(item: &Value) -> String {
    let Some(issued) = item.get("issued") else { return String::new() };
    if let Some(year) = issued.pointer("/date-parts/0/0") {
        return match year {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            _ => String::new(),
        };
    }
    let raw = text(issued, "raw") + &text(issued, "literal");
    raw.split(|c: char| !c.is_ascii_digit()).find(|w| w.len() == 4).unwrap_or("").to_string()
}

/// The names of a CSL name list, as BibTeX writes them (`Family, Given
/// and …`).
fn names(item: &Value, role: &str) -> Vec<String> {
    let Some(list) = item.get(role).and_then(Value::as_array) else { return vec![] };
    list.iter()
        .map(|n| {
            let (family, given, literal) = (text(n, "family"), text(n, "given"), text(n, "literal"));
            match (family.is_empty(), given.is_empty()) {
                (false, false) => format!("{family}, {given}"),
                (false, true) => family,
                _ => format!("{{{literal}}}"),
            }
        })
        .filter(|n| !n.is_empty() && n != "{}")
        .collect()
}

/// A key for a work: the first author's family name and the year
/// (`lovelace1843`), made unique among `taken` with a letter.
pub fn key(item: &Value, taken: &[String]) -> String {
    // The key the work had (decker's Word export, Better BibTeX).
    let own = text(item, "citation-key");
    if !own.is_empty() && !taken.contains(&own) && own.chars().all(|c| c.is_alphanumeric() || "_-:.".contains(c)) {
        return own;
    }
    let family = item
        .get("author")
        .or_else(|| item.get("editor"))
        .and_then(|a| a.get(0))
        .map(|a| {
            let f = text(a, "family");
            if f.is_empty() {
                text(a, "literal")
            } else {
                f
            }
        })
        .unwrap_or_default();
    let base: String =
        deck_ascii(&family).chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    let base = if base.is_empty() {
        deck_ascii(&text(item, "title"))
            .split_whitespace()
            .next()
            .unwrap_or("ref")
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_lowercase()
    } else {
        base
    };
    let base = format!("{}{}", if base.is_empty() { "ref" } else { &base }, year(item));
    let mut key = base.clone();
    let mut letter = b'a';
    while taken.contains(&key) {
        key = format!("{base}{}", letter as char);
        letter += 1;
    }
    key
}

/// Letters without their accents, for a key.
fn deck_ascii(text: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    text.nfd().filter(char::is_ascii).collect()
}

/// A CSL item as a BibTeX entry under `key`.
pub fn bibtex(item: &Value, key: &str) -> String {
    let kind = match text(item, "type").as_str() {
        "article-journal" | "article" | "article-magazine" | "article-newspaper" => "article",
        "book" => "book",
        "chapter" => "incollection",
        "paper-conference" => "inproceedings",
        "thesis" => "phdthesis",
        "report" => "techreport",
        _ => "misc",
    };
    let mut fields: Vec<(&str, String)> = vec![];
    let authors = names(item, "author");
    if !authors.is_empty() {
        fields.push(("author", authors.join(" and ")));
    }
    let editors = names(item, "editor");
    if !editors.is_empty() {
        fields.push(("editor", editors.join(" and ")));
    }
    fields.push(("title", format!("{{{}}}", text(item, "title"))));
    let container = text(item, "container-title");
    if !container.is_empty() {
        let field = match kind {
            "article" => "journal",
            "misc" => "howpublished",
            _ => "booktitle",
        };
        fields.push((field, container));
    }
    for (csl, bib) in [
        ("volume", "volume"),
        ("issue", "number"),
        ("page", "pages"),
        ("publisher", "publisher"),
        ("publisher-place", "address"),
        ("DOI", "doi"),
        ("URL", "url"),
        ("ISBN", "isbn"),
    ] {
        let value = text(item, csl);
        if !value.is_empty() {
            let value = if bib == "pages" { value.replace(['–', '-'], "--").replace("----", "--") } else { value };
            fields.push((bib, value));
        }
    }
    let year = year(item);
    if !year.is_empty() {
        fields.push(("year", year));
    }
    let mut out = format!("@{kind}{{{key},\n");
    for (name, value) in fields.into_iter().filter(|(_, v)| !v.is_empty() && v != "{}") {
        let value = value.replace(['\n', '\r'], " ");
        out.push_str(&format!("  {name} = {{{value}}},\n"));
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZOTERO: &str = r#"ADDIN ZOTERO_ITEM CSL_CITATION {"citationID":"x","properties":{"formattedCitation":"[1]"},"citationItems":[{"id":12,"uris":["http://zotero.org/users/1/items/AB"],"itemData":{"id":12,"type":"article-journal","title":"Waves in tanks","container-title":"Journal of Fluid Mechanics","volume":"12","page":"1-20","DOI":"10.1017/x","author":[{"family":"Lovelace","given":"Ada"},{"family":"Fourier","given":"Joseph"}],"issued":{"date-parts":[["1843",5]]}}}],"schema":"https://github.com/citation-style-language/schema/raw/master/csl-citation.json"}"#;

    #[test]
    fn a_zotero_citation_is_a_bibtex_entry() {
        let items = csl_citation(ZOTERO).unwrap();
        assert_eq!(items.len(), 1);
        let key = key(&items[0], &[]);
        assert_eq!(key, "lovelace1843");
        assert_eq!(super::key(&items[0], std::slice::from_ref(&key)), "lovelace1843a");
        let entry = bibtex(&items[0], &key);
        assert_eq!(
            entry,
            "@article{lovelace1843,\n  author = {Lovelace, Ada and Fourier, Joseph},\n  title = {{Waves in tanks}},\n  journal = {Journal of Fluid Mechanics},\n  volume = {12},\n  pages = {1--20},\n  doi = {10.1017/x},\n  year = {1843},\n}\n"
        );
        assert!(deck_core::cite::bib_keys(&entry).contains(&"lovelace1843".to_string()));
        assert!(csl_citation("ADDIN EN.CITE <EndNote>").is_none());
    }
}
