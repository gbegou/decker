//! What the macros of an extension ask and print, in the language of the window.
//!
//! A macro says everything in English. `[words.fr]` in `extension.toml` has the same in French, by the English text. The
//! macro is given those of its language when it starts, and `decker_kit` puts them in the place of the English
//! (`decker_kit/_words.py`). A person's own copy of a macro has them from the extension it was copied from.

use std::path::Path;

use super::copy::origin;
use super::manifest::{Manifest, MANIFEST};
use super::types::Extension;
use crate::macros::read_text;

/// How long the words given to a macro may be: Windows takes no more than 32,767 letters in one variable.
const MOST: usize = 30_000;

/// The words of the macro `file`, whose text is `source`, in a language (`fr-CA`), as JSON; `None` when there are none.
pub(crate) fn words_for(file: &Path, source: &str, extensions: &[Extension], language: &str) -> Option<String> {
    let has_it = |one: &&Extension| one.macros.iter().any(|entry| Path::new(&entry.path) == file);
    let extension = extensions.iter().find(has_it).or_else(|| origin(source, extensions).map(|found| found.0))?;
    let mut manifest = Manifest::read(&read_text(&Path::new(&extension.folder).join(MANIFEST))?).ok()?;
    let short = language.split(['-', '_']).next().unwrap_or_default();
    let words = manifest.words.remove(language).or_else(|| manifest.words.remove(short))?;
    let words = serde_json::to_string(&words).ok()?;
    if words.len() > MOST {
        log::warn!("the words of the extension {} in {language} are too many to be given to a macro", extension.id);
        return None;
    }
    Some(words)
}
