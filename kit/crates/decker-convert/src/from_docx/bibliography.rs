//! The entries cited through a reference manager, written as a BibTeX file beside the
//! document.
//!
//! Each manager keeps the data of the entries a citation cites in the citation's field:
//!
//! - Zotero and Mendeley: `ADDIN ZOTERO_ITEM CSL_CITATION {…}`, CSL JSON whose
//!   `citationItems` hold each entry's `itemData`;
//! - EndNote: `ADDIN EN.CITE <EndNote><Cite>…<record>…</record></Cite></EndNote>`, with
//!   the XML sometimes stored apart, in base64, in a field `ADDIN EN.CITE.DATA` inside;
//! - Word's own manager: `CITATION Lov43 \l 1033 \m Fou22`, the tags of sources kept in
//!   a part of the package (`customXml/item1.xml`, a `b:Sources`).
//!
//! Each entry is read as a CSL item (a JSON object), then written as a BibTeX entry under
//! a key made of its first author's name and its year (`lovelace1843`).

use std::collections::HashMap;

use decker_text::CitationItem;
use serde_json::Value;

use super::package::Package;
use super::File;

/// The name of the BibTeX file of the entries.
const BIBLIOGRAPHY_FILE: &str = "references.bib";

/// The key of an entry's data that holds the place cited, read from the citation
/// (`p. 12`).
const LOCATOR: &str = "x-decker-locator";

/// The namespace of the sources of Word's citation manager.
const SOURCES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/bibliography";

/// The entries cited so far.
#[derive(Debug, Clone, Default)]
pub(super) struct Bibliography {
    /// The sources of Word's own manager, as CSL items whose `id` is their tag.
    sources: Vec<Value>,
    /// The key given to each entry, by its id in the manager.
    keys: HashMap<String, String>,
    /// The entries, in the order of their first citation: key and BibTeX entry.
    entries: Vec<(String, String)>,
}

impl Bibliography {
    /// Reads the sources of Word's own manager, from the parts of the package that hold
    /// them.
    pub(super) fn sources(&mut self, package: &Package) {
        let names: Vec<String> = package
            .names()
            .into_iter()
            .filter(|name| name.starts_with("customXml/") && name.ends_with(".xml"))
            .cloned()
            .collect();
        for name in names {
            let Some(text) = package.text(&name) else { continue };
            if text.contains(SOURCES) {
                self.sources.extend(word_sources(&text));
            }
        }
    }

    /// The items of a citation of the entries given, each entry given a key the first
    /// time it is cited.
    pub(super) fn cite(&mut self, entries: Vec<Value>) -> Vec<CitationItem> {
        let mut items = Vec::new();
        for entry in entries {
            let id = entry.get("id").map(Value::to_string).unwrap_or_default();
            let key = match self.keys.get(&id) {
                Some(key) => key.clone(),
                None => {
                    let taken: Vec<String> = self.entries.iter().map(|(key, _)| key.clone()).collect();
                    let key = key(&entry, &taken);
                    self.entries.push((key.clone(), bibtex(&entry, &key)));
                    if !id.is_empty() && id != "null" {
                        self.keys.insert(id, key.clone());
                    }
                    key
                }
            };
            let locator = entry.get(LOCATOR).and_then(Value::as_str).unwrap_or_default().to_string();
            items.push(CitationItem { key, prefix: String::new(), locator });
        }
        items
    }

    /// The items of a citation of Word's own manager, from the tags it names: empty when
    /// none of its sources is in the file.
    pub(super) fn cite_tags(&mut self, instruction: &str) -> Vec<CitationItem> {
        let entries: Vec<Value> = word_citation(instruction)
            .iter()
            .filter_map(|tag| self.sources.iter().find(|source| source["id"] == tag.as_str()).cloned())
            .collect();
        self.cite(entries)
    }

    /// The BibTeX file of the entries cited, if any were.
    pub(super) fn file(&self) -> Option<File> {
        if self.entries.is_empty() {
            return None;
        }
        let content: Vec<String> = self.entries.iter().map(|(_, entry)| entry.clone()).collect();
        Some(File { name: BIBLIOGRAPHY_FILE.to_string(), content: content.join("\n").into_bytes() })
    }
}

