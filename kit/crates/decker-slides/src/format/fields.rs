//! One element, one slide or one layout as fields, read and changed one by one.
//!
//! The file of a presentation says everything a slide can be, with one name for each thing
//! (`records.rs`). A program that edits a presentation piece by piece (an assistant, see
//! `docs/manual/src/assistant.md`) uses the same names: it is shown an element as the fields the file
//! would hold, in JSON, and changes it by naming the fields that differ. There is thus one
//! description of an element to learn, and one place that reads it.
//!
//! - [`element_fields`], [`slide_fields`], [`head_fields`], [`design_fields`] give the
//!   fields of what is there;
//! - [`new_element`], [`new_slide`] make something from its fields;
//! - [`changed_element`], [`changed_slide`], [`changed_head`], [`changed_design`] give it
//!   back with some fields changed: a field that is `null` goes back to its usual value, one
//!   that is not named stays.
//!
//! The schemas ([`element_schema`] and the others) describe the fields, from the comments of
//! `records.rs`.

use std::collections::BTreeSet;

use decker_doc::{Diagnostic, Metadata};
use decker_text::markdown::Names;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};

use super::records::{ElementRecord, FileRecord, LayoutRecord, SlideRecord, ThemeRecord};
use super::unread::{self, Keeps, Way};
use super::{read::Reader, write, FormatError};
use crate::element::{Element, ElementKind};
use crate::presentation::{Presentation, Settings};
use crate::slide::Slide;
use crate::theme::{Layout, Theme};

/// The fields of a presentation that are lists of their own things, and the number of the format: the
/// head of the file leaves them out.
const LISTS: [&str; 6] = ["format", "themes", "layouts", "slides", "comments", "proposals"];

/// A layout or a theme, whichever has the name asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Design {
    /// A layout.
    Layout(Layout),
    /// A theme.
    Theme(Theme),
}

/// A record as a JSON object. A record holds only what JSON can hold, so this gives an empty
/// object for nothing but a bug.
fn object(record: &impl Serialize) -> Map<String, Value> {
    match serde_json::to_value(record) {
        Ok(Value::Object(fields)) => fields,
        _ => Map::new(),
    }
}

/// The names a record of the presentation has already that decker does not know: they may stay.
type Known = BTreeSet<String>;

/// The last name of the way to a field.
fn last(way: &Way) -> String {
    way.last().cloned().unwrap_or_default()
}

/// The names in some fields that decker does not know.
fn unknown<T: DeserializeOwned>(fields: &Map<String, Value>) -> Known {
    unread::read::<T, _>(fields).map_or_else(|_| Known::new(), |(_, ways)| ways.iter().map(last).collect())
}

/// A record from a JSON object. A field decker does not know is refused, unless it is one of `known`, or `known` is
/// `None`.
fn record<T: DeserializeOwned + Keeps + JsonSchema>(fields: Value, known: Option<&Known>) -> Result<T, FormatError> {
    let refused = |error: serde_json::Error| FormatError::Fields(error.to_string());
    let (mut record, ways) = unread::read::<T, _>(&fields).map_err(refused)?;
    for way in ways {
        let name = last(&way);
        if known.is_some_and(|known| !known.contains(&name)) {
            return Err(FormatError::Fields(not_known::<T>(&way, &name)));
        }
        let value = way.iter().try_fold(&fields, |value, name| match value {
            Value::Array(list) => list.get(name.parse::<usize>().ok()?),
            value => value.get(name),
        });
        // TOML has no `null`: a field with nothing in it is left out.
        if let Some(value) = value.and_then(|value| serde_json::from_value(value.clone()).ok()) {
            unread::keep(&mut record, &way, value);
        }
    }
    Ok(record)
}

/// Says that a field is not known, with those there are when it is one of the record itself.
fn not_known<T: JsonSchema>(way: &Way, name: &str) -> String {
    let schema = schemars::schema_for!(T);
    let fields = schema.get("properties").and_then(Value::as_object).filter(|_| way.len() == 1);
    let names: Vec<String> = fields.into_iter().flat_map(Map::keys).map(|field| format!("`{field}`")).collect();
    if names.is_empty() {
        return format!("unknown field `{name}`");
    }
    format!("unknown field `{name}`: the fields are {}", names.join(", "))
}

/// Puts the changes over the fields: `null` takes a field out, anything else takes its
/// place. An object inside (the `style` of a layout) is changed field by field too.
fn change(fields: &mut Map<String, Value>, changes: Map<String, Value>) {
    for (name, value) in changes {
        match (fields.get_mut(&name), value) {
            (_, Value::Null) => {
                fields.remove(&name);
            }
            (Some(Value::Object(inside)), Value::Object(changes)) => change(inside, changes),
            (_, value) => {
                fields.insert(name, value);
            }
        }
    }
}

