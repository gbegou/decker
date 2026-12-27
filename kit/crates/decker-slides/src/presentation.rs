//! The presentation: its slides, layouts and themes, and how its elements are found.
//!
//! [`Presentation`] is all that `presentation.toml` says, in memory: the slides, and the layouts
//! and themes that give them their style. As in a document, the content is private and changed by
//! operations only (`operation.rs`), so that every change can be undone.
//!
//! An element is found by its number wherever it is: on a slide, on a layout, on a theme, or
//! inside a group. [`Container`] says which.

use std::collections::HashMap;

use decker_doc::{Diagnostic, Metadata};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::element::{Element, ElementAttrs, ElementId, ElementKind};
use crate::geometry::{Rect, Size};
use crate::review::Review;
use crate::slide::{Slide, SlideAttrs, SlideId};
use crate::theme::{Layout, Theme};
use crate::visibility::SlideNumbers;

/// What applies to the whole presentation, apart from its title block.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Settings {
    /// The size of the slides.
    pub size: Size,
    /// Typst code put before every formula and every Typst element: definitions of one's
    /// own, imports of files of the presentation's folder. Empty for none.
    pub preamble: String,
    /// The style citations are printed in: a name Typst knows (`ieee`, `apa`) or a CSL
    /// file of the folder; empty for decker's.
    pub citation_style: String,
    /// The standard the PDF meets, as in a document's layout (`a-2b`, `ua-1`); empty for none.
    #[serde(default)]
    pub pdf_standard: String,
    /// The slides its PDF was last made of: they are proposed for the next one.
    #[serde(default)]
    pub pdf_slides: SlidesPdf,
    /// Whether the handout has the numbers of the talk.
    #[serde(default)]
    pub slide_numbers: SlideNumbers,
}

/// Which PDF of a presentation is made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum SlidesPdf {
    /// The talk: one page a click, the builds played, the slides of the talk only.
    Talk,
    /// The handout: one page a slide, every element at its place, the slides of the
    /// handout only.
    #[default]
    Handout,
    /// Every slide, drafts too, one page a slide, numbered as in the editor: to
    /// proofread.
    Everything,
    /// The speaker's notes: one page of paper a slide of the talk, the slide and its notes
    /// under it.
    Notes,
}

impl SlidesPdf {
    /// Each choice and its word in the file.
    const WORDS: [(SlidesPdf, &'static str); 4] = [
        (SlidesPdf::Talk, "talk"),
        (SlidesPdf::Handout, "handout"),
        (SlidesPdf::Everything, "everything"),
        (SlidesPdf::Notes, "notes"),
    ];

    /// Its word in the file; none for the handout, which is what a file that says nothing means.
    pub(crate) fn word(self) -> String {
        let word = SlidesPdf::WORDS.iter().find(|(one, _)| *one == self && self != SlidesPdf::default());
        word.map(|(_, word)| (*word).to_string()).unwrap_or_default()
    }

    /// The choice a word of the file stands for; the handout for an unknown one: a proposal is
    /// not worth refusing a file for.
    pub(crate) fn of_word(word: &str) -> SlidesPdf {
        SlidesPdf::WORDS.iter().find(|(_, one)| *one == word).map(|(one, _)| *one).unwrap_or_default()
    }
}

/// Where an element is kept: the list it is in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum Container {
    /// A slide.
    Slide(SlideId),
    /// A group, inside which rectangles are fractions of the group's.
    Group(ElementId),
    /// A layout, by name.
    Layout(String),
    /// A theme, by name.
    Theme(String),
}

/// A section or a subsection of the presentation, as the outline and the presenter list them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Section {
    /// 1 for a section, 2 for a subsection.
    pub level: u8,
    /// Its title.
    pub title: String,
    /// The rank of the slide it starts at, from 0.
    pub slide: usize,
}

