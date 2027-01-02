//! A session: one open file, alive on its own thread.
//!
//! The apps send it operations and questions; it applies them, keeps the undo history,
//! typesets when the document settles, runs the checks, saves recovery copies, and sends
//! back what changed in the view, with a revision number. It knows nothing of windows.
//!
//! The crate is read in this order:
//!
//! 1. `folder` (the files), `companions` (notations and bibliography), `history` (undo),
//!    `view` (the pages), `check`, `count`, `complete`: the parts;
//! 2. `open` ([`OpenDocument`]): all of it together, as plain calls, with the keyboard and the
//!    mouse in `open/input`;
//! 3. `requests` and `worker` ([`Session`]): the thread, and what is said to it and by it;
//! 4. `typesetting` and `whole`: a long document typeset on a second thread, once the person
//!    pauses;
//! 5. `on_disk` (the files of a document, a chapter in each or not), `saving`, `put_whole` and
//!    `recovery`: what is on the disk, and when; `open/outside`: what is done when someone else
//!    changes it.
//!
//! Beside that road:
//!
//! | Module | What it holds |
//! |---|---|
//! | `spelling` | which words are wrong |
//! | `source_view` | the text of the Source panel, and where each block or slide is in it |
//! | `picture_library` | the person's own pictures, which decker Library keeps and documents copy from |
//! | `library`, `notation_library`, over `library_file` | the person's own bibliography and notations, from which documents take |
//! | `manager` | such a file open by itself, in decker Library |
//! | `settings` | the settings of the person |
//! | `window` | what a window asks of another through the session |
//! | `assistants`, `macros` | who else works on the document |
//!
//! **Why a thread for each file**: typesetting takes longer than a key press. The window hands
//! over the key and goes on; the session works, and what waited meanwhile is typeset once.
//!
//! Two other kinds of open file reuse those parts: a Typst project (`project`,
//! [`ProjectSession`]), and a presentation (`slides/`, [`OpenPresentation`] and
//! [`SlideSession`]), which shares with documents the folder, the companions, the
//! clock, the recovery copy, the watch on the files and the shape of the thread. A
//! drawing of a document is such a presentation, of one slide (`slides/drawing.rs`).

mod assistants;
mod bib_entries;
mod chapter_at;
mod check;
mod clock;
mod companions;
mod complete;
mod copied;
mod count;
mod exam;
mod folder;
mod history;
mod kept_text;
mod label_names;
mod labels;
mod letters;
mod library;
mod library_file;
mod listener;
mod macro_form;
mod macros;
mod manager;
mod notation_library;
mod notations;
mod on_disk;
mod open;
mod others;
mod pdf_check;
mod pdf_choices;
pub mod pdf_notes;
mod picture_library;
mod places;
mod project;
mod put_whole;
mod queue;
mod receiving;
mod recovery;
mod requests;
mod room;
mod saving;
mod settings;
mod shared_places;
mod slides;
mod source_view;
mod spelling;
mod spelling_document;
mod spelling_text;
mod tag_checks;
mod template;
mod typesetting;
mod view;
mod whole;
mod window;
mod worker;
mod written;

