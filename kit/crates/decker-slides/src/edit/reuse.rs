//! Bringing slides from another presentation, and giving a presentation another's layouts.
//!
//! What comes is a [`Brought`]: slides with the layouts and themes they use, already
//! adapted by the session (its files copied and named anew). Here it is fitted to the
//! slides of this presentation, its layouts and themes are matched by name with those there
//! are, and all of it goes in as one step of undo.

use std::collections::BTreeMap;

use decker_doc::PictureInfo;

use super::follow::{follow, with_followers};
use super::slides::refresh;
use super::{transaction, Change, EditError, Editor, Selection};
use crate::element::{Element, ElementId, ElementKind};
use crate::operation::Operation;
use crate::presentation::Presentation;
use crate::reuse::{Brought, BroughtFormatting};
use crate::slide::{SlideAttrs, SlideId};
use crate::theme::{Layout, Theme};

/// Elements with no identity left, to compare what two of them draw.
fn unnamed(mut elements: Vec<Element>) -> Vec<Element> {
    for element in &mut elements {
        element.id = ElementId(0);
        if let ElementKind::Group(group) = &mut element.kind {
            group.elements = unnamed(std::mem::take(&mut group.elements));
        }
    }
    elements
}

/// Whether two themes are the same, but for their names when one was renamed on its way
/// in.
fn same_theme(own: &Theme, brought: &Theme) -> bool {
    let plain =
        |theme: &Theme| Theme { name: String::new(), elements: unnamed(theme.elements.clone()), ..theme.clone() };
    came_as(&own.name, &brought.name) && plain(own) == plain(brought)
}

/// Whether two layouts are the same, but for their names when one was renamed.
fn same_layout(own: &Layout, brought: &Layout) -> bool {
    let plain =
        |layout: &Layout| Layout { name: String::new(), elements: unnamed(layout.elements.clone()), ..layout.clone() };
    came_as(&own.name, &brought.name) && plain(own) == plain(brought)
}

/// Whether `own` is `name`, or what [`Arrived::free_name`] makes of it: "Ocean 2" for
/// "Ocean".
fn came_as(own: &str, name: &str) -> bool {
    let numbered = |rest: &str| rest.strip_prefix(' ').is_some_and(|number| number.parse::<u32>().is_ok());
    own.strip_prefix(name).is_some_and(|rest| rest.is_empty() || numbered(rest))
}

/// The names layouts and themes brought have here, by the names they had, and the
/// operations that add those that are new.
#[derive(Default)]
struct Arrived {
    /// The new names, by the old.
    names: BTreeMap<String, String>,
    /// What adds the new ones, themes first.
    operations: Vec<Operation>,
    /// The names taken by those added.
    taken: Vec<String>,
}

impl Arrived {
    /// The first name that is free: the name itself, else "Name 2", "Name 3"…
    fn free_name(&self, presentation: &Presentation, name: &str) -> String {
        let taken = |name: &str| {
            presentation.layout(name).is_some()
                || presentation.theme(name).is_some()
                || self.taken.iter().any(|own| own == name)
        };
        let mut free = name.to_string();
        let mut number = 2;
        while taken(&free) {
            free = format!("{name} {number}");
            number += 1;
        }
        free
    }

    /// Adds a theme, under a free name.
    fn add_theme(&mut self, presentation: &mut Presentation, mut theme: Theme) {
        let name = self.free_name(presentation, &theme.name);
        self.names.insert(std::mem::replace(&mut theme.name, name.clone()), name.clone());
        self.taken.push(name);
        refresh(presentation, &mut theme.elements);
        let added = self.operations.iter().filter(|one| matches!(one, Operation::InsertTheme { .. })).count();
        self.operations.push(Operation::InsertTheme { index: presentation.themes().len() + added, theme });
    }

    /// Adds a layout, under a free name.
    fn add_layout(&mut self, presentation: &mut Presentation, mut layout: Layout) {
        let name = self.free_name(presentation, &layout.name);
        self.names.insert(std::mem::replace(&mut layout.name, name.clone()), name.clone());
        self.taken.push(name);
        refresh(presentation, &mut layout.elements);
        let added = self.operations.iter().filter(|one| matches!(one, Operation::InsertLayout { .. })).count();
        self.operations.push(Operation::InsertLayout { index: presentation.layouts().len() + added, layout });
    }
}