/// A presentation.
///
/// The slides, layouts and themes are private: they change only through the operations
/// (`operation.rs`), which keep every id unique, or while the presentation is built
/// ([`Presentation::push_slide`] and the like). Read them with [`Presentation::slides`],
/// [`Presentation::layouts`] and [`Presentation::themes`].
///
/// Two presentations are equal when they say the same: the count that gives new ids is
/// not compared, since undoing a change does not give its ids back.
///
/// A presentation travels to a window as JSON, whole, when it is opened; after that the
/// window follows the operations.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Presentation {
    /// The title block: title, authors, date, language, bibliography. It is the document's
    /// own, so that a talk and its paper say who wrote them the same way.
    pub meta: Metadata,
    /// The size of the slides and what applies to all of them.
    pub settings: Settings,
    /// The themes.
    themes: Vec<Theme>,
    /// The layouts.
    layouts: Vec<Layout>,
    /// The slides, in order.
    slides: Vec<Slide>,
    /// The comments, and the changes that wait for a decision (see `review.rs`).
    #[serde(default)]
    pub review: Review,
    /// What was written in the file and could not be used, such as slides 0 points wide, with what
    /// is used instead: for the person to see. Empty for a presentation that was not just read.
    #[serde(skip)]
    pub put_right: Vec<Diagnostic>,
    /// The last id given to a slide or an element. It travels with the rest, so that a
    /// presentation sent and received back still gives ids nothing has.
    next_id: u64,
}

impl PartialEq for Presentation {
    /// Compares what the presentations hold; `next_id` and `put_right` are left out.
    fn eq(&self, other: &Presentation) -> bool {
        self.meta == other.meta
            && self.settings == other.settings
            && self.themes == other.themes
            && self.layouts == other.layouts
            && self.slides == other.slides
            && self.review == other.review
    }
}

impl Presentation {
    /// An empty presentation, of 16:9 slides.
    pub fn new() -> Presentation {
        Presentation::default()
    }

    /// The slides, in order.
    pub fn slides(&self) -> &[Slide] {
        &self.slides
    }

    /// The layouts.
    pub fn layouts(&self) -> &[Layout] {
        &self.layouts
    }

    /// The themes.
    pub fn themes(&self) -> &[Theme] {
        &self.themes
    }

    /// A slide by its id.
    pub fn slide(&self, id: SlideId) -> Option<&Slide> {
        self.slides.iter().find(|slide| slide.id == id)
    }

    /// The rank of a slide, from 0.
    pub fn slide_index(&self, id: SlideId) -> Option<usize> {
        self.slides.iter().position(|slide| slide.id == id)
    }

    /// A layout by its name.
    pub fn layout(&self, name: &str) -> Option<&Layout> {
        self.layouts.iter().find(|layout| layout.name == name)
    }

    /// A theme by its name.
    pub fn theme(&self, name: &str) -> Option<&Theme> {
        self.themes.iter().find(|theme| theme.name == name)
    }

    /// The layout here, else the theme, that has a name, whatever its capitals: how slides brought from
    /// another presentation find ours.
    pub fn own_name(&self, name: &str) -> Option<String> {
        let mut own = self.layouts.iter().map(|one| &one.name).chain(self.themes.iter().map(|one| &one.name));
        own.find(|own| own.to_lowercase() == name.to_lowercase()).cloned()
    }

    /// The layout a slide uses, put together with its theme (see [`Layout::resolved`]);
    /// `None` when it names none, or one that does not exist. A slide that names a theme
    /// uses the theme as a layout.
    pub fn layout_of(&self, slide: &Slide) -> Option<Layout> {
        self.layout_named(slide.attrs.layout.as_deref()?)
    }

    /// The layout of that name, or the theme used as one, put together with its theme; `None` when
    /// there is neither.
    pub fn layout_named(&self, name: &str) -> Option<Layout> {
        let layout = match self.layout(name) {
            Some(layout) => layout.clone(),
            None => self.theme(name)?.as_layout(),
        };
        let theme = layout.theme.as_deref().and_then(|theme| self.theme(theme));
        Some(layout.resolved(theme))
    }

    /// An element by its id, wherever it is.
    pub fn element(&self, id: ElementId) -> Option<&Element> {
        let (container, index) = self.locate(id)?;
        self.elements(&container)?.get(index)
    }

