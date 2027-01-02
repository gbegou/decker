//! What a window asks: [`Call`].
//!
//! It is long because it is a list, not because it is difficult: look for the call you need.
//! The calls are grouped by subject, with a comment at the head of each group that names the
//! file that answers them. The groups are not enums of their own in other files: each call would then
//! be one inside another in the messages, for the windows and for the Python package alike.

use super::{DrawingsAsked, ExportFormat, SessionId};
use crate::diagnosis::DiagnosisCall;
use crate::macros::MacroScope;
use crate::manager::ManagerCall;
use crate::spelling::SpellPlace;
use decker_doc::edit::{Command, Query};
use decker_doc::{Block, BlockId, Position};
use decker_history::{Access, Signer, VersionId};
use decker_session::{
    BibChange, BibEntryEdit, FieldsOf, InkChange, Input, Keep, LibraryChange, LibraryKind, MacroAnswer, MacroForm,
    NotationChange, NotationLibraryChange, PdfChoices, PersonSaid, Presenting, SlideInput, SlidesPages, SourceForm,
    Spelled, ValueChange, WindowRequest,
};
use decker_slides::edit::{Command as SlideCommand, Selection as SlideSelection};
use decker_slides::{BroughtFormatting, SampleWords, SlideId};
use decker_text::Reference;
use decker_typeset::pdf_pages::PagePart;
use serde::Deserialize;
use ts_rs::TS;
// For the links of the documentation only.
#[cfg(doc)]
use super::Reply;
#[cfg(doc)]
use decker_session::Event;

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
        /// The file or the folder, as the person or the system names it.
        path: String,
        /// The name that signs tracked changes and comments.
        author: String,
    },
    /// Which path opens one chapter of a document alone, with [`Call::Open`]. Answered by
    /// [`Reply::Path`], a whole path, or by a sentence that says which chapters are in files.
    ChapterPath {
        /// The path of the document: a `.dkw` file, or a folder (or the file inside it).
        path: String,
        /// The chapter: its file (`chapters/tank.md`), the name of the file alone (`tank`), or the
        /// label of its heading.
        chapter: String,
    },
    /// Make a new document: a `.dkw` file when the path ends so, otherwise a folder, which
    /// is made if it is not there. Answered by [`Reply::Done`]; the window then opens it
    /// with [`Call::Open`]. Refused when the file or the folder holds a document already.
    Create {
        /// The file or the folder of the new document.
        path: String,
        /// What its title block starts with; it may be empty.
        title: String,
        /// The locale of the person's system (`fr-CA`, `en_US.UTF-8`), which gives the new
        /// document its language and its paper; empty or missing when it is not known.
        #[serde(default)]
        locale: String,
        /// Whether it is an exam: a question to start from, its values, and the copies a teacher prints.
        #[serde(default)]
        exam: bool,
        /// The template to start from (`TemplateEntry::id`), such as `exams/exam`. The word TITLE in its title becomes this
        /// title.
        #[serde(default)]
        template: Option<String>,
    },
    /// The extensions of this computer, for a window with no document yet: decker's and the person's. Answered by
    /// [`Reply::Extensions`].
    Extensions,
    /// Turn an extension on or off, for every program of decker. Answered by [`Reply::Done`].
    SetExtension {
        /// Its id.
        id: String,
        /// Whether it is on.
        on: bool,
    },
    /// The layouts a document can start from (an article, a journal's page). Answered
    /// by [`Reply::Bases`].
    Bases,
    /// The fonts a text and the formulas of a document or a presentation can be set in: decker's, and
    /// those of its `fonts` folder. Answered by [`Reply::Fonts`].
    Fonts {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// The fonts for formulas installed on this computer, which a document can be given with
    /// [`Call::AddComputerFont`]. The first time takes a moment: every font file is looked at. Answered by
    /// [`Reply::ComputerFonts`].
    ComputerFonts,
    /// Copy a font for formulas of this computer into the `fonts` folder of the document, so that it is printed with it
    /// everywhere. The layout stays as it is. Answered by [`Reply::Path`].
    AddComputerFont {
        /// The session of the document.
        session: SessionId,
        /// Its family, one of [`Reply::ComputerFonts`].
        family: String,
    },
    /// Sign the tracked changes and the comments made from now on with another name:
    /// the person changed it in the settings.
    SetAuthor {
        /// The session of the document or presentation.
        session: SessionId,
        /// The name.
        author: String,
    },
    /// Say the messages that are in the pages (the box in the place of what Typst refused) in this language from now on:
    /// it is the one the window shows. It changes nothing that a document prints.
    Speak {
        /// Its tag (`fr`).
        language: String,
    },
    /// Close a session. Unsaved work is kept in a recovery copy.
    Close {
        /// What to close: a document, a presentation, a library, a Typst project or a PDF.
        session: SessionId,
    },
    /// The person pressed a key or used the mouse.
    Input {
        /// The session of the document.
        session: SessionId,
        /// What they did.
        input: Input,
    },
    /// Run an editing command directly: what a panel does.
    Run {
        /// The session of the document.
        session: SessionId,
        /// The command. Boxed because a command is large.
        command: Box<Command>,
        /// Where the caret is, if the panel knows.
        before: Option<Position>,
    },
    /// Save the document.
    Save {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// Read the document again from its file, dropping unsaved changes.
    Reload {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// Read again the chapters in files of their own that someone else changed while they had
    /// unsaved changes here (the names of `Event::FileChanged`), dropping the unsaved changes of
    /// those chapters only.
    ReloadChapters {
        /// The session of the document.
        session: SessionId,
    },
    /// Take the recovery copy as the document (`true`), or drop the copy.
    Recover {
        /// The session of the document or presentation.
        session: SessionId,
        /// Whether the copy is used.
        take: bool,
    },
    /// Send every page again: the window (re)draws from nothing.
    ShowAll {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// The window shows these pages of a document, first and last (from 0): from now on their
    /// pictures alone are pushed, and the size of the other pages. The pictures it lacks come
    /// as an `Event::Pages`. A window that never says so gets every picture. Nothing happens
    /// for a presentation or a Typst project.
    Look {
        /// The session of the document.
        session: SessionId,
        /// The first page shown.
        first: usize,
        /// The last page shown; the same as `first` when there is one.
        last: usize,
        /// How many pixels of the screen a point of them takes: the photos and the plots in the pages
        /// are made for that size, as thin lines are lost in one drawn much smaller than it is. Left
        /// out, they come whole.
        #[serde(default)]
        scale: Option<f64>,
    },
    /// What is selected and what can be undone at this moment, once everything asked before
    /// is done, without waiting for the pages. Answered by [`Reply::Now`]. A window asks it
    /// before a command that depends on the selection, when keys are still on their way: a
    /// comment asked right after Shift+End is on the words Shift+End selected.
    Now {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// Where the document was left the last time it was open on this computer, to offer to go on
    /// from there. Answered by [`Reply::LeftAt`]. Asked again when the person takes the offer: the
    /// blocks have other ids once the document was read again.
    LeftAt {
        /// The session of the document.
        session: SessionId,
    },
    /// The headings of the document, for an outline. Answered by [`Reply::Outline`].
    Outline {
        /// The session of the document.
        session: SessionId,
    },
    /// A block as it is now, for its panel. Answered by [`Reply::Block`].
    Block {
        /// The session of the document.
        session: SessionId,
        /// The block the panel is about.
        block: BlockId,
    },
    /// The labels decker would give to a block that has none, to show in gray in the field.
    /// Answered by [`Reply::LabelHints`].
    LabelHints {
        /// The session of the document.
        session: SessionId,
        /// The block the panel is about.
        block: BlockId,
    },
    /// Where the labels and the index entries are on some pages, to write them in the margin.
    /// Answered by [`Reply::LabelMarks`].
    LabelMarks {
        /// The session of the document.
        session: SessionId,
        /// The first page, from 0.
        first: usize,
        /// The last page.
        last: usize,
    },
    /// Where on some pages is what an edition leaves out, to dim it. Answered by [`Reply::LeftOut`].
    LeftOut {
        /// The session of the document.
        session: SessionId,
        /// The edition.
        edition: String,
        /// The first page, from 0.
        first: usize,
        /// The last page.
        last: usize,
    },
    /// The title block and the layout, for their panels. Answered by
    /// [`Reply::Whole`].
    Whole {
        /// The session of the document.
        session: SessionId,
    },
    /// What can complete a name being typed. Answered by [`Reply::Offers`].
    Complete {
        /// The session of the document or presentation.
        session: SessionId,
        /// What was typed so far.
        typed: String,
        /// Whether the name is typed in a formula (notations are offered) or after
        /// `@` (labels, acronyms, entries).
        formula: bool,
    },
    /// What the person wrote about entries that are cited, in a document or on a slide. Answered
    /// by [`Reply::Summaries`].
    Summaries {
        /// The session of the document or presentation.
        session: SessionId,
        /// The keys of the entries.
        keys: Vec<String>,
    },
    /// The document as source: its Markdown. Answered by [`Reply::Source`].
    Source {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// The document or presentation as source, in one form, with where each block or element is in
    /// it: what the Source panel shows. Answered by [`Reply::SourceView`].
    SourceView {
        /// The session of the document or presentation.
        session: SessionId,
        /// Which source.
        form: SourceForm,
        /// The edition viewed, by its name in the file. The sources of Typst and LaTeX have only what it shows; that
        /// of decker is the file, with everything. Left out: everything.
        #[serde(default)]
        #[ts(optional)]
        edition: Option<String>,
    },
    /// Make the document the one this source describes: what the source editor sends
    /// after the person typed in it.
    SetSource {
        /// The session of the document or presentation.
        session: SessionId,
        /// The whole source.
        text: String,
    },
    /// Every place where some words are in the document or the presentation. Answered by
    /// [`Reply::Found`], or [`Reply::FoundInSlides`].
    Find {
        /// The session of the document or presentation.
        session: SessionId,
        /// What is looked for.
        query: Query,
    },
    /// The boxes of every place [`Call::Find`] gives, on the pages (or the slides) `first` to
    /// `last`: the find bar marks them. Answered by [`Reply::FoundBoxes`], or
    /// [`Reply::FoundOnSlides`].
    FoundBoxes {
        /// The session of the document or presentation.
        session: SessionId,
        /// What is looked for.
        query: Query,
        /// The first page asked for (from 0).
        first: usize,
        /// The last page asked for.
        last: usize,
    },
    /// The selection as source and as HTML, to put on the clipboard of the system (see
    /// `clipboard.rs`). Answered by [`Reply::CopiedRich`].
    CopyRich {
        /// The session of the document.
        session: SessionId,
        /// The edition viewed, by its name in the file: what it dims is left out. Left out: all of it.
        #[serde(default)]
        #[ts(optional)]
        edition: Option<String>,
    },
    /// Paste the HTML another program put on the clipboard, read as blocks (headings,
    /// lists, tables…) in the place of the selection, as one step to undo. Answered by
    /// [`Reply::Done`]; the pages follow as pushes.
    PasteHtml {
        /// The session of the document.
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
        /// The session of the document.
        session: SessionId,
    },
    /// The tracked change after the selection (`forward`) or before it. The session does not
    /// select it: the window does. Answered by [`Reply::NextChange`].
    NextChange {
        /// The session of the document.
        session: SessionId,
        /// The next one (`true`) or the one before.
        forward: bool,
    },
    /// Make a picture part of the document: it is copied into the document's folder
    /// unless it is there already. Answered by [`Reply::Path`], the path to name in a
    /// figure.
    AddPicture {
        /// The session of the document or presentation.
        session: SessionId,
        /// The file the person chose.
        path: String,
    },
    /// What the file of a picture of the document says of whose it is and of what it shows, as cameras
    /// and agencies write it. Answered by [`Reply::PictureSays`].
    PictureSays {
        /// The session of the document or presentation.
        session: SessionId,
        /// The file, as figures and slides name it.
        file: String,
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
    /// Bring the numbers of sections, formulas, figures and tables up to date, in a document where
    /// they wait for that (`Metadata::numbers_on_demand`). Nothing happens in another.
    UpdateNumbers {
        /// The session of the document.
        session: SessionId,
    },
    /// The person's answer when the Typst code of the document takes long (`Event::TakesLong`): go on
    /// waiting for it as long as the document is open, or stop it.
    AnswerLong {
        /// The session.
        session: SessionId,
        /// Whether to go on waiting.
        wait: bool,
    },
    /// Make a picture part of the document or presentation from its bytes: one dropped
    /// in a browser or pasted from the clipboard, which has no file of its own. It is
    /// written into the folder's `figures/`. Answered by [`Reply::Path`].
    AddPictureData {
        /// The session of the document or presentation.
        session: SessionId,
        /// The name of the picture, such as `tank.png`: its ending says its kind.
        name: String,
        /// Its bytes, in base64 (JSON has no bytes).
        data: String,
    },
    /// The versions of the document. Answered by [`Reply::Versions`].
    Versions {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// Save the document, then keep it as it is as a version. Answered by
    /// [`Reply::Versions`], the list with the new version first; refused when nothing
    /// changed since the last version.
    SaveVersion {
        /// The session of the document or presentation.
        session: SessionId,
        /// What the person says about this version.
        note: String,
        /// Who saves it.
        signer: Signer,
    },
    /// Bring a version back as the document. The document as it is now is kept as a
    /// version first, so nothing is lost. Answered by [`Reply::Versions`].
    RestoreVersion {
        /// The session of the document or presentation.
        session: SessionId,
        /// The version to bring back.
        version: VersionId,
        /// Who does it: the two versions this makes are signed.
        signer: Signer,
    },
    /// Show what changed since a version, on pages of their own: the document stays as it is. Answered by
    /// [`Reply::Compared`], whose session is closed when it was looked at.
    CompareVersion {
        /// The session of the document.
        session: SessionId,
        /// The version to compare with.
        version: VersionId,
    },
    /// Say where the document is shared: an address on a git host, or a folder the
    /// co-authors all reach. Answered by [`Reply::Versions`].
    ShareWith {
        /// The session of the document.
        session: SessionId,
        /// The address of a repository, or the path of a folder.
        place: String,
    },
    /// Send the versions of the document to the place it is shared with. The document
    /// is saved, and kept as a version if it changed since the last one. Answered by
    /// [`Reply::Versions`], or [`Reply::NeedsKey`].
    Send {
        /// The session of the document.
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
        /// The session of the document.
        session: SessionId,
        /// What opens the shared place, if it asks.
        key: Access,
        /// Who receives: signs the versions this makes.
        signer: Signer,
    },
    /// The name to propose for a copy of a shared document: that of the document. Answered by
    /// [`Reply::SharedName`], or [`Reply::NeedsKey`].
    SharedName {
        /// The shared place.
        place: String,
        /// What opens the shared place, if it asks.
        key: Access,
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
    /// shows as tracked changes under their name. What the document was before is saved as a version. Answered by
    /// [`Reply::Merged`].
    MergeWord {
        /// The session of the document.
        session: SessionId,
        /// The Word file.
        path: String,
        /// Who merges: signs the version this makes.
        signer: Signer,
    },
    /// Choose between ours and a co-author's, for something both changed outside the text (see
    /// [`decker_doc::Difference`]). One step to undo. Answered by [`Reply::Done`].
    Choose {
        /// The session of the document.
        session: SessionId,
        /// The difference.
        difference: u64,
        /// What to keep.
        keep: Keep,
    },
    /// Write the document in another format. Answered by [`Reply::Exported`]. Each
    /// format says whether it is for documents, for presentations or for both.
    Export {
        /// The session of the document or presentation.
        session: SessionId,
        /// What to write; it says what `path` is.
        format: ExportFormat,
        /// Where to write: a folder for a format made of several files, a file
        /// otherwise.
        path: String,
        /// Whether the drawings in LaTeX's own words are typeset, for an export to LaTeX.
        #[serde(default)]
        #[ts(optional)]
        drawings: Option<DrawingsAsked>,
        /// In the window of a chapter, whether only this chapter is written, with the numbers it has in the
        /// document; otherwise all of it is.
        #[serde(default)]
        #[ts(optional)]
        chapter_only: Option<bool>,
        /// The edition of a document, by its id; the one it uses by itself when it is left out.
        #[serde(default)]
        #[ts(optional)]
        edition: Option<String>,
        /// The file of the folder whose named values are written, `values-B.toml`; that of the edition when
        /// it is left out.
        #[serde(default)]
        #[ts(optional)]
        values: Option<String>,
    },
    /// Ask for an example of the captions and the references of every kind, as the layout prints them. Answered by
    /// [`Reply::KindSamples`].
    KindSamples {
        /// The session.
        session: SessionId,
    },
    /// Ask what a reference at the caret prints in each form it can have. Answered by [`Reply::FormSamples`].
    FormSamples {
        /// The session.
        session: SessionId,
        /// The reference.
        reference: Reference,
    },
    /// Ask for the editions a document or a presentation can be exported in. Answered by [`Reply::Editions`].
    Editions {
        /// The session.
        session: SessionId,
    },
    /// Ask for the words a PDF gives to a formula nobody described, for people who listen to it.
    /// Answered by [`Reply::FormulaSaid`].
    SayFormula {
        /// The session, whose notations and language it has.
        session: SessionId,
        /// The formula, in Typst's math.
        formula: String,
    },
    /// Ask what keeps a document or a presentation from being the PDF chosen, and the metadata
    /// it would have. Nothing is written or typeset. Answered by [`Reply::PdfCheck`].
    PdfCheck {
        /// The session of the document or presentation.
        session: SessionId,
        /// What is chosen.
        #[serde(default)]
        choices: Box<PdfChoices>,
    },
    /// Write the document as PDF at a path.
    ExportPdf {
        /// The session of the document.
        session: SessionId,
        /// Where to write the file.
        path: String,
        /// What is chosen for this file.
        #[serde(default)]
        choices: Box<PdfChoices>,
    },
    /// Save as: keep the document or presentation, as it is now, as a copy: in a file
    /// (`.dkw`, `.dks`) when the path ends so, otherwise in a folder, which must not exist
    /// yet or be empty. The versions go with the copy. This is how a document changes from
    /// a folder to a file and back. Answered by [`Reply::Done`], or, when the session goes on
    /// with the copy, by [`Reply::Path`] with the folder its files are in from now on.
    SaveAs {
        /// The session of the document or presentation.
        session: SessionId,
        /// The file or the folder of the copy.
        path: String,
        /// Whether the session goes on with the copy, with all there is to undo and what is
        /// selected, and leaves the original as it was last saved. Otherwise it goes on with
        /// the original.
        #[serde(default)]
        go_on: bool,
    },
    /// Save over a file that someone else changed since it was opened (the answer to
    /// `Event::FileChanged` (of `decker-session`)): the person chose to
    /// replace their version. Answered by [`Reply::Done`].
    SaveOver {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// Open the address of a link in the browser or the mail program of the computer.
    /// Only web and mail addresses are opened (see `address.rs`). Answered by
    /// [`Reply::Done`].
    OpenAddress {
        /// The address, as the link has it.
        address: String,
    },
    /// Open what was just exported, a file with the person's program for it or a folder, or show it in its
    /// folder. A program is never opened. Answered by [`Reply::Done`].
    OpenExported {
        /// The path of the file or of the folder.
        path: String,
        /// Whether to show it in its folder rather than open it.
        show: bool,
    },
    /// Which of these files are there: the window asks before it writes several under names nobody typed, which no box
    /// of the system asked about. Answered by [`Reply::FilesThere`].
    FilesThere {
        /// The paths.
        paths: Vec<String>,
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
        /// The locale of the person's system, which gives it its language, as in [`Call::Create`].
        #[serde(default)]
        locale: String,
    },
    /// Run an editing command of slides on what is selected in a presentation. The
    /// pages and the selection follow as a push ([`Event::SlideDelta`]).
    SlidesRun {
        /// The session of the presentation.
        session: SessionId,
        /// The command. Boxed because a command is large.
        command: Box<SlideCommand>,
    },
    /// Select something else in a presentation: slides in the sorter, elements on the
    /// canvas, a caret in a text. Answered at once; what to draw of it follows as a
    /// push ([`Event::SlideShown`]).
    SlidesSelect {
        /// The session of the presentation.
        session: SessionId,
        /// What is selected now.
        selection: SlideSelection,
    },
    /// A key or a click in the text of an element of a presentation, as it is: the
    /// session moves the caret, types, deletes. Answered at once; what to draw follows
    /// as a push ([`Event::SlideShown`]), then the pages if the text changed.
    SlidesInput {
        /// The session of the presentation.
        session: SessionId,
        /// What the person did.
        input: SlideInput,
    },
    /// Undo the last command of a presentation.
    SlidesUndo {
        /// The session of the presentation.
        session: SessionId,
    },
    /// Do again the last command undone in a presentation.
    SlidesRedo {
        /// The session of the presentation.
        session: SessionId,
    },
    /// The presentation as it is now, whole: for the inspectors and the sorter, when
    /// it is opened and when a delta says it changed. Answered by
    /// [`Reply::SlidesModel`].
    SlidesModel {
        /// The session of the presentation.
        session: SessionId,
    },
    /// What is selected in a presentation, to put on the clipboard. Answered by
    /// [`Reply::SlidesCopied`]; refused when nothing is selected. To cut, copy, then
    /// run [`decker_slides::edit::Command::Cut`].
    SlidesCopy {
        /// The session of the presentation.
        session: SessionId,
        /// The edition viewed, by its name in the file: the slides it has not are left out. Left out: all of them.
        #[serde(default)]
        #[ts(optional)]
        edition: Option<String>,
    },
    /// The page of a slide at a click, to present it. Answered by
    /// [`Reply::SlidesPage`].
    SlidesPresent {
        /// The session of the presentation.
        session: SessionId,
        /// The slide to show.
        slide: SlideId,
        /// The click: 0 is the slide as it first appears.
        click: u32,
        /// How many pixels wide the slide is shown: the pictures in it are then brought down to
        /// that size. Left out: whole.
        #[serde(default)]
        #[ts(optional)]
        width: Option<u32>,
    },
    /// The page of a slide as the editor shows it, with its pictures brought down to the size
    /// they have in a view: the canvas, or a thumbnail. Answered by [`Reply::SlidesPage`]; `None`
    /// before the slide was first typeset. Or that of the layout or the theme being edited,
    /// answered by [`Reply::LayoutPage`].
    SlidesFitted {
        /// The session of the presentation.
        session: SessionId,
        /// The slide to show; `None` for the layout or the theme being edited.
        slide: Option<SlideId>,
        /// How many pixels wide it is shown.
        width: u32,
    },
    /// Present an edition from now on, in every window of the presentation: [`Call::SlidesPresent`] and
    /// [`Call::SlidesLayers`] give its pages, with its numbers. Answered by [`Reply::Done`].
    SlidesPresentEdition {
        /// The session of the presentation.
        session: SessionId,
        /// The id of the edition; `None` for the talk.
        edition: Option<String>,
    },
    /// The layers of a slide with builds, to play its clicks. Answered by
    /// [`Reply::SlidesLayers`].
    SlidesLayers {
        /// The session of the presentation.
        session: SessionId,
        /// The slide to play.
        slide: SlideId,
        /// How many pixels wide the slide is shown: the pictures in it are then brought down to
        /// that size. Left out: whole.
        #[serde(default)]
        #[ts(optional)]
        width: Option<u32>,
    },
    // ---- Slides and layouts from another presentation (see `reuse.rs`). `path` is a
    // presentation (a `.dks` file, a folder), a file of layouts (`.dkl`) or a PowerPoint file;
    // it is only read, and may be open elsewhere.
    /// The slides of another presentation, to choose from. Answered by
    /// [`Reply::SlidesOverview`].
    SlidesOverview {
        /// The other presentation.
        path: String,
        /// How many pixels wide each is shown: the pictures in it are then brought down to that
        /// size. Left out: whole.
        #[serde(default)]
        #[ts(optional)]
        width: Option<u32>,
    },
    /// The slides that changed from a version of the presentation to another, or since a version:
    /// each with its page before and after. Answered by [`Reply::SlidesCompared`].
    CompareSlides {
        /// The session of the presentation.
        session: SessionId,
        /// The version compared.
        version: VersionId,
        /// The later one; `None` for the presentation as it is now.
        later: Option<VersionId>,
        /// How many pixels wide each is shown: the pictures in it are then brought down to that
        /// size. Left out: whole.
        #[serde(default)]
        #[ts(optional)]
        width: Option<u32>,
    },
    /// Bring slides of another presentation after those selected, with their pictures,
    /// notations and entries. Answered by [`Reply::SlidesBrought`].
    SlidesBring {
        /// The session of the presentation.
        session: SessionId,
        /// The other presentation.
        path: String,
        /// The slides to bring, by rank from 0 in the other presentation.
        slides: Vec<usize>,
        /// Whether they take the formatting of this presentation or keep theirs.
        formatting: BroughtFormatting,
    },
    /// The pictures of the layouts and themes of a presentation, to choose one: each a slide that
    /// uses it, with these words in its places. Answered by [`Reply::LayoutPictures`].
    LayoutPictures {
        /// The session of the presentation.
        session: SessionId,
        /// What the places say.
        words: SampleWords,
        /// How many pixels wide each is shown: the pictures in it are then brought down to that
        /// size. Left out: whole.
        #[serde(default)]
        #[ts(optional)]
        width: Option<u32>,
    },
    /// The natural size of a picture of a presentation, by its path in the folder: what a crop
    /// is measured in. Answered by [`Reply::PictureSize`].
    SlidesPictureSize {
        /// The session of the presentation.
        session: SessionId,
        /// The picture, as the presentation names it.
        source: String,
    },
    /// The questions of another document, a `.dkw` file or a folder, to pick some for an exam. It is only read.
    /// Answered by [`Reply::Questions`].
    Questions {
        /// The other document.
        path: String,
    },
    /// Copy questions of another document into this one, with their solutions, pictures and values: one step of undo.
    /// Answered by [`Reply::QuestionsBrought`].
    BringQuestions {
        /// The session of the document.
        session: SessionId,
        /// The other document.
        path: String,
        /// The questions to copy, by rank from 0 in the other document, in the order they are to have.
        questions: Vec<usize>,
        /// The block they come after; `None` for the question the selection is in, or the end.
        #[serde(default)]
        after: Option<BlockId>,
    },
    /// Copy the whole text of another document into this one, with what it uses: one step of undo. Its title and its
    /// layout do not come. Answered by [`Reply::QuestionsBrought`].
    BringDocument {
        /// The session of the document.
        session: SessionId,
        /// The other document.
        path: String,
        /// The block it comes after; `None` for the start.
        after: Option<BlockId>,
        /// The tags of the editions that show it; empty for all of them.
        #[serde(default)]
        only: Vec<String>,
    },
    /// The questions of a document that is open, with their numbers and what each edition prints of them. Answered by
    /// [`Reply::PaperQuestions`].
    PaperQuestions {
        /// The session of the document.
        session: SessionId,
    },
    /// Give a presentation the layouts and themes of another. Answered by
    /// [`Reply::SlidesBrought`].
    LayoutsApply {
        /// The session of the presentation.
        session: SessionId,
        /// The other presentation, or the file of layouts.
        path: String,
    },
    /// Write the layouts and themes of a presentation as a file of layouts. Answered by
    /// [`Reply::Done`].
    LayoutsSave {
        /// The session of the presentation.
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
        /// The locale whose language it is in; empty for the language of `layouts`.
        #[serde(default)]
        locale: String,
    },
    /// Write a PDF of a presentation at a path. The edition is among the choices. Answered by
    /// [`Reply::Exported`], which says which slides the edition leaves out.
    SlidesExportPdf {
        /// The session of the presentation.
        session: SessionId,
        /// Where to write the file.
        path: String,
        /// What a page is.
        #[serde(default)]
        pages: SlidesPages,
        /// What is chosen for this file.
        #[serde(default)]
        choices: Box<PdfChoices>,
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
        /// The session of the document or presentation.
        session: SessionId,
        /// What is asked.
        request: WindowRequest,
    },
    // The bibliography manager (see `bibliography.rs`).
    /// The entries of the document's bibliography files, with where each is cited and what
    /// it lacks. Answered by [`Reply::BibEntries`].
    BibEntries {
        /// The session of the document.
        session: SessionId,
    },
    /// Adds, changes, deletes, duplicates, renames or imports entries. One step of undo.
    /// Answered by [`Reply::BibEntriesChanged`]; the pages follow as pushes.
    ChangeBibEntries {
        /// The session of the document or presentation.
        session: SessionId,
        /// The bibliography file; `None` for the file the entry is in, or the first, or a
        /// new `references.bib` for a document that names none.
        file: Option<String>,
        /// What to do. Boxed because it is large.
        change: Box<BibChange>,
    },
    /// The key an entry being written would get by the person's pattern, free in the document or the
    /// library. Answered by [`Reply::KeyMade`]; nothing is written.
    MakeKey {
        /// The document or the library.
        session: SessionId,
        /// The entry as it is in the form.
        entry: Box<BibEntryEdit>,
        /// The key it has in the file; `None` for a new one.
        old: Option<String>,
    },
    /// The person's library, for the panel: summaries of its entries. `reload` reads
    /// the file again. Answered by [`Reply::Library`].
    Library {
        /// The session of the document.
        session: SessionId,
        /// Whether to read the file again rather than use what was read.
        reload: bool,
    },
    /// Chooses a library file (the `.bib` library or the notations file) or clears the
    /// setting that names it, and reads it. Answered by [`Reply::LibraryChanged`], or
    /// [`Reply::Failed`].
    ChooseLibrary {
        /// The session of the document.
        session: SessionId,
        /// Which library file.
        kind: LibraryKind,
        /// The path of the file; `None` clears the setting.
        path: Option<String>,
    },
    /// The person's notation library, for the panel: summaries of its entries.
    /// `reload` reads the file again. Answered by [`Reply::NotationLibrary`].
    NotationLibrary {
        /// The session of the document.
        session: SessionId,
        /// Whether to read the file again rather than use what was read.
        reload: bool,
    },
    /// Changes the notation library (sends entries of the document to it). Not a step
    /// of undo. Answered by [`Reply::LibraryChanged`], or [`Reply::Failed`].
    ChangeNotationLibrary {
        /// The session of the document.
        session: SessionId,
        /// What to do.
        change: Box<NotationLibraryChange>,
    },
    /// Changes the library of entries: its keywords, and the entries sent to it. Not a step
    /// of undo. Answered by [`Reply::LibraryChanged`], or [`Reply::Failed`].
    ChangeLibrary {
        /// The session of the document.
        session: SessionId,
        /// What to do.
        change: Box<LibraryChange>,
    },
    // The notation manager (see `notations.rs`).
    /// The named values of the document (`values.toml`). Answered by [`Reply::Values`].
    Values {
        /// The session of the document.
        session: SessionId,
        /// The file of values, `values-B.toml`; `None` for `values.toml`.
        #[serde(default)]
        file: Option<String>,
    },
    /// Changes the named values: one step of undo. Answered by [`Reply::Done`]; the pages follow as pushes.
    ChangeValues {
        /// The session of the document.
        session: SessionId,
        /// The file of values, `values-B.toml`; `None` for `values.toml`.
        #[serde(default)]
        file: Option<String>,
        /// The change.
        change: Box<ValueChange>,
    },
    /// The notations and acronyms of the document, with where each is used. Answered by
    /// [`Reply::Notations`].
    Notations {
        /// The session of the document.
        session: SessionId,
    },
    /// Adds, changes, deletes, duplicates, moves, groups or imports notations and
    /// acronyms; a new name renames, and the formulas and text follow. One step of undo.
    /// Answered by [`Reply::NotationsChanged`]; the pages follow as pushes.
    ChangeNotations {
        /// The session of the document.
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
        /// The session of the document.
        session: SessionId,
        /// The text of the preamble.
        text: String,
    },
    // Spell checking (see `spelling.rs`). What is misspelled comes in the delta; these are
    // the questions and the actions.
    /// The word at a place, with up to six suggestions. Answered by
    /// [`Reply::Suggestions`].
    Suggest {
        /// The session of the document or presentation.
        session: SessionId,
        /// Where: a place in or next to the word.
        at: SpellPlace,
    },
    /// The misspelled word after the selection of a document (`forward`, F7) or before it
    /// (Shift+F7), going round at the ends. Answered by [`Reply::NextMisspelt`]; the window
    /// then selects it.
    NextMisspelt {
        /// The session of the document.
        session: SessionId,
        /// After the selection (true) or before it.
        forward: bool,
    },
    /// Replaces the word at a place by another: one edit, undone by Undo. Answered by
    /// [`Reply::Done`]; the pages follow as pushes.
    ReplaceWord {
        /// The session of the document or presentation.
        session: SessionId,
        /// Where: a place in or next to the word.
        at: SpellPlace,
        /// The new word.
        with: String,
    },
    /// Accepts a word until the document is closed. Answered by [`Reply::Done`]; the
    /// next delta no longer lists it.
    IgnoreWordOnce {
        /// The session of the document or presentation.
        session: SessionId,
        /// The word as it is written, without what surrounds it.
        word: String,
    },
    /// Accepts a word in this document for good: it is added to `spelling.txt` in the
    /// document's folder. Answered by [`Reply::Done`].
    IgnoreWordInDocument {
        /// The session of the document or presentation.
        session: SessionId,
        /// The word as it is written, without what surrounds it.
        word: String,
    },
    /// Accepts a word in every document: it is added to `words.txt` in the person's
    /// settings folder. Answered by [`Reply::Done`].
    AddWordToDictionary {
        /// The session of the document or presentation.
        session: SessionId,
        /// The word as it is written, without what surrounds it.
        word: String,
    },
    /// Turns spell checking on or off in this session (on when opened). Off, the next
    /// delta tells the window to draw nothing. Answered by [`Reply::Done`].
    SetSpelling {
        /// The session of the document or presentation.
        session: SessionId,
        /// Whether to check.
        on: bool,
    },
    /// The languages the document uses and which have a dictionary. Answered by
    /// [`Reply::Languages`]. The language of a selection or of a block is set with
    /// [`Call::Run`]: `Restyle` with `StyleChange::Language`, `SetBlockLanguage`.
    Languages {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// The boxes of the misspelled words on the pages `first` to `last`, for the red
    /// wavy lines. Asked by the window a moment after the pages changed, never for each
    /// key. For a presentation the pages are its slides, by rank: answered by
    /// [`Reply::SlideSquiggles`]. For a document, by [`Reply::Squiggles`].
    Squiggles {
        /// The session of the document or presentation.
        session: SessionId,
        /// The first page asked for (from 0).
        first: usize,
        /// The last page asked for.
        last: usize,
    },
    /// The folder where the person can put a dictionary. Answered by [`Reply::Path`], or
    /// [`Reply::Failed`] when the settings folder is not known.
    DictionaryFolder {
        /// The session of the document or presentation.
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
    /// The JSON schema of the messages this program was built with: a client built with another one compares
    /// them. Answered by [`Reply::Schema`].
    Schema,
    /// Several calls in one round trip, made in order. Answered by [`Reply::Batch`]: the
    /// answer of each, and no more after the first [`Reply::Failed`]. A [`Call::Run`] in a
    /// batch is done on the spot, so that a command that does not apply is a failure.
    Batch {
        /// What to do, the first to be done first.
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
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// Look at the files now, and read again what someone else wrote when no unsaved work is lost by
    /// it: a script or an assistant asks before it reads. By itself decker looks only when nothing was
    /// asked for half a second. What was read again is told by events, before the answer. Answered by
    /// [`Reply::Done`]. Nothing is looked at while a step is open.
    LookOutside {
        /// The session of the document or the presentation.
        session: SessionId,
    },
    /// A field of the window (the speaker notes, the source) holds something typed that it sends after a
    /// pause (`true`), or has sent it (`false`). Meanwhile the files are not read again: what is held would
    /// be put in another text than the one it was typed in. Answered by [`Reply::Done`].
    FieldHolds {
        /// The session of the document or the presentation.
        session: SessionId,
        /// Whether it holds something.
        holds: bool,
    },
    /// Read Markdown as blocks, as `document.md` is read, and put them after a block, or at
    /// the start, as one step of undo. Answered by [`Reply::Inserted`].
    InsertMarkdown {
        /// The session of the document.
        session: SessionId,
        /// The block they go after; `None` for the start of the document.
        after: Option<BlockId>,
        /// The text to read as blocks, in the format of `document.md`.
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
        /// What to insert, in the order of the document.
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
        /// The slide to draw.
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
    /// A slide or an element as the fields `presentation.toml` would hold. Answered by
    /// [`Reply::SlideFields`].
    SlideFields {
        /// The session of the presentation.
        session: SessionId,
        /// Which one.
        of: FieldsOf,
    },
    /// Change some of these fields, as one step of undo. Answered by [`Reply::Done`], or
    /// [`Reply::Failed`] with what a field lacks.
    ChangeSlideFields {
        /// The session of the presentation.
        session: SessionId,
        /// Of which slide or element.
        of: FieldsOf,
        /// The fields that change, by name; `null` for the usual value.
        #[ts(type = "Record<string, unknown>")]
        set: serde_json::Map<String, serde_json::Value>,
    },
    // Macros (see `macros/` and `docs/dev/python.md`).
    /// The macros of a document or presentation: its own and the person's. Answered by
    /// [`Reply::MacroList`].
    MacroList {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// Which Python would run a macro, and whether it can. Answered by
    /// [`Reply::MacroInterpreter`]. It starts Python, so it takes a moment: asked when the
    /// person opens the macros panel or runs a macro, not for every redraw.
    MacroInterpreter {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// Every Python of this computer, to choose the one macros run on. It looks in many folders and may start some
    /// Pythons: asked when the list opens. Answered by [`Reply::MacroPythons`].
    MacroPythons {
        /// The session of the document or presentation, which may have an environment beside it.
        session: SessionId,
    },
    /// Fetches decker's own Python, or a newer one in place of the one that is there, and unpacks it in the folder of
    /// settings. Only for a click of the person: it goes to the network, unless the installer brought the file. The
    /// window is told how far it is ([`decker_session::MacroEvent::GettingPython`]). Answered by [`Reply::Path`], its
    /// program, once it is there and works.
    GetPython {
        /// The session of the window that is told.
        session: SessionId,
    },
    /// Gives up fetching decker's own Python: the call that fetches it is then answered by [`Reply::Failed`]. Answered by
    /// [`Reply::Done`].
    StopPython,
    /// Removes decker's own Python. What was chosen to run on it goes back to being automatic. Answered by
    /// [`Reply::Done`].
    RemovePython,
    /// Sets the Python macros run on (a program, or the folder of an environment), or `None` to let decker take the
    /// first it finds. It is tried first: [`Reply::Failed`] says why macros cannot run on it. A setting of the person,
    /// kept in decker's settings file and never in the document. Answered by [`Reply::Done`].
    SetMacroInterpreter {
        /// The program, or a folder.
        path: Option<String>,
        /// The session of the document it is chosen in.
        #[serde(default)]
        #[ts(optional)]
        session: Option<SessionId>,
        /// Whether it is for the document of `session` alone.
        #[serde(default)]
        #[ts(as = "Option<bool>", optional)]
        for_document: bool,
    },
    /// Runs a macro on a session. Answered at once by [`Reply::Done`] (what it does arrives as
    /// pushes of [`decker_session::MacroEvent`]), by [`Reply::MacroNeedsConsent`] the first
    /// time a macro that came with the document is run, or by [`Reply::Failed`] with why not.
    RunMacro {
        /// The session of the document or presentation.
        session: SessionId,
        /// The path of the macro's file, as [`Call::MacroList`] gave it.
        path: String,
        /// That the person agreed to run the macros that come with this document, or those of the extension: it is
        /// kept.
        consent: bool,
        /// The language of the window, in which a macro of an extension speaks when it can; left out: English.
        language: Option<String>,
    },
    /// Stops the macro that runs on a session: the document is put back as it was. Answered by
    /// [`Reply::Done`]; the end comes as a push.
    StopMacro {
        /// The session of the document or presentation.
        session: SessionId,
    },
    /// Writes a new macro (a commented starter, or a copy of an example) and answers with
    /// its path in [`Reply::Path`].
    NewMacro {
        /// The session of the document or presentation.
        session: SessionId,
        /// Its name: it is the first line of the script and makes the name of the file.
        name: String,
        /// Where to keep it.
        scope: MacroScope,
        /// The example to start from (`MacroExample::id`), or `None` for the starter.
        from: Option<String>,
    },
    /// Copies a macro of an extension into the person's folder, with what it reads beside it, for them
    /// to change. Answered by [`Reply::Path`], its new file.
    CopyMacro {
        /// The session of the document or presentation.
        session: SessionId,
        /// The path of the macro's file, as [`Call::MacroList`] gave it.
        path: String,
    },
    /// Asks the person something in the window, from the macro that runs on the session, and waits. Answered by
    /// [`Reply::MacroAnswers`].
    AskPerson {
        /// The session the macro runs on.
        session: SessionId,
        /// What is asked.
        form: MacroForm,
    },
    /// What the person answers to a macro that asks ([`decker_session::MacroEvent::Asks`]). Answered by
    /// [`Reply::Done`].
    AnswerMacro {
        /// The session the macro runs on.
        session: SessionId,
        /// An answer for each field, in their order; `None` when the person gave up, which ends the macro.
        answers: Option<Vec<MacroAnswer>>,
    },
    /// Makes the macros folder of a scope if needed and shows it in the file manager. Answered
    /// by [`Reply::Path`], the folder.
    OpenMacroFolder {
        /// The session of the document or presentation.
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
        /// The slide to show.
        slide: SlideId,
        /// How many pixels wide each is shown: the pictures in it are then brought down to that
        /// size. Left out: whole.
        #[serde(default)]
        #[ts(optional)]
        width: Option<u32>,
    },
    /// A page of a document as it would be with a change proposed for its layout
    /// ([`decker_doc::LayoutProposal`]). Answered by [`Reply::LayoutPage`].
    LayoutProposed {
        /// The session of the document.
        session: SessionId,
        /// The number of the proposal in the document.
        proposal: u64,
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
        /// What the presenter did to the ink.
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
        /// How many pixels wide the part is shown: the pictures in it are then brought down to
        /// that size. Left out: whole.
        #[serde(default)]
        #[ts(optional)]
        width: Option<u32>,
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
