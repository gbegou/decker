//! What a window is told about extensions. The comments go to the TypeScript types and to the Python package.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::macros::MacroEntry;

/// Where an extension is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub enum ExtensionScope {
    /// It comes with decker, which nobody changes.
    Decker,
    /// In the `extensions` folder of the person's settings folder.
    Person,
    /// In the `extensions` folder of the document or presentation.
    Document,
}

/// The name and the description of something in one language.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
pub struct InLanguage {
    /// Its name; empty when it has none in this language.
    #[serde(default)]
    pub name: String,
    /// What it is for; empty when this is not said in this language.
    #[serde(default)]
    pub description: String,
}

/// An extension: a folder whose `extension.toml` says what it adds to decker.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct Extension {
    /// What tells it from the others: `exams`.
    pub id: String,
    /// Its name for a menu.
    pub name: String,
    /// What it is for.
    pub description: String,
    /// Its name and its description in other languages, by language (`fr`).
    pub translated: BTreeMap<String, InLanguage>,
    /// Its version.
    pub version: String,
    /// Who made it; empty when it does not say.
    pub author: String,
    /// Its license; empty when it does not say.
    pub license: String,
    /// Where it is.
    pub scope: ExtensionScope,
    /// Its folder.
    pub folder: String,
    /// Whether the person has it on. One that is off adds nothing.
    pub is_on: bool,
    /// Why it cannot be used, as a sentence for the person; `None` when it can. It then adds nothing.
    pub problem: Option<String>,
    /// Its macros that work on what is open, in the order it gives them.
    pub macros: Vec<MacroEntry>,
    /// The documents it offers to start from.
    pub templates: Vec<TemplateEntry>,
}

/// A document that an extension offers to start from.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct TemplateEntry {
    /// What to give [`crate::Call::Create`]: `exams/exam`.
    pub id: String,
    /// Its name for a menu.
    pub name: String,
    /// What it is for.
    pub description: String,
    /// Its name and its description in other languages, by language (`fr`).
    pub translated: BTreeMap<String, InLanguage>,
}
