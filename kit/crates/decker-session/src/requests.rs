//! What goes between an app and the thread of an open document: [`Request`]s one way,
//! [`Event`]s the other. The thread is in `worker.rs`.

use std::sync::mpsc::Sender;

use decker_doc::edit::Command;
use decker_doc::{Diagnostic, Position};
use serde::Serialize;
use ts_rs::TS;

use crate::macros::MacroEvent;
use crate::open::{Delta, Done, EchoDelta, Input, OpenDocument, Outside, Shown};
use crate::slides::{InkChange, Presenting, SlideDelta, SlideShown};
use crate::view::PageView;
use crate::whole::{Early, Whole};
use crate::window::WindowRequest;
#[cfg(doc)]
use crate::Session;

/// A function run on the thread with the open document: see [`Session::ask`].
///
/// `Box<dyn FnOnce…>` is "some function, whichever, behind a pointer": functions
/// written in different places are different types, and the box lets one channel carry
/// them all. `Send` says it may cross to another thread.
pub(crate) type Question = Box<dyn FnOnce(&OpenDocument) + Send>;

/// A function run on the thread that may change the document, and says what it did if it
/// did: see [`Session::change`].
pub(crate) type Change = Box<dyn FnOnce(&mut OpenDocument) -> Option<Done> + Send>;

/// What a document is like once typesetting has caught up with every change asked so far:
/// what a script waits for before it exports or counts pages (see [`Session::settle`]).
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Settled {
    /// The revision typeset.
    pub revision: u64,
    /// How many pages there are.
    pub page_count: usize,
    /// Everything there is to say about the document, the most serious first.
    pub diagnostics: Vec<Diagnostic>,
    /// Whether the pages print numbers that wait to be updated (see [`Request::UpdateNumbers`]).
    pub old_numbers: bool,
}

/// What an app asks of an open document.
pub enum Request {
    /// The person pressed a key or used the mouse: see [`Input`]. This is how a window
    /// edits; the selection is kept by the session.
    Input(Input),
    /// Run an editing command directly, whatever the selection (a panel changes a
    /// figure, the layout). `before` is where the caret is.
    Run {
        /// The command.
        command: Command,
        /// Where the caret is.
        before: Option<Position>,
    },
    /// Make the document the one this source describes: what the source editor sends.
    SetSource(String),
    /// Show, as tracked changes, what changed since this earlier text of the document
    /// (a version of its history).
    ShowChangesSince(String),
    /// Show, as tracked changes signed with their name, what a co-author changed in
    /// their copy of the document.
    Receive {
        /// The text both copies started from.
        base: String,
        /// The text of the co-author's copy.
        theirs: String,
        /// The co-author's name.
        author: String,
    },
    /// Undo the last command. The position is where the caret is.
    Undo(Option<Position>),
    /// Do again the last command undone.
    Redo(Option<Position>),
    /// From now on, sign tracked changes and comments with this name.
    SetAuthor(String),
    /// Save the document.
    Save,
    /// Save the document even over what someone else wrote: the person was asked.
    SaveOver,
    /// Read the document again from its file, dropping unsaved changes.
    Reload,
    /// Read again the chapters someone else changed, dropping the unsaved changes of those only.
    ReloadChapters,
    /// Take the text of the recovery copy as the document.
    UseRecovery(String),
    /// Drop the recovery copy.
    ForgetRecovery,
    /// Typeset again: a file the document shows changed (a drawing of it was saved).
    /// The pages that changed are sent.
    Refresh,
    /// Bring the numbers up to date, in a document where they wait for that. Nothing happens in
    /// another: they are right.
    UpdateNumbers,
    /// Send every page again: a window opened on the document.
    ShowAll,
    /// The window shows these pages, first and last (from 0): only their pictures are sent from
    /// now on, and the size of the others. Until this is asked, every picture is sent.
    Look {
        /// The first page shown.
        first: usize,
        /// The last.
        last: usize,
    },
    /// The whole document was typeset, on the thread that does that: sent by the session to
    /// itself. `None` when typesetting met a mistake of decker.
    #[doc(hidden)]
    Typeset(Option<Box<Typeset>>),
    /// Part of the document was typeset, on that thread too, which goes on with the rest.
    #[doc(hidden)]
    Begun(Box<Begun>),
    /// Run a function on the document: made by [`Session::ask`].
    Ask(Question),
    /// Run a function that changes the document: made by [`Session::change`].
    Change(Change),
    /// Typeset now if the document changed, and say how it came out: made by
    /// [`Session::settle`].
    Settle(Sender<Settled>),
    /// Look at the files now and read again what someone else wrote, when nothing is lost by it, then
    /// say so: made by [`Session::look_later`].
    LookOutside(Sender<()>),
    /// Say something to the windows of this session once everything asked before is done
    /// (and typeset, if the document changed): a window asks the others for something
    /// that must come after the edits it just sent (see [`WindowRequest`]).
    Say(Box<Event>),
    /// Stop the thread.
    Close,
}

