//! Where the notations and acronyms of a presentation are used: in its formulas, its texts and its
//! speaker notes; the twin of a document's (`decker-doc/src/notation_uses.rs`).
//!
//! The panel of notations lists these places and selects them, a renamed notation is changed there
//! (`edit/notations.rs`), and the list of symbols of a talk has the notations it uses.

use std::collections::BTreeSet;

use decker_doc::{Named, UseKind};
use decker_science::notations::{formula_words, rename_in_formula};
use decker_text::{InlineKind, Text};

use crate::edit::{Position, Selection};
use crate::editions::{slide_label, Output};
use crate::element::{Element, ElementKind};
use crate::presentation::{Container, Presentation};
use crate::slide::Slide;

/// One use of a notation or an acronym in a presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlideNotationUse {
    /// The name used.
    pub name: String,
    /// How it is used.
    pub kind: UseKind,
    /// What to select to show it: the caret beside it, its formula, or the slide of its notes.
    pub at: Selection,
    /// The formula it is in, or the words around the acronym.
    pub context: String,
}

impl Presentation {
    /// Every use of a notation in a formula, and of an acronym in a text: slide by slide, the
    /// speaker notes after the elements, then those of the layouts and the themes. `known` says which
    /// words of a formula are names to report; acronyms are all reported.
    ///
    /// ```
    /// use decker_slides::{Container, ElementAttrs, ElementKind, Formula, Presentation, SlideAttrs};
    ///
    /// let mut presentation = Presentation::new();
    /// let slide = Container::Slide(presentation.push_slide(SlideAttrs::default()));
    /// let formula = ElementKind::Formula(Formula { source: "velocity * t".into(), ..Formula::default() });
    /// presentation.push_element(&slide, ElementAttrs::default(), formula);
    /// let uses = presentation.notation_uses(&|word| word == "velocity");
    /// assert_eq!((uses.len(), uses[0].name.as_str()), (1, "velocity"));
    /// ```
    pub fn notation_uses(&self, known: &dyn Fn(&str) -> bool) -> Vec<SlideNotationUse> {
        let mut finder = Finder { known, shown: false, uses: Vec::new() };
        for slide in self.slides() {
            let container = Container::Slide(slide.id);
            finder.in_elements(&container, &slide.elements);
            finder.in_text(&slide.notes, &|_| Selection::on(container.clone()));
        }
        for layout in self.layouts() {
            finder.in_elements(&Container::Layout(layout.name.clone()), &layout.elements);
        }
        for theme in self.themes() {
            finder.in_elements(&Container::Theme(theme.name.clone()), &theme.elements);
        }
        finder.uses
    }

    /// What some of its slides name, with their notes, and what the title block, the layouts and the themes do: the
    /// notations, the acronyms and the entries that a file of these slides needs.
    pub fn named_by(&self, is_printed: impl Fn(&Slide) -> bool) -> Named {
        let mut named = Named::default();
        [&self.meta.title, &self.meta.summary].into_iter().for_each(|text| named.text(text));
        for slide in self.slides().iter().filter(|slide| is_printed(slide)) {
            name_elements(&slide.elements, &mut named);
            named.text(&slide.notes);
        }
        self.layouts().iter().for_each(|layout| name_elements(&layout.elements, &mut named));
        self.themes().iter().for_each(|theme| name_elements(&theme.elements, &mut named));
        named.code(&self.settings.preamble);
        named
    }
}

/// Adds what some elements name, those in groups too.
fn name_elements(elements: &[Element], named: &mut Named) {
    for element in elements {
        match &element.kind {
            ElementKind::Formula(formula) => named.formula(&formula.source),
            ElementKind::Typst(typst) => named.code(&typst.source),
            _ => {}
        }
        element.kind.parts().iter().filter_map(|part| element.kind.text(part)).for_each(|text| named.text(text));
        name_elements(element.kind.children(), named);
    }
}

/// The notations that the slides of an output use, for its list of symbols: on the slides themselves
/// and on their layouts, not in the notes, which nobody sees beside the list. For the editor
/// (`None`), those of all the slides but the drafts.
pub fn shown_notations(
    presentation: &Presentation,
    output: Option<Output>,
    known: &dyn Fn(&str) -> bool,
) -> BTreeSet<String> {
    let mut finder = Finder { known, shown: true, uses: Vec::new() };
    for (rank, slide) in presentation.slides().iter().enumerate() {
        if slide_label(presentation, rank, output).is_some() {
            let container = Container::Slide(slide.id);
            finder.in_elements(&container, &slide.elements);
            finder.in_elements(&container, &presentation.look_of(slide).layout.elements);
        }
    }
    finder.uses.into_iter().filter(|used| used.kind == UseKind::Formula).map(|used| used.name).collect()
}

