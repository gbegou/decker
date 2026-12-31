//! Which documents cite the entries of a library, before their keys change, and the documents that
//! follow such a change.
//!
//! A document has its own copy of what it cites, under its own key: when a key of the library
//! changes, nothing is lost in it, but the two no longer have the same word for the entry. So the
//! person is told first where the key is cited. An open document can then take the new key, in its
//! text and in its copy, as one step of undo. A presentation cannot yet: its bibliography file is not
//! part of its undo. Documents that are closed are not known, which the window says.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use decker_session::{full_path, BibChange, Folder};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::errands::{Done, Errand, OpenPlace};
use crate::host::Host;
use crate::messages::{Call, OpenedKind, Reply, SessionId};

/// A document or a presentation that cites some entries of a library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Citing {
    /// Which one.
    pub place: OpenPlace,
    /// The keys it cites among those asked about, and how many times each.
    pub counts: Vec<(String, usize)>,
    /// Whether it can take other keys: it is open, and it is a document.
    pub follows: bool,
    /// Whether the library is its own bibliography file. It then has no copy of its own: a citation
    /// that does not follow finds nothing any more.
    pub reads_it: bool,
}

/// How many times each of `keys` is among the words `cited`, without those that are not.
fn counted(keys: &[String], cited: impl Iterator<Item = String>) -> Vec<(String, usize)> {
    let mut found: HashMap<String, usize> = HashMap::new();
    cited.for_each(|key| *found.entry(key).or_default() += 1);
    keys.iter().filter_map(|key| Some((key.clone(), *found.get(key)?))).collect()
}

/// The keys cited in the source of a presentation, as often as they are: `@roe2001`. What is before
/// the first table is left out: the title there repeats the one of the first slide.
fn cited_in_slides(source: &str) -> impl Iterator<Item = String> + '_ {
    let in_key = |letter: char| letter.is_alphanumeric() || "_-:./+".contains(letter);
    let slides = source.find("\n[[").map_or(source, |start| &source[start..]);
    slides.split('@').skip(1).map(move |after| {
        let word: String = after.chars().take_while(|letter| in_key(*letter)).collect();
        word.trim_end_matches(['.', ':', '/', '-']).to_string()
    })
}

/// Whether a file is one of the bibliography files of a folder.
fn reads(folder: &Folder, names: &[String], library: &Path) -> bool {
    names.iter().any(|name| full_path(&folder.path().join(name)) == library)
}

impl Host {
    /// Where entries of a library are cited: in what is open in any decker app, and in the document
    /// at `also`, which may be closed.
    pub(super) fn cited_in(&self, library: PathBuf, keys: Vec<String>, also: Option<PathBuf>) -> Vec<Citing> {
        let mut found = self.cited_here(&library, &keys);
        let errand = Errand::Cited(library.clone(), keys.clone());
        let answers = self.libraries.neighbors.get().map(|others| others.ask(&errand)).unwrap_or_default();
        found.extend(answers.into_iter().flat_map(|done| if let Done::Cited(theirs) = done { theirs } else { vec![] }));
        if let Some(also) =
            also.filter(|also| !self.places_everywhere().iter().any(|one| Path::new(&one.place) == also))
        {
            // Closed: read from the file, in a private copy.
            let reader = Host::new(|_| {}).for_viewing();
            reader.call(Call::Open { path: also.display().to_string(), author: String::new() });
            found.extend(reader.cited_here(&library, &keys).into_iter().map(|one| Citing { follows: false, ..one }));
        }
        found
    }

    /// Where entries of a library are cited in what is open here.
    pub(super) fn cited_here(&self, library: &Path, keys: &[String]) -> Vec<Citing> {
        let places = self.opened_places().into_iter();
        let found = places.filter_map(|one| {
            let (library, keys) = (library.to_path_buf(), keys.to_vec());
            let (counts, reads_it) = self.counts_in(one.session, one.kind, library, keys)?;
            let follows = one.kind != OpenedKind::Presentation;
            Some(Citing { place: OpenPlace::of(&one), counts, follows, reads_it }).filter(|one| !one.counts.is_empty())
        });
        found.collect()
    }

    /// How many times each key is cited in one that is open here, and whether it reads the library.
    fn counts_in(
        &self,
        session: SessionId,
        kind: OpenedKind,
        library: PathBuf,
        keys: Vec<String>,
    ) -> Option<(Vec<(String, usize)>, bool)> {
        if kind == OpenedKind::Presentation {
            return self.on_presentation(session, move |open| {
                let counts = counted(&keys, cited_in_slides(&open.source().unwrap_or_default()));
                ((counts, reads(open.folder(), &open.presentation().meta.bibliography, &library)), false)
            });
        }
        self.on_document(session, move |open| {
            let counts = counted(&keys, open.document().citation_uses().into_iter().map(|used| used.key));
            ((counts, reads(open.folder(), &open.document().meta.bibliography, &library)), None)
        })
    }

    /// Gives entries of a document that is open here other keys, in its text and in its own copy, as
    /// one step of undo.
    pub(super) fn follow_keys(&self, session: SessionId, kind: OpenedKind, keys: Vec<(String, String)>) -> Done {
        if kind == OpenedKind::Presentation {
            return Done::Failed(
                "Could not change the citations of a presentation: it keeps the old keys.".to_string(),
            );
        }
        let change = Box::new(BibChange::RenameMany { keys });
        match self.call(Call::ChangeBibEntries { session, file: None, change }) {
            Reply::BibEntriesChanged(done) => {
                Done::Given { clashes: done.clashes, renamed: done.renamed, credited: false }
            }
            Reply::Failed(why) => Done::Failed(why),
            _ => Done::NotHere,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_citations_of_a_presentation_are_counted_in_its_source() {
        let source =
            "title = \"Of @roe2001\"\n[[slides]]\ntext = \"See [@roe2001; @poe-2] and @roe2001.\"\nauthor = \"a@roe\"";
        let keys = ["roe2001", "poe-2", "poe"].map(String::from);
        assert_eq!(counted(&keys, cited_in_slides(source)), [("roe2001".to_string(), 2), ("poe-2".to_string(), 1)]);
    }
}
