//! What a window of a library asks, and what it is answered: the calls of a manager that works
//! on a file of the person's, with or without a document.
//!
//! They are one call among the others, [`crate::Call::Manager`], as those of the diagnosis are.
//! The entries themselves travel in the calls a document's manager makes (`BibEntries`,
//! `ChangeBibEntries`, `Notations`, `ChangeNotations`), with the number of the library.

use decker_science::bib::KeyRule;
use decker_session::{
    BibEntryEdit, BibEntryField, ExportForm, LibraryKind, LibraryProposal, LibraryState, OnClash, Profile,
    ProposalAnswer,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::citing::Citing;
use super::errands::OpenPlace;
use crate::messages::SessionId;

/// What a window of a library asks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ManagerCall {
    /// Open a library file: the person's own when no path is given. Answered by
    /// [`ManagerReply::Opened`], or [`ManagerReply::NoLibrary`] when they have none yet.
    Open {
        /// What it holds.
        kind: LibraryKind,
        /// Its path.
        path: Option<String>,
    },
    /// Make an empty library file. Answered by [`crate::Reply::Done`].
    Create {
        /// What it will hold.
        kind: LibraryKind,
        /// Where.
        path: String,
    },
    /// Make a file the person's own library, which documents take from. Answered by
    /// [`crate::Reply::Done`].
    Choose {
        /// What it holds.
        kind: LibraryKind,
        /// Its path; `None` for no library.
        path: Option<String>,
    },
    /// Where the file is, what can be undone. Answered by [`ManagerReply::State`].
    State {
        /// The library.
        session: SessionId,
    },
    /// Undo the last step (`back`), or make the last undone one again. Answered by
    /// [`ManagerReply::State`].
    Step {
        /// The library.
        session: SessionId,
        /// Whether to undo.
        back: bool,
    },
    /// Write entries as a file. Answered by [`crate::Reply::Done`].
    Export {
        /// The library.
        session: SessionId,
        /// The keys or the names of the entries.
        names: Vec<String>,
        /// What to write.
        form: ExportForm,
        /// Where.
        path: String,
    },
    /// The same as text, for the clipboard. Answered by [`ManagerReply::Text`].
    ExportText {
        /// The library.
        session: SessionId,
        /// The keys or the names of the entries.
        names: Vec<String>,
        /// What to write.
        form: ExportForm,
    },
    /// The text of a file to import (`.bib`, `.ris`, `.json`, `.txt`), whatever its encoding.
    /// Answered by [`ManagerReply::Text`].
    ReadFile {
        /// Its path.
        path: String,
    },
    /// Entries as a citation style prints them. Answered by [`ManagerReply::Formatted`].
    Formatted {
        /// The library.
        session: SessionId,
        /// Their keys.
        keys: Vec<String>,
        /// The name of the style, one of [`ManagerOptions::styles`].
        style: String,
    },
    /// Make an entry from a PDF, or attach it to the entry of the same work. Answered by
    /// [`ManagerReply::PaperTaken`].
    TakePaper {
        /// The library.
        session: SessionId,
        /// The path of the file.
        path: String,
    },
    /// The same with a file dropped in a browser, which has no path: it is kept in the folder
    /// `papers` beside the library. Answered by [`ManagerReply::PaperTaken`].
    TakePaperData {
        /// The library.
        session: SessionId,
        /// The name of the file.
        name: String,
        /// Its bytes, in base64.
        data: String,
    },
    /// Attach a file to an entry. Answered by [`crate::Reply::Done`].
    AttachPaper {
        /// The library.
        session: SessionId,
        /// The key of the entry.
        key: String,
        /// The path of the file.
        path: String,
    },
    /// Open the PDF of an entry in the person's reader. Answered by [`crate::Reply::Done`].
    OpenPaper {
        /// The library.
        session: SessionId,
        /// The key of the entry.
        key: String,
    },
    /// Ask doi.org for the record of a DOI or an arXiv id. Only the identifier is sent.
    /// Answered by [`ManagerReply::Found`], or [`ManagerReply::MayNotLookUp`] when the person
    /// has not allowed it.
    LookUp {
        /// What holds the identifier: a DOI, an address, a line of text.
        text: String,
    },
    /// Allow or forbid looking up DOIs. Answered by [`ManagerReply::Options`].
    AllowLookUp {
        /// Whether it is allowed.
        allowed: bool,
    },
    /// Write some fields of an entry, or a new one: what the person took of a record looked up.
    /// Answered by [`ManagerReply::Taken`].
    TakeFields {
        /// The library.
        session: SessionId,
        /// The key of the entry there is, `None` for a new one.
        old: Option<String>,
        /// The type, when it is taken.
        kind: Option<String>,
        /// The key, when it is taken.
        key: Option<String>,
        /// The fields that are taken.
        fields: Vec<BibEntryField>,
    },
    /// What assistants propose for the library. Answered by [`ManagerReply::Proposals`].
    Proposals {
        /// The library.
        session: SessionId,
    },
    /// What the person says about a proposal. Answered by [`ManagerReply::Taken`].
    AnswerProposal {
        /// The library.
        session: SessionId,
        /// The number of the proposal.
        id: u64,
        /// The answer.
        answer: ProposalAnswer,
    },
    /// The choices about libraries. Answered by [`ManagerReply::Options`].
    Options,
    /// Write the research profile. Answered by [`ManagerReply::Options`].
    SetProfile(Profile),
    /// Choose how citation keys are made. Answered by [`ManagerReply::Options`].
    SetKeyRule(KeyRule),
    /// The keys entries would get if they were made again. Answered by [`ManagerReply::NewKeys`].
    NewKeys {
        /// The library.
        session: SessionId,
        /// The keys they have.
        keys: Vec<String>,
    },
    /// Where entries are cited: in all that is open in any decker app. Answered by
    /// [`ManagerReply::Cited`].
    CitedIn {
        /// The library.
        session: SessionId,
        /// Their keys.
        keys: Vec<String>,
        /// The path of a document to look in too, open or not.
        also: Option<String>,
    },
    /// Have an open document take keys that changed, in its text and in its own copy of the
    /// entries. Answered by [`ManagerReply::Used`].
    FollowKeys {
        /// The path of the document.
        place: String,
        /// The key each entry had, and the one it has.
        renamed: Vec<(String, String)>,
    },
    /// The documents and presentations open in any decker app. Answered by
    /// [`ManagerReply::Places`].
    Places,
    /// The keys a document cites, or the notations it uses, wherever it is. Answered by
    /// [`ManagerReply::Names`].
    UsedIn {
        /// What to look for.
        kind: LibraryKind,
        /// The path of the document.
        place: String,
    },
    /// Put entries in an open document. Answered by [`ManagerReply::Used`].
    Use {
        /// The library they come from.
        session: SessionId,
        /// Their keys or names.
        names: Vec<String>,
        /// The path of the document.
        place: String,
        /// What becomes of those the document has differently.
        clash: OnClash,
        /// Whether to cite them, or put the notation, at the caret.
        insert: bool,
    },
    /// Show the window of a library, which is opened when there is none: one window for a file,
    /// whichever app asks. Answered by [`crate::Reply::Done`].
    Show {
        /// What the library holds.
        kind: LibraryKind,
        /// Its path; the person's own for `None`.
        path: Option<String>,
        /// The document that asks, which "Cite" then goes to.
        from: Option<SessionId>,
    },
}

