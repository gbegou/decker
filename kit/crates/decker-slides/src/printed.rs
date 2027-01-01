//! A presentation as the files of an edition have it: what [`decker_doc::Printed`] is for slides.
//!
//! An edition of a presentation is some of its slides. [`Presentation::printed`] makes a copy with these alone, so that
//! an exporter writes all the slides it is given and asks nothing of any. Three things of the others stay, because the
//! audience sees them: the numbers of the slides that are kept, which are counted over all of them, and the name of a
//! section whose first slide is left out.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use decker_doc::{
    usual_of_slides, Asked, Audience, BlockId, Diagnostic, Edition, Kept, Metadata, Place, Printed, Prints, EVERYTHING,
    HANDOUT, TALK,
};
use decker_science::Values;

use crate::editions::{number_in, Output, DRAFT};
use crate::element::{Element, ElementKind};
use crate::operation::Operation;
use crate::presentation::Presentation;
use crate::slide::{Slide, SlideId};

impl Prints for Presentation {
    fn title_block(&self) -> &Metadata {
        &self.meta
    }

    fn numbered(&self, values: &Values, _: &BTreeMap<BlockId, f64>) -> Cow<'_, Presentation> {
        self.with_values(values)
    }
}

impl Presentation {
    /// The presentation as a file has it: the slides of the edition asked for or, without one, of the edition that this
    /// audience has.
    ///
    /// # Errors
    ///
    /// A sentence: it has no such edition, no slide is in it, or its values cannot be read.
    ///
    /// ```
    /// use decker_doc::{Asked, Audience, Edition};
    /// use decker_slides::{slide_label, Presentation, SlideAttrs};
    ///
    /// let mut talk = Presentation::new();
    /// for only in ["", "short", "draft", ""] {
    ///     talk.push_slide(SlideAttrs { only: decker_doc::tags_in([only]), ..SlideAttrs::default() });
    /// }
    /// talk.meta.editions = vec![Edition { id: "short".into(), shows: vec!["short".into()], ..Edition::default() }];
    /// let asked = |edition| talk.printed(Audience::Watches, Asked { edition, ..Asked::default() });
    /// assert_eq!(asked(None)?.with_names().slides().len(), 2);
    /// assert_eq!(asked(Some("short"))?.with_names().slides().len(), 3);
    /// assert_eq!(asked(Some("long")).unwrap_err(),
    ///            "The presentation has no edition \"long\". It has: talk, handout, short, all.");
    /// # Ok::<(), String>(())
    /// ```
    pub fn printed<'a>(&'a self, audience: Audience, asked: Asked<'a>) -> Result<Printed<'a, Presentation>, String> {
        let chosen = asked.edition.filter(|id| !id.is_empty());
        let id = chosen.unwrap_or(usual_of_slides(audience));
        let editions = self.editions();
        let Some(edition) = editions.iter().find(|edition| edition.id == id) else {
            let known: Vec<&str> = editions.iter().map(|edition| edition.id.as_str()).collect();
            return Err(format!("The presentation has no edition \"{id}\". It has: {}.", known.join(", ")));
        };
        let has = |shows: &[String]| self.slides().iter().any(|slide| slide.attrs.readers().are_of(shows));
        if id != EVERYTHING && !has(&edition.shows) {
            return Err(no_slide(id));
        }
        let values = asked.values_of(edition)?;
        let content = if id == EVERYTHING { Cow::Borrowed(self) } else { self.keeping(edition) };
        let is_less = content.slides().len() < self.slides().len();
        let only_there = is_less.then(|| self.named().but_for(&content.named()));
        let said = if is_less { self.slides_left_out(edition) } else { Vec::new() };
        Ok(Printed::from_kept(Kept { content, only_there, said }, values, &asked))
    }

