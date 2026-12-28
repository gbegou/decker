//! Typesetting a presentation whole, away from the thread it is edited on: what
//! `crate::whole` is for a document.
//!
//! A [`SlideJob`] holds a copy of all that is needed. The pages that differ from those the
//! window has are drawn here too: after a change of a theme they are all of them.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use decker_doc::{Diagnostic, Place};
use decker_slides::{ElementId, Presentation, Size, SlideId};
use decker_typeset::slides::{typeset_after, Options, PageOf, Typeset};
use decker_typeset::{Engine, Files};

use super::shown::SlidePage;
use crate::letters::letters_said;
use crate::view::page;
use crate::whole::State;

/// A presentation to typeset whole.
#[derive(Debug)]
pub(crate) struct SlideJob {
    /// The state of the presentation.
    pub(crate) state: State,
    /// The presentation.
    pub(crate) presentation: Presentation,
    /// Its files.
    pub(crate) files: Files,
    /// What the typesetter is told, with the elements it refused before.
    pub(crate) options: Options,
    /// The pages of the run before: most of what the run does is found in them.
    pub(crate) before: Option<Arc<Typeset>>,
    /// What the window was told of the page of each slide.
    pub(crate) reported: HashMap<SlideId, Reported>,
}

/// What was reported of the page of a slide.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Reported {
    /// Typst's fingerprint of the page; 0 for a page typeset alone, whose fingerprint is not
    /// the one it has among the others.
    pub(crate) page: u128,
    /// A fingerprint of its drawing (the SVG sent).
    pub(crate) drawing: u64,
    /// How large its texts are; `None` when they were not measured, as they are only where a font is replaced.
    pub(crate) words: Option<Arc<[(ElementId, Size)]>>,
}

/// Pages typeset, with what the view keeps of them.
#[derive(Debug)]
pub(crate) struct SlidesLaid {
    /// The pages.
    pub(crate) typeset: Arc<Typeset>,
    /// What is to be reported of the page of each slide.
    pub(crate) reported: HashMap<SlideId, Reported>,
    /// The pages that differ from those the window has.
    pub(crate) pages: Vec<SlidePage>,
}

/// What came out of a run.
#[derive(Debug)]
pub(crate) struct SlideWhole {
    /// The state of the presentation that was typeset.
    pub(crate) state: State,
    /// The presentation that was typeset.
    pub(crate) presentation: Presentation,
    /// The pages; `None` when Typst refused the presentation as a whole.
    pub(crate) laid: Option<SlidesLaid>,
    /// What the typesetter has to say.
    pub(crate) said: Vec<Diagnostic>,
    /// As for a document (`crate::whole::Whole`).
    pub(crate) is_to_wait: bool,
    /// As for a document.
    pub(crate) is_early: bool,
}

impl SlideJob {
    /// Typesets the presentation, and gives `early` its pages without some of its own Typst code when that takes long
    /// to be tried elsewhere.
    pub(crate) fn run_showing(self, engine: &Engine, early: impl FnOnce(SlideWhole) + Send) -> SlideWhole {
        let Some(patience) = self.files.patience() else { return self.run(engine) };
        let meanwhile = SlideJob {
            state: self.state,
            presentation: self.presentation.clone(),
            files: self.files.again_in_a_hurry(),
            options: self.options.clone(),
            before: self.before.clone(),
            reported: self.reported.clone(),
        };
        let show = || {
            let whole = meanwhile.run(engine);
            if whole.is_early && !whole.is_to_wait {
                early(whole);
            }
        };
        patience.meanwhile(|| self.run(engine), show)
    }

