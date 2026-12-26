//! What a proposal about a layout, a theme or the title block changes: the fields that differ, by the names
//! the file has ([`crate::format::design_fields`], [`crate::format::head_fields`]).
//!
//! See [`decker_doc::ProposedField`] and `docs/dev/architecture/design-proposals.md`.

use std::collections::BTreeSet;

use decker_doc::{Metadata, ProposedField};
use serde_json::{Map, Value};

use crate::format::{design_fields, design_of, head_fields, head_of, Design};
use crate::presentation::{Presentation, Settings};
use crate::review::Stale;

/// The fields of a layout or a theme that are not proposed: what it draws, and its name.
const NOT_PROPOSED: [&str; 2] = ["elements", "name"];

/// The fields of a layout or a theme that can be proposed.
fn proposable(presentation: &Presentation, name: &str) -> Value {
    let Some(Value::Object(mut fields)) = design_fields(presentation, name) else { return Value::Object(Map::new()) };
    fields.retain(|name, _| !NOT_PROPOSED.contains(&name.as_str()));
    Value::Object(fields)
}

/// What differs in the layout or the theme of a name between two presentations.
pub(crate) fn changes_of(name: &str, before: &Presentation, after: &Presentation) -> Vec<ProposedField> {
    ProposedField::between(&proposable(before, name), &proposable(after, name))
}

/// What differs in the title block and the settings of two presentations.
pub(crate) fn head_changes(before: &Presentation, after: &Presentation) -> Vec<ProposedField> {
    if before.meta == after.meta && before.settings == after.settings {
        return Vec::new();
    }
    ProposedField::between(&head_fields(before), &head_fields(after))
}

/// The title block and the settings with the changes proposed made to them.
///
/// # Errors
///
/// [`Stale::Changed`] when one of the fields was changed since.
pub(crate) fn head_with(presentation: &Presentation, changes: &[ProposedField]) -> Result<(Metadata, Settings), Stale> {
    let mut fields = head_fields(presentation);
    ProposedField::lay_all(changes, &mut fields).map_err(|_| Stale::Changed)?;
    let (mut meta, settings) = head_of(fields).map_err(|_| Stale::Changed)?;
    // A text that is not proposed stays the very one it is: reading it again would lose what only the
    // folder knows, as which names are acronyms.
    let own = &presentation.meta;
    let named = |name: &str| changes.iter().any(|one| one.path.first().is_some_and(|first| first == name));
    if !named("title") {
        meta.title.clone_from(&own.title);
    }
    if !named("abstract") {
        meta.summary.clone_from(&own.summary);
    }
    if !named("pictures") {
        meta.pictures.clone_from(&own.pictures);
    }
    meta.numbers_on_demand = own.numbers_on_demand;
    Ok((meta, settings))
}

/// The layout or the theme of a name with the changes proposed made to it.
///
/// # Errors
///
/// [`Stale`] when it is gone, or one of the fields was changed since.
pub(crate) fn with_changes(
    presentation: &Presentation,
    name: &str,
    changes: &[ProposedField],
) -> Result<Design, Stale> {
    let mut fields = design_fields(presentation, name).ok_or(Stale::Gone)?;
    ProposedField::lay_all(changes, &mut fields).map_err(|_| Stale::Changed)?;
    let Value::Object(fields) = fields else { return Err(Stale::Gone) };
    // The reader takes ids for the elements, which are then not used: from a copy.
    let read = design_of(&mut presentation.clone(), name, fields, true, &BTreeSet::new());
    read.map_err(|_| Stale::Changed)?.ok_or(Stale::Gone)
}

#[cfg(test)]
mod tests {
    use decker_text::Color;
    use serde_json::json;

    use super::*;
    use crate::{Size, Theme};

    /// A presentation of one theme, changed by a function.
    fn themed(change: impl FnOnce(&mut Theme)) -> Presentation {
        let mut theme = Theme::standard("Ocean", Size::default());
        change(&mut theme);
        let mut presentation = Presentation::new();
        presentation.push_theme(theme);
        presentation
    }

    /// The theme with changes made.
    fn made(presentation: &Presentation, changes: &[ProposedField]) -> Result<Theme, Stale> {
        match with_changes(presentation, "Ocean", changes)? {
            Design::Theme(theme) => Ok(theme),
            Design::Layout(_) => Err(Stale::Gone),
        }
    }

    #[test]
    fn a_change_is_the_fields_that_differ_and_goes_with_those_changed_since() {
        let (red, green) = (Color { red: 200, green: 0, blue: 0 }, Color { red: 0, green: 200, blue: 0 });
        let before = themed(|_| {});
        let wanted = themed(|theme| {
            theme.style.accent = Some(red);
            theme.placeholders[0].style.size = Some(50.0);
            theme.placeholders[1].style.bold = None;
        });
        let changes = changes_of("Ocean", &before, &wanted);
        let title = before.themes()[0].placeholders[0].name.clone();
        assert!(changes.iter().any(|one| one.path == ["style", "accent"] && one.to == Some(json!("#c80000"))));
        assert!(changes.iter().any(|one| one.path == ["placeholders", title.as_str(), "size"]));
        assert_eq!(made(&before, &changes).as_ref(), Ok(&wanted.themes()[0]));
        // Another field changed since is kept; the same one makes the proposal stale; the same value does not.
        let font = themed(|theme| theme.style.font = Some("Lato".into()));
        let both = made(&font, &changes).unwrap();
        assert_eq!((both.style.font.as_deref(), both.style.accent), (Some("Lato"), Some(red)));
        assert_eq!(made(&themed(|theme| theme.style.accent = Some(green)), &changes), Err(Stale::Changed));
        assert_eq!(made(&wanted, &changes).as_ref(), Ok(&wanted.themes()[0]));
        assert_eq!(made(&Presentation::new(), &changes), Err(Stale::Gone));
    }

    #[test]
    fn the_list_of_placeholders_is_one_field_when_they_are_not_the_same() {
        let before = themed(|_| {});
        let wanted = themed(|theme| drop(theme.placeholders.pop()));
        let changes = changes_of("Ocean", &before, &wanted);
        assert_eq!(changes.iter().map(|one| one.path.clone()).collect::<Vec<_>>(), [["placeholders"]]);
        assert_eq!(made(&before, &changes).as_ref(), Ok(&wanted.themes()[0]));
    }

    #[test]
    fn a_title_block_keeps_what_was_changed_since_and_the_texts_that_are_not_proposed() {
        let mut before = Presentation::new();
        before.meta.title = decker_text::Text::plain("Tides");
        let mut wanted = before.clone();
        wanted.meta.date = "May 2027".into();
        wanted.settings.size = Size { width: 720.0, height: 540.0 };
        let changes = head_changes(&before, &wanted);
        assert_eq!(changes.len(), 2, "{changes:?}");
        // The person changed the title while this waited.
        before.meta.title = decker_text::Text::plain("Spring tides");
        let (meta, settings) = head_with(&before, &changes).unwrap();
        assert_eq!((&meta.title, meta.date.as_str()), (&before.meta.title, "May 2027"));
        assert_eq!(settings.size, wanted.settings.size);
        before.meta.date = "June 2027".into();
        assert_eq!(head_with(&before, &changes), Err(Stale::Changed));
    }
}
