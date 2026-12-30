//! What a presentation is written as from its pages: a PDF, pictures, the file of notes a PDF
//! is presented with.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use decker_doc::{usual_of_slides, Audience};
use decker_science::{values::VALUES_FILE, Values};
use decker_slides::{Colors, Output, Presentation, SlidesPdf, Style};
use decker_typeset::slides::{Options, Pages, Typeset};
use decker_typeset::{Engine, Files, Moment, PdfRequest};

use super::shown::{printed, CopyOf, Printed};
use super::view::{Asked, PresentedEdition};
use super::OpenPresentation;
use crate::pdf_choices::PdfChoices;
use crate::pdf_notes;

/// How many pixels to a point the pictures of slides have: a slide of the usual size
/// (960 by 540 points) is 1920 by 1080, a full screen.
const PIXELS: f32 = 2.0;

/// The kinds of pictures slides are written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureFormat {
    /// Drawings, sharp at any size.
    Svg,
    /// Pixels: what every program reads.
    Png,
}

impl PictureFormat {
    /// The ending of the files.
    fn ending(self) -> &'static str {
        match self {
            PictureFormat::Svg => "svg",
            PictureFormat::Png => "png",
        }
    }
}

/// Whether an output is pages of paper, which are not one for each slide or click.
fn on_paper(of: SlidesPdf) -> bool {
    matches!(of, SlidesPdf::Notes | SlidesPdf::Sheets(_))
}

/// A PDF of a presentation, made.
#[derive(Debug, Clone)]
pub struct MadePdf {
    /// The file.
    pub pdf: Vec<u8>,
    /// How many pages it has.
    pub pages: usize,
    /// The notes of the slides, as the file decker Talk reads beside a PDF
    /// ([`crate::pdf_notes`]). Empty when no slide has notes.
    pub notes: String,
}