    /// Typesets the presentation and draws the pages that changed.
    pub(crate) fn run(self, engine: &Engine) -> SlideWhole {
        let SlideJob { state, presentation, files, options, before, reported } = self;
        let done = match typeset_after(engine, &presentation, &files, &options, before.as_deref()) {
            Ok(done) => done,
            Err(error) => {
                let is_to_wait = error.is_to_wait() || files.had_to_wait();
                let said: Vec<&str> = error.0.iter().map(|one| one.message.as_str()).collect();
                let message = format!("Could not typeset the presentation: {}.", said.join("; "));
                let refusal = Diagnostic::error("typeset.refused", Place::Document, message)
                    .with_hint("The slides shown are from before the change.");
                return SlideWhole {
                    state,
                    presentation,
                    laid: None,
                    said: vec![refusal],
                    is_to_wait,
                    is_early: false,
                };
            }
        };
        let (is_to_wait, is_early) = (files.had_to_wait(), files.has_stand_ins());
        let (mut reported, pages) = differing(&done, &reported);
        let mut said = done.diagnostics(&presentation);
        let missing = decker_typeset::missing_presentation_fonts(engine, &files, &presentation);
        said.extend(crate::view::missing_font_diagnostics(&missing));
        // A font whose letters are as wide takes the room the missing one would.
        if missing.iter().any(|font| !decker_typeset::as_wide(&font.family).contains(&font.fallback.as_str())) {
            said.extend(past_their_boxes(&done, &presentation, &mut reported));
        }
        said.extend(letters_said(&engine.letters_apart(&done.compiled), |apart| {
            let page = apart.page.and_then(|page| done.written.pages.get(page));
            page.map_or(Place::Document, |page| Place::Slide { slide: page.slide.0, element: None })
        }));
        let laid = SlidesLaid { typeset: Arc::new(done), reported, pages };
        SlideWhole { state, presentation, laid: Some(laid), said, is_to_wait, is_early }
    }
}

/// The pages that differ from those reported, and what is to be reported now.
fn differing(done: &Typeset, before: &HashMap<SlideId, Reported>) -> (HashMap<SlideId, Reported>, Vec<SlidePage>) {
    let mut reported = HashMap::new();
    let mut pages = Vec::new();
    for (index, PageOf { slide, .. }) in done.written.pages.iter().enumerate() {
        let Some(print) = done.compiled.page_fingerprint(index) else { continue };
        let before = before.get(slide).cloned();
        // Typst says nothing moved: the page is the one reported.
        if let Some(same) = before.as_ref().filter(|before| before.page == print) {
            reported.insert(*slide, same.clone());
            continue;
        }
        let Some(drawn) = page(&done.compiled, index) else { continue };
        let drawing = fingerprint(&drawn.svg);
        if before.is_none_or(|before| before.drawing != drawing) {
            pages.push(SlidePage { slide: *slide, page: drawn });
        }
        reported.insert(*slide, Reported { page: print, drawing, words: None });
    }
    (reported, pages)
}

/// Notes on the boxes whose words go past them, where a font is replaced by another whose letters are often wider.
/// The texts of a page that is the one reported before are not measured again.
fn past_their_boxes(
    done: &Typeset,
    presentation: &Presentation,
    reported: &mut HashMap<SlideId, Reported>,
) -> Vec<Diagnostic> {
    let mut said = Vec::new();
    for slide in presentation.slides() {
        let Some(known) = reported.get_mut(&slide.id) else { continue };
        let words = known.words.get_or_insert_with(|| decker_typeset::slides::sizes_of_words(done, slide).into());
        let past = slide.elements.iter().filter(|element| {
            words.iter().any(|(id, size)| *id == element.id && decker_typeset::slides::goes_past(element, *size))
        });
        said.extend(past.map(|element| {
            let place = Place::Slide { slide: slide.id.0, element: Some(element.id.0) };
            let message = "This text is larger than its box, in the font used instead of a missing one.";
            Diagnostic::note("slides.past-box", place, message)
                .with_hint("Add the missing font, or make the box larger.")
        }));
    }
    said
}

/// The elements a typesetting set aside, each as it was then, with what Typst said.
pub(crate) fn failed_in(
    done: &Typeset,
    presentation: &Presentation,
) -> BTreeMap<ElementId, (decker_slides::Element, String)> {
    let kept = |(id, said): (&ElementId, &String)| Some((*id, (presentation.element(*id)?.clone(), said.clone())));
    done.failed.iter().filter_map(kept).collect()
}

/// A number worked out from the drawing of a page, the same for equal drawings (a
/// "hash").
///
/// The labels Typst writes in the drawing (`data-typst-label="decker-t-12"`) are left
/// out: they number the texts of the whole presentation, so adding a text box on one
/// slide renumbers those of every slide after it, which look the same. No window reads
/// them (where texts are is worked out on this side).
pub(crate) fn fingerprint(svg: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    const LABEL: &str = " data-typst-label=\"";
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let mut rest = svg;
    // Each turn hashes what comes before the next label, and skips the label.
    while let Some(start) = rest.find(LABEL) {
        rest[..start].hash(&mut hasher);
        let after = &rest[start + LABEL.len()..];
        rest = after.find('"').map_or("", |end| &after[end + 1..]);
    }
    rest.hash(&mut hasher);
    hasher.finish()
}
