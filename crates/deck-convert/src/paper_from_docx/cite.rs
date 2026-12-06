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

/// The key of a work's data that holds the place cited, read from the
/// citation (`p. 12`).
pub const LOCATOR: &str = "x-decker-locator";

/// The works of a citation field's instruction (`ADDIN ZOTERO_ITEM
/// CSL_CITATION {…}`, `ADDIN CSL_CITATION {…}`), in their order; `None`
/// when the instruction holds none.
pub fn csl_citation(instruction: &str) -> Option<Vec<Value>> {
    let at = instruction.find('{')?;
    let end = instruction.rfind('}')?;
    let json: Value = serde_json::from_str(&instruction[at..=end]).ok()?;
    let items = json.get("citationItems")?.as_array()?;
    let data: Vec<Value> = items
        .iter()
        .filter_map(|i| {
            let mut data = i.get("itemData").cloned()?;
            // The place cited (`"locator": "12", "label": "page"`), as `p. 12`.
            if let (Some(locator), Some(object)) =
                (i.get("locator").and_then(Value::as_str).filter(|l| !l.trim().is_empty()), data.as_object_mut())
            {
                let label = match i.get("label").and_then(Value::as_str).unwrap_or("page") {
                    "page" if locator.contains(['-', '–', ',']) => "pp.".to_string(),
                    "page" => "p.".to_string(),
                    "chapter" => "chap.".to_string(),
                    "section" => "sec.".to_string(),
                    other => other.to_string(),
                };
                object.insert(LOCATOR.into(), Value::String(format!("{label} {}", locator.trim())));
            }
            Some(data)
        })
        .collect();
    (!data.is_empty()).then_some(data)
}

