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

use std::path::Path;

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