/// The entries of a citation field of Zotero or Mendeley (`ADDIN ZOTERO_ITEM CSL_CITATION
/// {…}`), in their order; `None` when the instruction holds none.
pub(super) fn csl_citation(instruction: &str) -> Option<Vec<Value>> {
    let at = instruction.find('{')?;
    let end = instruction.rfind('}')?;
    let json: Value = serde_json::from_str(instruction.get(at..=end)?).ok()?;
    let items = json.get("citationItems")?.as_array()?;
    let data: Vec<Value> = items
        .iter()
        .filter_map(|item| {
            let mut data = item.get("itemData").cloned()?;
            let locator = item.get("locator").and_then(Value::as_str).filter(|locator| !locator.trim().is_empty());
            // The place cited (`"locator": "12", "label": "page"`), as `p. 12`.
            if let (Some(locator), Some(object)) = (locator, data.as_object_mut()) {
                let label = match item.get("label").and_then(Value::as_str).unwrap_or("page") {
                    "page" if locator.contains(['-', '–', ',']) => "pp.",
                    "page" => "p.",
                    "chapter" => "chap.",
                    "section" => "sec.",
                    other => other,
                };
                object.insert(LOCATOR.into(), Value::String(format!("{label} {}", locator.trim())));
            }
            Some(data)
        })
        .collect();
    (!data.is_empty()).then_some(data)
}

/// The entries of an EndNote citation field (`ADDIN EN.CITE <EndNote>…</EndNote>`), as
/// CSL items whose `id` is EndNote's record number.
pub(super) fn endnote(instruction: &str) -> Option<Vec<Value>> {
    let start = instruction.find("<EndNote>")?;
    let end = instruction.rfind("</EndNote>")? + "</EndNote>".len();
    let tree = roxmltree::Document::parse(instruction.get(start..end)?).ok()?;
    let items: Vec<Value> = tree.descendants().filter(|node| node.has_tag_name("record")).map(endnote_record).collect();
    (!items.is_empty()).then_some(items)
}

/// The text inside an element of EndNote's XML, its styles left out.
fn endnote_text(node: Option<roxmltree::Node<'_, '_>>) -> String {
    let texts = node.map(|node| node.descendants().filter(roxmltree::Node::is_text).filter_map(|inner| inner.text()));
    let text: String = texts.map(Iterator::collect).unwrap_or_default();
    text.trim().to_string()
}

/// One record of EndNote, as a CSL item.
fn endnote_record(record: roxmltree::Node<'_, '_>) -> Value {
    let find = |path: &[&str]| {
        let mut node = record;
        for name in path {
            node = node.children().find(|inner| inner.has_tag_name(*name))?;
        }
        Some(node)
    };
    let kind = match find(&["ref-type"]).and_then(|node| node.attribute("name")).unwrap_or_default() {
        "Journal Article" | "Magazine Article" | "Newspaper Article" => "article-journal",
        "Book" | "Edited Book" => "book",
        "Book Section" => "chapter",
        "Conference Proceedings" | "Conference Paper" => "paper-conference",
        "Thesis" => "thesis",
        "Report" => "report",
        "Web Page" => "webpage",
        _ => "document",
    };
    let people = |role: &str| -> Vec<Value> {
        let list = find(&["contributors", role]);
        let names = list.into_iter().flat_map(|list| list.children().filter(|inner| inner.has_tag_name("author")));
        names.map(|name| person(&endnote_text(Some(name)))).collect()
    };
    let mut item = serde_json::Map::new();
    item.insert("id".into(), Value::String(format!("endnote-{}", endnote_text(find(&["rec-number"])))));
    item.insert("type".into(), Value::String(kind.into()));
    for (role, csl) in [("authors", "author"), ("secondary-authors", "editor")] {
        let list = people(role);
        if !list.is_empty() {
            item.insert(csl.into(), Value::Array(list));
        }
    }
    let container = endnote_text(find(&["titles", "secondary-title"]));
    let container = if container.is_empty() { endnote_text(find(&["periodical", "full-title"])) } else { container };
    for (name, value) in [
        ("title", endnote_text(find(&["titles", "title"]))),
        ("container-title", container),
        ("volume", endnote_text(find(&["volume"]))),
        ("issue", endnote_text(find(&["number"]))),
        ("page", endnote_text(find(&["pages"]))),
        ("publisher", endnote_text(find(&["publisher"]))),
        ("publisher-place", endnote_text(find(&["pub-location"]))),
        ("DOI", endnote_text(find(&["electronic-resource-num"]))),
        ("ISBN", endnote_text(find(&["isbn"]))),
        ("URL", endnote_text(find(&["urls", "related-urls", "url"]))),
    ] {
        if !value.is_empty() {
            item.insert(name.into(), Value::String(value));
        }
    }
    let year = endnote_text(find(&["dates", "year"]));
    if !year.is_empty() {
        item.insert("issued".into(), serde_json::json!({ "raw": year }));
    }
    Value::Object(item)
}

