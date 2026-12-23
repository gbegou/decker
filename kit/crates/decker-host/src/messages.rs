//! The messages between a window and the sessions.
//!
//! This file is the contract between Rust and the windows: [`Call`] is everything a window can
//! ask, [`Reply`] every answer, [`Push`] what a session says by itself. The TypeScript types
//! in `kit/apps/ui/src/wire/` and the Python ones are written from it, so a window cannot ask
//! for what does not exist.
//!
//! It is long because it is a list, not because it is difficult: look for the call you need.
//! The calls are grouped by subject, with a comment at the head of each group that names the
//! file that answers them. To add one, follow "Add a request to the session" in
//! `docs/dev/recipes.md`.

use crate::spelling::SpellPlace;
use decker_doc::edit::{Command, Query, Span};
use decker_doc::{Block, BlockId, Diagnostic, Metadata, Position, Review};
use decker_history::{Access, Signer, VersionId};
use decker_layout::Layout;
use decker_session::{
    BibChange, Event, Input, LanguageUse, LibraryChange, LibraryChanged, LibraryView, MasterKind,
    NotationLibraryChange, NotationLibraryView, Offer, SlideInput, SlideLayers, SlidePage, SlidesPdf, Suggestion,
    WindowRequest, WorkChanged, Works,
};
use decker_session::{SlideSquiggle, Squiggle};
// F7 in a document (see `spelling.rs`).
use decker_session::{EntrySummary, FoundMisspelt};
// The notation manager's types, apart from the others to keep the change small.
use decker_session::{MacroReview, NotationChange, Notations, NotationsChanged, Spelled};
// What scripts add (see `scripting.rs`).
use decker_session::{Selection, Settled, Shown, SlideShown};
// What macros add (see `macros/`).
use crate::macros::{Interpreter, MacroConsent, MacroList, MacroScope};
// What assistants add (see `assistants.rs`).
use decker_session::PersonSaid;
use decker_slides::edit::{Clipboard, Command as SlideCommand, Selection as SlideSelection, SlideSpan};
use decker_slides::{Presentation, SlideId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::clipboard::{LatexFormula, RichCopy};
use crate::follow::Followed;
// Finding the cause of a problem (see `diagnosis/`).
use crate::diagnosis::{DiagnosisCall, DiagnosisReply};
use crate::manager::{ManagerCall, ManagerReply};
use crate::scripting::Measures;
use crate::sharing::Received;
use crate::versions::VersionList;
// Slides and layouts from another presentation (see `reuse.rs`).
use decker_session::{Carried, SlidesCompared, SlidesOverview};
use decker_slides::BroughtLook;
// decker Talk's types (see `talk.rs`).
use crate::talk::PdfTalk;
use decker_session::{InkChange, PageView, Presenting};
use decker_typeset::pdf_pages::PagePart;

/// The number a session is known by in the messages. Given by [`Reply::Opened`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct SessionId(pub u32);

/// What a window asks.
///
/// As JSON, a call is `{"type": "Save", "value": {"session": 1}}`: the name of the
/// variant, then its fields. Every enumeration with fields travels this way.
#[derive(Debug, Clone, PartialEq, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Call {
    /// Open the document at a path: a `.dkw` or `.dks` file, or a folder (or the file
    /// inside it). Answered by [`Reply::Opened`]; its pages follow as pushes. A path that
    /// ends in `.typ` opens a Typst project, as source only; a `.dks` file, or a folder
    /// that holds a `presentation.toml` (or that file), opens a presentation. A file is
    /// unpacked into a working folder and locked: opened twice, it is refused.
    Open {
        /// The path.
        path: String,
        /// The name that signs tracked changes and comments.
        author: String,
    },
    /// Make a new document: a `.dkw` file when the path ends so, otherwise a folder, which
    /// is made if it is not there. Answered by [`Reply::Done`]; the window then opens it
    /// with [`Call::Open`]. Refused when the file or the folder holds a document already.
    Create {
        /// The file or the folder of the new document.
        path: String,
        /// Its title.
        title: String,
        /// The locale of the person's system (`fr-CA`, `en_US.UTF-8`), which gives the new
        /// document its language and its paper; empty or missing when it is not known.
        #[serde(default)]
        locale: String,
    },
    /// The layouts a document can start from (an article, a journal's page). Answered
    /// by [`Reply::Bases`].
    Bases,
    /// The fonts a text of a document or a presentation can be set in: decker's, and those of
    /// its `fonts` folder. Answered by [`Reply::Fonts`].
    Fonts {
        /// The session.
        session: SessionId,
    },
    /// Sign the tracked changes and the comments made from now on with another name:
    /// the person changed it in the settings.
    SetAuthor {
        /// The session.
        session: SessionId,
        /// The name.
        author: String,
    },
    /// Close a session. Unsaved work is kept in a recovery copy.
    Close {
        /// The session.
        session: SessionId,
    },
    /// The person pressed a key or used the mouse.
    Input {
        /// The session.
        session: SessionId,
        /// What they did.
        input: Input,
    },
    /// Run an editing command directly: what a panel does.
    Run {
        /// The session.
        session: SessionId,
        /// The command. Boxed because a command is large.
        command: Box<Command>,
        /// Where the caret is, if the panel knows.
        before: Option<Position>,
    },
    /// Save the document.
    Save {
        /// The session.
        session: SessionId,
    },
    /// Read the document again from its file, dropping unsaved changes.
    Reload {
        /// The session.
        session: SessionId,
    },
    /// Take the recovery copy as the document (`true`), or drop the copy.
    Recover {
        /// The session.
        session: SessionId,
        /// Whether the copy is used.
        take: bool,
    },
    /// Send every page again: the window (re)draws from nothing.
    ShowAll {
        /// The session.
        session: SessionId,
    },
    /// The window shows these pages of a document, first and last (from 0): from now on their
    /// pictures alone are pushed, and the size of the other pages. The pictures it lacks come
    /// as an `Event::Pages`. A window that never says so gets every picture. Nothing happens
    /// for a presentation or a Typst project.
    Look {
        /// The session.
        session: SessionId,
        /// The first page shown.
        first: usize,
        /// The last.
        last: usize,
    },
    /// What is selected and what can be undone at this moment, once everything asked before
    /// is done, without waiting for the pages. Answered by [`Reply::Now`]. A window asks it
    /// before a command that depends on the selection, when keys are still on their way: a
    /// comment asked right after Shift+End is on the words Shift+End selected.
    Now {
        /// The session.
        session: SessionId,
    },
    /// The headings of the document, for an outline. Answered by [`Reply::Outline`].
    Outline {
        /// The session.
        session: SessionId,
    },
    /// A block as it is now, for its panel. Answered by [`Reply::Block`].
    Block {
        /// The session.
        session: SessionId,
        /// The block.
        block: BlockId,
    },
    /// The title block and the layout, for their panels. Answered by
    /// [`Reply::Whole`].
    Whole {
        /// The session.
        session: SessionId,
    },
    /// What can complete a name being typed. Answered by [`Reply::Offers`].
    Complete {
        /// The session.
        session: SessionId,
        /// What was typed so far.
        typed: String,
        /// Whether the name is typed in a formula (notations are offered) or after
        /// `@` (labels, acronyms, works).
        formula: bool,
    },
    /// What the person wrote about entries that are cited, in a document or on a slide. Answered
    /// by [`Reply::Summaries`].
    Summaries {
        /// The session.
        session: SessionId,
        /// The keys of the entries.
        keys: Vec<String>,
    },
    /// The document as source: its Markdown. Answered by [`Reply::Source`].
    Source {
        /// The session.
        session: SessionId,
    },
    /// Make the document the one this source describes: what the source editor sends
    /// after the person typed in it.
    SetSource {
        /// The session.
        session: SessionId,
        /// The whole source.
        text: String,
    },
    /// Every place where some words are in the document or the presentation. Answered by
    /// [`Reply::Found`], or [`Reply::FoundInSlides`].
    Find {
        /// The session.
        session: SessionId,
        /// What is looked for.
        query: Query,
    },
    /// The selection as source, to put on the clipboard. Answered by
    /// [`Reply::Copied`].
    Copy {
        /// The session.
        session: SessionId,
    },
    /// The selection as source and as HTML, to put on the clipboard of the system (see
    /// `clipboard.rs`). Answered by [`Reply::CopiedRich`].
    CopyRich {
        /// The session.
        session: SessionId,
    },
    /// Paste the HTML another program put on the clipboard, read as blocks (headings,
    /// lists, tables…) in the place of the selection, as one step to undo. Answered by
    /// [`Reply::Done`]; the pages follow as pushes.
    PasteHtml {
        /// The session.
        session: SessionId,
        /// The HTML of the clipboard, a fragment or a whole page.
        html: String,
    },
    /// Read a formula written in LaTeX (typed by habit, or pasted) as Typst math. Needs no
    /// open document. Answered by [`Reply::Formula`].
    ReadLatexFormula {
        /// The formula, with or without its dollars or its environment.
        latex: String,
    },
    /// The tracked changes and the comments of the document, for the panel that lists
    /// them. Answered by [`Reply::Review`].
    Review {
        /// The session.
        session: SessionId,
    },
    /// Make a picture part of the document: it is copied into the document's folder
    /// unless it is there already. Answered by [`Reply::Path`], the path to name in a
    /// figure.
    AddPicture {
        /// The session.
        session: SessionId,
        /// The file the person chose.
        path: String,
    },
    /// Make a new, empty drawing in the document's folder (`figures/drawing-1.drawing`).
    /// Answered by [`Reply::Path`], the path to name in a figure (see `drawing.rs`).
    AddDrawing {
        /// The session of the document.
        session: SessionId,
    },
    /// Open a drawing of the document to edit it, in a session of its own: a
    /// presentation of one slide, edited with the calls that start with `Slides`.
    /// Answered by [`Reply::Opened`].
    OpenDrawing {
        /// The session of the document.
        session: SessionId,
        /// The drawing, as its figure names it.
        source: String,
        /// The name that signs what is signed.
        author: String,
    },
    /// Typeset the document again: a file it shows changed (a drawing was saved).
    Refresh {
        /// The session of the document.
        session: SessionId,
    },
    /// Make a picture part of the document or presentation from its bytes: one dropped
    /// in a browser or pasted from the clipboard, which has no file of its own. It is
    /// written into the folder's `figures/`. Answered by [`Reply::Path`].
    AddPictureData {
        /// The session.
        session: SessionId,
        /// The name of the picture, such as `tank.png`: its ending says its kind.
        name: String,
        /// Its bytes, in base64 (JSON has no bytes).
        data: String,
    },
    /// The versions of the document. Answered by [`Reply::Versions`].
    Versions {
        /// The session.
        session: SessionId,
    },
    /// Save the document, then keep it as it is as a version. Answered by
    /// [`Reply::Versions`], the list with the new version first; refused when nothing
    /// changed since the last version.
    SaveVersion {
        /// The session.
        session: SessionId,
        /// What the person says about this version.
        note: String,
        /// Who saves it.
        signer: Signer,
    },
    /// Bring a version back as the document. The document as it is now is kept as a
    /// version first, so nothing is lost. Answered by [`Reply::Versions`].
    RestoreVersion {
        /// The session.
        session: SessionId,
        /// The version to bring back.
        version: VersionId,
        /// Who does it: the two versions this makes are signed.
        signer: Signer,
    },
    /// Show what changed since a version: the document gets tracked changes that the
    /// person reviews like any other, and that one undo takes away.
    CompareVersion {
        /// The session.
        session: SessionId,
        /// The version to compare with.
        version: VersionId,
    },
    /// Say where the document is shared: an address on a git host, or a folder the
    /// co-authors all reach. Answered by [`Reply::Versions`].
    ShareWith {
        /// The session.
        session: SessionId,
        /// The place.
        place: String,
    },
    /// Send the versions of the document to the place it is shared with. The document
    /// is saved, and kept as a version if it changed since the last one. Answered by
    /// [`Reply::Versions`], or [`Reply::NeedsKey`].
    Send {
        /// The session.
        session: SessionId,
        /// What opens the shared place, if it asks.
        key: Access,
        /// Who sends: signs the version made of unsaved work.
        signer: Signer,
    },
    /// Receive what the co-authors sent to the shared place: their changes show in
    /// the document as tracked changes under their name. Answered by
    /// [`Reply::Received`], or [`Reply::NeedsKey`].
    Receive {
        /// The session.
        session: SessionId,
        /// What opens the shared place, if it asks.
        key: Access,
        /// Who receives: signs the versions this makes.
        signer: Signer,
    },
    /// Make a copy of a shared document, with its history: how a co-author starts.
    /// Answered by [`Reply::Done`]; the window then opens it.
    Join {
        /// The shared place.
        place: String,
        /// The file (`.dkw`) or the folder to make; it must not exist, or be an empty
        /// folder.
        path: String,
        /// What opens the shared place, if it asks.
        key: Access,
    },
    /// Read a file of another format (LaTeX, pandoc Markdown, Typst, Word) and write
    /// it as a new document: a `.dkw` file, or a folder. Answered by
    /// [`Reply::Imported`]; the window then opens it. A PowerPoint file (`.pptx`) is
    /// read as a new presentation instead: a `.dks` file, or a folder that holds a
    /// `presentation.toml`.
    Import {
        /// The file to read; its ending tells its format.
        source: String,
        /// The file or the folder to make the document (or the presentation) in; it
        /// must not hold one already.
        path: String,
    },
    /// Merge a Word file a co-author sent back into the document: what they changed
    /// shows as tracked changes under their name. Answered by [`Reply::Merged`].
    MergeWord {
        /// The session.
        session: SessionId,
        /// The Word file.
        path: String,
    },
    /// Write the document in another format. Answered by [`Reply::Exported`]. Each
    /// format says whether it is for documents, for presentations or for both.
    Export {
        /// The session.
        session: SessionId,
        /// The format.
        format: ExportFormat,
        /// Where to write: a folder for a format made of several files, a file
        /// otherwise.
        path: String,
    },
    /// Write the document as PDF at a path.
    ExportPdf {
        /// The session.
        session: SessionId,
        /// Where to write the file.
        path: String,
    },
    /// Save as: keep the document or presentation, as it is now, as a copy: in a file
    /// (`.dkw`, `.dks`) when the path ends so, otherwise in a folder, which must not exist
    /// yet or be empty. The versions go with the copy. Answered by [`Reply::Done`]; the
    /// window then opens the copy with [`Call::Open`]. This is how a document changes from
    /// a folder to a file and back.
    SaveAs {
        /// The session.
        session: SessionId,
        /// The file or the folder of the copy.
        path: String,
    },
    /// Save over a file that someone else changed since it was opened (the answer to
    /// `Event::FileChanged` (of `decker-session`)): the person chose to
    /// replace their version. Answered by [`Reply::Done`].
    SaveOver {
        /// The session.
        session: SessionId,
    },
    /// Open the address of a link in the browser or the mail program of the computer.
    /// Only web and mail addresses are opened (see `address.rs`). Answered by
    /// [`Reply::Done`].
    OpenAddress {
        /// The address, as the link has it.
        address: String,
    },
    // Finding the cause of a problem (see `diagnosis/`).
    /// The log, the debug mode, the diagnostics: answered by [`Reply::Diagnosis`], or as the
    /// call it carries says. Never waits for another call.
    Diagnosis(DiagnosisCall),
    /// What the window of a library asks (see `manager/`): answered by [`Reply::Manager`], or as
    /// the call it carries says.
    Manager(ManagerCall),
    /// Make a new presentation: a `.dks` file when the path ends so, otherwise a folder,
    /// which is made if it is not there. It has a theme of the name given, its usual
    /// layouts, and a title slide. Answered by [`Reply::Done`]; the window then opens it
    /// with [`Call::Open`]. Refused when the file or the folder holds a presentation or a
    /// document already.
    CreatePresentation {
        /// The file or the folder of the new presentation.
        path: String,
        /// Its title, typed on the first slide.
        title: String,
        /// The name of its theme.
        theme: String,
    },
    /// Run an editing command of slides on what is selected in a presentation. The
    /// pages and the selection follow as a push ([`Event::SlideDelta`]).
    SlidesRun {
        /// The session.
        session: SessionId,
        /// The command. Boxed because a command is large.
        command: Box<SlideCommand>,
    },
    /// Select something else in a presentation: slides in the sorter, elements on the
    /// canvas, a caret in a text. Answered at once; what to draw of it follows as a
    /// push ([`Event::SlideShown`]).
    SlidesSelect {
        /// The session.
        session: SessionId,
        /// What is selected now.
        selection: SlideSelection,
    },
    /// A key or a click in the text of an element of a presentation, as it is: the
    /// session moves the caret, types, deletes. Answered at once; what to draw follows
    /// as a push ([`Event::SlideShown`]), then the pages if the text changed.
    SlidesInput {
        /// The session.
        session: SessionId,
        /// What the person did.
        input: SlideInput,
    },
    /// Undo the last command of a presentation.
    SlidesUndo {
        /// The session.
        session: SessionId,
    },
    /// Do again the last command undone in a presentation.
    SlidesRedo {
        /// The session.
        session: SessionId,
    },
    /// The presentation as it is now, whole: for the inspectors and the sorter, when
    /// it is opened and when a delta says it changed. Answered by
    /// [`Reply::SlidesModel`].
    SlidesModel {
        /// The session.
        session: SessionId,
    },
    /// What is selected in a presentation, to put on the clipboard. Answered by
    /// [`Reply::SlidesCopied`]; refused when nothing is selected. To cut, copy, then
    /// run [`decker_slides::edit::Command::Cut`].
    SlidesCopy {
        /// The session.
        session: SessionId,
    },
    /// The page of a slide at a click, to present it. Answered by
    /// [`Reply::SlidesPage`].
    SlidesPresent {
        /// The session.
        session: SessionId,
        /// The slide.
        slide: SlideId,
        /// The click: 0 is the slide as it first appears.
        click: u32,
    },
    /// The layers of a slide with builds, to play its clicks. Answered by
    /// [`Reply::SlidesLayers`].
    SlidesLayers {
        /// The session.
        session: SessionId,
        /// The slide.
        slide: SlideId,
    },
    // ---- Slides and layouts from another presentation (see `reuse.rs`). `path` is a
    // presentation (a `.dks` file, a folder), a file of layouts (`.dkl`) or a PowerPoint file;
    // it is only read, and may be open elsewhere.
    /// The slides of another presentation, to choose from. Answered by
    /// [`Reply::SlidesOverview`].
    SlidesOverview {
        /// The other presentation.
        path: String,
    },
    /// The slides that changed from a version of the presentation to another, or since a version:
    /// each with its page before and after. Answered by [`Reply::SlidesCompared`].
    CompareSlides {
        /// The session.
        session: SessionId,
        /// The version compared.
        version: VersionId,
        /// The later one; `None` for the presentation as it is now.
        later: Option<VersionId>,
    },
    /// Bring slides of another presentation after those selected, with their pictures,
    /// notations and works. Answered by [`Reply::SlidesBrought`].
    SlidesBring {
        /// The session.
        session: SessionId,
        /// The other presentation.
        path: String,
        /// The slides to bring, by rank from 0 in the other presentation.
        slides: Vec<usize>,
        /// Whether they take the look of this presentation or keep theirs.
        look: BroughtLook,
    },
    /// The natural size of a picture of a presentation, by its path in the folder: what a crop
    /// is measured in. Answered by [`Reply::PictureSize`].
    SlidesPictureSize {
        /// The session.
        session: SessionId,
        /// The picture, as the presentation names it.
        source: String,
    },
    /// Give a presentation the layouts and themes of another. Answered by
    /// [`Reply::SlidesBrought`].
    LayoutsApply {
        /// The session.
        session: SessionId,
        /// The other presentation, or the file of layouts.
        path: String,
    },
    /// Write the layouts and themes of a presentation as a file of layouts. Answered by
    /// [`Reply::Done`].
    LayoutsSave {
        /// The session.
        session: SessionId,
        /// The file, whose name ends in `.dkl`; a file of layouts there already is replaced.
        path: String,
    },
    /// Make a new presentation, as [`Call::CreatePresentation`], with the layouts and themes
    /// of another. Answered by [`Reply::Done`].
    CreateWithLayouts {
        /// The file or the folder of the new presentation.
        path: String,
        /// Its title, typed on the first slide.
        title: String,
        /// The presentation, or the file of layouts, whose layouts it takes.
        layouts: String,
    },
    /// Write a PDF of a presentation at a path: the talk, the handout, or everything.
    SlidesExportPdf {
        /// The session.
        session: SessionId,
        /// Where to write the file.
        path: String,
        /// Which PDF.
        of: SlidesPdf,
    },
    /// A window attaches to a session another window of the same app opened, to show it
    /// in a second window (a manager beside the pages, the audience's window of decker
    /// Talk). Answered by [`Reply::Followed`]; from then on the pushes of the session
    /// reach this window too (see `follow.rs`).
    Follow {
        /// The session, opened by the other window.
        session: SessionId,
    },
    /// A window asks the other windows of a session for something: show the selection,
    /// put a panel back (see [`WindowRequest`]). Answered by [`Reply::Done`]; the other
    /// windows hear it as [`Event::Window`], after the edits sent before it.
    Tell {
        /// The session.
        session: SessionId,
        /// What is asked.
        request: WindowRequest,
    },
    // The bibliography manager (see `bibliography.rs`).
    /// The works of the document's bibliography files, with where each is cited and what
    /// it lacks. Answered by [`Reply::Works`].
    Works {
        /// The session.
        session: SessionId,
    },
    /// Adds, changes, deletes, duplicates, renames or imports works. One step of undo.
    /// Answered by [`Reply::WorksChanged`]; the pages follow as pushes.
    ChangeWorks {
        /// The session.
        session: SessionId,
        /// The bibliography file; `None` for the file the work is in, or the first, or a
        /// new `references.bib` for a document that names none.
        file: Option<String>,
        /// What to do. Boxed because it is large.
        change: Box<BibChange>,
    },
    /// The person's master library, for the panel: summaries of its works. `reload` reads
    /// the file again. Answered by [`Reply::Library`].
    Library {
        /// The session.
        session: SessionId,
        /// Whether to read the file again rather than use what was read.
        reload: bool,
    },
    /// Chooses a master file (the `.bib` library or the notations file) or clears the
    /// setting that names it, and reads it. Answered by [`Reply::LibraryChanged`], or
    /// [`Reply::Failed`].
    ChooseLibrary {
        /// The session.
        session: SessionId,
        /// Which master file.
        kind: MasterKind,
        /// The path of the file; `None` clears the setting.
        path: Option<String>,
    },
    /// The person's master notations file, for the panel: summaries of its entries.
    /// `reload` reads the file again. Answered by [`Reply::NotationLibrary`].
    NotationLibrary {
        /// The session.
        session: SessionId,
        /// Whether to read the file again rather than use what was read.
        reload: bool,
    },
    /// Changes the master notations file (sends entries of the document to it). Not a step
    /// of undo. Answered by [`Reply::LibraryChanged`], or [`Reply::Failed`].
    ChangeNotationLibrary {
        /// The session.
        session: SessionId,
        /// What to do.
        change: Box<NotationLibraryChange>,
    },
    /// Changes the library of works: its keywords, and the works sent to it. Not a step
    /// of undo. Answered by [`Reply::LibraryChanged`], or [`Reply::Failed`].
    ChangeLibrary {
        /// The session.
        session: SessionId,
        /// What to do.
        change: Box<LibraryChange>,
    },
    // The notation manager (see `notations.rs`).
    /// The notations and acronyms of the document, with where each is used. Answered by
    /// [`Reply::Notations`].
    Notations {
        /// The session.
        session: SessionId,
    },
    /// Adds, changes, deletes, duplicates, moves, groups or imports notations and
    /// acronyms; a new name renames, and the formulas and text follow. One step of undo.
    /// Answered by [`Reply::NotationsChanged`]; the pages follow as pushes.
    ChangeNotations {
        /// The session.
        session: SessionId,
        /// What to do. Boxed because it is large.
        change: Box<NotationChange>,
    },
    /// Draws symbols as they print, each alone. Answered by [`Reply::Drawn`]. It is about no
    /// document in particular.
    DrawSymbols {
        /// The symbols. One without a Typst form is drawn from its LaTeX form.
        symbols: Vec<Spelled>,
    },
    /// Reads the definitions of a LaTeX preamble (pasted text, or the text of a `.tex` or
    /// `.sty` file) and says what accepting each would do. Answered by
    /// [`Reply::PreambleRead`]. Nothing is changed: accepting is `ChangeNotations`.
    ReadPreamble {
        /// The session.
        session: SessionId,
        /// The text of the preamble.
        text: String,
    },
    // Spell checking (see `spelling.rs`). What is misspelt comes in the delta; these are
    // the questions and the actions.
    /// The word at a place, with up to six suggestions. Answered by
    /// [`Reply::Suggestions`].
    Suggest {
        /// The session.
        session: SessionId,
        /// Where: a place in or next to the word.
        at: SpellPlace,
    },
    /// The misspelt word after the selection of a document (`forward`, F7) or before it
    /// (Shift+F7), going round at the ends. Answered by [`Reply::NextMisspelt`]; the window
    /// then selects it.
    NextMisspelt {
        /// The session.
        session: SessionId,
        /// After the selection (true) or before it.
        forward: bool,
    },
    /// Replaces the word at a place by another: one edit, undone by Undo. Answered by
    /// [`Reply::Done`]; the pages follow as pushes.
    ReplaceWord {
        /// The session.
        session: SessionId,
        /// Where: a place in or next to the word.
        at: SpellPlace,
        /// The new word.
        with: String,
    },
    /// Accepts a word until the document is closed. Answered by [`Reply::Done`]; the
    /// next delta no longer lists it.
    IgnoreWordOnce {
        /// The session.
        session: SessionId,
        /// The word.
        word: String,
    },
    /// Accepts a word in this document for good: it is added to `spelling.txt` in the
    /// document's folder. Answered by [`Reply::Done`].
    IgnoreWordInDocument {
        /// The session.
        session: SessionId,
        /// The word.
        word: String,
    },
    /// Accepts a word in every document: it is added to `words.txt` in the person's
    /// settings folder. Answered by [`Reply::Done`].
    AddWordToDictionary {
        /// The session.
        session: SessionId,
        /// The word.
        word: String,
    },
    /// Turns spell checking on or off in this session (on when opened). Off, the next
    /// delta tells the window to draw nothing. Answered by [`Reply::Done`].
    SetSpelling {
        /// The session.
        session: SessionId,
        /// Whether to check.
        on: bool,
    },
    /// The languages the document uses and which have a dictionary. Answered by
    /// [`Reply::Languages`]. The language of a selection or of a block is set with
    /// [`Call::Run`]: `Restyle` with `StyleChange::Language`, `SetBlockLanguage`.
    Languages {
        /// The session.
        session: SessionId,
    },
    /// The boxes of the misspelt words on the pages `first` to `last`, for the red
    /// wavy lines. Asked by the window a moment after the pages changed, never for each
    /// key. For a presentation the pages are its slides, by rank: answered by
    /// [`Reply::SlideSquiggles`]. For a document, by [`Reply::Squiggles`].
    Squiggles {
        /// The session.
        session: SessionId,
        /// The first page asked for (from 0).
        first: usize,
        /// The last page asked for.
        last: usize,
    },
    /// The folder where the person can put a dictionary. Answered by [`Reply::Path`], or
    /// [`Reply::Failed`] when the settings folder is not known.
    DictionaryFolder {
        /// The session.
        session: SessionId,
    },
    // The calls of scripts (see `scripting.rs` and `docs/dev/python.md`).
    /// The first call of a script: who it is and which protocol it speaks. Answered by
    /// [`Reply::Hello`], or [`Reply::Failed`] when the protocols differ.
    Hello {
        /// The version of the protocol the client speaks (`PROTOCOL` in `scripting.rs`).
        protocol: u32,
        /// The name and version of the client, for the sentence of a refusal.
        client: String,
    },
    /// Several calls in one round trip, made in order. Answered by [`Reply::Batch`]: the
    /// answer of each, and no more after the first [`Reply::Failed`]. A [`Call::Run`] in a
    /// batch is done on the spot, so that a command that does not apply is a failure.
    Batch {
        /// The calls.
        calls: Vec<Call>,
    },
    /// Begin a step of undo: the commands run until [`Call::EndStep`] are undone together.
    /// One step is open at a time. Answered by [`Reply::Done`].
    BeginStep {
        /// The session of the document.
        session: SessionId,
        /// The name the Edit menu gives the step.
        name: String,
    },
    /// End the step: keep it as one step of undo (`keep`), or undo all that was done in it
    /// and forget it. Answered by [`Reply::Done`].
    EndStep {
        /// The session of the document.
        session: SessionId,
        /// Whether to keep what was done.
        keep: bool,
    },
    /// All the blocks of the document. Answered by [`Reply::Blocks`].
    Blocks {
        /// The session of the document.
        session: SessionId,
    },
    /// What is selected in the document, a caret or some words. Answered by
    /// [`Reply::Selection`].
    Selection {
        /// The session of the document.
        session: SessionId,
    },
    /// Wait until the pages are typeset as the document is now. Answered by
    /// [`Reply::Settled`] (for a document or a presentation).
    Settle {
        /// The session.
        session: SessionId,
    },
    /// Read Markdown as blocks, as `document.md` is read, and put them after a block, or at
    /// the start, as one step of undo. Answered by [`Reply::Inserted`].
    InsertMarkdown {
        /// The session of the document.
        session: SessionId,
        /// The block they go after; `None` for the start of the document.
        after: Option<BlockId>,
        /// The Markdown.
        markdown: String,
    },
    /// Put blocks after a block, or at the start, as one step of undo. The blocks are
    /// given whole (what a [`Call::Blocks`] gives), but their `id` is not used: the
    /// document gives new ones. Answered by [`Reply::Inserted`].
    InsertBlocks {
        /// The session of the document.
        session: SessionId,
        /// The block they go after; `None` for the start of the document.
        after: Option<BlockId>,
        /// The blocks.
        blocks: Vec<Block>,
    },
    /// A page of the document as a PNG picture, from the pages as last typeset (settle
    /// first). Answered by [`Reply::Png`].
    PagePng {
        /// The session of the document.
        session: SessionId,
        /// The page, from 0.
        page: usize,
        /// Pixels to the point: 1 is 72 to the inch.
        pixels: f32,
    },
    /// The page of a slide at a click as a PNG picture. Answered by [`Reply::Png`].
    SlidesPng {
        /// The session of the presentation.
        session: SessionId,
        /// The slide.
        slide: SlideId,
        /// The click: 0 is the slide as it first appears.
        click: u32,
        /// Pixels to the point: 1 is 72 to the inch.
        pixels: f32,
    },
    /// Write a picture into the document's `figures/` under exactly this name, replacing
    /// the one of that name, and typeset again. Where [`Call::AddPictureData`] never
    /// replaces a picture, this does: a script that draws a figure again each time it runs
    /// keeps one file. Answered by [`Reply::Path`], the path to name in a figure.
    PutPicture {
        /// The session of the document.
        session: SessionId,
        /// The name of the picture, such as `decay.svg`: its ending says its kind.
        name: String,
        /// Its bytes, in base64 (JSON has no bytes).
        data: String,
    },
    /// The sizes of the page and the text, for a figure that fits. Answered by
    /// [`Reply::Measures`].
    Measures {
        /// The session of the document.
        session: SessionId,
    },
    /// What is selected in a presentation. Answered by [`Reply::SlidesSelection`].
    SlidesSelection {
        /// The session of the presentation.
        session: SessionId,
    },
    // Macros (see `macros/` and `docs/dev/python.md`).
    /// The macros of a document or presentation: its own and the person's. Answered by
    /// [`Reply::MacroList`].
    MacroList {
        /// The session.
        session: SessionId,
    },
    /// Which Python would run a macro, and whether it can. Answered by
    /// [`Reply::MacroInterpreter`]. It starts Python, so it takes a moment: asked when the
    /// person opens the macros panel or runs a macro, not for every redraw.
    MacroInterpreter {
        /// The session.
        session: SessionId,
    },
    /// Sets the Python macros run on (a path), or `None` to let decker look for one. A setting
    /// of the person, kept in decker's settings file. Answered by [`Reply::Done`].
    SetMacroInterpreter {
        /// The program.
        path: Option<String>,
    },
    /// Runs a macro on a session. Answered at once by [`Reply::Done`] (what it does arrives as
    /// pushes of [`decker_session::MacroEvent`]), by [`Reply::MacroNeedsConsent`] the first
    /// time a macro that came with the document is run, or by [`Reply::Failed`] with why not.
    RunMacro {
        /// The session.
        session: SessionId,
        /// The path of the macro's file, as [`Call::MacroList`] gave it.
        path: String,
        /// That the person agreed to run the macros that come with this document: it is kept.
        consent: bool,
    },
    /// Stops the macro that runs on a session: the document is put back as it was. Answered by
    /// [`Reply::Done`]; the end comes as a push.
    StopMacro {
        /// The session.
        session: SessionId,
    },
    /// Writes a new macro (a commented starter, or a copy of an example) and answers with
    /// its path in [`Reply::Path`].
    NewMacro {
        /// The session.
        session: SessionId,
        /// Its name: it is the first line of the script and makes the name of the file.
        name: String,
        /// Where to keep it.
        scope: MacroScope,
        /// The example to start from (`MacroExample::id`), or `None` for the starter.
        from: Option<String>,
    },
    /// Makes the macros folder of a scope if needed and shows it in the file manager. Answered
    /// by [`Reply::Path`], the folder.
    OpenMacroFolder {
        /// The session.
        session: SessionId,
        /// Whose folder.
        scope: MacroScope,
    },
    // Assistants that work on what is open (see `assistants.rs`).
    /// Answers what an assistant asked the person ([`decker_session::AssistantQuestion`]).
    AnswerAssistant {
        /// The assistant.
        id: String,
        /// The number of the question.
        question: u32,
        /// What the person said.
        said: PersonSaid,
    },
    /// Stops an assistant, or lets it back in.
    StopAssistant {
        /// The assistant.
        id: String,
        /// Whether to stop it.
        stop: bool,
    },
    /// A slide as it would be with the changes proposed ([`decker_slides::Review`]). Answered
    /// by [`Reply::SlidesPage`].
    SlidesProposed {
        /// The session of the presentation.
        session: SessionId,
        /// The slide.
        slide: SlideId,
    },
    // decker Talk (see `talk.rs`): what the audience sees, the ink over it, and PDFs.
    /// The presenter's window shows the audience something else: another moment, a black or
    /// white screen, the pointer. The host keeps it and pushes it to every window as
    /// [`Event::Presenting`]. Answered by [`Reply::Done`].
    TalkShow {
        /// The session: a presentation or a PDF.
        session: SessionId,
        /// What the audience is to see now.
        presenting: Presenting,
    },
    /// The presenter drew, took back or rubbed out ink over a slide or page. The host keeps
    /// it and pushes it to every window as [`Event::Ink`]. Answered by [`Reply::Done`].
    TalkInk {
        /// The session: a presentation or a PDF.
        session: SessionId,
        /// The change.
        change: InkChange,
    },
    /// The pages (sizes, links) and the speaker's notes of a PDF opened to be presented.
    /// Answered by [`Reply::PdfTalk`].
    PdfTalk {
        /// The session of the PDF.
        session: SessionId,
    },
    /// A page of a PDF, drawn whole or one half. Answered by [`Reply::PdfPage`].
    PdfPage {
        /// The session of the PDF.
        session: SessionId,
        /// The page's rank, from 0.
        page: u32,
        /// Which part of it.
        part: PagePart,
    },
    /// Writes the speaker's note of a page of a PDF into the file of notes beside it
    /// (`talk.notes.md`); an empty text takes the note away. Answered by [`Reply::Done`].
    PdfSetNote {
        /// The session of the PDF.
        session: SessionId,
        /// The page's rank, from 0.
        page: u32,
        /// The note, as Markdown.
        text: String,
    },
}