pub use assistants::{AssistantQuestion, AssistantStanding, AssistantState, PersonSaid};
pub use chapter_at::ChapterAt;
pub use check::{check, Checked};
pub use clock::now;
pub use companions::{Bibliography, Companions};
pub use complete::{Citable, EntrySummary, Names, Offer, Offered};
pub use copied::CopyOf;
pub use count::{count, count_block, count_section, count_text, Counts};
pub use decker_container::{existing_path, full_path, future_path};
pub use exam::create_exam;
pub use folder::{is_presentation, Folder, FolderError, DOCUMENT_FILE, PRESENTATION_FILE};
pub use history::{FileEdit, History, Stepped};
pub use kept_text::read as read_text;
pub use labels::describe_block;
pub use library::{KeywordCount, Library, LibraryChange, LibraryChanged, LibraryEntry, LibraryView};
pub use library_file::{LibraryFile, LibraryText, Presence};
pub use macro_form::{MacroAnswer, MacroField, MacroFieldKind, MacroForm, MacroOption, MacroPath};
pub use macros::{MacroEnd, MacroEvent, MacroOutcome};
pub use manager::{
    is_opened, read_paper, read_references, Added, EntryFiles, EntryLink, ExportForm, FieldProposal, FilePlan, FileRow,
    FileRule, FileState, FilesFiled, Filing, Focus, GivenPicture, KeptPicture, LibraryProposal, LibraryState,
    OpenLibrary, PaperText, PictureThere, Profile, ProposalAnswer, ProposalKind, Proposals, Taking,
};
pub use notation_library::{LibraryNotation, NotationLibrary, NotationLibraryChange, NotationLibraryView};
pub use notations::{
    missing_from, notations, notations_of_slides, review_acronym, review_macro, EntryEdit, EntryKind, GroupRow,
    ImportItem, MacroRead, MacroReview, NotationChange, NotationRow, NotationUse, Notations, ReviewStatus, Spelled,
    UsePlace, Words,
};
pub use open::{
    with_both, BibChange, BibEntriesChanged, BibliographyError, BroughtQuestions, CaptionPlace, Copied, CopiedPart,
    Delta, Done, EchoDelta, FoundAgain, FoundChange, Input, Keep, Key, LabelHints, LabelMark, LeftAt, NotCopied,
    NotationsChanged, NotationsError, OnClash, OpenDocument, Outside, Selection, Shown, SourceError, Squiggle,
    TitlePart, ValueChange, ValueRow, ValuesView,
};
pub use others::Others;
pub use pdf_check::{check_pdf, check_slides_pdf};
// It is kept in the presentation, and named with the calls that make the PDF.
pub use decker_slides::{Sheets, SlidesPages};
pub use pdf_choices::{pages_of, slides_of, GivenMetadata, PdfChoices};
pub use picture_library::{
    LibraryPicture, LibraryPictures, PictureField, PictureLibraryChange, PictureRow, PictureSource, PictureTexts,
};
pub use project::{OpenProject, ProjectRequest, ProjectSession};
pub use receiving::{TheirCopy, TheirFile, Told};
pub use recovery::has_unsaved_work;
pub use settings::{LibraryKind, Settings, SettingsError, PICTURES_FILE, SETTINGS_FILE};
pub use slides::{
    create_drawing, create_presentation, create_presentation_with, drawing_folder, ElementFrame, LayerPicture,
    MisspeltSlide, OpenPresentation, Pointer, Presenting, SlideDelta, SlideHistory, SlideInput, SlideLayer,
    SlideLayers, SlideMisspellings, SlideMisspelt, SlidePage, SlideRequest, SlideSession, SlideShown, SlideSourceError,
    SlideSquiggle, SlideStepped, TextShown,
};
// Slides and layouts that go from one presentation to another (see `slides/reuse.rs`).
pub use slides::{compare as compare_states, ComparedSlide, SlideDifference, SlidesAt, SlidesCompared};
pub use slides::{create_with_layouts, Carried, OverviewSlide, ReuseError, SlidesOverview};
pub use slides::{LayoutPicture, LayoutSamples};
// What decker Talk presents: the moment, the covers, the ink (see `slides/presenting.rs`).
pub use bib_entries::{
    bib_entries, bib_entries_of, bib_entries_with, BibEntries, BibEntryEdit, BibEntryField, BibEntryRow,
};
pub use requests::{Event, Request, Settled, Typeset};
pub use slides::{Cover, Ink, InkChange, InkEdit, InkPlace, InkPoint, InkStroke, InkTool, PlaceInk, Showing};
pub use slides::{FieldsOf, MadePdf, PictureFormat};
pub use source_view::{SourceFile, SourceForm, SourcePlace, SourceView};
pub use spelling::{Checker, LanguageUse, Suggestion, SPELLING_FILE, WORDS_FILE};
pub use spelling_document::{FoundMisspelt, Misspellings, Misspelt, MisspeltBlock, Spelling};
pub use template::create_from;
pub use view::{BlankPage, PageView, View};
pub use window::{TalkKey, WindowRequest};
pub use worker::Session;
