//! Commands on the design of a presentation: its layouts and themes, its settings, its
//! title block.
//!
//! Layouts and themes are named, not selected: these commands carry the name of the one
//! they change. Whatever names a layout or a theme follows when it is renamed or removed:
//! the slides that use it, the layouts that belong to a theme, and the selection when it
//! is in the one renamed.

use decker_doc::Metadata;

use super::follow::with_followers;
use super::{rename_layout, transaction, Change, EditError, Editor, Selection};
use crate::format::Design;
use crate::operation::Operation;
use crate::presentation::{Container, Presentation, Settings};
use crate::slide::SlideAttrs;
use crate::theme::{Layout, Preset, Theme};

/// The selection with a layout or a theme renamed, when it is in it.
fn renamed(selection: &Selection, old: &Container, new: Container) -> Selection {
    match selection {
        Selection::Elements { container, elements } if container == old => {
            Selection::Elements { container: new, elements: elements.clone() }
        }
        _ => selection.clone(),
    }
}

/// The layouts that belong to a theme.
fn layouts_of<'a>(presentation: &'a Presentation, theme: &'a str) -> impl Iterator<Item = &'a Layout> {
    presentation.layouts().iter().filter(move |layout| layout.theme.as_deref() == Some(theme))
}

/// A changed layout that was given another theme, or none, with a place for each of its
/// placeholders.
fn in_place(presentation: &Presentation, name: &str, layout: Layout) -> Layout {
    let old = presentation.layout(name).and_then(|before| before.theme.as_deref());
    if old == layout.theme.as_deref() {
        return layout;
    }
    let new = layout.theme.as_deref().and_then(|theme| presentation.theme(theme));
    old.and_then(|old| presentation.theme(old)).map_or_else(|| layout.clone(), |old| layout.leaving(old, new))
}

/// The operations that put a changed layout or theme in the place of the one of a name, with all
/// that goes along: the layouts that counted on what a theme loses, the boxes of the slides. The
/// window, an assistant and a proposal that is accepted all change a design this way.
///
/// # Errors
///
/// [`EditError::Operation`] when there is none of this name, or the elements it draws would change.
pub fn design_operations(presentation: &Presentation, name: &str, design: Design) -> Result<Vec<Operation>, EditError> {
    let operations = match design {
        Design::Layout(layout) => {
            let layout = in_place(presentation, name, layout);
            vec![Operation::SetLayout { name: name.to_string(), layout }]
        }
        Design::Theme(theme) => {
            let mut layouts = Vec::new();
            if let Some(old) = presentation.theme(name) {
                for layout in layouts_of(presentation, name) {
                    let kept = layout.leaving(old, Some(&theme));
                    if kept != *layout {
                        layouts.push(Operation::SetLayout { name: layout.name.clone(), layout: kept });
                    }
                }
            }
            layouts.insert(0, Operation::SetTheme { name: name.to_string(), theme });
            layouts
        }
    };
    with_followers(presentation, operations)
}