/// What kind of file a session holds: what [`Reply::Opened`] says, so that a window
/// knows which calls to make.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum OpenedKind {
    /// A decker document: edited in its pages or as source.
    Document,
    /// A Typst project: edited as source only.
    Project,
    /// A presentation: edited with the calls that start with `Slides`.
    Presentation,
    /// A PDF made elsewhere, opened by decker Talk to present it (the calls that start
    /// with `Pdf`).
    Pdf,
}

/// A format a document can be written in, besides PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum ExportFormat {
    /// A Typst project: a folder with the source, decker's template and the files
    /// the document reads, that Typst alone can typeset.
    TypstProject,
    /// LaTeX: a folder with `main.tex`, the notations as commands, the bibliography
    /// and the pictures.
    Latex,
    /// pandoc Markdown: a folder with `main.md`, the bibliography and the pictures,
    /// for pandoc to turn into what it writes (Word, HTML, EPUB…).
    Pandoc,
    /// A Word file (`.docx`), with the tracked changes and the comments as Word's own.
    Word,
    /// A PowerPoint file (`.pptx`), with the builds and the transitions as
    /// PowerPoint's own. For presentations only.
    PowerPoint,
    /// A folder with a drawing of each slide of the handout. For presentations only.
    Svg,
    /// A folder with a picture in pixels of each slide of the handout. For presentations
    /// only.
    Png,
}