/// What goes through the elements and texts, and notes the uses.
struct Finder<'k> {
    /// Whether a word of a formula is a name to report.
    known: &'k dyn Fn(&str) -> bool,
    /// Whether the elements left out of every page are left out here too.
    shown: bool,
    /// The uses found.
    uses: Vec<SlideNotationUse>,
}

impl Finder<'_> {
    /// Looks in the elements of a container, groups opened.
    fn in_elements(&mut self, container: &Container, elements: &[Element]) {
        let shown = self.shown;
        for element in elements.iter().filter(|element| !(shown && element.attrs.hidden)) {
            if let ElementKind::Formula(formula) = &element.kind {
                let at = Selection::elements(container.clone(), vec![element.id]);
                self.in_formula(&formula.source, &at);
            }
            for part in element.kind.parts() {
                if let Some(text) = element.kind.text(&part) {
                    let caret = |offset| Position { element: element.id, part: part.clone(), offset };
                    self.in_text(text, &|offset| Selection::caret(caret(offset)));
                }
            }
            self.in_elements(&Container::Group(element.id), element.kind.children());
        }
    }

    /// Looks in a text and in its notes; `at` says what to select for a place of it.
    fn in_text(&mut self, text: &Text, at: &dyn Fn(usize) -> Selection) {
        let mut offset = 0;
        for inline in text.inlines() {
            match &inline.kind {
                InlineKind::Math(math) => self.in_formula(&math.source, &at(offset)),
                InlineKind::Note(note) => self.in_text(&note.content, &|_| at(offset)),
                InlineKind::Acronym(acronym) => self.uses.push(SlideNotationUse {
                    name: acronym.key.clone(),
                    kind: UseKind::Acronym,
                    at: at(offset),
                    context: around(text, offset),
                }),
                _ => {}
            }
            offset += inline.len();
        }
    }

    /// Notes the names in a formula.
    fn in_formula(&mut self, source: &str, at: &Selection) {
        for word in formula_words(source).into_iter().filter(|word| (self.known)(&word.text)) {
            let context = decker_doc::short_formula(source);
            self.uses.push(SlideNotationUse { name: word.text, kind: UseKind::Formula, at: at.clone(), context });
        }
    }
}

/// The words around a place of a text, for a list.
fn around(text: &Text, offset: usize) -> String {
    /// How many places are kept on each side.
    const SIDE: usize = 25;
    let from = offset.saturating_sub(SIDE);
    let to = (offset + SIDE).min(text.len());
    let words = text.slice(from..to).map(|slice| slice.to_words()).unwrap_or_default();
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Gives a notation or an acronym another name in the content of an element, but not in the elements
/// of a group. Whether something changed.
pub(crate) fn rename_in_kind(kind: &mut ElementKind, from: &str, to: &str) -> bool {
    if let ElementKind::Formula(formula) = kind {
        let renamed = rename_in_formula(&formula.source, from, to);
        return renamed.map(|source| formula.source = source).is_some();
    }
    let mut changed = false;
    for part in kind.parts() {
        if let Some(text) = kind.text_mut(&part) {
            changed |= rename_in_text(text, from, to);
        }
    }
    changed
}

/// Does the same in elements, groups opened.
pub(crate) fn rename_in_elements(elements: &mut [Element], from: &str, to: &str) -> bool {
    let mut changed = false;
    for element in elements {
        changed |= match &mut element.kind {
            ElementKind::Group(group) => rename_in_elements(&mut group.elements, from, to),
            kind => rename_in_kind(kind, from, to),
        };
    }
    changed
}

/// Does the same in a text and in its notes.
pub(crate) fn rename_in_text(text: &mut Text, from: &str, to: &str) -> bool {
    let mut changed = false;
    for place in 0..text.len() {
        changed |= match text.atom_at_mut(place) {
            Some(InlineKind::Math(math)) => {
                let renamed = rename_in_formula(&math.source, from, to);
                renamed.map(|source| math.source = source).is_some()
            }
            Some(InlineKind::Acronym(acronym)) if acronym.key == from => {
                acronym.key = to.to_string();
                true
            }
            Some(InlineKind::Note(note)) => rename_in_text(&mut note.content, from, to),
            _ => false,
        };
    }
    changed
}