/// The fields of an element, with its `id`, and those of the elements of a group.
///
/// ```
/// use decker_slides::{format, Container, ElementAttrs, ElementKind, Formula, Presentation, SlideAttrs};
/// use std::collections::BTreeSet;
///
/// let mut presentation = Presentation::new();
/// let slide = presentation.push_slide(SlideAttrs::default());
/// let kind = ElementKind::Formula(Formula { source: "a = b".into(), ..Formula::default() });
/// let id = presentation.push_element(&Container::Slide(slide), ElementAttrs::default(), kind).unwrap();
///
/// let element = presentation.element(id).unwrap().clone();
/// assert_eq!(format::element_fields(&element)["source"], "a = b");
///
/// let changes = serde_json::json!({ "source": "a = c" });
/// let changed = format::changed_element(&mut presentation, &element, changes, &BTreeSet::new())?;
/// assert_eq!((changed.id, &format::element_fields(&changed)["source"]), (id, &"a = c".into()));
/// # Ok::<(), decker_slides::format::FormatError>(())
/// ```
pub fn element_fields(element: &Element) -> Value {
    let mut fields = Map::new();
    fields.insert("id".into(), element.id.0.into());
    fields.append(&mut object(&write::element(element)));
    if let ElementKind::Group(group) = &element.kind {
        fields.insert("elements".into(), group.elements.iter().map(element_fields).collect());
    }
    Value::Object(fields)
}

/// The fields of a slide, with its `id` and without its elements.
pub fn slide_fields(slide: &Slide) -> Value {
    let mut fields = Map::new();
    fields.insert("id".into(), slide.id.0.into());
    fields.append(&mut object(&write::slide(slide)));
    fields.remove("elements");
    Value::Object(fields)
}

/// The fields of the presentation as a whole: its title block and its settings.
pub fn head_fields(presentation: &Presentation) -> Value {
    let mut fields = object(&write::file(presentation));
    fields.retain(|name, _| !LISTS.contains(&name.as_str()));
    Value::Object(fields)
}

/// The fields of the layout or the theme of that name; `None` when there is none. Its
/// elements have no `id`: they are changed as a whole.
pub fn design_fields(presentation: &Presentation, name: &str) -> Option<Value> {
    let fields = match (presentation.layout(name), presentation.theme(name)) {
        (Some(layout), _) => object(&write::layout(layout)),
        (None, Some(theme)) => object(&write::theme(theme)),
        (None, None) => return None,
    };
    Some(Value::Object(fields))
}