/// The layouts and themes brought as they are: those there are already the same are used,
/// the others added.
fn keeping_theirs(presentation: &mut Presentation, brought: &Brought) -> Arrived {
    let mut arrived = Arrived::default();
    for theme in &brought.themes {
        match presentation.themes().iter().find(|own| same_theme(own, theme)).map(|own| own.name.clone()) {
            Some(own) => drop(arrived.names.insert(theme.name.clone(), own)),
            None => arrived.add_theme(presentation, theme.clone()),
        }
    }
    for layout in &brought.layouts {
        let theme = layout.theme.as_ref().map(|theme| arrived.names.get(theme).unwrap_or(theme).clone());
        let layout = Layout { theme, ..layout.clone() };
        match presentation.layouts().iter().find(|own| same_layout(own, &layout)).map(|own| own.name.clone()) {
            Some(own) => drop(arrived.names.insert(layout.name, own)),
            None => arrived.add_layout(presentation, layout),
        }
    }
    arrived
}

/// The layouts brought matched with those of this presentation: by name (whatever the
/// capitals); one there is none of comes along, in the theme of this presentation.
fn taking_ours(presentation: &mut Presentation, brought: &Brought) -> Arrived {
    let mut arrived = Arrived::default();
    let main = main_theme(presentation);
    let same = |own: &str, name: &str| own.to_lowercase() == name.to_lowercase();
    let own_theme = |presentation: &Presentation, name: &str| {
        presentation.themes().iter().map(|own| own.name.clone()).find(|own| same(own, name))
    };
    for theme in &brought.themes {
        // A theme used as a layout becomes the theme of this presentation.
        match own_theme(presentation, &theme.name).or_else(|| main.clone()) {
            Some(own) => drop(arrived.names.insert(theme.name.clone(), own)),
            None => arrived.add_theme(presentation, theme.clone()),
        }
    }
    for layout in &brought.layouts {
        let own = presentation.layouts().iter().map(|own| own.name.clone()).find(|own| same(own, &layout.name));
        if let Some(own) = own {
            arrived.names.insert(layout.name.clone(), own);
            continue;
        }
        let theme = layout.theme.as_ref().and_then(|theme| arrived.names.get(theme).cloned());
        arrived.add_layout(presentation, Layout { theme: theme.or_else(|| main.clone()), ..layout.clone() });
    }
    arrived
}

/// Makes an element of a slide that is not in the presentation yet follow its layout.
fn follow_in(element: &mut Element, old: &Layout, new: &Layout) {
    for operation in follow(element, old, new) {
        match operation {
            Operation::SetElementAttrs { attrs, .. } => element.attrs = attrs,
            Operation::SetKind { kind, .. } => element.kind = kind,
            _ => {}
        }
    }
}

/// The theme most layouts of a presentation belong to, else its first theme.
fn main_theme(presentation: &Presentation) -> Option<String> {
    let layouts = |theme: &Theme| {
        presentation.layouts().iter().filter(|layout| layout.theme.as_deref() == Some(theme.name.as_str())).count()
    };
    // `rev`: of several with as many, `max_by_key` gives the last, which is then the first.
    presentation.themes().iter().rev().max_by_key(|theme| layouts(theme)).map(|theme| theme.name.clone())
}

