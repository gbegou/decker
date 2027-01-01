//! What a window is answered: [`Reply`]. See `messages.rs`.
//!
//! The comment of each call names the reply it gets. TypeScript has the same list, written from
//! this file.

use std::collections::BTreeMap;

use super::{Now, OpenedKind, OutlineEntry, SessionId};
use crate::chapter::OpenedChapter;
use crate::clipboard::{LatexFormula, RichCopy};
use crate::comparison::Compared;
use crate::diagnosis::DiagnosisReply;
use crate::extensions::Extension;
use crate::follow::Followed;
use crate::macros::{Interpreter, MacroConsent, MacroList, PythonList};
use crate::manager::ManagerReply;
use crate::scripting::Measures;
use crate::sharing::Received;
use crate::talk::PdfTalk;
use crate::versions::VersionList;
use crate::word::MergedWord;
use decker_doc::edit::Span;
use decker_doc::{
    Block, BlockId, Diagnostic, Edition, FormSample, KindSample, Metadata, PaperQuestion, PictureInfo, Question,
    Review, WrittenMetadata,
};
use decker_layout::Layout;
use decker_session::{
    BibEntries, BibEntriesChanged, BroughtQuestions, Carried, Citable, EntrySummary, FoundAgain, FoundChange,
    FoundMisspelt, LabelHints, LabelMark, LanguageUse, LayoutPicture, LibraryChanged, LibraryView, MacroAnswer,
    MacroReview, NotCopied, NotationLibraryView, Notations, NotationsChanged, Offer, PageView, Selection, Settled,
    SlideLayers, SlidePage, SlideSquiggle, SlidesCompared, SlidesOverview, SourceView, Squiggle, Suggestion,
    ValuesView,
};
use decker_slides::edit::{Clipboard, Selection as SlideSelection, SlideSpan};
use decker_slides::{Presentation, SlidesShown};
use decker_typeset::Spot;
use serde::Serialize;
use ts_rs::TS;
// For the links of the documentation only.
#[cfg(doc)]
use super::Call;

/// A document as a bank of questions.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct Bank {
    /// Its title; empty when it has none.
    pub title: String,
    /// Its questions, in order.
    pub questions: Vec<Question>,
    /// The documents in the same folder, this one included: a bank can be several.
    pub beside: Vec<String>,
}

/// A presentation, whole, and what a window would have to work out of it.
#[derive(Debug, Clone, PartialEq, Serialize, TS, schemars::JsonSchema)]
pub struct SlidesModel {
    /// The presentation: its fields are beside `shown`.
    #[serde(flatten)]
    pub presentation: Presentation,
    /// Which slides each edition has, and their numbers.
    pub shown: SlidesShown,
}