    /// Whether an element is on a slide (or in a group that is), and not of a layout or a theme.
    pub fn is_on_a_slide(&self, id: ElementId) -> bool {
        let mut at = id;
        loop {
            match self.locate(at) {
                Some((Container::Slide(_), _)) => return true,
                Some((Container::Group(group), _)) => at = group,
                _ => return false,
            }
        }
    }

    /// Where an element is: the list that holds it and its rank in that list.
    pub fn locate(&self, id: ElementId) -> Option<(Container, usize)> {
        let slides = self.slides.iter().map(|slide| (Container::Slide(slide.id), &slide.elements));
        let layouts = self.layouts.iter().map(|layout| (Container::Layout(layout.name.clone()), &layout.elements));
        let themes = self.themes.iter().map(|theme| (Container::Theme(theme.name.clone()), &theme.elements));
        for (container, elements) in slides.chain(layouts).chain(themes) {
            if let Some(found) = find_in(elements, id, container) {
                return Some(found);
            }
        }
        None
    }

    /// The elements of a container; `None` when it does not exist (or is an element that
    /// is not a group).
    pub fn elements(&self, container: &Container) -> Option<&[Element]> {
        match container {
            Container::Slide(id) => Some(&self.slide(*id)?.elements),
            Container::Layout(name) => Some(&self.layout(name)?.elements),
            Container::Theme(name) => Some(&self.theme(name)?.elements),
            Container::Group(id) => match &self.element(*id)?.kind {
                ElementKind::Group(group) => Some(&group.elements),
                _ => None,
            },
        }
    }

    /// The rectangle an element covers on its slide, in points: its own rectangle carried
    /// out of the groups it is in.
    pub fn rect_on_slide(&self, id: ElementId) -> Option<Rect> {
        let mut rect = self.element(id)?.attrs.rect;
        let mut container = self.locate(id)?.0;
        // Each turn goes one group up, until the list is not a group's.
        while let Container::Group(group) = container {
            let parent = self.element(group)?;
            rect = rect.outside(&parent.attrs.rect);
            container = self.locate(group)?.0;
        }
        Some(rect)
    }

    /// The rectangle a container's elements are placed in: the slide for slides, layouts
    /// and themes, the unit square for a group (whose elements are placed in fractions).
    pub fn frame_of(&self, container: &Container) -> Rect {
        match container {
            Container::Group(_) => Rect::UNIT,
            _ => Rect::of_size(self.settings.size),
        }
    }

    /// The sections and subsections, in the order of the slides.
    pub fn outline(&self) -> Vec<Section> {
        let mut sections = Vec::new();
        for (index, slide) in self.slides.iter().enumerate() {
            let starts = [(1, &slide.attrs.section), (2, &slide.attrs.subsection)];
            for (level, title) in starts {
                if let Some(title) = title {
                    sections.push(Section { level, title: title.clone(), slide: index });
                }
            }
        }
        sections
    }

    /// The same presentation with its ids given again from 1, in the order of the file:
    /// the elements of the themes, of the layouts, then each slide and its elements. Two
    /// presentations that say the same thing are equal once renumbered, whatever ids they
    /// had: that is how a test compares a presentation with the one read from its file.
    pub fn renumbered(&self) -> Presentation {
        let mut copy = self.clone();
        copy.next_id = 0;
        for theme in &mut copy.themes {
            renumber(&mut theme.elements, &mut copy.next_id);
        }
        for layout in &mut copy.layouts {
            renumber(&mut layout.elements, &mut copy.next_id);
        }
        for slide in &mut copy.slides {
            copy.next_id += 1;
            slide.id = SlideId(copy.next_id);
            renumber(&mut slide.elements, &mut copy.next_id);
        }
        copy.review_as_in(&self.review, self);
        copy
    }

