//! How each edit of `edit_presentation` is made, on a draft of the presentation.
//!
//! `edit_slides.rs` says what an edit is ([`SlideEdit`]) and answers the call; here [`drafted`]
//! makes the edits, one after another, on a copy. If one is refused the copy is dropped, and the
//! presentation is as it was: an assistant never leaves half of what it asked for. The operations
//! gathered in the [`Draft`] are then applied as one step of undo, or kept as proposed changes.
//!
//! An edit gives fields as JSON (`{"rect": [40, 60, 300, 80]}`), with the names they have in
//! the file of a presentation. They are laid over the fields the slide or element has, and the
//! whole is read as the file is (`decker_slides::format`): so a wrong name or value is refused with
//! the same sentence as in a file. `in_full` first writes in full the short forms an assistant may use.

use std::collections::{BTreeMap, BTreeSet};

use decker_slides::edit::{self, Draft, Order};
use decker_slides::format::{self, FormatError};
use decker_slides::{Container, Element, ElementId, ElementKind, Layout, Operation, Part, Presentation, SlideId};
use decker_text::markdown::{self, Names};
use decker_text::Text;
use serde_json::{json, Value};

use super::edit_slides::{Fields, SlideEdit};
use super::slides_read::{no_element, no_slide};
use super::words;

/// The draft with every edit made on it, or why one could not be.
pub(super) fn drafted(
    presentation: &Presentation,
    acronyms: BTreeSet<String>,
    edits: Vec<SlideEdit>,
) -> Result<Draft, String> {
    let mut drafting = Drafting { draft: Draft::of(presentation), acronyms };
    for (rank, edit) in edits.into_iter().enumerate() {
        drafting.make(edit).map_err(|why| format!("Edit {} cannot be made, so none was: {why}", rank + 1))?;
    }
    Ok(drafting.draft)
}

/// A draft with what is needed to read texts into it.
struct Drafting {
    /// What the edits are made on; the presentation changes only when all of them are right.
    draft: Draft,
    /// The names of the acronyms, which tell `@dns` the acronym from `@dns` the entry.
    acronyms: BTreeSet<String>,
}

/// An error of the libraries as a sentence.
fn said(error: impl ToString) -> String {
    error.to_string()
}

impl Drafting {
    /// Makes one edit.
    fn make(&mut self, edit: SlideEdit) -> Result<(), String> {
        match edit {
            SlideEdit::AddSlide { after, layout, fill, elements, set } => {
                self.add_slide(after, layout, &fill, elements, set)
            }
            SlideEdit::DuplicateSlide { slide } => {
                self.slide(slide)?;
                self.draft.run(|copy| edit::duplicate_slide(copy, SlideId(slide))).map(|_| ()).map_err(said)
            }
            SlideEdit::ChangeSlide { slide, set } => self.change_slide(slide, set),
            SlideEdit::RemoveSlides { slides } => self.remove_slides(&slides),
            SlideEdit::MoveSlides { slides, after } => self.move_slides(&slides, after),
            SlideEdit::AddElements { slide, elements, behind } => {
                self.slide(slide)?;
                self.add_elements(SlideId(slide), elements, behind)
            }
            SlideEdit::ChangeElement { element, set } => self.change_element(element, set),
            SlideEdit::RemoveElements { elements } => {
                for id in elements {
                    self.element(id)?;
                    self.apply(Operation::RemoveElement { element: ElementId(id) })?;
                }
                Ok(())
            }
            SlideEdit::MoveElements { elements, slide, behind } => self.move_elements(&elements, slide, behind),
            SlideEdit::Group { elements } => {
                let ids: Vec<ElementId> = elements.into_iter().map(ElementId).collect();
                self.draft.run(|copy| edit::group(copy, &ids)).map(|_| ()).map_err(said)
            }
            SlideEdit::Ungroup { element } => {
                self.draft.run(|copy| Ok((edit::ungroup(copy, ElementId(element))?, ()))).map_err(said)
            }
            SlideEdit::ReplaceText { find, with, inside, all } => self.replace_text(&find, &with, inside, all),
            SlideEdit::ChangePresentation { set } => self.change_head(set),
            SlideEdit::ChangeDesign { name, set } => self.change_design(&name, set),
        }
    }

    /// The presentation as drafted so far.
    fn presentation(&self) -> &Presentation {
        self.draft.presentation()
    }

    /// Makes one operation on the draft.
    fn apply(&mut self, operation: Operation) -> Result<(), String> {
        self.draft.apply(operation).map_err(said)
    }