impl SlidesModel {
    /// The one of a presentation.
    pub(crate) fn of(presentation: &Presentation) -> SlidesModel {
        SlidesModel { presentation: presentation.clone(), shown: presentation.shown() }
    }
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
        /// The chapter, when a chapter was opened alone: `folder` is then that of its document.
        chapter: Option<Box<OpenedChapter>>,
    },
    /// What is selected and what can be undone.
    Now(Box<Now>),
    /// Where the document was left; `None` when that is not known on this computer, when it was left
    /// at its start, or when the section is no longer there.
    LeftAt(Option<FoundAgain>),
    /// The headings of the document, in order.
    Outline(Vec<OutlineEntry>),
    /// What the file of a picture says of itself; `None` when it says nothing.
    PictureSays(Option<Box<PictureInfo>>),
    /// A block; `None` when the document has no such block (any more).
    Block(Option<Box<Block>>),
    /// The labels decker would give to a block and to its panels.
    LabelHints(LabelHints),
    /// The labels and the index entries on the pages asked for, from the top.
    LabelMarks(Vec<LabelMark>),
    /// Where on the pages asked for is what the edition leaves out.
    LeftOut(Vec<Spot>),
    /// The title block and the layout.
    Whole {
        /// The title block.
        meta: Box<Metadata>,
        /// How the document looks, as its header says it.
        layout: Box<Layout>,
    },
    /// What can complete the name being typed.
    Offers {
        /// What fits what was typed.
        offers: Vec<Offer>,
        /// Where there are entries to cite.
        citable: Citable,
    },
    /// The entries asked about that have a summary.
    Summaries(Vec<EntrySummary>),
    /// The document as source.
    Source(String),
    /// The document as source, with where everything is in it.
    SourceView(SourceView),
    /// The places where the words looked for are, in the order of the document.
    Found(Vec<Span>),
    /// The places where the words looked for are, in the reading order of the presentation.
    FoundInSlides(Vec<SlideSpan>),
    /// The boxes of the words looked for on the pages asked for, one for each line they run over.
    FoundBoxes(Vec<Spot>),
    /// The words looked for on the slides asked for, each with its boxes on the slide; those in the
    /// notes have none.
    FoundOnSlides(Vec<SlideSquiggle>),
    /// The selection as source and as HTML; `None` when nothing is selected.
    CopiedRich(Option<RichCopy>),
    /// A formula of LaTeX in Typst's math.
    Formula(LatexFormula),
    /// The tracked changes and the comments. Boxed because it is large.
    Review(Box<Review>),
    /// The next tracked change of a document; `None` when it has none.
    NextChange(Option<FoundChange>),
    /// The layouts a document can start from, the usual one first.
    Bases(Vec<Layout>),
    /// The names of the fonts there are, each list in alphabetical order.
    Fonts {
        /// Those for text.
        text: Vec<String>,
        /// Those for formulas that decker comes with.
        math: Vec<String>,
        /// Those for formulas of the `fonts` folder.
        math_folder: Vec<String>,
    },
    /// The names of the fonts for formulas of this computer, in alphabetical order.
    ComputerFonts(Vec<String>),
    /// The path of a file, relative to the document's folder; a whole path for [`Call::ChapterPath`].
    Path(String),
    /// The files that are there, among those asked about.
    FilesThere(Vec<String>),
    /// The versions of the document. Boxed because it is large.
    Versions(Box<VersionList>),
    /// The shared place asks who is there: the window asks the person for a user name
    /// and an access token, and makes the call again with them.
    NeedsKey,
    /// The name to propose for a copy of a shared document, without an ending; it can be the name of a file.
    SharedName(String),
    /// What receiving brought. Boxed because it is large.
    Received(Box<Received>),
    /// The document was written in another format: what could not be written as the
    /// document has it, and what was done instead. Empty when all of it was.
    Exported(Vec<Diagnostic>),
    /// Nothing was exported yet: the document has these drawings in LaTeX's own words (TikZ), and the person
    /// has not said whether they may be typeset. The window asks, then makes the call again.
    DrawingsNeedConsent(Vec<String>),
    /// The words of a formula; `None` for one that Typst refuses.
    FormulaSaid(Option<String>),
    /// What a PDF would be.
    PdfCheck {
        /// What keeps the document from the standard chosen, each with its place.
        problems: Vec<Diagnostic>,
        /// The metadata the file would have.
        written: Box<WrittenMetadata>,
        /// The editions the file can be, the one used by itself first; empty when there is nothing to choose.
        editions: Vec<Edition>,
        /// The files of values in the folder of the document, its own first: one is chosen when there are several.
        value_files: Vec<String>,
        /// What the editions nobody named are called in the names of their files, by their ids, in the language of
        /// the document: whoever gets "exam - Answer booklet.pdf" reads the document, not decker. `paper` is the one
        /// without an id, in an exam.
        edition_names: BTreeMap<String, String>,
    },
    /// An example of each kind of caption and reference, in the order a person chooses from.
    KindSamples(Vec<KindSample>),
    /// What a reference prints in each form it can have.
    FormSamples(Vec<FormSample>),
    /// The editions of a document, the one used by itself first; empty when there is nothing to choose. Those of a
    /// presentation start with its talk and its handout.
    Editions {
        /// The editions.
        editions: Vec<Edition>,
        /// The points each prints, added up, by its id; nothing for one without points.
        points: BTreeMap<String, f64>,
    },
    /// A file of another format was read as a new document: what was not understood,
    /// and what was done instead. Empty when all of it was.
    Imported(Vec<Diagnostic>),
    /// A Word file was merged into the document. Boxed because it is large.
    Merged(Box<MergedWord>),
    /// A presentation, whole. Boxed because it is large.
    SlidesModel(Box<SlidesModel>),
    /// A slide or an element, as the fields `presentation.toml` would hold.
    SlideFields(#[ts(type = "Record<string, unknown>")] serde_json::Value),
    /// What is selected in a presentation, copied.
    SlidesCopied {
        /// The copy: the window keeps it on the clipboard as its JSON, and sends it
        /// back to paste ([`decker_slides::edit::Command::Paste`]).
        clipboard: Clipboard,
        /// The same as plain text, for other programs.
        plain: String,
        /// What it says of the edition viewed.
        left: NotCopied,
    },
    /// The page of a slide at a click; `None` when there is no such slide. Boxed
    /// because a page is large.
    SlidesPage(Option<Box<SlidePage>>),
    /// The layers of the slide asked for ([`Call::SlidesLayers`]); `None` when it has no
    /// builds (its page is shown), or when the presentation has no such slide.
    SlidesLayers(Option<Box<SlideLayers>>),
    /// The slides of another presentation, to choose from. Boxed because it is large.
    SlidesOverview(Box<SlidesOverview>),
    /// What changed in a document since a version. Boxed because it is large.
    Compared(Box<Compared>),
    /// What changed between two versions of a presentation. Boxed because it is large.
    SlidesCompared(Box<SlidesCompared>),
    /// The pictures of the layouts, then of the themes, in their order.
    LayoutPictures(Vec<LayoutPicture>),
    /// The natural size of a picture, in points; `None` for a file that is no picture.
    PictureSize(Option<decker_slides::Size>),
    /// Slides or layouts were brought: what the person should know of it.
    SlidesBrought(Carried),
    /// The questions of another document, to pick some.
    Questions(Bank),
    /// The questions of an open document.
    PaperQuestions(Vec<PaperQuestion>),
    /// Questions were copied: what the person should know of it. Boxed because it is large.
    QuestionsBrought(Box<BroughtQuestions>),
    /// A window is attached to a session: what it holds.
    Followed(Followed),
    /// The entries of the bibliography. Boxed because it is large.
    BibEntries(Box<BibEntries>),
    /// What a change of the entries did.
    BibEntriesChanged(Box<BibEntriesChanged>),
    /// A key for an entry being written.
    KeyMade(String),
    /// The library, as summaries. Boxed because it is large.
    Library(Box<LibraryView>),
    /// What a change of a library file did.
    LibraryChanged(Box<LibraryChanged>),
    /// The notation library, as summaries. Boxed because it is large.
    NotationLibrary(Box<NotationLibraryView>),
    /// The notations of the document. Boxed because it is large.
    Notations(Box<Notations>),
    /// What a change of the notations did.
    NotationsChanged(Box<NotationsChanged>),
    /// The answer to [`Call::Values`].
    Values(ValuesView),
    /// Symbols drawn, each as an SVG picture; `None` for one that cannot be.
    Drawn(Vec<Option<String>>),
    /// The definitions of a preamble, each with what accepting it would do.
    PreambleRead(Vec<MacroReview>),
    /// The word at a place and its suggestions; `None` when there is no word there.
    Suggestions(Option<Suggestion>),
    /// The next misspelled word of a document; `None` when nothing is misspelled.
    NextMisspelt(Option<FoundMisspelt>),
    /// The languages of the document and which have a dictionary.
    Languages(Vec<LanguageUse>),
    /// The misspelled words with their boxes on the pages asked for.
    Squiggles(Vec<Squiggle>),
    /// The misspelled words of the slides asked for (ranks `first` to `last`), with their boxes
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
    /// The JSON schema of the messages, as text.
    Schema(String),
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
    /// The Pythons of this computer, decker's own first.
    MacroPythons(PythonList),
    /// The macro was not started: nobody chose a Python yet and decker's own is not there. The window shows the list,
    /// then makes the call again.
    MacroNeedsPython,
    /// The macro came with the document and the person has not agreed yet to run those: the
    /// window shows its text and asks, then makes the call again with `consent`.
    MacroNeedsConsent(Box<MacroConsent>),
    /// The extensions of this computer.
    Extensions(Vec<Extension>),
    /// What the person answered to a macro, for each field in order; `None` when they gave up.
    MacroAnswers(Option<Vec<MacroAnswer>>),
    /// What a window asked for a diagnosis. Boxed because the state is large.
    Diagnosis(Box<DiagnosisReply>),
    /// What the window of a library is answered.
    Manager(Box<ManagerReply>),

    /// A page of a document as it would be; `None` when the change no longer applies. Boxed because a page is
    /// large.
    LayoutPage(Option<Box<PageView>>),

    // The replies of decker Talk (see `talk.rs`).
    /// The pages and notes of a PDF opened to be presented. Boxed because it is large.
    PdfTalk(Box<PdfTalk>),
    /// A page of a PDF; `None` when there is no such page. Boxed because a page is large.
    PdfPage(Option<Box<PageView>>),
}