    /// Every slide, drafts too, without values nor notations: to look at a presentation as it is.
    pub fn every_slide(&self) -> Printed<'_, Presentation> {
        let kept = Kept { content: Cow::Borrowed(self), only_there: None, said: Vec::new() };
        Printed::from_kept(kept, Arc::default(), &Asked::default())
    }

    /// The slides of an edition alone, without their tags, and nothing that is said of the others;
    /// itself when that is what it is.
    fn keeping(&self, edition: &Edition) -> Cow<'_, Presentation> {
        let is_kept = |slide: &Slide| slide.attrs.readers().are_of(&edition.shows);
        if self.meta.editions.is_empty() && self.slides().iter().all(|slide| slide.attrs.only.is_empty()) {
            return Cow::Borrowed(self);
        }
        let mut made = self.clone();
        // An edition of the presentation's own counts its own slides, and nothing is to be kept for it.
        let outputs: Vec<Output> = match edition.id.as_str() {
            TALK => vec![Output::Talk, Output::Handout],
            HANDOUT => vec![Output::Handout],
            _ => Vec::new(),
        };
        let number = |(rank, slide): (usize, &Slide)| {
            Some((slide.id, outputs.iter().find_map(|output| number_in(self, rank, *output))?))
        };
        made.kept_numbers =
            self.slides().iter().enumerate().filter(|(_, slide)| is_kept(slide)).filter_map(number).collect();
        made.sections_kept(is_kept);
        let gone: Vec<SlideId> = self.slides().iter().filter(|slide| !is_kept(slide)).map(|slide| slide.id).collect();
        for slide in &gone {
            // It is there: it was just found.
            let _ = made.apply(Operation::RemoveSlide { slide: *slide });
        }
        // The names of the editions and the tags would tell that there are others.
        made.meta.editions.clear();
        made.slides_mut().iter_mut().for_each(|slide| slide.attrs.only.clear());
        if !gone.is_empty() {
            // Nor what the title block knows of the pictures that only they show.
            let (before, still) = (self.picture_files(), made.picture_files());
            made.meta.pictures.retain(|one| still.contains(&one.file) || !before.contains(&one.file));
            // Comments and proposals are for those who write the presentation.
            made.review = crate::review::Review::default();
            made.put_right.clear();
        }
        Cow::Owned(made)
    }

    /// What to say of the slides that an edition leaves out: how many there are, and why. The drafts are counted apart:
    /// the others are in some other edition, a draft is in none until its tag is taken off.
    fn slides_left_out(&self, edition: &Edition) -> Vec<Diagnostic> {
        let gone = self.slides().iter().filter(|slide| !slide.attrs.readers().are_of(&edition.shows));
        // `partition` shares them between two lists, by the answer to the question.
        let (drafts, others): (Vec<&Slide>, Vec<&Slide>) =
            gone.partition(|slide| slide.attrs.only.iter().all(|tag| tag == DRAFT));
        let of_drafts = match drafts.len() {
            0 => None,
            1 => Some(String::from("One draft slide was left out.")),
            count => Some(format!("{count} draft slides were left out.")),
        };
        let of_others = match (others.len(), edition.id.as_str()) {
            (0, _) => None,
            (1, TALK) => Some(String::from("One slide was left out: it isn't in the talk.")),
            (count, TALK) => Some(format!("{count} slides were left out: they aren't in the talk.")),
            (1, HANDOUT) => Some(String::from("One slide was left out: it isn't in the handout.")),
            (count, HANDOUT) => Some(format!("{count} slides were left out: they aren't in the handout.")),
            (1, _) => Some(format!("One slide was left out: it isn't in the edition \"{}\".", edition.title())),
            (count, _) => {
                Some(format!("{count} slides were left out: they aren't in the edition \"{}\".", edition.title()))
            }
        };
        let note = |message| Diagnostic::note("edition.left-out", Place::Document, message);
        of_others.into_iter().chain(of_drafts).map(note).collect()
    }

    /// Before slides are left out, has the first one that stays in a section say its name.
    fn sections_kept(&mut self, is_kept: impl Fn(&Slide) -> bool) {
        // What slides that go have said, and no slide that stays has yet.
        let (mut section, mut subsection) = (None, None);
        for slide in self.slides_mut() {
            let stays = is_kept(slide);
            let attrs = &mut slide.attrs;
            if attrs.section.is_some() {
                (section, subsection) = (attrs.section.clone(), None);
            }
            if attrs.subsection.is_some() {
                subsection.clone_from(&attrs.subsection);
            }
            if stays {
                attrs.section = section.take();
                attrs.subsection = subsection.take();
            }
        }
    }

    /// The files of the pictures its slides, its layouts and its themes show.
    #[must_use]
    pub fn picture_files(&self) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        self.slides().iter().for_each(|slide| gather_pictures(&slide.elements, &mut found));
        self.layouts().iter().for_each(|layout| gather_pictures(&layout.elements, &mut found));
        self.themes().iter().for_each(|theme| gather_pictures(&theme.elements, &mut found));
        found
    }
}

