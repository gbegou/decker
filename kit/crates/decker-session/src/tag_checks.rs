//! What Problems says of the tags and the editions of a document or a presentation: a tag that no edition shows, one
//! that an edition shows and nothing has, a file of values that is not there.
//!
//! A block and a slide are both a **thing with tags** here, so there is one set of checks. What only one of the two
//! can have wrong is beside its own checks: `check/editions.rs` (a reference to what is left out), `slides/editions.rs`
//! (an id that every presentation has).

use std::collections::BTreeSet;

use decker_doc::{Diagnostic, Edition, Place, Readers};

use crate::folder::Folder;

/// Something with tags, and where it is.
pub(crate) struct Tagged<'a> {
    /// Where a person finds it.
    pub place: Place,
    /// Who reads it.
    pub readers: Readers<'a>,
}

/// What the tags and the editions are checked against.
pub(crate) struct Tags<'a> {
    /// The editions a person made, those that are used.
    pub editions: Vec<&'a Edition>,
    /// The things of what is open, in order.
    pub things: Vec<Tagged<'a>>,
    /// The tags of things that are elsewhere: the other chapters of the document.
    pub elsewhere: BTreeSet<String>,
    /// The tags that need no edition of the person's own, such as `talk`, and `draft` which is meant to be in none.
    pub known: &'a [&'a str],
    /// The folder, for the files of values; `None` when there is none yet.
    pub folder: Option<&'a Folder>,
}

impl Tags<'_> {
    /// Says all that is wrong.
    pub fn check(&self, found: &mut Vec<Diagnostic>) {
        self.unshown(found);
        for edition in &self.editions {
            self.unused(edition, found);
            self.without_values(edition, found);
        }
    }

    /// Whether a tag is on something.
    fn is_used(&self, tag: &str) -> bool {
        let is_here = || self.things.iter().any(|thing| thing.readers.tags().any(|own| own == tag));
        self.elsewhere.contains(tag) || is_here()
    }

    /// The tags that no edition shows, each at the first thing that has it.
    fn unshown(&self, found: &mut Vec<Diagnostic>) {
        let shows = self.editions.iter().flat_map(|edition| edition.shows.iter().map(String::as_str));
        let mut said: BTreeSet<&str> = shows.chain(self.known.iter().copied()).collect();
        for thing in &self.things {
            for tag in thing.readers.tags() {
                if !said.insert(tag) {
                    continue;
                }
                let message =
                    format!("No edition shows the tag \"{tag}\": what has only this tag is left out of every file.");
                let hint = "Add the tag to an edition in Document, Editions, or change it under Show in.";
                let place = thing.place.clone();
                found.push(Diagnostic::warning("edition.unshown-tag", place, message).with_hint(hint));
            }
        }
    }

    /// The tags an edition shows and nothing has. One of its own name waits for its first use: an edition starts so.
    fn unused(&self, edition: &Edition, found: &mut Vec<Diagnostic>) {
        let is_expected = |tag: &str| tag == edition.id || self.known.contains(&tag) || self.is_used(tag);
        for tag in edition.shows.iter().filter(|tag| !is_expected(tag)) {
            let message = format!("The edition {} shows the tag \"{tag}\", which nothing has.", edition.title());
            found.push(Diagnostic::note("edition.unused-tag", Place::Document, message));
        }
    }

    /// The file of values of an edition, when it is not there.
    fn without_values(&self, edition: &Edition, found: &mut Vec<Diagnostic>) {
        let is_there = |file: &str| self.folder.is_none_or(|folder| folder.path().join(file).is_file());
        if !edition.values.is_empty() && !is_there(&edition.values) {
            let message = format!(
                "The edition {} takes its values from {}, which is not in the document folder.",
                edition.title(),
                edition.values
            );
            found.push(Diagnostic::error("edition.no-values", Place::Document, message));
        }
    }
}
