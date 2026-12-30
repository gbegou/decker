//! The description of a tool's arguments, as JSON Schema.
//!
//! The schemas are written from the Rust types. For the arguments of a tool, which are types of this
//! crate, the comments become the descriptions an assistant reads: they are written for it. For the
//! fields of a slide or a title block, which are types of the documents, the words are those of
//! `words_of_fields.rs`, and no comment is sent. What `schemars` writes is then made shorter and
//! plainer: some programs do not follow references inside a schema, and every word of a tool's
//! description takes room in what the assistant can keep in mind.

use schemars::generate::SchemaSettings;
use schemars::JsonSchema;
use serde_json::{json, Map, Value};

use crate::words_of_fields::{Words, ELEMENT, FILE, HEAD, SLIDE};

/// The schema of a type, with everything written in place.
pub fn of<T: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft2020_12().with(|settings| settings.inline_subschemas = true);
    let mut schema = settings.into_generator().into_root_schema_for::<T>().to_value();
    plain(&mut schema);
    // Some programs refuse an object that does not say it has no properties.
    if let Some(fields) = schema.as_object_mut().filter(|fields| fields.get("type") == Some(&json!("object"))) {
        fields.entry("properties").or_insert_with(|| json!({}));
        // "The arguments of `read`": the tool says more of itself.
        fields.remove("description");
    }
    schema
}

/// The fields of an element of a slide that most calls use. The list of the tools has these; the
/// others are described when they are asked for (`tools/describe.rs`).
const USUAL: [&str; 16] = [
    "type",
    "rect",
    "text",
    "placeholder",
    "source",
    "alt",
    "caption",
    "shape",
    "fill",
    "stroke",
    "color",
    "size",
    "rows",
    "appear",
    "disappear",
    "elements",
];

/// The schema of all the fields of an element of a slide. The elements a group holds are described
/// once: a schema that contains itself is refused by some programs.
pub fn element() -> Value {
    let mut schema = in_place(decker_slides::format::element_schema());
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.insert("elements".into(), json!({"type": "array", "items": {"type": "object"}}));
        // Three short forms an assistant may use, which the file does not have (`slide_edits.rs`).
        properties.insert("text".into(), json!({"type": "string"}));
        properties.insert("appear".into(), json!({"type": "integer"}));
        properties.insert("disappear".into(), json!({"type": "integer"}));
    }
    told(schema, ELEMENT)
}

/// The schema of the usual fields of an element, with the names of the others.
pub fn usual_element() -> Value {
    let mut schema = element();
    let Some(fields) = schema.as_object_mut() else { return schema };
    let mut others = Vec::new();
    if let Some(properties) = fields.get_mut("properties").and_then(Value::as_object_mut) {
        properties.retain(|name, _| {
            let usual = USUAL.contains(&name.as_str());
            if !usual {
                others.push(name.clone());
            }
            usual
        });
    }
    fields.insert("additionalProperties".into(), json!(true));
    let about = format!("The usual fields. `describe_fields` tells of the others: {}.", others.join(", "));
    fields.insert("description".into(), about.into());
    schema
}

/// The schema of the fields of a slide, without its elements.
pub fn slide() -> Value {
    told(without(in_place(decker_slides::format::slide_schema()), &["elements"]), SLIDE)
}

/// The schema of the title block and the settings of a presentation, without what the tool
/// does not change.
pub fn head() -> Value {
    const ELSEWHERE: [&str; 7] =
        ["themes", "layouts", "slides", "comments", "proposals", "bibliography", "track_changes"];
    let mut schema = told(without(in_place(decker_slides::format::file_schema()), &ELSEWHERE), HEAD);
    if let Some(place) = schema.pointer_mut("/properties/file") {
        let own = place["description"].clone();
        *place = file();
        place["description"] = own;
    }
    if let Some(edition) = schema.pointer_mut("/properties/editions/additionalProperties") {
        // What an edition says of answers is for documents.
        *edition = without(edition.take(), &["values", "answers", "question_text"]);
    }
    schema
}

