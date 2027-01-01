//! The calls that are questions about an open document: what it holds, what it shows, what it gives
//! outside of itself. None of them changes it.
//!
//! Each arm says which session is asked, and the function that reads the document there: it runs on the
//! thread of the session ([`Host::question`]), after what the session was sent before.

use std::sync::Arc;

use decker_session::Request;

use crate::exchange::{about_picture, export, export_pdf, font_taken_in, outline, pdf_check, source_view, Exported};
use crate::host::{Host, Question};
use crate::messages::{Call, DrawingsAsked, ExportFormat, Now, Reply, SessionId};
use crate::versions;

impl Host {
    /// Answers the calls that are questions about a document.
    pub(crate) fn ask(&self, call: Call) -> Reply {
        let (id, question): (SessionId, Question) = match call {
            Call::Outline { session } => (session, Box::new(outline)),
            Call::Now { session } => (session, Box::new(now)),
            Call::Block { session, block } => {
                (session, Box::new(move |open| Reply::Block(open.document().block(block).cloned().map(Box::new))))
            }
            Call::LabelHints { session, block } => {
                (session, Box::new(move |open| Reply::LabelHints(open.label_hints(block))))
            }
            Call::LabelMarks { session, first, last } => {
                (session, Box::new(move |open| Reply::LabelMarks(open.label_marks(first, last))))
            }
            Call::LeftOut { session, edition, first, last } => {
                (session, Box::new(move |open| Reply::LeftOut(open.hidden_spots(&edition, first, last))))
            }
            Call::Whole { session } => (
                session,
                Box::new(|open| Reply::Whole {
                    meta: Box::new(open.document().meta.clone()),
                    layout: Box::new(open.document().layout.clone()),
                }),
            ),
            Call::Source { session } => (
                session,
                Box::new(|open| match open.source() {
                    Ok(text) => Reply::Source(text),
                    Err(error) => Reply::Failed(error.to_string()),
                }),
            ),
            Call::SourceView { session, form, edition } => {
                let engine = Arc::clone(&self.engine);
                (session, Box::new(move |open| source_view(open, &engine, form, edition.as_deref())))
            }
            Call::Find { session, query } => {
                (session, Box::new(move |open| Reply::Found(open.document().find(&query))))
            }
            Call::FoundBoxes { session, query, first, last } => {
                (session, Box::new(move |open| Reply::FoundBoxes(open.found_boxes(&query, first, last))))
            }
            Call::Review { session } => (session, Box::new(|open| Reply::Review(Box::new(open.review())))),
            Call::NextChange { session, forward } => {
                (session, Box::new(move |open| Reply::NextChange(open.next_change(forward))))
            }
            about @ (Call::AddPicture { session, .. }
            | Call::AddPictureData { session, .. }
            | Call::PictureSays { session, .. }) => {
                (session, Box::new(move |open| about_picture(open.folder(), &about)))
            }
            Call::AddComputerFont { session, family } => {
                (session, Box::new(move |open| font_taken_in(open.folder(), &family)))
            }
            examples @ (Call::KindSamples { .. } | Call::FormSamples { .. } | Call::SayFormula { .. }) => {
                return self.ask_for_words(examples)
            }
            other => return self.ask_for_files(other),
        };
        self.question(id, question)
    }

    /// Answers the questions about how things are said: captions and references, and a formula read aloud.
    fn ask_for_words(&self, call: Call) -> Reply {
        let (id, question): (SessionId, Question) = match call {
            Call::KindSamples { session } => (session, Box::new(|open| Reply::KindSamples(open.kind_samples()))),
            Call::FormSamples { session, reference } => {
                (session, Box::new(move |open| Reply::FormSamples(open.form_samples(&reference))))
            }
            Call::SayFormula { session, formula } => {
                let engine = Arc::clone(&self.engine);
                (session, Box::new(move |open| Reply::FormulaSaid(open.say_formula(&engine, &formula))))
            }
            // The other calls are in the other parts of [`Host::ask`].
            _ => return Reply::Failed("This call is not a question.".to_string()),
        };
        self.question(id, question)
    }

