//! The dictionaries of the program, each read once and shared by all that is open.
//!
//! Reading a dictionary (tens of thousands of words, with the rules that make others from
//! them) takes from a tenth of a second to half a second. Two documents open in the same
//! language use the same one, and the second does not wait.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use crate::dictionary::Dictionary;
use crate::folders::Source;

/// What tells a dictionary from the others: where it comes from, and when its file was last
/// written, so that one the person replaced is read again.
type Key = (String, Option<SystemTime>);

/// The place of a dictionary: empty until somebody read it; `None` inside when it does not
/// load. A `OnceLock` is filled once: whoever comes while it is being filled waits for it.
type Place = Arc<OnceLock<Option<Arc<Dictionary>>>>;

/// The dictionaries read so far.
static SHELF: OnceLock<Mutex<HashMap<Key, Place>>> = OnceLock::new();

/// The dictionary of a source, read now if nobody has yet; `None` when it does not load.
pub(crate) fn take(source: &Source) -> Option<Arc<Dictionary>> {
    let written = match source {
        Source::File(path) => std::fs::metadata(path).and_then(|file| file.modified()).ok(),
        Source::BuiltIn(_) => None,
    };
    let shelf = SHELF.get_or_init(Mutex::default);
    // The lock is held only to find the place, not while the dictionary is read: another
    // language can be taken meanwhile.
    let place = {
        let mut places = shelf.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(places.entry((source.describe(), written)).or_default())
    };
    place.get_or_init(|| read(source).map(Arc::new)).clone()
}

/// Reads the dictionary of a source.
fn read(source: &Source) -> Option<Dictionary> {
    match source {
        Source::File(path) => Dictionary::from_files(path).ok(),
        Source::BuiltIn(built_in) => Dictionary::from_text(built_in.affix, built_in.words, &source.describe()).ok(),
    }
}
