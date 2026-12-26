//! The tool that tells of the fields of a slide or an element, one by one.
//!
//! An element has some seventy fields, and most calls use ten. To list them all with the tools would
//! take a sixth of what an assistant keeps in mind from its first word on: the tools name them, and
//! this one describes them to whoever needs one.

use schemars::JsonSchema;
use serde::Deserialize;

use super::{Effect, Tool};
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{Answer, Outcome};
use crate::schema;

/// What has fields.
#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Described {
    /// An element of a slide.
    Element,
    /// A slide.
    Slide,
    /// A presentation.
    Presentation,
}

/// The arguments of `describe_fields`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Asked {
    /// What the fields are of.
    of: Described,
}

/// The tool.
pub(super) fn tool() -> Tool {
    Tool::new(
        "describe_fields",
        "Describe fields",
        Effect::Reads,
        "Every field of a slide, of an element or of a presentation, as a JSON schema: tables, builds, paths, \
         pictures, videos. Needs no document.",
        describe,
    )
}

/// Answers with the schema.
fn describe(_: &Desk, _: &Caller, asked: Asked) -> Answer {
    let schema = match asked.of {
        Described::Element => schema::element(),
        Described::Slide => schema::slide(),
        Described::Presentation => schema::head(),
    };
    Ok(Outcome::text(schema.to_string()))
}
