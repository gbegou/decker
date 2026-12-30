//! A presentation as the files of an edition have it: what [`decker_doc::Printed`] is for slides.
//!
//! An edition of a presentation is some of its slides. [`Presentation::printed`] makes a copy with these alone, so that
//! an exporter writes all the slides it is given and asks nothing of any. Three things of the others stay, because the
//! audience sees them: the numbers of the slides that are kept, which are counted over all of them, and the name of a
//! section whose first slide is left out.

use std::borrow::Cow;
use std::collections::BTreeSet;

use decker_doc::{
    usual_of_slides, Asked, Audience, Edition, Kept, Metadata, Printed, Prints, EVERYTHING, HANDOUT, TALK,
};
use decker_science::Values;

use crate::editions::{number_in, Output};
use crate::element::{Element, ElementKind};
use crate::operation::Operation;
use crate::presentation::Presentation;
use crate::sheets::SlidesPdf;
use crate::slide::{Slide, SlideId};

impl Prints for Presentation {
    fn title_block(&self) -> &Metadata {
        &self.meta
    }

    fn numbered(&self, values: &Values) -> Cow<'_, Presentation> {
        self.with_values(values)
    }
}

impl SlidesPdf {
    /// Who it is for, which says its edition without a choice; nobody for every slide.
    fn audience(self) -> Option<Audience> {
        match self {
            SlidesPdf::Talk | SlidesPdf::Notes => Some(Audience::Watches),
            SlidesPdf::Handout | SlidesPdf::Sheets(_) => Some(Audience::Reads),
            SlidesPdf::Everything => None,
        }
    }
}

impl Presentation {
    /// The presentation as a file has it: the slides of the edition asked for or, without one, of the edition that `of`
    /// is made of. The speaker's notes are on paper: without an edition, they have the slides of the talk and those of
    /// the handout between them.
    ///
    /// # Errors
    ///
    /// A sentence: it has no such edition, no slide is in it, or its values cannot be read.
    ///
    /// ```
    /// use decker_doc::{Asked, Edition};
    /// use decker_slides::{slide_label, Presentation, SlideAttrs, SlidesPdf};
    ///
    /// let mut talk = Presentation::new();
    /// for only in ["", "short", "draft", ""] {
    ///     talk.push_slide(SlideAttrs { only: decker_doc::tags_in([only]), ..SlideAttrs::default() });
    /// }
    /// talk.meta.editions = vec![Edition { id: "short".into(), shows: vec!["short".into()], ..Edition::default() }];
    /// let asked = |edition| talk.printed(SlidesPdf::Talk, Asked { edition, ..Asked::default() });
    /// assert_eq!(asked(None)?.with_names().slides().len(), 2);
    /// assert_eq!(asked(Some("short"))?.with_names().slides().len(), 3);
    /// assert_eq!(asked(Some("long")).unwrap_err(),
    ///            "The presentation has no edition \"long\". It has: talk, handout, short, all.");
    /// # Ok::<(), String>(())
    /// ```
    pub fn printed<'a>(&'a self, of: SlidesPdf, asked: Asked<'a>) -> Result<Printed<'a, Presentation>, String> {
        let chosen = asked.edition.filter(|id| !id.is_empty());
        let id = chosen.unwrap_or(of.audience().map_or(EVERYTHING, usual_of_slides));
        let editions = self.editions();
        let Some(edition) = editions.iter().find(|edition| edition.id == id) else {
            let known: Vec<&str> = editions.iter().map(|edition| edition.id.as_str()).collect();
            return Err(format!("The presentation has no edition \"{id}\". It has: {}.", known.join(", ")));
        };
        let has = |shows: &[String]| self.slides().iter().any(|slide| slide.attrs.readers().are_of(shows));
        let has_some =
            if id == EVERYTHING { chosen.is_none() || !self.slides().is_empty() } else { has(&edition.shows) };
        if !has_some {
            return Err(no_slide(id));
        }
        let values = asked.values_of(edition)?;
        let mut shows = edition.shows.clone();
        if chosen.is_none() && of == SlidesPdf::Notes {
            shows.push(HANDOUT.to_string());
        }
        let content = if id == EVERYTHING { Cow::Borrowed(self) } else { self.keeping(&shows, edition) };
        let is_less = content.slides().len() < self.slides().len();
        let only_there = is_less.then(|| self.named().but_for(&content.named()));
        Ok(Printed::from_kept(Kept { content, only_there, said: Vec::new() }, values, &asked))
    }

    /// The slides that show one of these tags alone, without their tags, and nothing that is said of the others;
    /// itself when that is what it is.
    fn keeping(&self, shows: &[String], edition: &Edition) -> Cow<'_, Presentation> {
        let is_kept = |slide: &Slide| slide.attrs.readers().are_of(shows);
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
    fn picture_files(&self) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        self.slides().iter().for_each(|slide| gather_pictures(&slide.elements, &mut found));
        self.layouts().iter().for_each(|layout| gather_pictures(&layout.elements, &mut found));
        self.themes().iter().for_each(|theme| gather_pictures(&theme.elements, &mut found));
        found
    }
}

/// Says that an edition has no slide: a file of it would still be one empty page, since Typst always makes one.
fn no_slide(id: &str) -> String {
    let (name, only) = match id {
        TALK => ("talk", "Talk only"),
        HANDOUT => ("handout", "Handout only"),
        own => return format!("No slide is in the edition \"{own}\"."),
    };
    format!("No slide is in the {name}. Set Show in to Talk and handout, or {only}, for a slide.")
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
    use decker_doc::{Asked, Edition};

    use crate::{slide_label, Presentation, SlideAttrs, SlidesPdf};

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
    fn told(all: &Presentation, of: SlidesPdf, edition: Option<&str>) -> String {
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
        assert_eq!(told(&all, SlidesPdf::Talk, None), "1A 2B 3D");
        assert_eq!(told(&all, SlidesPdf::Handout, None), "1A 2.1B 3D");
        assert_eq!(told(&all, SlidesPdf::Notes, None), "1A 2B 2.1B 3D");
        assert_eq!(told(&all, SlidesPdf::Notes, Some("talk")), "1A 2B 3D");
        assert_eq!(told(&all, SlidesPdf::Handout, Some("short")), "1A 2D 3D");
        assert_eq!(told(&all, SlidesPdf::Handout, Some("all")), "1A 2B 2.1B -C -D 3D");
    }

    #[test]
    fn a_file_without_a_slide_is_refused() {
        let all = slides(&[("talk", "")]);
        let refused = |edition| all.printed(SlidesPdf::Handout, Asked { edition, ..Asked::default() }).err();
        assert!(refused(None).is_some_and(|why| why.starts_with("No slide is in the handout.")));
        assert_eq!(refused(Some("short")).as_deref(), Some("No slide is in the edition \"short\"."));
        assert_eq!(refused(Some("talk")), None);
    }
}