/// The schema of the metadata of the PDFs made of a document or a presentation.
pub fn file() -> Value {
    told(of::<decker_doc::FileMetadataEntry>(), FILE)
}

/// A schema whose comments are replaced by the words written for an assistant.
fn told(mut schema: Value, words: Words) -> Value {
    without_comments(&mut schema);
    each_field(&mut schema, "", &mut |path, field| {
        let said = words.iter().find(|(name, _)| *name == path).map_or("", |(_, said)| said);
        if let Some(field) = field.as_object_mut().filter(|_| !said.is_empty()) {
            field.insert("description".into(), said.into());
        }
    });
    schema
}

/// Takes the comments out of a schema. A field may be called `description`: its schema is an object,
/// where a comment is a text.
fn without_comments(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            if fields.get("description").is_some_and(Value::is_string) {
                fields.remove("description");
            }
            fields.values_mut().for_each(without_comments);
        }
        Value::Array(items) => items.iter_mut().for_each(without_comments),
        _ => {}
    }
}

/// Calls `visit` with each field of a schema and its path (`steps.at`), those inside lists and
/// inside a choice with nothing included.
///
/// `&mut dyn FnMut` is "any function that may change what it holds on to": one that gathers the
/// paths, or one that writes in the fields.
fn each_field(schema: &mut Value, path: &str, visit: &mut dyn FnMut(&str, &mut Value)) {
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        for (name, field) in properties {
            let path = if path.is_empty() { name.clone() } else { format!("{path}.{name}") };
            each_field(field, &path, visit);
            visit(&path, field);
        }
    }
    if let Some(items) = schema.get_mut("items") {
        each_field(items, path, visit);
    }
    for one in schema.get_mut("anyOf").and_then(Value::as_array_mut).into_iter().flatten() {
        each_field(one, path, visit);
    }
}

/// A schema without some of its properties.
fn without(mut schema: Value, names: &[&str]) -> Value {
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.retain(|name, _| !names.contains(&name.as_str()));
    }
    schema
}

/// A schema with its references (`$ref`) replaced by what they name. One that names itself
/// stops at an object without a description, which its caller replaces.
fn in_place(mut schema: Value) -> Value {
    let definitions = schema.as_object_mut().and_then(|schema| schema.remove("$defs"));
    let definitions = definitions.and_then(|definitions| definitions.as_object().cloned()).unwrap_or_default();
    replace(&mut schema, &definitions, 0);
    plain(&mut schema);
    schema
}

/// The deepest a reference is followed inside another: enough for every type here, and an
/// end for one that contains itself.
const DEEPEST: usize = 3;

/// Replaces the references in a value.
fn replace(value: &mut Value, definitions: &Map<String, Value>, depth: usize) {
    match value {
        Value::Object(fields) => {
            let named = fields.get("$ref").and_then(Value::as_str).and_then(|path| path.rsplit('/').next());
            if let Some(definition) = named.and_then(|name| definitions.get(name)).cloned() {
                let description = fields.get("description").cloned();
                *value = if depth < DEEPEST { definition } else { json!({"type": "object"}) };
                replace(value, definitions, depth + 1);
                // The words beside the reference are about this use of the type.
                if let (Some(description), Value::Object(fields)) = (description, value) {
                    fields.insert("description".into(), description);
                }
                return;
            }
            fields.values_mut().for_each(|inside| replace(inside, definitions, depth));
        }
        Value::Array(items) => items.iter_mut().for_each(|inside| replace(inside, definitions, depth)),
        _ => {}
    }
}

