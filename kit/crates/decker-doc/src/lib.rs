//! The document: the model decker Write edits.
//!
//! A [`Document`] is a list of [`Block`]s (headings, paragraphs, equations, figures,
//! tables, lists and the rest), each with an identity, plus its [`Metadata`] and its
//! [`Comment`]s. The texts inside blocks are [`decker_text::Text`]s. How it looks on the
//! page is its [`decker_layout::Layout`].
//!
//! The list is flat: a block that belongs to the one before it (the second paragraph of a
//! theorem, an equation in a list item) says so with [`BlockAttrs::continues`].
//!
//! It knows nothing of Typst or of windows.
//!
//! Every change is an [`Operation`], and applying one gives back its inverse
//! ([`Document::apply`]).
//!
//! A document is saved as `document.md` ([`mod@format`]). What a person does to it (typing,
//! splitting a paragraph, adding a row) is a command of [`edit::Editor`], which builds
//! the operations. Two versions of a document are compared with [`diff()`], which shows
//! what changed as tracked changes.
//!
//! What decker has to say about a document (a check, an import, the typesetter) is a list
//! of [`Diagnostic`]s.

mod answers;
mod atoms;
mod block;
mod booklet;
mod chapter_files;
mod citations;
mod comment;
mod comment_ids;
mod credits;
mod diagnostic;
mod diff;
mod difference;
mod document;
pub mod edit;
mod edition;
mod equation_row;
mod figure;
pub mod format;
mod in_sentence;
mod label;
mod layout_proposal;
mod letter;
mod list_order;
mod meta;
mod nesting;
mod notation_uses;
mod numbers;
mod operation;
mod picture_info;
mod points;
mod properties;
mod proposed_field;
mod questions;
pub mod readable;
mod reference;
mod review;
mod samples;
mod section_language;

mod spots;
mod table;
mod table_edit;
mod values;
mod walk;

pub use answers::{leads_to_answer, AnswerForm, AnswerSpace, Answers};
pub use atoms::{atoms, Atom};
pub use block::{
    Block, BlockAttrs, BlockId, BlockKind, Code, Equation, Heading, ListItem, Listing, Paragraph, Part, Quote, Raw,
    Styled, Theorem,
};
pub use chapter_files::{is_chapter_file_name, same_file_key, ChapterFile, ChaptersKept, CutOut};
pub use citations::CitationUse;
pub use comment::{Comment, CommentId, Message};
pub use credits::{picture_credits, CreditList, Credited};
pub use diagnostic::{Diagnostic, ElementsOn, Place, Severity};
pub use diff::{
    compare, diff, merge, resaved, signed_words, translated, Comparison, Merged, SignedWords, TitleChange, VersionState,
};
pub use difference::{Difference, DifferenceOf, ShownDifference};
pub use document::{Document, Position};
pub use edition::{
    hidden_from, references_left_out, renamed_tag, tags_in, tags_of, to_hand_out, usual_of_slides, Asked, Audience,
    Edition, ExamPart, Kept, Letters, Named, Printed, Prints, Readers, TagSettings, ValuesOf, Why, EVERYTHING, HANDOUT,
    TALK,
};
pub use equation_row::row_length;
pub use figure::{drawing_file, drawing_picture, is_drawing, Crop, Figure, Picture, DRAWING_ENDING, DRAWING_FILE};
pub use in_sentence::InSentence;
pub use label::{folded, label_fault, slug, usable_label, words_of_label};
pub use layout_proposal::{LayoutProposal, ProposedLayout};
pub use letter::{before_subject, letter_part, ENCLOSURES, LETTER_PARTS, PLACE_DATE, RECIPIENT, SENDER, SIGNATURE};
pub use meta::{Author, Metadata};
pub use nesting::{depth_next_to, from_inside, group_end};
pub use notation_uses::{short_formula, NotationUse, UseKind};
pub use numbers::{citations, numbers, numbers_of, panel_letter, Number, Numbers, Target};
pub use operation::{Operation, OperationError, Transaction};
pub use picture_info::{Credit, CreditPlace, PictureChange, PictureEntry, PictureInfo};
pub use points::{exercise_points, points_among, points_around};
pub use properties::{FileDate, FileMetadata, FileMetadataEntry, WrittenMetadata};
pub use proposed_field::{ChangedSince, ProposedField};
pub use questions::{PaperQuestion, PrintedQuestion, Question};
pub use readable::{Readable, ReadableLine, ReadableSymbol};
pub use reference::{in_words, references_in_words, Piece, Says, TargetOf};
pub use review::{review, PlacedComment, Review, TrackedChange};
pub use samples::{form_samples, FormSample, KindSample};
pub use section_language::SectionLanguages;

pub use table::{Align, Column, Merge, Table};
pub use walk::{word_around, word_boundary, Stop};
