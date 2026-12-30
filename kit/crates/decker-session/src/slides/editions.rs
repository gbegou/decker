//! What Problems says of the editions of a presentation: what is wrong with its tags (`tag_checks.rs`), and an id that
//! is taken.

use std::collections::BTreeSet;

use decker_doc::{Diagnostic, Place, HANDOUT, TALK};
use decker_slides::{is_built_in, Presentation, DRAFT};

use crate::folder::Folder;
use crate::tag_checks::{Tagged, Tags};

/// What is wrong with the editions of a presentation.
pub(super) fn editions(presentation: &Presentation, folder: Option<&Folder>) -> Vec<Diagnostic> {
    let (taken, used) = presentation.meta.editions.iter().partition(|edition| is_built_in(&edition.id));
    let things = presentation.slides().iter().map(|slide| Tagged {
        place: Place::Slide { slide: slide.id.0, element: None },
        readers: slide.attrs.readers(),
    });
    let known = &[TALK, HANDOUT, DRAFT];
    let mut found = Vec::new();
    Tags { editions: used, things: things.collect(), elsewhere: BTreeSet::new(), known, folder }.check(&mut found);
    let taken: Vec<&decker_doc::Edition> = taken;
    found.extend(taken.into_iter().map(|edition| {
        let message = format!("Every presentation has an edition \"{}\", so yours is not used.", edition.id);
        let hint = "Give it another id in the source.";
        Diagnostic::warning("edition.taken", Place::Document, message).with_hint(hint)
    }));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_no_edition_shows_and_an_edition_that_cannot_be_used_are_told() {
        let text = "[editions.short]\nshows = [\"short\", \"talk\", \"brief\"]\nvalues = \"b.toml\"\n[editions.talk]\n\
                    [[slides]]\nonly = [\"draft\"]\n[[slides]]\nonly = [\"shrt\", \"handout\"]\n[[slides]]\nonly = [\"shrt\"]\n";
        let presentation = decker_slides::format::read(text, &BTreeSet::new()).expect("a presentation");
        let place = tempfile::tempdir().expect("a folder");
        std::fs::write(place.path().join("presentation.toml"), text).expect("written");
        let folder = Folder::of_presentation(place.path());
        let said: Vec<_> =
            editions(&presentation, Some(&folder)).into_iter().map(|one| (one.code, one.message)).collect();
        let codes: Vec<_> = said.iter().map(|one| one.0).collect();
        assert_eq!(codes, ["edition.unshown-tag", "edition.unused-tag", "edition.no-values", "edition.taken"]);
        assert_eq!(said[1].1, "The edition short shows the tag \"brief\", which nothing has.");
    }
}