/// Says that an edition has no slide: a file of it would still be one empty page, since Typst always makes one.
fn no_slide(id: &str) -> String {
    match id {
        TALK | HANDOUT => format!("No slide is in the {id}. Under Show in, choose {id} for a slide, or nothing."),
        own => format!("No slide is in the edition \"{own}\"."),
    }
}

/// Adds the files of the pictures among some elements, those in groups too.
fn gather_pictures(elements: &[Element], found: &mut BTreeSet<String>) {
    for element in elements {
        if let ElementKind::Picture(picture) = &element.kind {
            found.insert(picture.picture.source.clone());
        }
        gather_pictures(element.kind.children(), found);
    }
}

#[cfg(test)]
mod tests {
    use decker_doc::{Asked, Audience, Edition};

    use crate::{slide_label, Presentation, SlideAttrs};

    /// A presentation of slides with these tags and sections.
    fn slides(all: &[(&str, &str)]) -> Presentation {
        let mut made = Presentation::new();
        for (tags, section) in all {
            let section = (!section.is_empty()).then(|| section.to_string());
            made.push_slide(SlideAttrs { only: decker_doc::tags_in([tags]), section, ..SlideAttrs::default() });
        }
        let shows = vec!["short".to_string()];
        made.meta.editions = vec![Edition { id: "short".into(), shows, ..Edition::default() }];
        made
    }

    /// The numbers and the sections of the slides of a file.
    fn told(all: &Presentation, of: Audience, edition: Option<&str>) -> String {
        let printed = all.printed(of, Asked { edition, ..Asked::default() }).expect("slides");
        let made = printed.with_names();
        assert!(edition == Some("all") || made.slides().iter().all(|slide| slide.attrs.only.is_empty()));
        let one = |rank| {
            format!("{}{}", slide_label(made, rank).unwrap_or("-".into()), made.section_of(rank).0.unwrap_or(""))
        };
        (0..made.slides().len()).map(one).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_file_has_the_slides_of_its_edition_with_the_numbers_they_have_among_all() {
        let all = slides(&[("", "A"), ("talk", "B"), ("handout", ""), ("draft", "C"), ("short", "D"), ("", "")]);
        assert_eq!(told(&all, Audience::Watches, None), "1A 2B 3D");
        assert_eq!(told(&all, Audience::Reads, None), "1A 2.1B 3D");
        assert_eq!(told(&all, Audience::Reads, Some("short")), "1A 2D 3D");
        assert_eq!(told(&all, Audience::Reads, Some("all")), "1A 2B 2.1B -C -D 3D");
    }

    #[test]
    fn a_file_says_how_many_slides_it_leaves_out_and_why() {
        let all = slides(&[("", ""), ("talk", ""), ("handout", ""), ("short", ""), ("draft", ""), ("draft", "")]);
        let said = |edition| {
            let printed = all.printed(Audience::Reads, Asked { edition, ..Asked::default() }).expect("slides");
            printed.left_out().iter().map(|one| one.message.clone()).collect::<Vec<_>>()
        };
        let drafts = "2 draft slides were left out.";
        assert_eq!(said(None), ["2 slides were left out: they aren't in the handout.", drafts]);
        assert_eq!(said(Some("short")), ["2 slides were left out: they aren't in the edition \"short\".", drafts]);
        assert!(said(Some("all")).is_empty());
        let one = slides(&[("", ""), ("handout", ""), ("draft", "")]);
        let printed = one.printed(Audience::Watches, Asked::default()).expect("slides");
        let found: Vec<&str> = printed.left_out().iter().map(|one| one.message.as_str()).collect();
        assert_eq!(found, ["One slide was left out: it isn't in the talk.", "One draft slide was left out."]);
    }

    #[test]
    fn a_file_without_a_slide_is_refused() {
        let all = slides(&[("talk", "")]);
        let refused = |edition| all.printed(Audience::Reads, Asked { edition, ..Asked::default() }).err();
        assert!(refused(None).is_some_and(|why| why.starts_with("No slide is in the handout.")));
        assert_eq!(refused(Some("short")).as_deref(), Some("No slide is in the edition \"short\"."));
        assert_eq!(refused(Some("talk")), None);
    }
}
