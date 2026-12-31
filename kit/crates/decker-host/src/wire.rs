//! The TypeScript side of the messages, written from the Rust side.
//!
//! Every type a window sends or receives is a Rust type that derives `TS` (from the
//! `ts-rs` crate). [`write()`] writes them all as TypeScript, one file per type, into a
//! folder: `kit/apps/ui/src/wire/`, which is committed.
//!
//! After changing a type that travels (a field of a block, a new call), run
//!
//! ```text
//! cargo run -p decker-host --example wire
//! ```
//!
//! A test fails when the files are out of date, and the TypeScript compiler then
//! points at every place of the front end the change concerns.
//!
//! The Python package has the same messages as a JSON schema, `kit/python/decker_kit/_wire/
//! schema.json`, written by the same command from the same Rust types (they derive
//! `schemars::JsonSchema` beside `TS`). `kit/python/tools/wire.py` turns it into the
//! Python types. The schema is the first-class description of the wire for any language
//! that is not TypeScript.

use std::path::Path;

use schemars::JsonSchema;
use ts_rs::{Config, ExportError, TS};

use crate::messages::{Call, Push, Reply};

/// Writes the TypeScript types of the messages, and of everything they hold, into a
/// folder.
///
/// # Errors
///
/// [`ExportError`] when a file cannot be written.
pub fn write(folder: &Path) -> Result<(), ExportError> {
    // Rust's large whole numbers (the identity of a block, a revision) travel as plain
    // JSON numbers, so TypeScript is told to see them as `number`.
    let config = Config::new().with_out_dir(folder).with_large_int("number");
    // Each of these writes the type and, from it, every type it is made of.
    Call::export_all(&config)?;
    Reply::export_all(&config)?;
    Push::export_all(&config)
}

/// The three messages in one value, so that one schema describes them all: the types they
/// are made of are listed once, under `$defs`. Never made, only described.
#[derive(JsonSchema)]
#[allow(dead_code)]
struct Wire {
    /// A call, as a client sends it.
    call: Call,
    /// A reply, as the host answers.
    reply: Reply,
    /// A push, as the host says on its own.
    push: Push,
}

/// The JSON schema of the messages as text: indented, keys in alphabetical order, one line
/// end at the end. The same text every time for the same types, so that it can be
/// committed and compared.
pub fn schema() -> String {
    let mut schema = serde_json::to_value(schemars::schema_for!(Wire)).unwrap_or_default();
    // The doc comments are not kept: they would make the file four times larger, and the
    // Python types do not use them.
    without_descriptions(&mut schema);
    // `to_string_pretty` cannot fail on plain JSON values.
    let mut text = serde_json::to_string_pretty(&schema).unwrap_or_default();
    text.push('\n');
    text
}

/// Takes the `description` of every schema out of a JSON value, however deep.
fn without_descriptions(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            // A property may be called `description`: only a text there is a description.
            if map.get("description").is_some_and(serde_json::Value::is_string) {
                map.remove("description");
            }
            map.values_mut().for_each(without_descriptions);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(without_descriptions),
        _ => {}
    }
}

/// Writes the JSON schema of the messages to a file.
///
/// # Errors
///
/// [`std::io::Error`] when the file cannot be written.
pub fn write_schema(file: &Path) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, schema())
}
