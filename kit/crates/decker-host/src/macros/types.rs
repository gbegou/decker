//! The values the macro calls exchange with a window: the list of macros, the interpreter, the
//! question about a macro that came with the document.
//!
//! They are part of the messages: their comments go to the TypeScript types and to the Python package.

use std::collections::BTreeMap;

use decker_session::MacroForm;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::extensions::{Extension, InLanguage};

/// Where a macro lives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
pub enum MacroScope {
    /// In the person's own macros folder (in decker's settings folder): their tools, for any
    /// document.
    #[default]
    Person,
    /// In the `macros/` folder of the document or presentation: shared with whoever has the
    /// document. The first run asks the person (see [`MacroConsent`]).
    Document,
    /// In an extension: a person who wants to change it copies it to their own folder.
    Extension,
}

/// One macro found in a folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS, JsonSchema)]
pub struct MacroEntry {
    /// The path of its file, to give to [`crate::Call::RunMacro`].
    pub path: String,
    /// The name of the file: `figures.py`.
    pub file: String,
    /// Its name for a menu: the first line of its docstring (or of the comment that heads the
    /// file), the name of the file when it has none.
    pub name: String,
    /// What it does: the rest of the docstring, in the person's words.
    pub description: String,
    /// Where it is.
    pub scope: MacroScope,
    /// Whether it may run without asking: always for a person's own macro; for a document's
    /// own, once the person agreed for that document's folder.
    pub trusted: bool,
    /// Whether it is the person's copy of a macro of an extension, which has another version of that one by now.
    pub is_outdated: bool,
    /// Its name and its description in other languages, by language (`fr`): the extension it is in says them.
    pub translated: BTreeMap<String, InLanguage>,
    /// Its keyboard shortcut (`Mod+Alt+G`), when its extension gives it one. The app's own keys come first.
    pub key: Option<String>,
}

/// A macro the app offers to copy into the person's folder as a start.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct MacroExample {
    /// What to give [`crate::Call::NewMacro`] to start from it.
    pub id: String,
    /// Its name for a menu.
    pub name: String,
    /// What it does.
    pub description: String,
}

/// The macros of a document, and what is needed to show them.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct MacroList {
    /// The macros: the document's own first, then the person's, each by name.
    pub macros: Vec<MacroEntry>,
    /// The extensions there are, those that are off included.
    pub extensions: Vec<Extension>,
    /// The person's macros folder; `None` when this computer has no place for settings.
    pub person_folder: Option<String>,
    /// The `macros/` folder of the document (it may not exist yet).
    pub document_folder: String,
    /// The Python the person chose; `None` when decker looks for one itself.
    pub python: Option<String>,
    /// What the app can copy as a starting point, besides an empty macro.
    pub examples: Vec<MacroExample>,
    /// The name of the macro that is running now, when one is.
    pub running: Option<String>,
    /// What that macro asks the person now, when it does.
    pub asking: Option<MacroForm>,
}

/// Where a Python comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, JsonSchema)]
pub enum PythonKind {
    /// The one that came with decker.
    Own,
    /// A virtual environment: a folder made by `python -m venv`, often `.venv` beside a document.
    Venv,
    /// An environment of conda (Anaconda, Miniconda, Miniforge).
    Conda,
    /// A version that pyenv installed.
    Pyenv,
    /// One installed for the whole computer or by hand.
    System,
}

/// A Python found on this computer, one line of the list to choose from.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct PythonEntry {
    /// The program, to give to [`crate::Call::SetMacroInterpreter`].
    pub path: String,
    /// The name of its environment: `base`, `thesis`, `.venv`; empty when it has none.
    pub name: String,
    /// Its version, such as `3.12.3`; `None` when it is not known before it is chosen.
    pub version: Option<String>,
    /// Where it comes from.
    pub kind: PythonKind,
    /// Why macros cannot run on it; `None` when they can, as far as is known without starting it.
    pub problem: Option<String>,
}

/// The Pythons a person chooses from.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct PythonList {
    /// Those found on this computer, decker's own first when it is there.
    pub pythons: Vec<PythonEntry>,
    /// decker's own Python as this decker can get it; `None` when it was built without one.
    pub offer: Option<PythonOffer>,
    /// Whether decker's own Python is there and can be removed.
    pub removable: bool,
}

/// decker's own Python, to get or to update.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct PythonOffer {
    /// Its version, such as `3.14.1`.
    pub version: String,
    /// How large the file to fetch is, in bytes.
    #[ts(type = "number")]
    pub size: u64,
    /// Whether it is there already, this one or another.
    pub update: bool,
}

/// Which Python runs macros, and whether it can.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct Interpreter {
    /// The program that will run macros; `None` when none was found.
    pub path: Option<String>,
    /// Its version, such as `3.12.3`.
    pub version: Option<String>,
    /// Where it comes from; `None` when none was found.
    pub kind: Option<PythonKind>,
    /// The name of its environment; empty when it has none.
    pub name: String,
    /// Whether the person chose it (and not decker's own search).
    pub chosen: bool,
    /// Whether they chose it for this document alone.
    pub for_document: bool,
    /// Why macros cannot run, as a sentence for the person; `None` when they can.
    pub problem: Option<String>,
}

/// What the person must see before a macro that came with the document, or that is in an extension that did not come with
/// decker, runs the first time, and again when a file of the extension has changed.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct MacroConsent {
    /// The path of the macro.
    pub path: String,
    /// What the menu calls it: see [`MacroEntry::name`].
    pub name: String,
    /// The name of the extension it is in; `None` for a macro of the document's own folder.
    pub extension: Option<String>,
    /// The folder that agreeing is remembered for: the document's, or the extension's.
    pub folder: String,
    /// The whole text of the macro, so that it can be read before it runs.
    pub text: String,
    /// The other Python files that agreeing covers: the macros beside it, and what they import.
    pub others: Vec<MacroCode>,
}

/// A Python file the person can read before they agree to run it.
#[derive(Debug, Clone, PartialEq, Serialize, TS, JsonSchema)]
pub struct MacroCode {
    /// Its name, with the folder it is in when that is another: `tools/draw.py`.
    pub name: String,
    /// The whole text.
    pub text: String,
}