    /// The rank of a slide.
    fn slide(&self, id: u64) -> Result<usize, String> {
        self.presentation().slide_index(SlideId(id)).ok_or_else(|| no_slide(id))
    }

    /// An element.
    fn element(&self, id: u64) -> Result<&Element, String> {
        self.presentation().element(ElementId(id)).ok_or_else(|| no_element(id))
    }

    /// Reads something of the presentation, which gives the ids.
    fn read<T>(
        &mut self,
        read: impl FnOnce(&mut Presentation, &BTreeSet<String>) -> Result<T, FormatError>,
    ) -> Result<T, String> {
        let acronyms = &self.acronyms;
        self.draft.with_ids(|copy| read(copy, acronyms)).map_err(said)
    }

    /// The rank of what comes after a slide: 0 for the start, the end without one.
    fn place_after(&self, after: Option<u64>) -> Result<usize, String> {
        match after {
            None => Ok(self.presentation().slides().len()),
            Some(0) => Ok(0),
            Some(id) => Ok(self.slide(id)? + 1),
        }
    }

    /// Adds a slide with its texts and its elements.
    fn add_slide(
        &mut self,
        after: Option<u64>,
        layout: Option<String>,
        fill: &BTreeMap<String, String>,
        elements: Vec<Fields>,
        set: Fields,
    ) -> Result<(), String> {
        let index = self.place_after(after)?;
        let before = index.checked_sub(1).and_then(|before| self.presentation().slides().get(before));
        let layout = layout.or_else(|| self.layout_for(before.and_then(|slide| slide.attrs.layout.as_deref()), fill));
        self.check_layout(layout.as_deref())?;
        let slide = self.draft.run(|copy| edit::add_slide(copy, index, layout.as_deref())).map_err(said)?;
        for (name, text) in fill {
            self.fill(slide, name, text)?;
        }
        if !set.is_empty() {
            self.change_slide(slide.0, set)?;
        }
        self.add_elements(slide, elements, false)
    }

    /// The layout of a new slide when none was named: that of the slide before when it has
    /// the text boxes to fill, else the most used of those that have them.
    fn layout_for(&self, before: Option<&str>, fill: &BTreeMap<String, String>) -> Option<String> {
        let layouts = self.presentation().layouts();
        let has =
            |layout: &&Layout| fill.keys().all(|name| layout.placeholders.iter().any(|one| is_named(&one.name, name)));
        let own = layouts.iter().find(|layout| before == Some(layout.name.as_str())).filter(has);
        let used = |layout: &&Layout| {
            let slides = self.presentation().slides().iter();
            slides.filter(|slide| slide.attrs.layout.as_deref() == Some(layout.name.as_str())).count()
        };
        // `max_by_key` gives the last of equals: the list is read from its end.
        own.or_else(|| layouts.iter().filter(has).rev().max_by_key(used))
            .map(|layout| layout.name.clone())
            .or(before.map(String::from))
    }

    /// Refuses the name of a layout that is not there, with those that are.
    fn check_layout(&self, name: Option<&str>) -> Result<(), String> {
        let presentation = self.presentation();
        let known = name.is_none_or(|name| presentation.layout(name).is_some() || presentation.theme(name).is_some());
        if known {
            return Ok(());
        }
        let names: Vec<String> = presentation.layouts().iter().map(|one| format!("\"{}\"", one.name)).collect();
        Err(format!("there is no layout \"{}\"; there are {}", name.unwrap_or_default(), names.join(", ")))
    }

    /// Fills the text box of a placeholder.
    fn fill(&mut self, slide: SlideId, name: &str, text: &str) -> Result<(), String> {
        let elements = self.presentation().slide(slide).map(|slide| slide.elements.clone()).unwrap_or_default();
        let named = |element: &Element| match &element.kind {
            ElementKind::Text(text_box) => text_box.placeholder.clone(),
            _ => None,
        };
        let found = elements.iter().find(|element| named(element).is_some_and(|own| is_named(&own, name)));
        let Some(element) = found else {
            let names: Vec<String> = elements.iter().filter_map(named).collect();
            let has = if names.is_empty() { "none: name another `layout`".to_string() } else { names.join(", ") };
            return Err(format!("the layout has no placeholder `{name}`; it has {has}"));
        };
        let mut set = Fields::new();
        set.insert("text".into(), text.into());
        self.change_element(element.id.0, set)
    }

