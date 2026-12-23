//! Finding the pictures Typst cannot read.
//!
//! Typst says that a picture is damaged without saying which, and refuses the whole
//! document for it. So, when it refuses something without a place, each picture is tried
//! alone, and what shows one that is refused is set aside: the rest is typeset, and the
//! person is told the file. This happens only then, so a sound document pays nothing.

use std::collections::BTreeMap;

use crate::engine::{CompileError, Engine};
use crate::files::Files;
use crate::source::{Call, Content};

/// Sets aside what shows a damaged picture: `shown` gives each element or block with the
/// file of a picture of it, `failed` receives what is said of it. Gives whether something
/// was set aside.
pub(crate) fn set_aside<'a, Id: Ord + Copy>(
    engine: &Engine,
    files: &Files,
    errors: &CompileError,
    shown: impl Iterator<Item = (Id, &'a str)>,
    failed: &mut BTreeMap<Id, String>,
) -> bool {
    if errors.0.iter().all(|error| error.source.is_some()) {
        return false;
    }
    let before = failed.len();
    // A picture shown twice is tried once.
    let mut tried: BTreeMap<&str, Option<String>> = BTreeMap::new();
    for (id, file) in shown {
        let why = tried.entry(file).or_insert_with(|| refusal(engine, files, file));
        if let Some(why) = why {
            failed.entry(id).or_insert_with(|| why.clone());
        }
    }
    failed.len() > before
}

/// Why Typst refuses a picture, as a sentence without its full stop; `None` when it reads it.
fn refusal(engine: &Engine, files: &Files, file: &str) -> Option<String> {
    let mut alone = Content::new();
    alone.value(Call::new("image").arg(file));
    let errors = engine.compile(&alone.render().text, files).err()?;
    let why = errors.0.first().map_or("", |error| error.message.as_str());
    Some(format!("{file} is damaged, or is not a picture ({why})"))
}