/// The choices of the person about their libraries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct ManagerOptions {
    /// Whether DOIs may be looked up.
    pub may_look_up: bool,
    /// What they look for in a paper.
    pub profile: Profile,
    /// How the citation keys are made.
    pub key_rule: KeyRule,
    /// Patterns to choose from, each with the key it gives a paper known to many.
    pub key_patterns: Vec<(String, String)>,
    /// The names a pattern may use.
    pub key_parts: Vec<String>,
    /// The citation styles an entry can be shown in: name, and how a menu shows it.
    pub styles: Vec<(String, String)>,
    /// The path of the person's `.bib` library.
    pub bibliography: Option<String>,
    /// The path of the person's notation library.
    pub notations: Option<String>,
}

/// What a window of a library is answered.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ManagerReply {
    /// A library is open.
    Opened {
        /// Its number, for the calls that follow.
        session: SessionId,
        /// Where it is and what can be undone.
        state: LibraryState,
    },
    /// The person has no library of this kind yet.
    NoLibrary,
    /// Where the library is and what can be undone.
    State(LibraryState),
    /// A text.
    Text(String),
    /// Entries as a style prints them: key and HTML, those that could be read.
    Formatted(Vec<(String, String)>),
    /// A PDF was taken.
    PaperTaken {
        /// The key of its entry.
        key: String,
        /// Whether the entry is new; else the file was attached to one there was.
        new: bool,
        /// The key a new entry would have, which another entry has.
        taken: Option<String>,
    },
    /// The record of an entry.
    Found(BibEntryEdit),
    /// The person has not allowed looking up DOIs. The window asks them.
    MayNotLookUp,
    /// What was taken is written.
    Taken {
        /// The key or the name of the entry; `None` when nothing was taken.
        key: Option<String>,
        /// The key a new entry would have, which another entry has.
        taken: Option<String>,
    },
    /// What assistants propose.
    Proposals(Vec<LibraryProposal>),
    /// The choices about libraries.
    Options(ManagerOptions),
    /// The documents and presentations that are open.
    Places(Vec<OpenPlace>),
    /// Keys, or names of notations.
    Names(Vec<String>),
    /// What became of entries in a document.
    Used {
        /// Those it has differently, which were left. Nothing was cited then.
        clashes: Vec<String>,
        /// Those that have another key there than they came with, or than they had.
        renamed: Vec<(String, String)>,
    },
    /// The entries whose key would change: the key each has, and the new one.
    NewKeys(Vec<(String, String)>),
    /// Where entries are cited.
    Cited(Vec<Citing>),
}