/// Pages typeset, on their way back to the thread of their document.
pub struct Typeset(pub(crate) Whole);

/// Pages of a typesetting that goes on, on their way to the same thread.
pub struct Begun(pub(crate) Early);

/// What an open document, project or presentation tells the app.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Event {
    /// A command, an undo or a redo was done: where the caret goes. The pages follow in
    /// a [`Event::Delta`].
    Done(Done),
    /// A request could not be done, with why as a sentence. The document is unchanged.
    Refused(String),
    /// The document as it is now: the pages that changed, the diagnostics, the counts.
    Delta(Delta),
    /// What changed, shown at once on the pages of a long document, before it is typeset
    /// whole. A [`Event::Delta`] follows when it is.
    Echo(EchoDelta),
    /// The pictures of pages the window did not have and now shows (see [`Request::Look`]).
    Pages(Vec<PageView>),
    /// What to draw of the selection: the caret, the boxes behind selected text. Sent
    /// when the selection moves, and after each [`Event::Delta`] and [`Event::Echo`] (the pages
    /// moved under it).
    Shown(Shown),
    /// The document was saved.
    Saved,
    /// The files changed outside decker.
    Outside(Outside),
    /// These chapters, by their files, were changed by someone else and read again. It comes before
    /// the [`Event::Outside`] that says so, for the window to name them. The host leaves out those
    /// that are open alone in a window of the same program: it was the person who saved them.
    ChaptersRead(Vec<String>),
    /// The presentation as it is now: the pages of the slides that changed, what is
    /// selected, the diagnostics. What a presentation sends where a document sends
    /// [`Event::Delta`] (see [`crate::SlideSession`]).
    SlideDelta(Box<SlideDelta>),
    /// What is selected in a presentation moved, and nothing else changed: what to draw
    /// of it.
    SlideShown(SlideShown),
    /// The moment a presentation is presented at moved: what the audience is to see.
    /// Not sent by a session but by the host, to every window of the presentation,
    /// when the presenter's window says so (see [`Presenting`]).
    Presenting(Presenting),
    /// The ink drawn over a slide or page changed (decker Talk's pen). Sent by the host, as
    /// [`Event::Presenting`] is.
    Ink(InkChange),
    /// A library changed, whoever changed it: the one this session is, or the person's own
    /// that a document looks at (sent by the host, see `decker-host/src/manager/`).
    Library(crate::LibraryKind),
    /// What a macro run from this window is doing (see [`MacroEvent`]). Sent by the host, not
    /// by the session.
    Macro(MacroEvent),
    /// An assistant that works on this document came, did something, asks something or went
    /// (see [`crate::AssistantState`]). Sent by the host, not by the session.
    Assistant(crate::AssistantState),
    /// A window of this session asks the others for something (see [`WindowRequest`]).
    /// Sent by the host when a window says so, after the edits it made before.
    Window(WindowRequest),
    /// The session was closed. Sent by the host, so that a window that only follows the
    /// session (a manager in a window of its own) knows to go away.
    Closed,
    /// The file was changed by someone else since it was opened here, and there is unsaved work
    /// here: saving does not write it. The window asks the person: replace their version (the
    /// host's `SaveOver` call), save a copy elsewhere, read the file again (`Reload`), or keep
    /// working. Sent by the session for a folder, by the host for a `.dkw` or `.dks` file.
    ///
    /// With names, it is only about these files of chapters (`ReloadChapters` then reads them
    /// again, and nothing else).
    FileChanged(Vec<String>),
    /// The document was saved, and these files of chapters it has no more were left in the
    /// folder: someone else changed them.
    LeftBehind(Vec<String>),
    /// A save found no file under the name the document was opened by, and made it again: the
    /// person may have renamed or moved it, and has two now. The path of the file.
    MadeAgain(String),
    /// The Typst code of the document's own takes long, and may never end: the window asks whether to
    /// go on waiting (`true`), until it is answered or over (`false`). See [`Session::answer_long`].
    TakesLong(bool),
}