    /// The section and the subsection a slide belongs to, by its rank.
    pub fn section_of(&self, index: usize) -> (Option<&str>, Option<&str>) {
        let mut section = None;
        let mut subsection = None;
        for slide in self.slides.iter().take(index + 1) {
            if slide.attrs.section.is_some() {
                section = slide.attrs.section.as_deref();
                subsection = None;
            }
            if slide.attrs.subsection.is_some() {
                subsection = slide.attrs.subsection.as_deref();
            }
        }
        (section, subsection)
    }
}

/// Gives new ids to elements and to those inside them, each before what it holds.
fn renumber(elements: &mut [Element], next_id: &mut u64) {
    for element in elements {
        *next_id += 1;
        element.id = ElementId(*next_id);
        if let ElementKind::Group(group) = &mut element.kind {
            renumber(&mut group.elements, next_id);
        }
    }
}

/// Where an element is among some elements and the groups inside them: the container it
/// is directly in, and its rank there. `container` is the one that holds `elements`.
fn find_in(elements: &[Element], id: ElementId, container: Container) -> Option<(Container, usize)> {
    for (index, element) in elements.iter().enumerate() {
        if element.id == id {
            return Some((container, index));
        }
        if let Some(found) = find_in(element.kind.children(), id, Container::Group(element.id)) {
            return Some(found);
        }
    }
    None
}

/// The review of a presentation that says the same with other ids.
impl Presentation {
    /// Takes the review of `other`, a presentation of the same slides with other ids: what it
    /// says of a slide or an element is said of the one at the same place here.
    pub(crate) fn review_as_in(&mut self, review: &Review, other: &Presentation) {
        let mut ids: HashMap<u64, u64> = HashMap::new();
        for (own, slide) in self.slides.iter().zip(&other.slides) {
            ids.insert(slide.id.0, own.id.0);
            let own_ids = own.elements.iter().flat_map(Element::ids);
            ids.extend(slide.elements.iter().flat_map(Element::ids).zip(own_ids).map(|(old, new)| (old.0, new.0)));
        }
        let mut review = review.clone();
        // What is only in a proposal gets an id of its own.
        review.change_ids(&mut |id| *ids.entry(id).or_insert_with(|| self.fresh_id()));
        self.review = review;
    }
}

/// Building, and what the operations need.
impl Presentation {
    /// An id nothing has yet.
    pub(crate) fn fresh_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Notes an id that is in use (of a slide or an element), so that
    /// [`Presentation::fresh_id`] never gives it: an element put back by an undo, or
    /// pasted from elsewhere, may have an id larger than any given so far.
    pub(crate) fn keep_above(&mut self, id: u64) {
        self.next_id = self.next_id.max(id);
    }

    /// Makes an element with an id nothing has, ready for
    /// [`crate::Operation::InsertElement`]. The elements inside a group must have been
    /// made by this function too.
    pub fn new_element(&mut self, attrs: ElementAttrs, kind: ElementKind) -> Element {
        Element { id: ElementId(self.fresh_id()), attrs, kind }
    }

    /// Makes an empty slide with an id nothing has, ready for
    /// [`crate::Operation::InsertSlide`].
    pub fn new_slide(&mut self, attrs: SlideAttrs) -> Slide {
        Slide { id: SlideId(self.fresh_id()), attrs, elements: Vec::new(), notes: Default::default() }
    }

    /// Adds a new empty slide at the end, and gives its id.
    ///
    /// This and the next functions build a presentation, when it is read from a file or
    /// made by a program. An open presentation is changed with operations instead, so that
    /// every change can be undone.
    pub fn push_slide(&mut self, attrs: SlideAttrs) -> SlideId {
        let slide = self.new_slide(attrs);
        let id = slide.id;
        self.slides.push(slide);
        id
    }

    /// Adds a new element at the end (at the front) of a container, and gives its id;
    /// `None` when there is no such container.
    pub fn push_element(&mut self, container: &Container, attrs: ElementAttrs, kind: ElementKind) -> Option<ElementId> {
        let element = self.new_element(attrs, kind);
        let id = element.id;
        let elements = self.elements_mut(container)?;
        elements.push(element);
        Some(id)
    }