/// The works of an EndNote citation field (`ADDIN EN.CITE
/// <EndNote><Cite>…<record>…</record></Cite></EndNote>`), as CSL items
/// whose `id` is EndNote's record number. The data EndNote stores apart,
/// in a field `EN.CITE.DATA` inside the citation's, is decoded into the
/// instruction before (see `end_field`).
pub fn endnote(instruction: &str) -> Option<Vec<Value>> {
    let start = instruction.find("<EndNote>")?;
    let end = instruction.rfind("</EndNote>")? + "</EndNote>".len();
    let doc = roxmltree::Document::parse(&instruction[start..end]).ok()?;
    let text = |node: Option<roxmltree::Node>| -> String {
        node.map(|n| n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect::<String>())
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    let mut items = vec![];
    for record in doc.descendants().filter(|n| n.has_tag_name("record")) {
        let find = |path: &[&str]| -> Option<roxmltree::Node> {
            let mut node = record;
            for name in path {
                node = node.children().find(|c| c.has_tag_name(*name))?;
            }
            Some(node)
        };
        let kind = find(&["ref-type"]).and_then(|n| n.attribute("name")).unwrap_or("");
        let kind = match kind {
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
            find(&["contributors", role])
                .map(|list| {
                    list.children().filter(|c| c.has_tag_name("author")).map(|a| person(&text(Some(a)))).collect()
                })
                .unwrap_or_default()
        };
        let mut item = serde_json::Map::new();
        let id = text(find(&["rec-number"]));
        item.insert("id".into(), Value::String(format!("endnote-{id}")));
        item.insert("type".into(), Value::String(kind.into()));
        let authors = people("authors");
        if !authors.is_empty() {
            item.insert("author".into(), Value::Array(authors));
        }
        let editors = people("secondary-authors");
        if !editors.is_empty() {
            item.insert("editor".into(), Value::Array(editors));
        }
        let container = text(find(&["titles", "secondary-title"]));
        let container = if container.is_empty() { text(find(&["periodical", "full-title"])) } else { container };
        for (name, value) in [
            ("title", text(find(&["titles", "title"]))),
            ("container-title", container),
            ("volume", text(find(&["volume"]))),
            ("issue", text(find(&["number"]))),
            ("page", text(find(&["pages"]))),
            ("publisher", text(find(&["publisher"]))),
            ("publisher-place", text(find(&["pub-location"]))),
            ("DOI", text(find(&["electronic-resource-num"]))),
            ("ISBN", text(find(&["isbn"]))),
            ("URL", text(find(&["urls", "related-urls", "url"]))),
        ] {
            if !value.is_empty() {
                item.insert(name.into(), Value::String(value));
            }
        }
        let year = text(find(&["dates", "year"]));
        if !year.is_empty() {
            item.insert("issued".into(), serde_json::json!({ "raw": year }));
        }
        items.push(Value::Object(item));
    }
    (!items.is_empty()).then_some(items)
}

/// A name as EndNote and Word write it (`Lovelace, Ada` or `Ada
/// Lovelace`), as a CSL name.
fn person(name: &str) -> Value {
    match name.split_once(',') {
        Some((family, given)) => serde_json::json!({ "family": family.trim(), "given": given.trim() }),
        None => match name.trim().rsplit_once(' ') {
            Some((given, family)) => serde_json::json!({ "family": family, "given": given }),
            None => serde_json::json!({ "family": name.trim() }),
        },
    }
}

/// The sources of Word's own citation manager (a `b:Sources` part of the
/// package), as CSL items whose `id` is the source's tag.
pub fn word_sources(xml: &str) -> Vec<Value> {
    const NS_B: &str = "http://schemas.openxmlformats.org/officeDocument/2006/bibliography";
    let Ok(doc) = roxmltree::Document::parse(xml) else { return vec![] };
    let mut items = vec![];
    for source in doc.descendants().filter(|n| n.has_tag_name((NS_B, "Source"))) {
        let field = |name: &str| -> String {
            source
                .children()
                .find(|c| c.has_tag_name((NS_B, name)))
                .and_then(|c| c.text())
                .unwrap_or("")
                .trim()
                .to_string()
        };
        let tag = field("Tag");
        if tag.is_empty() {
            continue;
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
            let people: Vec<Value> = source
                .children()
                .filter(|n| n.has_tag_name((NS_B, role)))
                .flat_map(|r| r.descendants().filter(|n| n.has_tag_name((NS_B, "Person"))))
                .map(|p| {
                    let part = |name: &str| {
                        p.children()
                            .filter(|c| c.has_tag_name((NS_B, name)))
                            .filter_map(|c| c.text())
                            .collect::<Vec<_>>()
                            .join(" ")
                    };
                    let given = [part("First"), part("Middle")].join(" ").trim().to_string();
                    serde_json::json!({ "family": part("Last"), "given": given })
                })
                .collect();
            let corporate = source
                .children()
                .filter(|n| n.has_tag_name((NS_B, role)))
                .flat_map(|r| r.descendants().filter(|n| n.has_tag_name((NS_B, "Corporate"))))
                .filter_map(|c| c.text())
                .map(|t| serde_json::json!({ "literal": t.trim() }));
            let people: Vec<Value> = people.into_iter().chain(corporate).collect();
            if !people.is_empty() {
                item.insert(csl.into(), Value::Array(people));
            }
        }
        let container = [field("JournalName"), field("BookTitle"), field("ConferenceName"), field("PeriodicalTitle")]
            .into_iter()
            .find(|t| !t.is_empty())
            .unwrap_or_default();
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
        ] {
            if !value.is_empty() {
                item.insert(name.into(), Value::String(value));
            }
        }
        let year = field("Year");
        if !year.is_empty() {
            item.insert("issued".into(), serde_json::json!({ "raw": year }));
        }
        items.push(Value::Object(item));
    }
    items
}

/// The tags a citation of Word's own manager cites: `CITATION Lov43 \l
/// 1033 \m Fou22` cites `Lov43` and `Fou22`.
pub fn word_citation(instruction: &str) -> Vec<String> {
    let words: Vec<&str> = instruction.split_whitespace().collect();
    let mut tags = vec![];
    if let Some(first) = words.get(1).filter(|w| !w.starts_with('\\')) {
        tags.push(first.to_string());
    }
    for pair in words.windows(2) {
        if pair[0] == "\\m" {
            tags.push(pair[1].to_string());
        }
    }
    tags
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

    #[test]
    fn endnote_and_word_citations_are_bibtex_entries() {
        let field = r#"ADDIN EN.CITE <EndNote><Cite><Author>Lovelace</Author><Year>1843</Year><RecNum>7</RecNum><record><rec-number>7</rec-number><ref-type name="Journal Article">17</ref-type><contributors><authors><author><style face="normal">Lovelace, Ada</style></author></authors></contributors><titles><title>Notes</title><secondary-title>Memoirs</secondary-title></titles><pages>1-20</pages><volume>3</volume><dates><year>1843</year></dates></record></Cite></EndNote>"#;
        let items = endnote(field).unwrap();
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
}
