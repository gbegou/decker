//! What a macro asks the person: a form with a few fields, shown in the Macros panel (`decker.ask` in Python).
//!
//! The macro waits until the person answers. A field says what kind of answer it takes, so that the window can show
//! the right control and give back only answers the macro can use.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a macro asks, all at once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
pub struct MacroForm {
    /// What it is about, over the fields.
    pub title: String,
    /// The fields, in order.
    pub fields: Vec<MacroField>,
}

/// One thing asked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
pub struct MacroField {
    /// What it is called.
    pub label: String,
    /// A sentence under it; empty for none.
    pub help: String,
    /// What it takes.
    pub kind: MacroFieldKind,
}

/// What a field takes, and the answer it starts with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum MacroFieldKind {
    /// A line of text.
    Text {
        /// What it starts with.
        value: String,
        /// Whether it may be left empty.
        may_be_empty: bool,
    },
    /// A number.
    Number {
        /// What it starts with.
        value: Option<f64>,
        /// The least it may be.
        least: Option<f64>,
        /// The most it may be.
        most: Option<f64>,
        /// Whether it has no decimals.
        whole: bool,
    },
    /// Yes or no.
    Check {
        /// What it starts with.
        value: bool,
    },
    /// Some of a list: one, or as many as the person wants.
    Choice {
        /// The list.
        options: Vec<MacroOption>,
        /// Those chosen at the start, by rank from 0.
        chosen: Vec<usize>,
        /// Whether several can be chosen.
        several: bool,
    },
    /// The path of a file or a folder.
    Path {
        /// What it starts with.
        value: String,
        /// What is looked for.
        of: MacroPath,
    },
}

/// Something to choose in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub struct MacroOption {
    /// What it is.
    pub name: String,
    /// What helps to choose it; empty for nothing.
    pub about: String,
}

/// What a path leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub enum MacroPath {
    /// A document that is there.
    Document,
    /// A document to make.
    NewDocument,
    /// A folder.
    Folder,
}

/// The answer to a field: of the kind that the field takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum MacroAnswer {
    /// A text or a path.
    Text(String),
    /// A number.
    Number(f64),
    /// Yes or no.
    Check(bool),
    /// What was chosen, by rank.
    Chosen(Vec<usize>),
}