/// Leaves out what an assistant has no use for, and writes a choice between words as a list
/// of words.
fn plain(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for noise in ["$schema", "title", "format", "default"] {
                // A property may have one of these names: its schema is an object. A default
                // may be an object too, but stands beside the word for a type.
                let of_a_schema = noise == "default" && fields.get("type").is_some_and(|kind| !kind.is_object());
                if of_a_schema || !fields.get(noise).is_some_and(Value::is_object) {
                    fields.remove(noise);
                }
            }
            // That a number is not negative is said by every id and every rank, and the tool checks it.
            if fields.get("minimum") == Some(&json!(0)) {
                fields.remove("minimum");
            }
            // The list says what it holds: "An author, as written" adds nothing to "The authors".
            if fields.contains_key("description") {
                if let Some(item) = fields.get_mut("items").and_then(Value::as_object_mut) {
                    item.remove("description");
                }
            }
            if let Some(words) = fields.get("oneOf").and_then(words_of) {
                fields.remove("oneOf");
                // "`Left`: To the left" says nothing that `Left` does not.
                let is_plain = words.iter().all(|(name, about)| repeats(name, about));
                let (names, about): (Vec<Value>, Vec<String>) = words.into_iter().unzip();
                let about = if is_plain { String::new() } else { about.join(" ") };
                let own = fields.get("description").and_then(Value::as_str).unwrap_or_default();
                let description = format!("{own} {about}").trim().to_string();
                fields.insert("type".into(), "string".into());
                fields.insert("enum".into(), names.into());
                fields.insert("description".into(), description.into());
            }
            if let Some(Value::String(words)) = fields.get_mut("description") {
                *words = sentence(words);
            }
            fields.values_mut().for_each(plain);
            left_out(fields);
            without_nothing(fields);
        }
        Value::Array(items) => items.iter_mut().for_each(plain),
        _ => {}
    }
}

/// Writes "this, or nothing" (`anyOf` with `null`) as one type that may be `null`, shorter. What the type says of itself is
/// kept for a list of choices, beside what the field says.
fn left_out(fields: &mut Map<String, Value>) {
    let Some([one, nothing]) = fields.get("anyOf").and_then(Value::as_array).map(Vec::as_slice) else { return };
    let (Some(one), true) = (one.as_object(), *nothing == json!({"type": "null"})) else { return };
    let (Some(Value::String(kind)), mut one) = (one.get("type"), one.clone()) else { return };
    one.insert("type".into(), json!([kind, "null"]));
    if let Some(choices) = one.get_mut("enum").and_then(Value::as_array_mut) {
        choices.push(Value::Null);
    }
    let about =
        |fields: &Map<String, Value>| fields.get("description").and_then(Value::as_str).unwrap_or_default().to_string();
    let (own, choices) = (about(fields), Some(about(&one)).filter(|about| about.contains('`')).unwrap_or_default());
    one.insert("description".into(), format!("{own} {choices}").trim().into());
    fields.remove("anyOf");
    fields.extend(one);
}

/// Leaves out that a field may be `null` when it may be left out, which says the same.
fn without_nothing(fields: &mut Map<String, Value>) {
    let required = fields.get("required").and_then(Value::as_array).cloned().unwrap_or_default();
    let Some(properties) = fields.get_mut("properties").and_then(Value::as_object_mut) else { return };
    for (_, schema) in properties.iter_mut().filter(|(name, _)| !required.contains(&json!(name))) {
        if let Some(kinds) = schema.get_mut("type").and_then(Value::as_array_mut) {
            kinds.retain(|kind| kind != "null");
            if let [kind] = kinds.as_slice() {
                schema["type"] = kind.clone();
            }
            if let Some(choices) = schema.get_mut("enum").and_then(Value::as_array_mut) {
                choices.retain(|choice| !choice.is_null());
            }
        }
    }
}

/// A comment of the source as a sentence for an assistant: its lines end where the source wants,
/// and a link to a field (`` [`Shape::flip`] ``) is the name of the field.
fn sentence(comment: &str) -> String {
    let words = comment.replace('\n', " ");
    let mut pieces = words.split("[`");
    let mut said = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        match piece.split_once("`]") {
            Some((link, after)) => said.extend(["`", link.rsplit("::").next().unwrap_or(link), "`", after]),
            None => said.extend(["[`", piece]),
        }
    }
    said
}

/// Whether what is said of a word ("`Left`: To the left.") is that word again, in a few more.
fn repeats(name: &Value, about: &str) -> bool {
    let name = name.as_str().unwrap_or_default().to_lowercase();
    let said = about.split_once(": ").map_or("", |(_, said)| said).to_lowercase();
    said.split_whitespace().count() <= 3 && said.contains(&name)
}

