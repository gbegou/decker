//! What slides and layouts need when they go from one presentation to another.
//!
//! Slides do not stand alone: they name pictures and videos of their folder, entries of its
//! bibliography, notations; their layouts and themes; and they are drawn for one size of
//! slide. This module says what a set of elements needs ([`Needs`]) and adapts it: other
//! names for its files ([`rename_files`]), another size (`fit`). Which layouts and themes
//! go along, and under which names, is the business of the commands (`edit/reuse.rs`);
//! copying files is the session's (`decker-session`), since nothing here touches the disk.

use std::collections::{BTreeMap, BTreeSet};

use decker_doc::PictureInfo;
use decker_text::{InlineKind, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::edit::refresh;
use crate::element::{Element, ElementKind};
use crate::geometry::{Rect, Size};
use crate::presentation::Presentation;
use crate::slide::Slide;
use crate::style::Style;
use crate::text::TextBody;
use crate::theme::{Layout, Placeholder, Theme};

/// Which look slides brought from another presentation have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum BroughtFormatting {
    /// The formatting of this presentation: its layouts of the same names. A slide whose layout has
    /// no namesake here keeps its own formatting: in another theme its colors would mean something
    /// else, and what its layout repeats would be drawn over what ours does.
    #[default]
    Ours,
    /// The formatting they had: their layouts and themes come along.
    Theirs,
}

/// Slides taken from a presentation, with the layouts and the themes they use, or a
/// presentation's whole design (no slides).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Brought {
    /// The slides, in their order.
    pub slides: Vec<Slide>,
    /// The layouts they use, or all of them.
    pub layouts: Vec<Layout>,
    /// The themes of those layouts, and those used as layouts.
    pub themes: Vec<Theme>,
    /// The size of slide all of it was drawn for.
    pub size: Size,
    /// A file of entries to add to the bibliography of the presentation they go to, when it
    /// has none to put the entries they cite in.
    pub bibliography: Option<String>,
    /// What is known of the pictures they show: captions and credits.
    pub pictures: Vec<PictureInfo>,
}

impl Brought {
    /// The slides of some ranks (from 0, in the order of the presentation; a rank it does
    /// not have is left out), with the layouts and themes they use.
    pub fn slides(presentation: &Presentation, ranks: &[usize]) -> Brought {
        let chosen = presentation.slides().iter().enumerate().filter(|(rank, _)| ranks.contains(rank));
        let slides: Vec<Slide> = chosen.map(|(_, slide)| slide.clone()).collect();
        let used: BTreeSet<&str> = slides.iter().filter_map(|slide| slide.attrs.layout.as_deref()).collect();
        let layouts: Vec<Layout> =
            presentation.layouts().iter().filter(|layout| used.contains(layout.name.as_str())).cloned().collect();
        let of_layouts: BTreeSet<&str> = layouts.iter().filter_map(|layout| layout.theme.as_deref()).collect();
        let needed = |theme: &&Theme| used.contains(theme.name.as_str()) || of_layouts.contains(theme.name.as_str());
        let themes = presentation.themes().iter().filter(needed).cloned().collect();
        Brought { themes, size: presentation.settings.size, layouts, slides, bibliography: None, pictures: Vec::new() }
            .knowing(presentation)
    }

    /// The part that keeps its formatting when the slides go to `presentation` and take its layouts:
    /// the layouts and themes the slides use that have no namesake there, and the themes of those
    /// layouts. No slide is in it.
    pub fn unmatched(&self, presentation: &Presentation) -> Brought {
        let has = |name: &str| presentation.own_name(name).is_some();
        let used = |name: &str| self.slides.iter().any(|slide| slide.attrs.layout.as_deref() == Some(name));
        let layouts: Vec<Layout> = self.layouts.iter().filter(|layout| !has(&layout.name)).cloned().collect();
        let of_layouts = |name: &str| layouts.iter().any(|layout| layout.theme.as_deref() == Some(name));
        let kept = |theme: &&Theme| of_layouts(&theme.name) || (used(&theme.name) && !has(&theme.name));
        let themes = self.themes.iter().filter(kept).cloned().collect();
        Brought { slides: Vec::new(), layouts, themes, bibliography: None, pictures: Vec::new(), ..self.clone() }
    }