/// Lends a reader the presentation, which gives the ids, and takes it back.
fn reading<T>(
    presentation: &mut Presentation,
    acronyms: &BTreeSet<String>,
    read: impl FnOnce(&mut Reader<'_>) -> Result<T, FormatError>,
) -> Result<T, FormatError> {
    let names = Names { labels: BTreeSet::new(), acronyms: acronyms.clone() };
    let mut reader = Reader::new(&names, std::mem::take(presentation));
    let before = reader.presentation.put_right.len();
    let done = read(&mut reader);
    *presentation = reader.presentation;
    let refused = presentation.put_right.split_off(before);
    accepted(&refused)?;
    done
}

/// Refuses fields with a number that cannot be used: who gives fields one by one can give another, where a file
/// is opened all the same.
fn accepted(refused: &[Diagnostic]) -> Result<(), FormatError> {
    refused.first().map_or(Ok(()), |one| Err(FormatError::Fields(one.message.clone())))
}

/// Makes an element from its fields, with ids nothing in the presentation has. It is not put
/// anywhere yet. `acronyms` are as in [`super::read()`].
///
/// # Errors
///
/// [`FormatError`] when a field is not known or cannot be read.
pub fn new_element(
    presentation: &mut Presentation,
    fields: Value,
    acronyms: &BTreeSet<String>,
) -> Result<Element, FormatError> {
    let record: ElementRecord = record(fields, Some(&Known::new()))?;
    reading(presentation, acronyms, |reader| reader.element(record))
}

/// Makes a slide from its fields (its `elements` among them), with ids nothing in the
/// presentation has. It is not put anywhere yet.
///
/// # Errors
///
/// As [`new_element`].
pub fn new_slide(
    presentation: &mut Presentation,
    fields: Value,
    acronyms: &BTreeSet<String>,
) -> Result<Slide, FormatError> {
    let record: SlideRecord = record(fields, Some(&Known::new()))?;
    reading(presentation, acronyms, |reader| reader.slide(record))
}

/// An element with some fields changed. It keeps its id. The elements of a group are not
/// changed this way: each has its own id.
///
/// # Errors
///
/// As [`new_element`]; and when `changes` is not an object, or changes the elements of a
/// group.
pub fn changed_element(
    presentation: &mut Presentation,
    element: &Element,
    changes: Value,
    acronyms: &BTreeSet<String>,
) -> Result<Element, FormatError> {
    let mut fields = object(&write::element(element));
    let changes = asked(changes)?;
    if changes.contains_key("elements") {
        return Err(FormatError::Fields("the elements of a group are changed one by one, each by its id".into()));
    }
    let known = unknown::<ElementRecord>(&fields);
    change(&mut fields, changes);
    let record: ElementRecord = record(Value::Object(fields), Some(&known))?;
    let mut changed = reading(presentation, acronyms, |reader| reader.element(record))?;
    changed.id = element.id;
    if let (ElementKind::Group(new), ElementKind::Group(old)) = (&mut changed.kind, &element.kind) {
        new.elements.clone_from(&old.elements);
    }
    Ok(changed)
}

/// A slide with some fields changed. It keeps its id and its elements.
///
/// # Errors
///
/// As [`changed_element`].
pub fn changed_slide(
    presentation: &mut Presentation,
    slide: &Slide,
    changes: Value,
    acronyms: &BTreeSet<String>,
) -> Result<Slide, FormatError> {
    let mut fields = object(&write::slide(slide));
    fields.remove("elements");
    let changes = asked(changes)?;
    if changes.contains_key("elements") {
        return Err(FormatError::Fields("the elements of a slide are changed one by one, each by its id".into()));
    }
    let known = unknown::<SlideRecord>(&fields);
    change(&mut fields, changes);
    let record: SlideRecord = record(Value::Object(fields), Some(&known))?;
    let changed = reading(presentation, acronyms, |reader| reader.slide(record))?;
    Ok(Slide { id: slide.id, elements: slide.elements.clone(), ..changed })
}

/// The title block and the settings of a presentation with some fields changed.
///
/// # Errors
///
/// As [`changed_element`].
pub fn changed_head(
    presentation: &Presentation,
    changes: Value,
    acronyms: &BTreeSet<String>,
) -> Result<(Metadata, Settings), FormatError> {
    let mut fields = object(&write::file(presentation));
    let changes = asked(changes)?;
    fields.retain(|name, _| !LISTS.contains(&name.as_str()));
    if let Some(list) = LISTS.iter().find(|list| changes.contains_key(**list)) {
        return Err(FormatError::Fields(format!("the {list} are not a field of the presentation as a whole")));
    }
    let known = unknown::<FileRecord>(&fields);
    change(&mut fields, changes);
    read_head(Value::Object(fields), Some(&known), acronyms)
}

/// The title block and the settings as fields say they are, all of them given.
///
/// # Errors
///
/// As [`changed_element`].
pub(crate) fn head_of(fields: Value) -> Result<(Metadata, Settings), FormatError> {
    read_head(fields, None, &BTreeSet::new())
}

/// Reads all the fields of a title block and its settings.
fn read_head(
    fields: Value,
    known: Option<&Known>,
    acronyms: &BTreeSet<String>,
) -> Result<(Metadata, Settings), FormatError> {
    let record: FileRecord = record(fields, known)?;
    let names = Names { labels: BTreeSet::new(), acronyms: acronyms.clone() };
    let read = Reader::new(&names, Presentation::new()).file(record)?;
    accepted(&read.put_right)?;
    Ok((read.meta, read.settings))
}

/// The layout or the theme of that name with some fields changed; `None` when there is none.
/// Its elements get new ids when they are among the changes.
///
/// # Errors
///
/// As [`changed_element`].
pub fn changed_design(
    presentation: &mut Presentation,
    name: &str,
    changes: Value,
    acronyms: &BTreeSet<String>,
) -> Result<Option<Design>, FormatError> {
    let changes = asked(changes)?;
    let own_elements = !changes.contains_key("elements");
    let Some(Value::Object(mut fields)) = design_fields(presentation, name) else { return Ok(None) };
    let known = match presentation.layout(name) {
        Some(_) => unknown::<LayoutRecord>(&fields),
        None => unknown::<ThemeRecord>(&fields),
    };
    change(&mut fields, changes);
    read_design(presentation, name, (fields, Some(&known)), own_elements, acronyms)
}

/// The layout or the theme of that name as other fields say it is, all of them given; `None` when there is
/// none. With `own_elements` it keeps those it has.
///
/// # Errors
///
/// As [`changed_element`].
pub(crate) fn design_of(
    presentation: &mut Presentation,
    name: &str,
    fields: Map<String, Value>,
    own_elements: bool,
    acronyms: &BTreeSet<String>,
) -> Result<Option<Design>, FormatError> {
    read_design(presentation, name, (fields, None), own_elements, acronyms)
}

/// Reads all the fields of a layout or a theme, given with the names not known that may stay (see [`record`]).
fn read_design(
    presentation: &mut Presentation,
    name: &str,
    (fields, known): (Map<String, Value>, Option<&Known>),
    own_elements: bool,
    acronyms: &BTreeSet<String>,
) -> Result<Option<Design>, FormatError> {
    let fields = Value::Object(fields);
    if let Some(old) = presentation.layout(name).cloned() {
        let record: LayoutRecord = record(fields, known)?;
        let mut layout = reading(presentation, acronyms, |reader| reader.layout(record))?;
        if own_elements {
            layout.elements = old.elements;
        }
        return Ok(Some(Design::Layout(layout)));
    }
    let Some(old) = presentation.theme(name).cloned() else { return Ok(None) };
    let record: ThemeRecord = record(fields, known)?;
    let mut theme = reading(presentation, acronyms, |reader| reader.theme(record))?;
    if own_elements {
        theme.elements = old.elements;
    }
    Ok(Some(Design::Theme(theme)))
}

/// The changes asked for, which must be an object. An `id` given back with them is dropped:
/// it is shown with the fields and is not one of them.
fn asked(changes: Value) -> Result<Map<String, Value>, FormatError> {
    match changes {
        Value::Object(mut changes) => {
            changes.remove("id");
            Ok(changes)
        }
        _ => Err(FormatError::Fields("the changes are written as an object: {\"field\": value}".into())),
    }
}

/// The JSON schema of the fields of an element, whatever its kind.
pub fn element_schema() -> Value {
    schemars::schema_for!(ElementRecord).to_value()
}

/// The JSON schema of the fields of a slide.
pub fn slide_schema() -> Value {
    schemars::schema_for!(SlideRecord).to_value()
}

/// The JSON schema of the whole file, which has that of its title block, its layouts and its
/// themes.
pub fn file_schema() -> Value {
    schemars::schema_for!(FileRecord).to_value()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::slide::SlideAttrs;
    use crate::Container;

    #[test]
    fn a_slide_is_made_from_its_fields_and_changed_field_by_field() {
        let mut presentation = Presentation::new();
        let none = BTreeSet::new();
        let elements = json!([{"type": "text", "rect": [0, 0, 100, 50], "paragraphs": [{"text": "The *moon*"}]}]);
        let made = json!({"section": "Tides", "notes": "Slowly.", "elements": elements});
        let slide = new_slide(&mut presentation, made, &none).unwrap();
        assert_eq!((slide.title().as_str(), slide.attrs.section.as_deref()), ("The moon", Some("Tides")));

        let changes = json!({"section": null, "background": "#102030"});
        let changed = changed_slide(&mut presentation, &slide, changes, &none).unwrap();
        assert_eq!((changed.id, changed.attrs.section, &changed.elements), (slide.id, None, &slide.elements));
        assert_eq!(changed.notes, slide.notes);
        assert!(changed.attrs.background.is_some());
    }

    #[test]
    fn a_field_that_does_not_exist_is_refused_by_name() {
        let mut presentation = Presentation::new();
        let slide = presentation.push_slide(SlideAttrs::default());
        assert!(presentation.elements(&Container::Slide(slide)).is_some());
        let refused = new_element(&mut presentation, json!({"type": "text", "tint": "red"}), &BTreeSet::new());
        let said = refused.unwrap_err().to_string();
        assert!(said.contains("tint"), "{said}");
        // The presentation lent to the reader came back.
        assert_eq!(presentation.slides().len(), 1);
    }

    #[test]
    fn the_list_of_the_pictures_takes_the_place_of_the_one_there() {
        let mut presentation = Presentation::new();
        for credit in ["Ana", "Ben"] {
            let pictures = json!({"pictures": [{"file": "tank.png", "credit": credit}]});
            presentation.meta = changed_head(&presentation, pictures, &BTreeSet::new()).unwrap().0;
            let known: Vec<&str> = presentation.meta.pictures.iter().map(|one| one.credit.author.as_str()).collect();
            assert_eq!(known, [credit]);
        }
    }

    #[test]
    fn the_schema_says_what_each_field_is() {
        let schema = element_schema();
        let steps = &schema["properties"]["steps"]["description"];
        assert_eq!(steps, "The build steps.");
    }
}