/// A name as EndNote and Word write it (`Lovelace, Ada` or `Ada Lovelace`), as a CSL
/// name.
fn person(name: &str) -> Value {
    match name.split_once(',') {
        Some((family, given)) => serde_json::json!({ "family": family.trim(), "given": given.trim() }),
        None => match name.trim().rsplit_once(' ') {
            Some((given, family)) => serde_json::json!({ "family": family, "given": given }),
            None => serde_json::json!({ "family": name.trim() }),
        },
    }
}

/// The sources of Word's own citation manager (a `b:Sources` part), as CSL items whose
/// `id` is the source's tag.
fn word_sources(xml: &str) -> Vec<Value> {
    let Ok(tree) = roxmltree::Document::parse(xml) else { return Vec::new() };
    tree.descendants().filter(|node| node.has_tag_name((SOURCES, "Source"))).filter_map(word_source).collect()
}

/// One source of Word's manager, as a CSL item; `None` without a tag.
fn word_source(source: roxmltree::Node<'_, '_>) -> Option<Value> {
    let field = |name: &str| {
        let found = source.children().find(|inner| inner.has_tag_name((SOURCES, name)));
        found.and_then(|inner| inner.text()).unwrap_or_default().trim().to_string()
    };
    let tag = field("Tag");
    if tag.is_empty() {
        return None;
    }
    let kind = match field("SourceType").as_str() {
        "JournalArticle" | "ArticleInAPeriodical" => "article-journal",
        "Book" => "book",
        "BookSection" => "chapter",
        "ConferenceProceedings" => "paper-conference",
        "Report" => "report",
        "InternetSite" | "DocumentFromInternetSite" => "webpage",
        _ => "document",
    };
    let mut item = serde_json::Map::new();
    item.insert("id".into(), Value::String(tag));
    item.insert("type".into(), Value::String(kind.into()));
    for (role, csl) in [("Author", "author"), ("Editor", "editor")] {
        let people = word_people(source, role);
        if !people.is_empty() {
            item.insert(csl.into(), Value::Array(people));
        }
    }
    let containers = [field("JournalName"), field("BookTitle"), field("ConferenceName"), field("PeriodicalTitle")];
    let container = containers.into_iter().find(|title| !title.is_empty()).unwrap_or_default();
    for (name, value) in [
        ("title", field("Title")),
        ("container-title", container),
        ("volume", field("Volume")),
        ("issue", field("Issue")),
        ("page", field("Pages")),
        ("publisher", field("Publisher")),
        ("publisher-place", field("City")),
        ("DOI", field("DOI")),
        ("URL", field("URL")),
        ("ISBN", field("StandardNumber")),
        ("issued", field("Year")),
    ] {
        if name == "issued" && !value.is_empty() {
            item.insert(name.into(), serde_json::json!({ "raw": value }));
        } else if !value.is_empty() {
            item.insert(name.into(), Value::String(value));
        }
    }
    Some(Value::Object(item))
}

/// The people of a role of a source of Word's manager (`Author`, `Editor`), as CSL
/// names: persons, then institutions.
fn word_people(source: roxmltree::Node<'_, '_>, role: &str) -> Vec<Value> {
    let roles: Vec<roxmltree::Node<'_, '_>> =
        source.children().filter(|inner| inner.has_tag_name((SOURCES, role))).collect();
    let mut people = Vec::new();
    for person in roles.iter().flat_map(|node| node.descendants()).filter(|n| n.has_tag_name((SOURCES, "Person"))) {
        let part = |name: &str| {
            let parts: Vec<&str> = person
                .children()
                .filter(|inner| inner.has_tag_name((SOURCES, name)))
                .filter_map(|inner| inner.text())
                .collect();
            parts.join(" ")
        };
        let given = format!("{} {}", part("First"), part("Middle")).trim().to_string();
        people.push(serde_json::json!({ "family": part("Last"), "given": given }));
    }
    for body in roles.iter().flat_map(|node| node.descendants()).filter(|n| n.has_tag_name((SOURCES, "Corporate"))) {
        people.push(serde_json::json!({ "literal": body.text().unwrap_or_default().trim() }));
    }
    people
}

/// The tags a citation of Word's own manager cites: `CITATION Lov43 \l 1033 \m Fou22`
/// cites `Lov43` and `Fou22`.
fn word_citation(instruction: &str) -> Vec<String> {
    let words: Vec<&str> = instruction.split_whitespace().collect();
    let mut tags = Vec::new();
    if let Some(first) = words.get(1).filter(|word| !word.starts_with('\\')) {
        tags.push((*first).to_string());
    }
    // `windows(2)` gives each word with the one after it.
    for pair in words.windows(2) {
        if pair[0] == "\\m" {
            tags.push(pair[1].to_string());
        }
    }
    tags
}

