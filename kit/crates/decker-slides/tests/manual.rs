//! The manual's page on `presentation.toml` (`docs/manual/src/slide-source.md`) against the format itself: its
//! examples are read, and it names every field a file can have, with every word a field takes.

use std::collections::{BTreeMap, BTreeSet};

use decker_slides::format;
use serde_json::Value;

/// The page, with Unix line ends: a checkout on Windows may give it `\r\n`, and the tests below look for `\n`.
fn page() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../docs/manual/src/slide-source.md");
    std::fs::read_to_string(path).expect("the page is there").replace("\r\n", "\n")
}

/// What an example needs before it to be a whole file: the slide of an element, the element of its builds.
fn before(example: &str) -> &'static str {
    match example.lines().next().unwrap_or_default() {
        "[[slides.elements]]" => "[[slides]]\n",
        first if first.starts_with("[[slides.elements.steps") || first.starts_with("reveal") => {
            "[[slides]]\n[[slides.elements]]\ntype = \"table\"\nrows = [[\"a\"], [\"b\"]]\n"
        }
        _ => "",
    }
}

#[test]
fn every_example_is_read_without_a_word() {
    let page = page();
    let examples: Vec<&str> =
        page.split("```toml\n").skip(1).filter_map(|rest| rest.split_once("```")).map(|(example, _)| example).collect();
    assert!(examples.len() >= 8, "the page has its examples");
    for example in examples {
        let whole = format!("{}{example}", before(example));
        let read = format::read(&whole, &BTreeSet::new()).unwrap_or_else(|error| panic!("{error}\n{whole}"));
        assert!(read.put_right.is_empty(), "{:?}\n{whole}", read.put_right);
    }
}

/// What the page has no words for: the records that decker writes for itself, and the answers of an exam, which
/// only a document has.
const OWN: [&str; 3] = ["CommentRecord", "ProposalRecord", "Answers"];

/// The words that are the usual ones, which are not written, and `none`, which is an older way to say so.
const USUAL: [&str; 9] = ["Cut", "solid", "With", "EaseInOut", "WhenShown", "none", "everywhere", "automatic", "talk"];

/// The fields of a record, and the words that one of a few can be, wherever they are in a schema.
fn words_of(schema: &Value, found: &mut BTreeSet<String>) {
    match schema {
        Value::Object(fields) => {
            found.extend(fields.get("const").and_then(Value::as_str).map(String::from));
            let some = fields.get("enum").and_then(Value::as_array).into_iter().flatten();
            found.extend(some.filter_map(Value::as_str).map(String::from));
            fields.values().for_each(|inside| words_of(inside, found));
        }
        Value::Array(list) => list.iter().for_each(|inside| words_of(inside, found)),
        _ => {}
    }
}

#[test]
fn every_field_and_every_word_of_the_format_is_on_the_page() {
    let page = page();
    let schema = format::file_schema();
    let mut records: BTreeMap<String, &Value> = BTreeMap::from([("the file".to_string(), &schema)]);
    let parts = schema["$defs"].as_object().expect("the parts");
    // From the file on: what only a comment or a proposal has is not asked for.
    let mut to_see = vec![&schema["properties"]];
    while let Some(part) = to_see.pop() {
        let text = part.to_string();
        for (name, definition) in parts {
            let is_named = text.contains(&format!("\"#/$defs/{name}\""));
            if is_named && !OWN.contains(&name.as_str()) && !records.contains_key(name) {
                records.insert(name.clone(), definition);
                to_see.push(definition);
            }
        }
    }
    let mut missing = Vec::new();
    for (name, record) in &records {
        for field in record["properties"].as_object().into_iter().flat_map(|fields| fields.keys()) {
            // In the words of the page, in an example, or as a table of its own.
            let is_there = page.contains(&format!("`{field}`"))
                || page.contains(&format!("`{field} ="))
                || page.contains(&format!("\n{field} ="))
                || page.contains(&format!(" {field} ="))
                || page.contains(&format!("[[{field}]]"));
            if !is_there {
                missing.push(format!("the field {field} of {name}"));
            }
        }
        let mut words = BTreeSet::new();
        if *name != "the file" {
            words_of(record, &mut words);
        }
        words.retain(|word| !USUAL.contains(&word.as_str()) && !page.contains(&format!("\"{word}\"")));
        missing.extend(words.into_iter().map(|word| format!("the word {word} of {name}")));
    }
    assert!(missing.is_empty(), "docs/manual/src/slide-source.md says nothing of:\n{}", missing.join("\n"));
}
