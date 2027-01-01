//! What a window of a library asks, and what it is answered: the calls of a manager that works
//! on a file of the person's, with or without a document.
//!
//! They are one call among the others, [`crate::Call::Manager`], as those of the diagnosis are.
//! The entries themselves travel in the calls a document's manager makes (`BibEntries`,
//! `ChangeBibEntries`, `Notations`, `ChangeNotations`), with the number of the library.

use decker_science::bib::KeyRule;
use decker_session::{
    BibEntryEdit, BibEntryField, EntryFiles, ExportForm, FilePlan, FileRule, FilesFiled, Filing, KeptPicture,
    LibraryKind, LibraryPictures, LibraryProposal, LibraryState, OnClash, PictureLibraryChange, PictureThere, Profile,
    ProposalAnswer, Taking,
};
use decker_text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::citing::Citing;
use super::errands::OpenPlace;
use crate::messages::SessionId;

/// What a document says of a picture at one of the places it shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct TextsHere {
    /// Its description, for those who cannot see it.
    pub alt: String,
    /// The caption printed under it. It is that of the picture when the picture has none of its own.
    pub caption: Text,
}

/// What a window of a library asks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum ManagerCall {
    /// Open a library file: the person's own when no path is given. Answered by
    /// [`ManagerReply::Opened`], or [`ManagerReply::NoLibrary`] when they have none yet.
    Open {
        /// What it holds.
        kind: LibraryKind,
        /// The library file; `None` for the person's own.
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
    /// The pictures of a library of them. Answered by [`ManagerReply::Pictures`].
    Pictures {
        /// The library.
        session: SessionId,
    },
    /// Change what a library says of its pictures, or take some out. Answered by [`crate::Reply::Done`].
    ChangePictures {
        /// The library.
        session: SessionId,
        /// What to change.
        change: Box<PictureLibraryChange>,
    },
    /// A picture drawn small, for the list. Answered by [`ManagerReply::SmallPicture`].
    SmallPicture {
        /// The library.
        session: SessionId,
        /// The file of the picture in it.
        file: String,
    },
    /// Copy a picture file into the library. Answered by [`ManagerReply::PictureKept`].
    KeepPicture {
        /// The library.
        session: SessionId,
        /// The path of the file.
        path: String,
        /// The number of the drop it is of: files of one drop are one step of undo.
        group: Option<u64>,
    },
    /// The same with a file dropped in a browser, which has no path. Answered by [`ManagerReply::PictureKept`].
    KeepPictureData {
        /// The library.
        session: SessionId,
        /// The name of the file.
        name: String,
        /// Its bytes, in base64.
        data: String,
        /// The number of the drop it is of.
        group: Option<u64>,
    },
    /// Copy a picture of a document into the person's own library, with its caption and its credit. Answered by
    /// [`ManagerReply::PictureKept`], or [`ManagerReply::NoLibrary`] when they have no library of pictures.
    SendPicture {
        /// The session of the document or presentation.
        session: SessionId,
        /// The file, as figures and slides name it.
        file: String,
        /// What is said of it where it was chosen.
        texts: TextsHere,
        /// Whether what the library says otherwise is replaced (`Replace`) or named in the answer.
        clash: OnClash,
    },
    /// The text of a file to import (`.bib`, `.ris`, `.json`, `.txt`), whatever its encoding.
    /// Answered by [`ManagerReply::Text`].
    ReadFile {
        /// The file the person chose.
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
        /// The number of the drop it is of: files of one drop are one step of undo.
        group: Option<u64>,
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
        /// The number of the drop it is of.
        group: Option<u64>,
    },
    /// Attach a file to an entry, any file. Answered by [`ManagerReply::PaperTaken`].
    AttachFile {
        /// The library.
        session: SessionId,
        /// The key of the entry.
        key: String,
        /// The path of the file.
        path: String,
        /// The number of what it is attached together with.
        group: Option<u64>,
    },
    /// The same with a file dropped in a browser. Answered by [`ManagerReply::PaperTaken`].
    AttachFileData {
        /// The library.
        session: SessionId,
        /// The key of the entry.
        key: String,
        /// The name of the file.
        name: String,
        /// Its bytes, in base64.
        data: String,
        /// The number of what it is attached together with.
        group: Option<u64>,
    },
    /// The files to take of what was dropped: of a folder, the PDF files in it. Answered by
    /// [`ManagerReply::Dropped`].
    Dropped {
        /// The paths of the files and the folders.
        paths: Vec<String>,
    },
    /// The files of an entry and its pages on the web. Answered by [`ManagerReply::Files`].
    Files {
        /// The library.
        session: SessionId,
        /// The key of the entry.
        key: String,
    },
    /// Open a file of an entry in the person's program for it, or show it in its folder. Answered by
    /// [`crate::Reply::Done`].
    OpenAttached {
        /// The library.
        session: SessionId,
        /// The key of the entry.
        key: String,
        /// The path of the file, as the entry has it.
        path: String,
        /// Whether to show it in its folder.
        folder: bool,
    },
    /// Say where a file that is missing is now. Answered by [`crate::Reply::Done`].
    LocateFile {
        /// The library.
        session: SessionId,
        /// The key of the entry.
        key: String,
        /// The path of the file, as the entry has it.
        path: String,
        /// Where it is.
        found: String,
    },
    /// Open a page of the web an entry leads to. Answered by [`crate::Reply::Done`].
    OpenPage {
        /// Its address, `https://` or `http://`.
        address: String,
    },
    /// What [`ManagerCall::FileAway`] would do. Answered by [`ManagerReply::FilePlan`].
    FilePlan {
        /// The library.
        session: SessionId,
        /// The keys of the entries.
        keys: Vec<String>,
        /// What is asked for their files.
        what: Filing,
    },
    /// Store the files of entries in the person's folder, or name them by the pattern. Answered by
    /// [`ManagerReply::Filed`].
    FileAway {
        /// The library.
        session: SessionId,
        /// The keys of the entries.
        keys: Vec<String>,
        /// What is asked for their files.
        what: Filing,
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
        /// The number of what they are taken together with.
        group: Option<u64>,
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
        /// What the person decided about it.
        answer: ProposalAnswer,
    },
    /// The choices about libraries. Answered by [`ManagerReply::Options`].
    Options,
    /// Write the research profile. Answered by [`ManagerReply::Options`].
    SetProfile(Profile),
    /// Choose how citation keys are made. Answered by [`ManagerReply::Options`].
    SetKeyRule(KeyRule),
    /// Choose how attached files are kept. Answered by [`ManagerReply::Options`].
    SetFileRule(FileRule),
    /// Keep the name that signs comments and changes, for every program of decker. Answered by
    /// [`ManagerReply::Options`].
    SetSigner {
        /// The name; empty to sign nothing.
        name: String,
    },
    /// Keep the language of the interface, for every program of decker. Answered by
    /// [`ManagerReply::Options`].
    SetLanguage {
        /// Its tag (`fr`); `None` for the language of the system.
        language: Option<String>,
    },
    /// Keep the language that new documents and presentations start in, for every program of decker. Answered by
    /// [`ManagerReply::Options`].
    SetNewLanguage {
        /// Its tag (`en-GB`); `None` for the language of the interface.
        language: Option<String>,
    },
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
    /// What the person's library says of a picture of an open document or presentation, to offer what it says otherwise.
    /// Answered by [`ManagerReply::PictureThere`]; the document hears from then on when the library changes.
    PictureThere {
        /// The document.
        session: SessionId,
        /// The picture, as the document names it.
        file: String,
        /// The caption printed under it: that of the picture when it has none of its own.
        caption: Text,
    },
    /// The pictures of a library that an open document has copies of. Answered by [`ManagerReply::Names`].
    PicturesIn {
        /// The library.
        session: SessionId,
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
    /// The name that signs comments and changes; `None` when it was never given on this computer.
    pub signer: Option<String>,
    /// The language of the interface, by its tag (`fr`); `None` for that of the system.
    pub language: Option<String>,
    /// The language that new documents start in (`en-GB`); `None` for that of the interface.
    pub new_language: Option<String>,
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
    /// How attached files are kept.
    pub file_rule: FileRule,
    /// Patterns of file names to choose from, each with the name it gives that paper.
    pub file_patterns: Vec<(String, String)>,
    /// The names a pattern of file names may use.
    pub file_parts: Vec<String>,
    /// The citation styles an entry can be shown in: name, and how a menu shows it.
    pub styles: Vec<(String, String)>,
    /// The path of the person's `.bib` library.
    pub bibliography: Option<String>,
    /// The path of the person's notation library.
    pub notations: Option<String>,
    /// The path of the person's library of pictures.
    pub pictures: Option<String>,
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
    /// The pictures of a library.
    Pictures(Box<LibraryPictures>),
    /// A small picture, as a PNG in base64; `None` when the file is missing or cannot be drawn.
    SmallPicture(Option<String>),
    /// A picture was given to a library: what became of it.
    PictureKept(KeptPicture),
    /// What the person's library says of a picture; `None` when they have no library, or it does not have the picture.
    PictureThere(Option<PictureThere>),
    /// What was asked for as a text: a file to import, or entries in another form.
    Text(String),
    /// Entries as a style prints them: key and HTML, those that could be read.
    Formatted(Vec<(String, String)>),
    /// A file was taken.
    PaperTaken {
        /// The key of its entry.
        key: String,
        /// What became of it.
        how: Taking,
        /// The key a new entry would have, which another entry has.
        taken: Option<String>,
        /// Whether a DOI or an arXiv ID is known of a new entry.
        identified: bool,
    },
    /// The files to take of what was dropped.
    Dropped {
        /// Their paths.
        files: Vec<String>,
        /// How many folders there were.
        folders: usize,
    },
    /// The files of an entry, and its pages on the web.
    Files(EntryFiles),
    /// What storing or renaming files would do.
    FilePlan(FilePlan),
    /// What storing or renaming files did.
    Filed(FilesFiled),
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
    Options(Box<ManagerOptions>),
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
        /// Whether a picture came with its credit printed, since its license asks for it.
        credited: bool,
    },
    /// The entries whose key would change: the key each has, and the new one.
    NewKeys(Vec<(String, String)>),
    /// Where entries are cited.
    Cited(Vec<Citing>),
}