/// One heading of an outline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct OutlineEntry {
    /// The block of the heading.
    pub block: BlockId,
    /// Its level: 1 for a section.
    pub level: u8,
    /// Its title, as plain words.
    pub title: String,
}

/// The answer to a [`Call`].
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Reply {
    /// Done. What it changed, if anything, comes as pushes.
    Done,
    /// The call could not be done, with why as a sentence for the person.
    Failed(String),
    /// A document was opened.
    Opened {
        /// The session to name in the calls that follow.
        session: SessionId,
        /// Whether the last run left unsaved work: the person is asked whether to
        /// take it, and [`Call::Recover`] says which.
        recovery: bool,
        /// Whether what was opened is a Typst project: it is edited as source only,
        /// and few calls mean something for it (see `project.rs`). The same as `kind`
        /// being [`OpenedKind::Project`], kept for the windows that read it.
        source_only: bool,
        /// What was opened.
        kind: OpenedKind,
        /// The folder the files are in: the folder opened, or, for a `.dkw` or `.dks`
        /// file, its working folder. Pictures and videos are read from it.
        folder: String,
    },
    /// What is selected and what can be undone.
    Now(Box<Now>),
    /// The headings of the document, in order.
    Outline(Vec<OutlineEntry>),
    /// A block; `None` when the document has no such block (any more).
    Block(Option<Box<Block>>),
    /// The title block and the layout.
    Whole {
        /// The title block.
        meta: Box<Metadata>,
        /// The layout.
        layout: Box<Layout>,
    },
    /// What can complete the name being typed.
    Offers(Vec<Offer>),
    /// The entries asked about that have a summary.
    Summaries(Vec<EntrySummary>),
    /// The document as source.
    Source(String),
    /// The places where the words looked for are, in the order of the document.
    Found(Vec<Span>),
    /// The places where the words looked for are, in the reading order of the presentation.
    FoundInSlides(Vec<SlideSpan>),
    /// The selection as source; `None` when nothing is selected.
    Copied(Option<String>),
    /// The selection as source and as HTML; `None` when nothing is selected.
    CopiedRich(Option<RichCopy>),
    /// A formula of LaTeX in Typst's math.
    Formula(LatexFormula),
    /// The tracked changes and the comments. Boxed because it is large.
    Review(Box<Review>),
    /// The layouts a document can start from, the usual one first.
    Bases(Vec<Layout>),
    /// The names of fonts, in alphabetical order.
    Fonts(Vec<String>),
    /// The path of a file, relative to the document's folder.
    Path(String),
    /// The versions of the document. Boxed because it is large.
    Versions(Box<VersionList>),
    /// The shared place asks who is there: the window asks the person for a user name
    /// and an access token, and makes the call again with them.
    NeedsKey,
    /// What receiving brought.
    Received(Received),
    /// The document was written in another format: what could not be written as the
    /// document has it, and what was done instead. Empty when all of it was.
    Exported(Vec<Diagnostic>),
    /// A file of another format was read as a new document: what was not understood,
    /// and what was done instead. Empty when all of it was.
    Imported(Vec<Diagnostic>),
    /// A Word file was merged into the document.
    Merged {
        /// Who saved the file last: their name signs the changes.
        from: String,
        /// How many places both sides had changed: their wording shows there as a
        /// change, and rejecting it keeps ours.
        conflicts: usize,
        /// What was not understood in the file, and what was done instead.
        remarks: Vec<Diagnostic>,
    },
    /// A presentation, whole. Boxed because it is large.
    SlidesModel(Box<Presentation>),
    /// What is selected in a presentation, copied.
    SlidesCopied {
        /// The copy: the window keeps it on the clipboard as its JSON, and sends it
        /// back to paste ([`decker_slides::edit::Command::Paste`]).
        clipboard: Clipboard,
        /// The same as plain text, for other programs.
        plain: String,
    },
    /// The page of a slide at a click; `None` when there is no such slide. Boxed
    /// because a page is large.
    SlidesPage(Option<Box<SlidePage>>),
    /// The layers of the slide asked for ([`Call::SlidesLayers`]); `None` when it has no
    /// builds (its page is shown), or when the presentation has no such slide.
    SlidesLayers(Option<Box<SlideLayers>>),
    /// The slides of another presentation, to choose from. Boxed because it is large.
    SlidesOverview(Box<SlidesOverview>),
    /// What changed between two versions of a presentation. Boxed because it is large.
    SlidesCompared(Box<SlidesCompared>),
    /// The natural size of a picture, in points; `None` for a file that is no picture.
    PictureSize(Option<decker_slides::Size>),
    /// Slides or layouts were brought: what the person should know of it.
    SlidesBrought(Carried),
    /// A window is attached to a session: what it holds.
    Followed(Followed),
    /// The works of the bibliography. Boxed because it is large.
    Works(Box<Works>),
    /// What a change of the works did.
    WorksChanged(Box<WorkChanged>),
    /// The master library, as summaries. Boxed because it is large.
    Library(Box<LibraryView>),
    /// What a change of a master file did.
    LibraryChanged(Box<LibraryChanged>),
    /// The master notations file, as summaries. Boxed because it is large.
    NotationLibrary(Box<NotationLibraryView>),
    /// The notations of the document. Boxed because it is large.
    Notations(Box<Notations>),
    /// What a change of the notations did.
    NotationsChanged(Box<NotationsChanged>),
    /// Symbols drawn, each as an SVG picture; `None` for one that cannot be.
    Drawn(Vec<Option<String>>),
    /// The definitions of a preamble, each with what accepting it would do.
    PreambleRead(Vec<MacroReview>),
    /// The word at a place and its suggestions; `None` when there is no word there.
    Suggestions(Option<Suggestion>),
    /// The next misspelt word of a document; `None` when nothing is misspelt.
    NextMisspelt(Option<FoundMisspelt>),
    /// The languages of the document and which have a dictionary.
    Languages(Vec<LanguageUse>),
    /// The misspelt words with their boxes on the pages asked for.
    Squiggles(Vec<Squiggle>),
    /// The misspelt words of the slides asked for (ranks `first` to `last`), with their boxes
    /// on the slide.
    SlideSquiggles(Vec<SlideSquiggle>),
    // The replies of scripts (see `scripting.rs`).
    /// The host's side of the handshake.
    Hello {
        /// The protocol the host speaks.
        protocol: u32,
        /// The version of the program.
        decker: String,
        /// The fingerprint of the schema the Python types were generated from.
        schema: String,
        /// What the host can do, by name.
        capabilities: Vec<String>,
    },
    /// The answers of a batch, in the order of its calls; the last is a failure when the
    /// batch stopped.
    Batch(Vec<Reply>),
    /// All the blocks of the document, at a revision. A script keeps them until the
    /// revision changes.
    Blocks {
        /// The revision of the document they are of.
        revision: u64,
        /// The blocks, in order.
        blocks: Vec<Block>,
    },
    /// What is selected.
    Selection(Selection),
    /// The pages are typeset: how it came out.
    Settled(Settled),
    /// The blocks that Markdown made, in order.
    Inserted(Vec<BlockId>),
    /// A picture, as PNG bytes in base64 (JSON has no bytes).
    Png(String),
    /// The sizes of the page and the text.
    Measures(Measures),
    /// What is selected in a presentation.
    SlidesSelection(SlideSelection),
    // The replies of macros (see `macros/`).
    /// The macros of a document, and what the window needs to show them.
    MacroList(Box<MacroList>),
    /// Which Python runs macros.
    MacroInterpreter(Interpreter),
    /// The macro came with the document and the person has not agreed yet to run those: the
    /// window shows its text and asks, then makes the call again with `consent`.
    MacroNeedsConsent(MacroConsent),
    /// What a window asked for a diagnosis. Boxed because the state is large.
    Diagnosis(Box<DiagnosisReply>),
    /// What the window of a library is answered.
    Manager(Box<ManagerReply>),

    // The replies of decker Talk (see `talk.rs`).
    /// The pages and notes of a PDF opened to be presented. Boxed because it is large.
    PdfTalk(Box<PdfTalk>),
    /// A page of a PDF; `None` when there is no such page. Boxed because a page is large.
    PdfPage(Option<Box<PageView>>),
}

/// What a session tells its window without being asked.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Push {
    /// The session.
    pub session: SessionId,
    /// What it has to say.
    pub event: Event,
}

/// What is selected in an open document or presentation at a moment, and what can be done
/// next: the answer to [`Call::Now`]. The pages may not show it yet.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Now {
    /// The selection of a document; `None` for a presentation.
    pub shown: Option<Shown>,
    /// The selection of a presentation; `None` for a document.
    pub slides: Option<SlideShown>,
    /// Whether there are changes that are not saved.
    pub modified: bool,
    /// The name of the command that can be undone, if any.
    pub undo: Option<String>,
    /// The name of the command that can be redone, if any.
    pub redo: Option<String>,
}