    /// How many of the slides keep their formatting then.
    pub fn count_unmatched(&self, presentation: &Presentation) -> usize {
        let unmatched = |name: &String| {
            let known = self.layouts.iter().any(|layout| layout.name == *name)
                || self.themes.iter().any(|theme| theme.name == *name);
            known && presentation.own_name(name).is_none()
        };
        self.slides.iter().filter(|slide| slide.attrs.layout.as_ref().is_some_and(unmatched)).count()
    }

    /// The design of a presentation: every layout and theme, no slide.
    pub fn design(presentation: &Presentation) -> Brought {
        Brought {
            slides: Vec::new(),
            layouts: presentation.layouts().to_vec(),
            themes: presentation.themes().to_vec(),
            size: presentation.settings.size,
            bibliography: None,
            pictures: Vec::new(),
        }
        .knowing(presentation)
    }

    /// The same, with what `presentation` knows of the pictures shown.
    fn knowing(mut self, presentation: &Presentation) -> Brought {
        let files = self.needs().files;
        let known = presentation.meta.pictures.iter().filter(|info| files.contains(&info.file));
        self.pictures = known.cloned().collect();
        self
    }

    /// A presentation of this design with no slide: what a file of layouts holds.
    pub fn into_presentation(self) -> Presentation {
        let mut presentation = Presentation::new();
        presentation.settings.size = self.size;
        presentation.meta.pictures = self.pictures;
        // The ids of the elements are those of the other presentation: new ones are given, or
        // those of the first slide added would be taken already.
        for mut theme in self.themes {
            refresh(&mut presentation, &mut theme.elements);
            presentation.push_theme(theme);
        }
        for mut layout in self.layouts {
            refresh(&mut presentation, &mut layout.elements);
            presentation.push_layout(layout);
        }
        presentation
    }

    /// Every list of elements: of the slides, the layouts, the themes.
    fn elements_mut(&mut self) -> impl Iterator<Item = &mut Vec<Element>> {
        let slides = self.slides.iter_mut().map(|slide| &mut slide.elements);
        let layouts = self.layouts.iter_mut().map(|layout| &mut layout.elements);
        slides.chain(layouts).chain(self.themes.iter_mut().map(|theme| &mut theme.elements))
    }

    /// What all of it needs of its folder.
    pub fn needs(&self) -> Needs {
        let mut needs = Needs::default();
        for slide in &self.slides {
            needs.of_elements(&slide.elements);
            needs.of_text(&slide.notes);
        }
        self.layouts.iter().for_each(|layout| needs.of_elements(&layout.elements));
        self.themes.iter().for_each(|theme| needs.of_elements(&theme.elements));
        needs
    }

    /// Gives files other names, wherever they are named (see [`Needs::files`] and
    /// [`Needs::quoted`]).
    pub fn rename_files(&mut self, names: &BTreeMap<String, String>) {
        self.elements_mut().for_each(|elements| rename_files(elements, names));
        for info in &mut self.pictures {
            if let Some(new) = names.get(&info.file) {
                info.file.clone_from(new);
            }
        }
    }

    /// Gives entries other keys, wherever they are cited (see [`Needs::entries`]).
    pub fn rename_entries(&mut self, keys: &BTreeMap<String, String>) {
        if keys.is_empty() {
            return;
        }
        self.slides.iter_mut().for_each(|slide| rename_entries(&mut slide.notes, keys));
        self.elements_mut().for_each(|elements| rename_entries_in(elements, keys));
    }