    /// Adds a theme at the end; one of the same name is replaced.
    pub fn push_theme(&mut self, theme: Theme) {
        self.themes.retain(|own| own.name != theme.name);
        self.themes.push(theme);
    }

    /// Adds a layout at the end; one of the same name is replaced.
    pub fn push_layout(&mut self, layout: Layout) {
        self.layouts.retain(|own| own.name != layout.name);
        self.layouts.push(layout);
    }

    /// The slides, lent for changing.
    pub(crate) fn slides_mut(&mut self) -> &mut Vec<Slide> {
        &mut self.slides
    }

    /// The layouts, lent for changing.
    pub(crate) fn layouts_mut(&mut self) -> &mut Vec<Layout> {
        &mut self.layouts
    }

    /// The themes, lent for changing.
    pub(crate) fn themes_mut(&mut self) -> &mut Vec<Theme> {
        &mut self.themes
    }

    /// A slide by its id, lent for changing.
    pub(crate) fn slide_mut(&mut self, id: SlideId) -> Option<&mut Slide> {
        self.slides.iter_mut().find(|slide| slide.id == id)
    }

    /// An element by its id, lent for changing.
    pub(crate) fn element_mut(&mut self, id: ElementId) -> Option<&mut Element> {
        let (container, index) = self.locate(id)?;
        self.elements_mut(&container)?.get_mut(index)
    }

    /// The elements of a container, lent for changing.
    pub(crate) fn elements_mut(&mut self, container: &Container) -> Option<&mut Vec<Element>> {
        match container {
            Container::Slide(id) => Some(&mut self.slide_mut(*id)?.elements),
            Container::Layout(name) => Some(&mut self.layouts.iter_mut().find(|own| &own.name == name)?.elements),
            Container::Theme(name) => Some(&mut self.themes.iter_mut().find(|own| &own.name == name)?.elements),
            Container::Group(id) => match &mut self.element_mut(*id)?.kind {
                ElementKind::Group(group) => Some(&mut group.elements),
                _ => None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::Group;

    #[test]
    fn an_element_in_a_group_is_found_and_placed_on_its_slide() {
        let mut presentation = Presentation::new();
        let slide = presentation.push_slide(SlideAttrs::default());
        let inner = ElementAttrs { rect: Rect::new(0.5, 0.0, 0.5, 1.0), ..ElementAttrs::default() };
        let child = presentation.new_element(inner, ElementKind::Group(Group::default()));
        let child_id = child.id;
        let outer = ElementAttrs { rect: Rect::new(100.0, 100.0, 200.0, 50.0), ..ElementAttrs::default() };
        let group = ElementKind::Group(Group { elements: vec![child] });
        let group_id = presentation.push_element(&Container::Slide(slide), outer, group).unwrap();
        assert_eq!(presentation.locate(child_id), Some((Container::Group(group_id), 0)));
        assert_eq!(presentation.rect_on_slide(child_id), Some(Rect::new(200.0, 100.0, 100.0, 50.0)));
        assert_eq!(presentation.elements(&Container::Group(child_id)).map(<[Element]>::len), Some(0));
    }

    #[test]
    fn sections_are_listed_and_a_slide_knows_its_own() {
        let mut presentation = Presentation::new();
        let section = |section: Option<&str>, subsection: Option<&str>| SlideAttrs {
            section: section.map(String::from),
            subsection: subsection.map(String::from),
            ..SlideAttrs::default()
        };
        presentation.push_slide(section(Some("Tides"), None));
        presentation.push_slide(section(None, Some("Moon")));
        presentation.push_slide(section(Some("Waves"), None));
        let titles: Vec<(u8, String)> = presentation.outline().into_iter().map(|s| (s.level, s.title)).collect();
        assert_eq!(titles, [(1, "Tides".into()), (2, "Moon".into()), (1, "Waves".into())]);
        assert_eq!(presentation.section_of(1), (Some("Tides"), Some("Moon")));
        assert_eq!(presentation.section_of(2), (Some("Waves"), None));
    }
}