    /// Changes the fields of a slide. A new layout moves its text boxes too, as in the app:
    /// those that were not moved from the places of the old one.
    fn change_slide(&mut self, id: u64, mut set: Fields) -> Result<(), String> {
        self.slide(id)?;
        if let Some(layout) = set.remove("layout") {
            let layout = layout.as_str().map(String::from);
            self.check_layout(layout.as_deref())?;
            self.draft
                .run(|copy| Ok((edit::use_layout(copy, &[SlideId(id)], layout.as_deref())?, ())))
                .map_err(said)?;
        }
        if set.is_empty() {
            return Ok(());
        }
        let Some(old) = self.presentation().slide(SlideId(id)).cloned() else { return Err(no_slide(id)) };
        let new = self.read(|copy, acronyms| format::changed_slide(copy, &old, Value::Object(set), acronyms))?;
        if new.attrs != old.attrs {
            self.apply(Operation::SetSlideAttrs { slide: old.id, attrs: new.attrs })?;
        }
        if new.notes != old.notes {
            self.apply(Operation::ReplaceNotes { slide: old.id, start: 0, end: old.notes.len(), with: new.notes })?;
        }
        Ok(())
    }

    /// Removes slides; one stays, as in the app.
    fn remove_slides(&mut self, ids: &[u64]) -> Result<(), String> {
        for id in ids {
            self.slide(*id)?;
            if self.presentation().slides().len() == 1 {
                return Err("A presentation needs at least one slide.".to_string());
            }
            self.apply(Operation::RemoveSlide { slide: SlideId(*id) })?;
        }
        Ok(())
    }

    /// Moves slides after another.
    fn move_slides(&mut self, ids: &[u64], after: Option<u64>) -> Result<(), String> {
        for id in ids {
            self.slide(*id)?;
        }
        if after.is_some_and(|after| ids.contains(&after)) {
            return Err("the slides cannot go after one of themselves".to_string());
        }
        let place = self.place_after(after)?;
        // The last slide before the place that stays where it is.
        let before = &self.presentation().slides()[..place];
        let mut anchor = before.iter().rev().map(|slide| slide.id.0).find(|id| !ids.contains(id));
        for id in ids {
            let from = self.slide(*id)?;
            // The rank once the slide is taken out of its place.
            let to = match anchor.map(|anchor| self.slide(anchor)).transpose()? {
                None => 0,
                Some(anchor) if from < anchor => anchor,
                Some(anchor) => anchor + 1,
            };
            self.apply(Operation::MoveSlide { slide: SlideId(*id), to })?;
            anchor = Some(*id);
        }
        Ok(())
    }

    /// Adds elements to a slide.
    fn add_elements(&mut self, slide: SlideId, elements: Vec<Fields>, behind: bool) -> Result<(), String> {
        let container = Container::Slide(slide);
        for (rank, fields) in elements.into_iter().enumerate() {
            let fields = in_full(fields)?;
            if !fields.contains_key("rect") {
                return Err("an element needs a `rect`: [x, y, width, height] in points".to_string());
            }
            let element = self.read(|copy, acronyms| format::new_element(copy, Value::Object(fields), acronyms))?;
            let there = self.presentation().elements(&container).map_or(0, <[Element]>::len);
            let index = if behind { rank } else { there };
            self.apply(Operation::InsertElement { container: container.clone(), index, element })?;
        }
        Ok(())
    }

    /// Changes the fields of an element.
    fn change_element(&mut self, id: u64, set: Fields) -> Result<(), String> {
        let old = self.element(id)?.clone();
        let set = in_full(set)?;
        let new = self.read(|copy, acronyms| format::changed_element(copy, &old, Value::Object(set), acronyms))?;
        if new.attrs != old.attrs {
            self.apply(Operation::SetElementAttrs { element: old.id, attrs: new.attrs })?;
        }
        if new.kind != old.kind {
            self.apply(Operation::SetKind { element: old.id, kind: new.kind })?;
        }
        Ok(())
    }

    /// Moves elements to a slide, and in front of or behind the others.
    fn move_elements(&mut self, ids: &[u64], slide: Option<u64>, behind: bool) -> Result<(), String> {
        for id in ids {
            self.element(*id)?;
        }
        if let Some(slide) = slide {
            self.slide(slide)?;
            let container = Container::Slide(SlideId(slide));
            for id in ids {
                let element = ElementId(*id);
                // An element taken out of a group keeps the place it had on its slide.
                let rect = self.presentation().rect_on_slide(element).ok_or_else(|| no_element(*id))?;
                let mut attrs = self.element(*id)?.attrs.clone();
                let own = self.presentation().locate(element).is_some_and(|(place, _)| place == container);
                let index = self.presentation().elements(&container).map_or(0, <[Element]>::len) - usize::from(own);
                self.apply(Operation::MoveElement { element, container: container.clone(), index })?;
                if attrs.rect != rect {
                    attrs.rect = rect;
                    self.apply(Operation::SetElementAttrs { element, attrs })?;
                }
            }
        }
        let ids: Vec<ElementId> = ids.iter().copied().map(ElementId).collect();
        let order = if behind { Order::Back } else { Order::Front };
        self.draft.run(|copy| Ok((edit::reorder(copy, &ids, order)?, ()))).map_err(said)
    }