impl OpenPresentation {
    /// Typesets an output of the presentation, or lends its pages when they are kept.
    fn output(&mut self, engine: &Engine, of: SlidesPdf, copied: CopyOf<'_>) -> Result<Cow<'_, Typeset>, String> {
        let (files, mut options) = self.typesetting();
        let values = self.values_of(copied)?;
        options.texts.values = values.clone().unwrap_or(options.texts.values);
        let edition_presented = PresentedEdition { values, ..PresentedEdition::default() };
        let asked = Asked {
            engine,
            presentation: &self.presentation,
            files: &files,
            options: &options,
            state: self.state(),
            edition: &edition_presented,
        };
        self.view.output(asked, of, copied.edition)
    }

    /// The values that a file of an edition prints when they are not those of `values.toml`: those of the file chosen,
    /// or else of the one the edition names.
    ///
    /// # Errors
    ///
    /// A sentence, when that file cannot be used.
    pub(crate) fn values_of(&self, copied: CopyOf<'_>) -> Result<Option<Arc<Values>>, String> {
        let own =
            copied.edition.and_then(|id| self.presentation.own_edition(id)).map(|edition| edition.values.as_str());
        let file = copied.values.or(own).filter(|file| !file.is_empty() && *file != VALUES_FILE);
        file.map(|file| self.companions.values_from(&self.folder, Some(file))).transpose()
    }

    /// The presentation, the files Typst may read and the options an output is written with, for a Typst
    /// project of it, as an edition has it when one is asked for.
    ///
    /// # Errors
    ///
    /// A sentence: there is no such edition, no slide in it, or its values cannot be read.
    pub fn typesetting_of(
        &self,
        of: SlidesPdf,
        copied: CopyOf<'_>,
    ) -> Result<(Cow<'_, Presentation>, Files, Options), String> {
        let (files, options) = self.typesetting();
        let Printed { presentation, pages, output } = printed(&self.presentation, of, copied.edition)?;
        let mut made = Options { pages, output, ..options };
        let printed = presentation.named_by(|slide| made.has(slide));
        let left_out = self.presentation.named_by(|_| true).but_for(&printed);
        made.texts = self.companions.options_without(&self.presentation.meta.language, &left_out);
        made.texts.values = self.values_of(copied)?.unwrap_or(made.texts.values);
        made.left_out = left_out.into_cited();
        Ok((presentation, files, made))
    }

    /// The options the handout is written with, though no slide may be in it.
    pub(crate) fn handout_options(&self) -> Options {
        Options { pages: Pages::Slides, output: Some(Output::Handout), ..self.typesetting().1 }
    }

    /// The presentation a PowerPoint file is made of: the talk, unless another edition is asked for. PowerPoint shows a
    /// hidden slide to whoever looks for it, so the slides that are not in the talk are there only with every slide.
    ///
    /// # Errors
    ///
    /// A sentence: there is no such edition, or no slide in it.
    pub fn for_powerpoint(&self, copied: CopyOf<'_>) -> Result<Presentation, String> {
        let asked = copied.edition.filter(|id| !id.is_empty()).unwrap_or(usual_of_slides(Audience::Watches));
        let Printed { presentation, output, .. } = printed(&self.presentation, SlidesPdf::Handout, Some(asked))?;
        let made = presentation.keeping(|slide| output.is_none_or(|output| slide.attrs.is_in(output)));
        let values = self.values_of(copied)?.unwrap_or_else(|| self.companions.values.clone());
        Ok(made.with_values(&values).into_owned())
    }

    /// What came out of the last whole typesetting of the canvas; `None` before the first.
    pub(crate) fn last_typeset(&self) -> Option<&decker_typeset::slides::Typeset> {
        self.view.typeset()
    }

    /// The words a PDF would give to a formula of this presentation; `None` for one that Typst
    /// refuses.
    pub fn say_formula(&self, engine: &Engine, source: &str) -> Option<String> {
        // The words are the same in any color.
        let source = Colors::of(&Style::default(), None).in_formula(source);
        self.companions.say_formula(engine, &self.folder, &self.presentation.meta.language, &source)
    }

    /// The presentation as a PDF: the talk, the handout, every slide as the editor has
    /// them, or the notes, or those pages of an edition; as the presentation says and `choices` changes.
    ///
    /// # Errors
    ///
    /// A sentence for the person: no pages yet, no slide in the output, Typst refused the
    /// presentation, the PDF could not be made.
    pub fn pdf(&mut self, engine: &Engine, of: SlidesPdf, choices: &PdfChoices) -> Result<MadePdf, String> {
        let metadata = choices.written(&self.presentation.meta);
        let standard = choices.standard.clone().unwrap_or_else(|| self.presentation.settings.pdf_standard.clone());
        let done =
            self.output(engine, of, CopyOf { edition: choices.edition.as_deref(), values: choices.values.as_deref() })?;
        let ranks = choices.ranks(done.compiled.page_count())?;
        let asked = PdfRequest {
            standard: &standard,
            tagged: choices.tagged,
            pages: ranks.as_deref(),
            metadata: Some(&metadata),
            now: Moment::now(),
            symbols: None,
        };
        let pdf = done.compiled.pdf_as(&asked).map_err(|error| error.to_string())?;
        let pages = ranks.as_ref().map_or(done.compiled.page_count(), Vec::len);
        // The pages of notes print them already, and decker Talk shows no page of paper.
        let shown = if on_paper(of) { Vec::new() } else { done.written.pages.clone() };
        let kept = |rank: &usize| ranks.as_ref().is_none_or(|ranks| ranks.contains(rank));
        let shown = shown.iter().enumerate().filter(|(rank, _)| kept(rank)).map(|(_, page)| page);
        let notes: Vec<Option<String>> = shown.map(|page| note(&self.presentation, page.slide)).collect();
        Ok(MadePdf { pdf, pages, notes: pdf_notes::write(&notes) })
    }

    /// Writes a picture of each page of an output, or of an edition, in the folder `to`, made if it is not
    /// there: `slide-02.svg`, or `slide-02-1.svg` for the first click of slide 2 in the
    /// talk. `file` is given the name and the content of each, and gives what to write: an
    /// anonymous presentation has its drawings cleaned there. Gives the names of the files.
    ///
    /// # Errors
    ///
    /// A sentence, as for [`OpenPresentation::pdf`], or when a file cannot be written.
    pub fn pictures(
        &mut self,
        engine: &Engine,
        (of, copied): (SlidesPdf, CopyOf<'_>),
        format: PictureFormat,
        to: &Path,
        file: &mut dyn FnMut(&str, Vec<u8>) -> Vec<u8>,
    ) -> Result<Vec<String>, String> {
        let done = self.output(engine, of, copied)?;
        std::fs::create_dir_all(to).map_err(|error| decker_disk::not_saved(to, &error))?;
        let mut names = Vec::new();
        let mut rank = 0;
        for index in 0..done.compiled.page_count() {
            let shown = done.written.pages.get(index).filter(|_| !on_paper(of));
            // The first page of a slide is the one that shows no click, or click 0.
            rank += usize::from(shown.is_none_or(|page| page.click.is_none_or(|click| click == 0)));
            let click = shown.and_then(|page| page.click).map_or_else(String::new, |click| format!("-{click}"));
            // Long notes go on to a second page: those are numbered as pages.
            let what = if shown.is_some() { "slide" } else { "page" };
            let name = format!("{what}-{rank:02}{click}.{}", format.ending());
            let picture = match format {
                PictureFormat::Svg => done.compiled.svg(index).map(String::into_bytes),
                PictureFormat::Png => done.compiled.png(index, PIXELS),
            };
            let picture = picture.ok_or_else(|| format!("Could not draw {name}."))?;
            std::fs::write(to.join(&name), file(&name, picture))
                .map_err(|error| decker_disk::not_saved(&name, &error))?;
            names.push(name);
        }
        Ok(names)
    }
}

/// The notes of a slide as plain words; `None` when it has none.
fn note(presentation: &Presentation, slide: decker_slides::SlideId) -> Option<String> {
    let words = presentation.slide(slide)?.notes.to_plain();
    (!words.trim().is_empty()).then_some(words)
}