    /// Answers the questions about what a document gives outside of itself (exports, versions), and
    /// about its pages with another layout. The second part of [`Host::ask`].
    fn ask_for_files(&self, call: Call) -> Reply {
        let (id, question): (SessionId, Question) = match call {
            Call::PdfCheck { session, choices } => {
                (session, self.about_whole(session, false, move |open| pdf_check(open, &choices)))
            }
            Call::ExportPdf { session, path, choices } => {
                // The pages shown may be an echo, or have old numbers: what is exported is right.
                self.send(session, Request::UpdateNumbers);
                self.settle_for(session);
                let engine = Arc::clone(&self.engine);
                (session, self.about_whole(session, true, move |open| export_pdf(open, &engine, &choices, &path)))
            }
            Call::LayoutProposed { session, proposal } => {
                let engine = Arc::clone(&self.engine);
                let page = move |open: &decker_session::OpenDocument| open.proposed_layout_page(&engine, proposal);
                let reply = |page: Option<_>| Reply::LayoutPage(page.map(Box::new));
                (session, Box::new(move |open| page(open).map_or_else(Reply::Failed, reply)))
            }
            Call::Editions { session } => {
                (session, Box::new(|open| Reply::Editions { editions: open.editions(), points: open.points() }))
            }
            Call::PaperQuestions { session } => {
                (session, Box::new(|open| Reply::PaperQuestions(open.paper_questions())))
            }
            Call::Versions { session } => {
                self.recall_places(session);
                (session, Box::new(|open| versions::listed(open.folder())))
            }
            Call::Export { session, format, path, drawings, chapter_only, edition, values } => {
                let drawings = self.drawings_agreed(session, drawings.unwrap_or_default());
                // The file has the right numbers: so have the pages, or they would not agree.
                self.send(session, Request::UpdateNumbers);
                let engine = Arc::clone(&self.engine);
                let chapter = self.chapter_of(session).filter(|_| chapter_only.unwrap_or_default());
                let asked = Exported { format, path, chapter, drawings, edition, values };
                let written = move |open: &_| export(open, &engine, &asked);
                // Typst writes a chapter alone as its window shows it; the others cut it out of the whole.
                let as_shown = format == ExportFormat::TypstProject && chapter_only.unwrap_or_default();
                let question = if as_shown { Box::new(written) } else { self.about_whole(session, false, written) };
                let reply = self.question(session, question);
                if format == ExportFormat::Latex && drawings == DrawingsAsked::Agreed {
                    // The pages show the drawings made for the export.
                    self.send(session, Request::Refresh);
                }
                return reply;
            }
            // The other calls are answered in `host.rs`.
            _ => return Reply::Failed("This call is not a question.".to_string()),
        };
        self.question(id, question)
    }
}

impl Host {
    /// Whether the drawings in LaTeX's own words of a session's document may be typeset, knowing what the person
    /// agreed to before; what they agree to now is remembered.
    fn drawings_agreed(&self, session: SessionId, asked: DrawingsAsked) -> DrawingsAsked {
        if asked == DrawingsAsked::Leave {
            return asked;
        }
        let folder = || self.ask_for(session, |open| open.folder().path().to_path_buf());
        let Some(key) = self.file_of(session).or_else(folder) else { return asked };
        let settings = self.macros.settings();
        if asked == DrawingsAsked::Agreed {
            if let Err(error) = settings.trust_drawings(&key) {
                log::warn!("that the drawings may be typeset is not remembered: {error}");
            }
        }
        if settings.drawings_trusted(&key) {
            DrawingsAsked::Agreed
        } else {
            asked
        }
    }
}

/// What a document shows now, for a window that opens on it.
fn now(open: &decker_session::OpenDocument) -> Reply {
    Reply::Now(Box::new(Now {
        shown: Some(open.shown()),
        slides: None,
        modified: open.is_modified(),
        undo: open.undo_name().map(str::to_string),
        redo: open.redo_name().map(str::to_string),
    }))
}