    /// Changes the title block and the settings.
    fn change_head(&mut self, set: Fields) -> Result<(), String> {
        for name in ["bibliography", "track_changes"] {
            if set.contains_key(name) {
                return Err(format!("`{name}` is not changed here; `edit_references` adds entries"));
            }
        }
        let read = format::changed_head(self.presentation(), Value::Object(set), &self.acronyms);
        let (meta, settings) = read.map_err(said)?;
        if meta != self.presentation().meta {
            self.apply(Operation::SetMetadata { meta: Box::new(meta) })?;
        }
        if settings != self.presentation().settings {
            self.apply(Operation::SetSettings { settings })?;
        }
        Ok(())
    }

    /// Changes a layout or a theme.
    fn change_design(&mut self, name: &str, set: Fields) -> Result<(), String> {
        if set.get("name").is_some_and(|new| new != name) {
            return Err("a layout is not renamed here: the slides name it".to_string());
        }
        if set.contains_key("elements") {
            return Err("the elements a layout draws are changed in the app".to_string());
        }
        let changed = self.read(|copy, acronyms| format::changed_design(copy, name, Value::Object(set), acronyms))?;
        let design = changed.ok_or_else(|| format!("there is no layout and no theme \"{name}\""))?;
        // The boxes of the slides follow, as when a person changes a layout.
        let operations = edit::design_operations(self.presentation(), name, design).map_err(said)?;
        operations.into_iter().try_for_each(|operation| self.apply(operation))
    }

    /// Replaces words in the texts of elements, in formulas and in notes.
    fn replace_text(&mut self, find: &str, with: &str, inside: Option<u64>, all: bool) -> Result<(), String> {
        let replacing = Replacing {
            find,
            with,
            names: Names { labels: BTreeSet::new(), acronyms: self.acronyms.clone() },
            found: Vec::new(),
            operations: Vec::new(),
        };
        let replacing = replacing.over(self.presentation(), inside)?;
        let count = replacing.found.len();
        if count == 0 {
            return Err(format!("the words \"{find}\" are not there; copy them as `read` shows them"));
        }
        if count > 1 && !all {
            let mut ids: Vec<String> = replacing.found.iter().map(u64::to_string).collect();
            ids.dedup();
            return Err(format!(
                "the words \"{find}\" are in {count} places (ids {}); give more words, `in`, or `all`",
                ids.join(", ")
            ));
        }
        replacing.operations.into_iter().try_for_each(|operation| self.apply(operation))
    }
}

/// Whether a placeholder is the one meant by a name: its own, or its own without the number
/// (`body` for `body1`; the first of several is taken).
fn is_named(own: &str, name: &str) -> bool {
    own == name || own.trim_end_matches(|c: char| c.is_ascii_digit()) == name
}

/// The replacement of words, as it goes through a presentation.
struct Replacing<'a> {
    /// The words looked for.
    find: &'a str,
    /// What takes their place.
    with: &'a str,
    /// The names `@name` may stand for.
    names: Names,
    /// The id of the element or slide of each place found.
    found: Vec<u64>,
    /// What to do.
    operations: Vec<Operation>,
}