impl Editor<'_> {
    /// Refuses a name that a layout or a theme has.
    fn check_free(&self, name: &str) -> Result<(), EditError> {
        if self.presentation.layout(name).is_some() || self.presentation.theme(name).is_some() {
            return Err(EditError::NameTaken(name.to_string()));
        }
        Ok(())
    }

    /// The operations that make the slides that use a layout (or a theme, by name) use
    /// another, or none.
    fn slides_follow(&self, old: &str, new: Option<&str>) -> Vec<Operation> {
        let using = self.presentation.slides().iter().filter(|slide| slide.attrs.layout.as_deref() == Some(old));
        let follow = |slide: &crate::Slide| {
            let attrs = SlideAttrs { layout: new.map(String::from), ..slide.attrs.clone() };
            Operation::SetSlideAttrs { slide: slide.id, attrs }
        };
        using.map(follow).collect()
    }

    /// Adds a layout of a preset, belonging to a theme or not, after the others.
    ///
    /// # Errors
    ///
    /// [`EditError::NameTaken`] when a layout or a theme has the name,
    /// [`EditError::NoTheme`] for a theme that does not exist.
    pub fn add_layout(
        &mut self,
        selection: &Selection,
        name: &str,
        preset: Preset,
        theme: Option<&str>,
    ) -> Result<Change, EditError> {
        self.check_free(name)?;
        let size = self.presentation.settings.size;
        let layout = match theme {
            Some(theme) => {
                let theme = self.presentation.theme(theme).ok_or_else(|| EditError::NoTheme(theme.to_string()))?;
                Layout::preset_of(name, preset, theme, size)
            }
            None => Layout::preset(name, preset, size),
        };
        let index = self.presentation.layouts().len();
        let operations = vec![Operation::InsertLayout { index, layout }];
        self.commit(transaction("New layout", operations), selection.clone())
    }

    /// Removes a layout. The slides that used it use its theme instead, or none.
    ///
    /// # Errors
    ///
    /// [`EditError::NoLayout`] when no layout has the name.
    pub fn remove_layout(&mut self, selection: &Selection, name: &str) -> Result<Change, EditError> {
        let layout = self.presentation.layout(name).ok_or_else(|| EditError::NoLayout(name.to_string()))?;
        let theme = layout.theme.clone().filter(|theme| self.presentation.theme(theme).is_some());
        let mut operations = self.slides_follow(name, theme.as_deref());
        operations.push(Operation::RemoveLayout { name: name.to_string() });
        let operations = with_followers(self.presentation, operations)?;
        self.commit(transaction("Delete layout", operations), selection.clone())
    }

    /// Renames a layout; the slides that use it follow (see [`rename_layout`]).
    ///
    /// # Errors
    ///
    /// [`EditError::NoLayout`] when no layout has the name, [`EditError::NameTaken`] when
    /// the new name is taken.
    pub fn rename_layout(&mut self, selection: &Selection, old: &str, new: &str) -> Result<Change, EditError> {
        if old != new {
            self.check_free(new)?;
        }
        let renaming = rename_layout(self.presentation, old, new)?;
        let after = renamed(selection, &Container::Layout(old.to_string()), Container::Layout(new.to_string()));
        self.commit(renaming, after)
    }

    /// Replaces a layout with a changed one: its style, its placeholders, as the
    /// inspector of the layout changes them. Its elements are changed as elements are,
    /// with the layout shown; its name with [`Editor::rename_layout`]. The boxes of its slides
    /// follow the places changed, but for those the person moved.
    ///
    /// # Errors
    ///
    /// [`EditError::Operation`] when no layout has the name, or the elements it holds
    /// would change.
    pub fn change_layout(&mut self, selection: &Selection, name: &str, layout: Layout) -> Result<Change, EditError> {
        let operations = design_operations(self.presentation, name, Design::Layout(layout))?;
        self.commit(transaction("Change layout", operations), selection.clone())
    }

    /// Adds a theme with the usual placeholders, after the others. It is in the font of the
    /// first theme, so that a new style does not change the letters of the talk.
    ///
    /// # Errors
    ///
    /// [`EditError::NameTaken`] when a layout or a theme has the name.
    pub fn add_theme(&mut self, selection: &Selection, name: &str) -> Result<Change, EditError> {
        self.check_free(name)?;
        let mut theme = Theme::standard(name, self.presentation.settings.size);
        theme.style.font = self.presentation.themes().first().and_then(|first| first.style.font.clone());
        let index = self.presentation.themes().len();
        let operations = vec![Operation::InsertTheme { index, theme }];
        self.commit(transaction("New theme", operations), selection.clone())
    }

    /// Removes a theme. The layouts that belonged to it stand alone, looking as they
    /// did but for the theme's elements; the slides that used
    /// it as a layout use none.
    ///
    /// # Errors
    ///
    /// [`EditError::NoTheme`] when no theme has the name.
    pub fn remove_theme(&mut self, selection: &Selection, name: &str) -> Result<Change, EditError> {
        let theme = self.presentation.theme(name).ok_or_else(|| EditError::NoTheme(name.to_string()))?;
        let mut operations = Vec::new();
        for layout in self.layouts_of(name) {
            let alone = layout.leaving(theme, None);
            operations.push(Operation::SetLayout { name: layout.name.clone(), layout: alone });
        }
        operations.extend(self.slides_follow(name, None));
        operations.push(Operation::RemoveTheme { name: name.to_string() });
        self.commit(transaction("Delete theme", operations), selection.clone())
    }

    /// The layouts that belong to a theme.
    fn layouts_of<'a>(&'a self, theme: &'a str) -> impl Iterator<Item = &'a Layout> {
        layouts_of(self.presentation, theme)
    }

    /// Renames a theme; its layouts, and the slides that use it as a layout, follow.
    ///
    /// # Errors
    ///
    /// [`EditError::NoTheme`] when no theme has the name, [`EditError::NameTaken`] when
    /// the new name is taken.
    pub fn rename_theme(&mut self, selection: &Selection, old: &str, new: &str) -> Result<Change, EditError> {
        let theme = self.presentation.theme(old).ok_or_else(|| EditError::NoTheme(old.to_string()))?;
        if old != new {
            self.check_free(new)?;
        }
        let theme = Theme { name: new.to_string(), ..theme.clone() };
        let mut operations = vec![Operation::SetTheme { name: old.to_string(), theme }];
        for layout in self.layouts_of(old) {
            let changed = Layout { theme: Some(new.to_string()), ..layout.clone() };
            operations.push(Operation::SetLayout { name: layout.name.clone(), layout: changed });
        }
        operations.extend(self.slides_follow(old, Some(new)));
        let after = renamed(selection, &Container::Theme(old.to_string()), Container::Theme(new.to_string()));
        self.commit(transaction("Rename theme", operations), after)
    }

    /// Replaces a theme with a changed one: its fonts, colors, background, the style of
    /// its placeholders. Its elements are changed as elements are; its name with
    /// [`Editor::rename_theme`]. A layout that counted on a placeholder removed from the theme
    /// keeps it, where it was. The boxes of the slides follow, as with [`Editor::change_layout`].
    ///
    /// # Errors
    ///
    /// [`EditError::Operation`] when no theme has the name, or the elements it holds
    /// would change.
    pub fn change_theme(&mut self, selection: &Selection, name: &str, theme: Theme) -> Result<Change, EditError> {
        let operations = design_operations(self.presentation, name, Design::Theme(theme))?;
        self.commit(transaction("Change theme", operations), selection.clone())
    }

    /// Replaces the settings: the size of the slides, the preamble, the citation style.
    ///
    /// # Errors
    ///
    /// None in practice: replacing the settings always applies.
    pub fn set_settings(&mut self, selection: &Selection, settings: Settings) -> Result<Change, EditError> {
        let operations = vec![Operation::SetSettings { settings }];
        self.commit(transaction("Change settings", operations), selection.clone())
    }

    /// Replaces the title block.
    ///
    /// # Errors
    ///
    /// None in practice: replacing the title block always applies.
    pub fn set_metadata(&mut self, selection: &Selection, meta: Metadata) -> Result<Change, EditError> {
        let operations = vec![Operation::SetMetadata { meta: Box::new(meta) }];
        self.commit(transaction("Change title block", operations), selection.clone())
    }
}
