//! What Problems says of the editions of a presentation: a tag that none of them shows, one that no slide has, a name
//! that is taken. Documents have the same check (`check/editions.rs`).

use decker_doc::{Diagnostic, Edition, Place};
use decker_slides::{is_built_in, Output, Presentation, DRAFT};

/// What is wrong with the editions of a presentation.
pub(super) fn editions(presentation: &Presentation) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    unshown_tags(presentation, &mut found);
    presentation.meta.editions.iter().for_each(|edition| about(presentation, edition, &mut found));
    found
}

/// The tags that no edition shows, each at the first slide that has it. A draft is meant to be in none.
fn unshown_tags(presentation: &Presentation, found: &mut Vec<Diagnostic>) {
    let editions = &presentation.meta.editions;
    let is_shown = |tag: &String| {
        [Output::Talk.id(), Output::Handout.id(), DRAFT].contains(&tag.as_str())
            || editions.iter().any(|edition| edition.shows.contains(tag))
    };
    let mut said: Vec<&String> = Vec::new();
    for slide in presentation.slides() {
        for tag in slide.attrs.only.iter().filter(|tag| !is_shown(tag)) {
            if said.contains(&tag) {
                continue;
            }
            said.push(tag);
            let message =
                format!("No edition shows the tag \"{tag}\": a slide with only this tag is left out of every file.");
            let hint = "Add the tag to an edition in Document, Editions, or change it in Only in.";
            let place = Place::Slide { slide: slide.id.0, element: None };
            found.push(Diagnostic::warning("edition.unshown-tag", place, message).with_hint(hint));
        }
    }
}

/// What is wrong with one edition.
fn about(presentation: &Presentation, edition: &Edition, found: &mut Vec<Diagnostic>) {
    let title = edition.title();
    if is_built_in(&edition.id) {
        let message = format!("Every presentation has an edition \"{}\", so yours is not used.", edition.id);
        let hint = "Give it another id in the source.";
        found.push(Diagnostic::warning("edition.taken", Place::Document, message).with_hint(hint));
        return;
    }
    let is_used = |tag: &str| presentation.slides().iter().any(|slide| slide.attrs.only.iter().any(|own| own == tag));
    // An edition starts with a tag named after it, which waits for its first slide.
    for tag in edition.shows.iter().filter(|tag| **tag != edition.id && !is_used(tag)) {
        if [Output::Talk.id(), Output::Handout.id()].contains(&tag.as_str()) {
            continue;
        }
        let message = format!("The edition {title} shows the tag \"{tag}\", which no slide has.");
        found.push(Diagnostic::note("edition.unused-tag", Place::Document, message));
    }
    if !edition.values.is_empty() {
        let message = format!("The edition {title} prints the values of values.toml: a presentation has no others.");
        found.push(Diagnostic::warning("edition.values", Place::Document, message));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn a_tag_no_edition_shows_and_an_edition_that_cannot_be_used_are_told() {
        let text = "[editions.short]\nshows = [\"short\", \"talk\", \"brief\"]\nvalues = \"b.toml\"\n[editions.talk]\n\
                    [[slides]]\nonly = [\"draft\"]\n[[slides]]\nonly = [\"shrt\", \"handout\"]\n[[slides]]\nonly = [\"shrt\"]\n";
        let presentation = decker_slides::format::read(text, &BTreeSet::new()).expect("a presentation");
        let said: Vec<_> = editions(&presentation).into_iter().map(|one| (one.code, one.message)).collect();
        let codes: Vec<_> = said.iter().map(|one| one.0).collect();
        assert_eq!(codes, ["edition.unshown-tag", "edition.unused-tag", "edition.values", "edition.taken"]);
        assert_eq!(said[1].1, "The edition short shows the tag \"brief\", which no slide has.");
    }
}