impl Replacing<'_> {
    /// Goes through one slide, one element, or everything.
    fn over(mut self, presentation: &Presentation, inside: Option<u64>) -> Result<Self, String> {
        let element = inside.and_then(|id| presentation.element(ElementId(id)));
        if let Some(element) = element {
            self.in_element(element);
            return Ok(self);
        }
        if let Some(id) = inside.filter(|id| presentation.slide(SlideId(*id)).is_none()) {
            return Err(format!("There is no slide and no element {id}."));
        }
        for slide in presentation.slides().iter().filter(|slide| inside.is_none_or(|id| slide.id.0 == id)) {
            slide.elements.iter().for_each(|element| self.in_element(element));
            if let Some(notes) = self.replaced(slide.id.0, &markdown::write_paragraphs(&slide.notes)) {
                let with = markdown::read_paragraphs(notes.trim(), &self.names);
                let end = slide.notes.len();
                self.operations.push(Operation::ReplaceNotes { slide: slide.id, start: 0, end, with });
            }
        }
        Ok(self)
    }

    /// Goes through the texts of an element, and of those it holds.
    fn in_element(&mut self, element: &Element) {
        for part in element.kind.parts() {
            let Some(text) = element.kind.text(&part) else { continue };
            self.in_text(element.id, part, text);
        }
        let mut kind = element.kind.clone();
        let source = match &mut kind {
            ElementKind::Formula(formula) => Some(&mut formula.source),
            ElementKind::Typst(typst) => Some(&mut typst.source),
            _ => None,
        };
        if let Some(source) = source {
            if let Some(new) = self.replaced(element.id.0, source) {
                *source = new;
                self.operations.push(Operation::SetKind { element: element.id, kind });
            }
        }
        element.kind.children().iter().for_each(|held| self.in_element(held));
    }

    /// Looks in one text of an element.
    fn in_text(&mut self, element: ElementId, part: Part, text: &Text) {
        if let Some(new) = self.replaced(element.0, &markdown::write_on_one_line(text)) {
            let with = markdown::read(new.trim(), &self.names);
            self.operations.push(Operation::ReplaceText { element, part, start: 0, end: text.len(), with });
        }
    }

    /// A text with the words replaced; `None` when they are not in it.
    fn replaced(&mut self, id: u64, text: &str) -> Option<String> {
        let places = words::places(text, self.find);
        self.found.extend(places.iter().map(|_| id));
        (!places.is_empty()).then(|| words::replaced(text, &places, self.with))
    }
}

/// The fields of an element with what an assistant may write in short written in full:
/// `text` for the paragraphs, `appear` and `disappear` for the clicks.
fn in_full(mut fields: Fields) -> Result<Fields, String> {
    if let Some(text) = fields.remove("text") {
        let text = text.as_str().ok_or("`text` is written as a string")?;
        fields.insert("paragraphs".into(), text.lines().map(paragraph).collect());
    }
    let clicks: Vec<(u64, f64)> = [("appear", 1.0), ("disappear", 0.0)]
        .into_iter()
        .filter_map(|(name, opacity)| fields.remove(name).map(|click| (click, opacity)))
        .map(|(click, opacity)| Ok((click.as_u64().ok_or("a click is a whole number, from 1")?, opacity)))
        .collect::<Result<_, &str>>()?;
    if !clicks.is_empty() {
        let mut steps = Vec::new();
        // What appears is hidden until then.
        if clicks.iter().any(|(_, opacity)| *opacity > 0.0) {
            steps.push(json!({"at": 0, "opacity": 0.0}));
        }
        steps.extend(clicks.iter().map(|(at, opacity)| json!({"at": at, "opacity": opacity, "duration": 0.3})));
        steps.sort_by_key(|step| step["at"].as_u64());
        fields.insert("steps".into(), steps.into());
    }
    Ok(fields)
}

/// A paragraph from a line: `- ` starts a bullet and `1. ` a number, two spaces before it for each level. The number
/// itself says nothing, as in Markdown: a list counts by itself.
fn paragraph(line: &str) -> Value {
    let words = line.trim_start();
    let level = (line.len() - words.len()) / 2;
    match words.strip_prefix("- ").or_else(|| words.strip_prefix("* ")) {
        Some(words) => json!({"text": words, "bullet": level.min(8)}),
        None => match words.split_once(". ") {
            Some((number, words)) if number.len() < 4 && number.parse::<u16>().is_ok() => {
                json!({"text": words, "bullet": level.min(8), "numbers": "1."})
            }
            _ => json!({"text": words}),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fields from JSON.
    fn fields(value: Value) -> Fields {
        value.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn a_text_in_short_becomes_paragraphs_and_a_click_steps() {
        let full = in_full(fields(json!({"text": "The moon\n- pulls\n  - twice", "appear": 2}))).expect("read");
        assert_eq!(
            full["paragraphs"],
            json!([{"text": "The moon"}, {"text": "pulls", "bullet": 0}, {"text": "twice", "bullet": 1}])
        );
        assert_eq!(paragraph("  2. Low tide"), json!({"text": "Low tide", "bullet": 1, "numbers": "1."}));
        assert_eq!(paragraph("1905. A year"), json!({"text": "1905. A year"}));
        assert_eq!(full["steps"][0], json!({"at": 0, "opacity": 0.0}));
        assert_eq!(full["steps"][1]["at"], 2);
        assert!(in_full(fields(json!({"appear": "soon"}))).is_err());
    }
}