    /// Fits all of it to slides of another size: made larger or smaller as one, its
    /// proportions kept, and put in the middle.
    pub fn fit(&mut self, size: Size) {
        if self.size == size || self.size.width <= 0.0 || self.size.height <= 0.0 {
            return;
        }
        let fit = Fit::between(self.size, size);
        self.elements_mut().flat_map(|elements| elements.iter_mut()).for_each(|element| fit.element(element));
        for layout in &mut self.layouts {
            fit.design(&mut layout.style, &mut layout.placeholders);
        }
        for theme in &mut self.themes {
            fit.design(&mut theme.style, &mut theme.placeholders);
        }
        self.size = size;
    }
}

/// What elements need of the folder of their presentation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Needs {
    /// The files they name: pictures, videos, the pictures shown before videos.
    pub files: BTreeSet<String>,
    /// The words between double quotes in their Typst markup, among which are the files
    /// it reads (`image("tank.png")`).
    pub quoted: BTreeSet<String>,
    /// The entries they cite, by key.
    pub entries: BTreeSet<String>,
    /// The acronyms they use, by name.
    pub acronyms: BTreeSet<String>,
    /// The sources of their formulas and of their Typst markup, where notations and
    /// definitions are used by name.
    pub sources: Vec<String>,
}

impl Needs {
    /// Adds what some elements need.
    fn of_elements(&mut self, elements: &[Element]) {
        for element in elements {
            for part in element.kind.parts() {
                if let Some(text) = element.kind.text(&part) {
                    self.of_text(text);
                }
            }
            match &element.kind {
                ElementKind::Picture(picture) => drop(self.files.insert(picture.picture.source.clone())),
                ElementKind::Video(video) => {
                    self.files.insert(video.source.clone());
                    self.files.extend(video.poster.clone());
                }
                ElementKind::Formula(formula) => self.sources.push(formula.source.clone()),
                ElementKind::Typst(typst) => {
                    self.quoted.extend(quoted(&typst.source));
                    self.sources.push(typst.source.clone());
                }
                _ => {}
            }
            self.of_elements(element.kind.children());
        }
    }

    /// Adds what a text needs, its notes included.
    fn of_text(&mut self, text: &Text) {
        for inline in text.inlines() {
            match &inline.kind {
                InlineKind::Math(math) => self.sources.push(math.source.clone()),
                InlineKind::Note(note) => self.of_text(&note.content),
                InlineKind::Citation(citation) => {
                    self.entries.extend(citation.items.iter().map(|item| item.key.clone()))
                }
                InlineKind::Acronym(acronym) => drop(self.acronyms.insert(acronym.key.clone())),
                _ => {}
            }
        }
    }
}

/// The words between double quotes of a Typst source, those with an escape left out: no
/// name of a file needs one.
fn quoted(source: &str) -> Vec<String> {
    source
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|word| !word.is_empty() && !word.contains('\\'))
        .map(String::from)
        .collect()
}

/// Gives the files named by elements other names, in their Typst markup too.
fn rename_files(elements: &mut [Element], names: &BTreeMap<String, String>) {
    let rename = |name: &mut String| {
        if let Some(new) = names.get(name) {
            name.clone_from(new);
        }
    };
    for element in elements {
        match &mut element.kind {
            ElementKind::Picture(picture) => rename(&mut picture.picture.source),
            ElementKind::Video(video) => {
                rename(&mut video.source);
                video.poster.iter_mut().for_each(rename);
            }
            ElementKind::Typst(typst) => {
                for (old, new) in names {
                    typst.source = typst.source.replace(&format!("\"{old}\""), &format!("\"{new}\""));
                }
            }
            ElementKind::Group(group) => rename_files(&mut group.elements, names),
            _ => {}
        }
    }
}

/// Gives the entries cited in elements other keys.
fn rename_entries_in(elements: &mut [Element], keys: &BTreeMap<String, String>) {
    for element in elements {
        for part in element.kind.parts() {
            if let Some(text) = element.kind.text_mut(&part) {
                rename_entries(text, keys);
            }
        }
        if let ElementKind::Group(group) = &mut element.kind {
            rename_entries_in(&mut group.elements, keys);
        }
    }
}