/// A text field of a CSL item, a number written as text.
fn field(item: &Value, name: &str) -> String {
    match item.get(name) {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// The year of a CSL date (`{"date-parts": [[2020, 5]]}`, or a raw date).
fn year(item: &Value) -> String {
    let Some(issued) = item.get("issued") else { return String::new() };
    if let Some(year) = issued.pointer("/date-parts/0/0") {
        return match year {
            Value::Number(number) => number.to_string(),
            Value::String(text) => text.clone(),
            _ => String::new(),
        };
    }
    let raw = field(issued, "raw") + &field(issued, "literal");
    raw.split(|c: char| !c.is_ascii_digit()).find(|word| word.len() == 4).unwrap_or_default().to_string()
}

/// The names of a CSL name list, as BibTeX writes them (`Family, Given`).
fn names(item: &Value, role: &str) -> Vec<String> {
    let Some(list) = item.get(role).and_then(Value::as_array) else { return Vec::new() };
    list.iter()
        .map(|name| {
            let (family, given, literal) = (field(name, "family"), field(name, "given"), field(name, "literal"));
            match (family.is_empty(), given.is_empty()) {
                (false, false) => format!("{family}, {given}"),
                (false, true) => family,
                _ => format!("{{{literal}}}"),
            }
        })
        .filter(|name| !name.is_empty() && name != "{}")
        .collect()
}

/// A key for an entry: the first author's family name and the year (`lovelace1843`),
/// made unique among `taken` with a letter.
fn key(item: &Value, taken: &[String]) -> String {
    // The key the entry had (Better BibTeX writes it).
    let own = field(item, "citation-key");
    if !own.is_empty() && !taken.contains(&own) && own.chars().all(|c| c.is_alphanumeric() || "_-:.".contains(c)) {
        return own;
    }
    let first = item.get("author").or_else(|| item.get("editor")).and_then(|people| people.get(0));
    let family = first.map(|person| {
        let family = field(person, "family");
        if family.is_empty() {
            field(person, "literal")
        } else {
            family
        }
    });
    let mut base = ascii_word(&family.unwrap_or_default());
    if base.is_empty() {
        base = ascii_word(field(item, "title").split_whitespace().next().unwrap_or_default());
    }
    if base.is_empty() {
        base = String::from("ref");
    }
    let base = format!("{base}{}", year(item));
    let mut key = base.clone();
    let mut letter = 'a';
    while taken.contains(&key) {
        key = format!("{base}{letter}");
        letter = char::from_u32(u32::from(letter) + 1).unwrap_or('z');
    }
    key
}

/// A word in lower-case ASCII letters and digits, its accents taken off.
fn ascii_word(word: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    // `nfd` splits a letter from its accent, which is then not ASCII.
    word.nfd().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase()
}

/// A CSL item as a BibTeX entry under `key`.
fn bibtex(item: &Value, key: &str) -> String {
    let kind = match field(item, "type").as_str() {
        "article-journal" | "article" | "article-magazine" | "article-newspaper" => "article",
        "book" => "book",
        "chapter" => "incollection",
        "paper-conference" => "inproceedings",
        "thesis" => "phdthesis",
        "report" => "techreport",
        _ => "misc",
    };
    let mut fields: Vec<(&str, String)> = Vec::new();
    for (role, name) in [("author", "author"), ("editor", "editor")] {
        let people = names(item, role);
        if !people.is_empty() {
            fields.push((name, people.join(" and ")));
        }
    }
    fields.push(("title", format!("{{{}}}", field(item, "title"))));
    let container = field(item, "container-title");
    let container_field = match kind {
        "article" => "journal",
        "misc" => "howpublished",
        _ => "booktitle",
    };
    fields.push((container_field, container));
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
        let value = field(item, csl);
        let value = if bib == "pages" { value.replace(['–', '-'], "--").replace("----", "--") } else { value };
        fields.push((bib, value));
    }
    fields.push(("year", year(item)));
    let mut out = format!("@{kind}{{{key},\n");
    for (name, value) in fields.into_iter().filter(|(_, value)| !value.is_empty() && value != "{}") {
        out.push_str(&format!("  {name} = {{{}}},\n", value.replace(['\n', '\r'], " ")));
    }
    out.push_str("}\n");
    out
}

/// Decodes base64 (the data EndNote stores in `w:fldData`), its white space left out;
/// `None` when it is not base64.
pub(super) fn base64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(u32::from(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        }))
    };
    let digits: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    // Each four digits of six bits are three bytes; a last group of two or three digits
    // is one or two bytes.
    for group in digits.chunks(4) {
        let mut bits = 0u32;
        for (rank, digit) in group.iter().enumerate() {
            bits |= value(*digit)? << (18 - 6 * rank);
        }
        let bytes = bits.to_be_bytes();
        let count = match group.len() {
            4 => 3,
            3 => 2,
            2 => 1,
            _ => return None,
        };
        out.extend_from_slice(&bytes[1..=count]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A citation of Zotero, as Zotero writes its field.
    const ZOTERO: &str = r#"ADDIN ZOTERO_ITEM CSL_CITATION {"citationID":"x","properties":{"formattedCitation":"[1]"},"citationItems":[{"id":12,"uris":["http://zotero.org/users/1/items/AB"],"itemData":{"id":12,"type":"article-journal","title":"Waves in tanks","container-title":"Journal of Fluid Mechanics","volume":"12","page":"1-20","DOI":"10.1017/x","author":[{"family":"Lovelace","given":"Ada"},{"family":"Fourier","given":"Joseph"}],"issued":{"date-parts":[["1843",5]]}}}],"schema":"https://github.com/citation-style-language/schema/raw/master/csl-citation.json"}"#;

    #[test]
    fn a_zotero_citation_is_a_bibtex_entry() {
        let items = csl_citation(ZOTERO).expect("a citation");
        assert_eq!(items.len(), 1);
        let first = key(&items[0], &[]);
        assert_eq!(first, "lovelace1843");
        assert_eq!(key(&items[0], std::slice::from_ref(&first)), "lovelace1843a");
        assert_eq!(
            bibtex(&items[0], &first),
            "@article{lovelace1843,\n  author = {Lovelace, Ada and Fourier, Joseph},\n  title = {{Waves in tanks}},\n  \
             journal = {Journal of Fluid Mechanics},\n  volume = {12},\n  pages = {1--20},\n  doi = {10.1017/x},\n  \
             year = {1843},\n}\n"
        );
        assert!(csl_citation("ADDIN EN.CITE <EndNote>").is_none());
    }

    #[test]
    fn endnote_and_word_citations_are_bibtex_entries() {
        let field = r#"ADDIN EN.CITE <EndNote><Cite><Author>Lovelace</Author><Year>1843</Year><RecNum>7</RecNum><record><rec-number>7</rec-number><ref-type name="Journal Article">17</ref-type><contributors><authors><author><style face="normal">Lovelace, Ada</style></author></authors></contributors><titles><title>Notes</title><secondary-title>Memoirs</secondary-title></titles><pages>1-20</pages><volume>3</volume><dates><year>1843</year></dates></record></Cite></EndNote>"#;
        let items = endnote(field).expect("a citation");
        assert_eq!(items[0]["id"], "endnote-7");
        let entry = bibtex(&items[0], &key(&items[0], &[]));
        assert!(entry.starts_with("@article{lovelace1843,"), "{entry}");
        assert!(entry.contains("journal = {Memoirs}") && entry.contains("pages = {1--20}"), "{entry}");
        let sources = r#"<b:Sources xmlns:b="http://schemas.openxmlformats.org/officeDocument/2006/bibliography"><b:Source><b:Tag>Fou22</b:Tag><b:SourceType>Book</b:SourceType><b:Author><b:Author><b:NameList><b:Person><b:Last>Fourier</b:Last><b:First>Joseph</b:First></b:Person></b:NameList></b:Author></b:Author><b:Title>Théorie</b:Title><b:Year>1822</b:Year><b:Publisher>Didot</b:Publisher></b:Source></b:Sources>"#;
        let items = word_sources(sources);
        assert_eq!(items[0]["id"], "Fou22");
        let entry = bibtex(&items[0], &key(&items[0], &[]));
        assert!(entry.starts_with("@book{fourier1822,") && entry.contains("author = {Fourier, Joseph}"), "{entry}");
        assert_eq!(word_citation(r" CITATION Fou22 \l 1036  \m Lov43"), ["Fou22", "Lov43"]);
    }

    #[test]
    fn base64_is_decoded() {
        assert_eq!(base64("TWFu").as_deref(), Some(b"Man".as_slice()));
        assert_eq!(base64("TWE=").as_deref(), Some(b"Ma".as_slice()));
        assert_eq!(base64("T Q\n==").as_deref(), Some(b"M".as_slice()));
        assert_eq!(base64("T!"), None);
    }
}