impl Editor<'_> {
    /// What adds a file of entries to those the presentation names, and what is known of the pictures
    /// brought; `None` when all of it is there already. A picture known here keeps what is said
    /// of it here.
    fn naming(&self, file: Option<String>, pictures: Vec<PictureInfo>) -> Option<Operation> {
        let mut meta = self.presentation.meta.clone();
        meta.bibliography.extend(file.filter(|file| !self.presentation.meta.bibliography.contains(file)));
        for info in pictures {
            if meta.picture(&info.file).is_none() {
                meta.set_picture(info);
            }
        }
        (meta != self.presentation.meta).then(|| Operation::SetMetadata { meta: Box::new(meta) })
    }

    /// Inserts slides brought from another presentation after those selected (or at the
    /// end), with their formatting or this presentation's. They are selected after.
    ///
    /// # Errors
    ///
    /// [`EditError::EmptyClipboard`] when nothing is brought.
    pub fn bring_slides(
        &mut self,
        selection: &Selection,
        mut brought: Brought,
        formatting: BroughtFormatting,
    ) -> Result<Change, EditError> {
        if brought.slides.is_empty() {
            return Err(EditError::EmptyClipboard);
        }
        brought.fit(self.presentation.settings.size);
        let arrived = match formatting {
            BroughtFormatting::Theirs => keeping_theirs(self.presentation, &brought),
            BroughtFormatting::Ours => taking_ours(self.presentation, &brought),
        };
        let chosen = selection.slides(self.presentation);
        let ranks = chosen.iter().filter_map(|id| self.presentation.slide_index(*id));
        let index = ranks.max().map_or(self.presentation.slides().len(), |rank| rank + 1);
        // Their slides as they were, and our layouts with those that come: where their boxes stood,
        // and where they go.
        let theirs = Brought { slides: Vec::new(), ..brought.clone() }.into_presentation();
        let mut ours = self.presentation.clone();
        ours.apply_all(transaction("", arrived.operations.clone()))?;
        let mut operations = arrived.operations;
        operations.extend(self.naming(brought.bibliography.take(), std::mem::take(&mut brought.pictures)));
        let mut ids = Vec::new();
        for (offset, mut slide) in brought.slides.into_iter().enumerate() {
            slide.id = SlideId(self.presentation.fresh_id());
            let old = theirs.layout_of(&slide);
            refresh(self.presentation, &mut slide.elements);
            // They continue the section they are put in, as a copy of a slide does: a section
            // of theirs would take the slides after them out of ours.
            slide.attrs.section = None;
            slide.attrs.subsection = None;
            slide.attrs.layout = slide.attrs.layout.map(|name| arrived.names.get(&name).cloned().unwrap_or(name));
            if let (Some(old), Some(new)) = (old, ours.layout_of(&slide)) {
                slide.elements.iter_mut().for_each(|element| follow_in(element, &old, &new));
            }
            ids.push(slide.id);
            operations.push(Operation::InsertSlide { index: index + offset, slide });
        }
        self.commit(transaction("Insert slides", operations), Selection::Slides(ids))
    }

    /// Gives the presentation the layouts and themes of another, or of a file of layouts.
    /// Those of the same name are replaced, those it lacks are added; its other layouts stay,
    /// in the first theme brought; the themes nothing uses any more go. So every slide
    /// takes the new formatting, and keeps its content; its boxes go to the places of the new
    /// layouts, but for those the person moved.
    ///
    /// # Errors
    ///
    /// [`EditError::EmptyClipboard`] when no layout and no theme is brought.
    pub fn apply_design(&mut self, selection: &Selection, mut brought: Brought) -> Result<Change, EditError> {
        if brought.layouts.is_empty() && brought.themes.is_empty() {
            return Err(EditError::EmptyClipboard);
        }
        brought.fit(self.presentation.settings.size);
        let main = brought.themes.first().map(|theme| theme.name.clone());
        let replaced = |name: &str| {
            brought.layouts.iter().any(|layout| layout.name == name)
                || brought.themes.iter().any(|theme| theme.name == name)
        };
        // Everything of the old design goes out, then the new one comes in: a name may go
        // from a theme to a layout.
        let mut kept: Vec<Layout> = Vec::new();
        let mut operations: Vec<Operation> =
            self.naming(brought.bibliography.take(), std::mem::take(&mut brought.pictures)).into_iter().collect();
        for layout in self.presentation.layouts() {
            operations.push(Operation::RemoveLayout { name: layout.name.clone() });
            if !replaced(&layout.name) {
                kept.push(Layout { theme: main.clone().or_else(|| layout.theme.clone()), ..layout.clone() });
            }
        }
        let stays = |theme: &Theme| main.is_none() && !replaced(&theme.name);
        let gone: Vec<String> =
            self.presentation.themes().iter().filter(|theme| !stays(theme)).map(|theme| theme.name.clone()).collect();
        operations.extend(gone.iter().map(|name| Operation::RemoveTheme { name: name.clone() }));
        let staying = self.presentation.themes().len() - gone.len();
        for (offset, mut theme) in brought.themes.into_iter().enumerate() {
            refresh(self.presentation, &mut theme.elements);
            operations.push(Operation::InsertTheme { index: staying + offset, theme });
        }
        let known: Vec<String> = brought.layouts.iter().chain(&kept).map(|layout| layout.name.clone()).collect();
        for (index, mut layout) in brought.layouts.into_iter().chain(kept).enumerate() {
            refresh(self.presentation, &mut layout.elements);
            operations.push(Operation::InsertLayout { index, layout });
        }
        // A slide drawn with a theme that went is drawn with the new one.
        for slide in self.presentation.slides() {
            let lost = slide.attrs.layout.as_ref().filter(|name| gone.contains(name) && !known.contains(name));
            if lost.is_some_and(|name| Some(name) != main.as_ref()) {
                let attrs = SlideAttrs { layout: main.clone(), ..slide.attrs.clone() };
                operations.push(Operation::SetSlideAttrs { slide: slide.id, attrs });
            }
        }
        let operations = with_followers(self.presentation, operations)?;
        self.commit(transaction("Apply layouts", operations), selection.clone())
    }
}