/// Gives the entries cited in a text, and in its notes, other keys.
fn rename_entries(text: &mut Text, keys: &BTreeMap<String, String>) {
    for place in 0..text.len() {
        match text.atom_at_mut(place) {
            Some(InlineKind::Citation(citation)) => {
                for item in &mut citation.items {
                    if let Some(new) = keys.get(&item.key) {
                        item.key.clone_from(new);
                    }
                }
            }
            Some(InlineKind::Note(note)) => rename_entries(&mut note.content, keys),
            _ => {}
        }
    }
}

/// How things drawn for slides of one size are put on slides of another.
pub(crate) struct Fit {
    /// How much larger or smaller they are.
    scale: f64,
    /// How far they are moved, in points of the new slide.
    left: f64,
    /// How far down.
    top: f64,
}

impl Fit {
    /// The largest that fits, in the middle.
    pub(crate) fn between(from: Size, to: Size) -> Fit {
        let scale = (to.width / from.width).min(to.height / from.height);
        Fit { scale, left: (to.width - from.width * scale) / 2.0, top: (to.height - from.height * scale) / 2.0 }
    }

    /// A rectangle of the slide.
    fn rect(&self, rect: &mut Rect) {
        *rect = Rect::new(
            self.left + rect.x * self.scale,
            self.top + rect.y * self.scale,
            rect.width * self.scale,
            rect.height * self.scale,
        );
    }

    /// A size of text, when one is set.
    fn length(&self, length: &mut Option<f64>) {
        *length = length.map(|length| length * self.scale);
    }

    /// The sizes of the paragraphs of a text, and the space around them.
    fn body(&self, body: &mut TextBody) {
        for paragraph in &mut body.paragraphs {
            self.length(&mut paragraph.size);
            self.length(&mut paragraph.space_before);
            self.length(&mut paragraph.space_after);
        }
    }

    /// What a layout or a theme says besides its elements: the size of its text, and its placeholders.
    pub(crate) fn design(&self, style: &mut Style, placeholders: &mut [Placeholder]) {
        self.length(&mut style.size);
        placeholders.iter_mut().for_each(|placeholder| self.placeholder(placeholder));
    }

    /// A placeholder of a layout, with the size of its text.
    fn placeholder(&self, placeholder: &mut Placeholder) {
        placeholder.rect.iter_mut().for_each(|rect| self.rect(rect));
        let style = &mut placeholder.style;
        self.length(&mut style.size);
        self.length(&mut style.space_before);
        self.length(&mut style.space_after);
        style.levels.iter_mut().for_each(|level| self.length(&mut level.size));
    }

    /// An element of a slide, with the places its builds bring it to.
    pub(crate) fn element(&self, element: &mut Element) {
        self.rect(&mut element.attrs.rect);
        element.attrs.steps.iter_mut().filter_map(|step| step.changes.rect.as_mut()).for_each(|rect| self.rect(rect));
        self.texts(&mut element.kind);
    }

    /// The sizes of the texts of an element, and of those inside a group (whose places are
    /// fractions of it: they follow).
    fn texts(&self, kind: &mut ElementKind) {
        match kind {
            ElementKind::Text(text) => self.body(&mut text.body),
            ElementKind::Shape(shape) => self.body(&mut shape.body),
            ElementKind::Table(table) => self.length(&mut table.size),
            ElementKind::Formula(formula) => self.length(&mut formula.size),
            ElementKind::Outline(outline) => self.length(&mut outline.size),
            ElementKind::References(references) => self.length(&mut references.size),
            ElementKind::Credits(credits) => self.length(&mut credits.size),
            ElementKind::Symbols(symbols) => self.length(&mut symbols.size),
            ElementKind::Group(group) => group.elements.iter_mut().for_each(|child| self.texts(&mut child.kind)),
            ElementKind::Picture(_) | ElementKind::Video(_) | ElementKind::Typst(_) => {}
        }
    }
}