/// The words of a choice where each is a constant, with what each means; `None` for a choice
/// between other things.
fn words_of(choice: &Value) -> Option<Vec<(Value, String)>> {
    let word = |one: &Value| {
        let name = one.get("const")?.as_str()?.to_string();
        let about = one.get("description").and_then(Value::as_str).unwrap_or_default();
        Some((Value::from(name.clone()), format!("`{name}`: {about}")))
    };
    choice.as_array()?.iter().map(word).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a word is anywhere in a value, as a name or as a text.
    fn has(value: &Value, word: &str) -> bool {
        value.to_string().contains(word)
    }

    #[test]
    fn a_field_that_may_be_left_out_is_not_said_to_be_null() {
        let either = json!(["number", "null"]);
        let mut schema = json!({"properties": {"a": {"type": either}, "b": {"type": either}}, "required": ["b"]});
        plain(&mut schema);
        assert_eq!(schema["properties"]["a"]["type"], "number");
        assert_eq!(schema["properties"]["b"]["type"], either);
    }

    #[test]
    fn the_schema_of_an_element_refers_to_nothing_and_ends() {
        let schema = element();
        assert!(!has(&schema, "$ref"), "{schema}");
        assert_eq!(schema["properties"]["source"]["type"], "string");
        assert!(has(&schema["properties"]["steps"], "opacity"));
        assert!(schema["properties"]["shape"]["enum"].is_array(), "{}", schema["properties"]["shape"]);
        // Where the text sits: the names say it all.
        assert!(schema["properties"]["vertical"]["enum"].is_array());
        assert!(!has(&schema["properties"]["vertical"], "At the top"), "{}", schema["properties"]["vertical"]);
        assert!(has(&schema["properties"]["shape"], "A path through"));
    }

    #[test]
    fn a_link_of_a_comment_is_the_name_of_what_it_leads_to() {
        assert_eq!(sentence("When [`Shape::flip`]\nis set, as [`flip`]."), "When `flip` is set, as `flip`.");
        assert_eq!(sentence("A key, `[@key]`, and [`open"), "A key, `[@key]`, and [`open");
    }

    #[test]
    fn every_field_of_a_slide_has_words_and_every_word_a_field() {
        for (mut schema, words) in [(element(), ELEMENT), (slide(), SLIDE), (file(), FILE)] {
            let mut fields = Vec::new();
            each_field(&mut schema, "", &mut |path, _| fields.push(path.to_string()));
            let named: Vec<&str> = words.iter().map(|(name, _)| *name).collect();
            let silent: Vec<&String> = fields.iter().filter(|field| !named.contains(&field.as_str())).collect();
            assert!(silent.is_empty(), "say in `words_of_fields.rs` what these are: {silent:?}");
            let gone: Vec<&&str> = named.iter().filter(|name| !fields.iter().any(|field| field == *name)).collect();
            assert!(gone.is_empty(), "no field has these names any more: {gone:?}");
        }
        let mut fields = Vec::new();
        each_field(&mut head(), "", &mut |path, _| fields.push(path.to_string()));
        fields.retain(|field| !field.starts_with("file."));
        assert!(fields.iter().all(|field| HEAD.iter().any(|(name, _)| name == field)), "{fields:?}");
        assert_eq!(fields.len(), HEAD.len(), "{fields:?}");
    }

    #[test]
    fn the_usual_fields_are_there_and_the_others_are_named() {
        let schema = usual_element();
        for name in USUAL {
            assert!(schema["properties"][name].is_object(), "{name}");
        }
        let about = schema["description"].as_str().expect("the names of the others");
        assert!(about.contains("steps") && about.contains("reveal") && !about.contains("placeholder"), "{about}");
    }

    #[test]
    fn a_property_called_title_is_kept() {
        assert!(head()["properties"]["title"].is_object());
        assert!(slide()["properties"].get("elements").is_none());
    }
}
