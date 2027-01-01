//! Finding the extensions, in the three places they can be: with decker, in the person's folder, beside the document.

use std::path::{Path, PathBuf};

use decker_session::Settings;

use super::manifest::{DeclaredTemplate, Manifest, MANIFEST};
use super::types::{Extension, ExtensionScope, TemplateEntry};
use crate::macros::{entry_of, MacroEntry, MacroScope};

/// The name of the folder of extensions, in each of the three places.
pub(super) const FOLDER: &str = "extensions";

/// The document whose window asks.
pub(crate) struct Beside<'a> {
    /// Its folder.
    pub folder: &'a Path,
    /// What a yes of the person about it is kept for: its file, or its folder.
    pub key: &'a Path,
    /// Whether it is a presentation.
    pub presentation: bool,
}

/// The folder of the extensions that come with this program.
fn of_decker() -> Option<PathBuf> {
    use crate::macros::python::{package_folder, PACKAGE};
    Some(package_folder()?.join(PACKAGE).join(FOLDER))
}

/// The folder of the person's extensions.
pub(super) fn of_person(settings: &Settings) -> Option<PathBuf> {
    Some(settings.folder()?.join(FOLDER))
}

/// Every extension there is for a document; without one, for a window that has none open yet.
///
/// An id counts once: the person's own extension takes the place of decker's, and that of a document takes the place
/// of none. The one left out is listed, and says so.
pub(crate) fn all(settings: &Settings, beside: Option<&Beside>) -> Vec<Extension> {
    let places = [
        (of_person(settings), ExtensionScope::Person),
        (of_decker(), ExtensionScope::Decker),
        (beside.map(|beside| beside.folder.join(FOLDER)), ExtensionScope::Document),
    ];
    let mut found: Vec<Extension> = Vec::new();
    for (folder, scope) in places {
        let Some(folder) = folder else { continue };
        for mut extension in in_folder(&folder, scope, settings, beside) {
            if found.iter().any(|other| other.id == extension.id) {
                extension = Extension {
                    problem: Some(format!("Not used: another extension has the id {}.", extension.id)),
                    macros: Vec::new(),
                    templates: Vec::new(),
                    ..extension
                };
            }
            found.push(extension);
        }
    }
    found
}

/// The extensions in a folder, by name.
fn in_folder(folder: &Path, scope: ExtensionScope, settings: &Settings, beside: Option<&Beside>) -> Vec<Extension> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut found: Vec<Extension> = entries
        .map(|entry| entry.path())
        .filter(|path| path.join(MANIFEST).is_file())
        .map(|path| read(&path, scope, settings, beside))
        .collect();
    found.sort_by_key(|extension| extension.name.to_lowercase());
    found
}

/// The extension in a folder.
pub(super) fn read(folder: &Path, scope: ExtensionScope, settings: &Settings, beside: Option<&Beside>) -> Extension {
    let named = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut extension = Extension {
        id: named.clone(),
        name: named,
        description: String::new(),
        translated: std::collections::BTreeMap::new(),
        version: String::new(),
        author: String::new(),
        license: String::new(),
        scope,
        folder: folder.to_string_lossy().into_owned(),
        is_on: true,
        problem: None,
        macros: Vec::new(),
        templates: Vec::new(),
    };
    let text = std::fs::read_to_string(folder.join(MANIFEST))
        .map_err(|error| decker_disk::not_opened(folder.join(MANIFEST), &error));
    let manifest = match text.and_then(|text| Manifest::read(&text)) {
        Ok(manifest) => manifest,
        Err(why) => return Extension { problem: Some(why), ..extension },
    };
    let trusted = super::agreed::is_agreed(folder, scope, settings, beside);
    extension.macros = macros_of(&manifest, folder, beside.is_some_and(|beside| beside.presentation), trusted);
    extension.templates = manifest.templates.iter().map(|one| template_of(one, &manifest.id)).collect();
    extension.problem = adds_nothing(&manifest, folder);
    extension.is_on = !settings.extension_is_off(&manifest.id);
    let Manifest { id, name, description, translated, version, author, license, .. } = manifest;
    Extension { id, name, description, translated, version, author, license, ..extension }
}

/// Why an extension adds nothing, as a sentence for the person who wrote it; `None` when it adds something.
fn adds_nothing(manifest: &Manifest, folder: &Path) -> Option<String> {
    let declared = || {
        let macros = manifest.macros.iter().map(|one| &one.file);
        macros.chain(manifest.templates.iter().map(|one| &one.path))
    };
    if declared().any(|file| folder.join(file).exists()) {
        return None;
    }
    Some(match declared().next() {
        Some(missing) => format!("It adds nothing: {missing}, named in {MANIFEST}, is not in the folder."),
        None => format!(
            "It adds nothing that decker knows. In {MANIFEST}, write [[macros]] on a line for each macro, and its file \
             under it, such as file = \"mark.py\"."
        ),
    })
}

/// The macros of an extension for a presentation, or for a document.
fn macros_of(manifest: &Manifest, folder: &Path, presentation: bool, trusted: bool) -> Vec<MacroEntry> {
    let listed = manifest.macros_for(presentation).filter_map(|one| {
        let path = folder.join(&one.file);
        let entry = path.is_file().then(|| entry_of(&path, MacroScope::Extension, trusted)).flatten();
        if entry.is_none() {
            log::warn!("the extension {} has no file {}", manifest.id, one.file);
        }
        Some(MacroEntry { translated: one.translated.clone(), key: one.key.clone(), ..entry? })
    });
    listed.collect()
}

/// A template as the list has it. Its id is that of the extension and the name of its file or folder, without an ending.
fn template_of(declared: &DeclaredTemplate, extension: &str) -> TemplateEntry {
    let stem = Path::new(&declared.path).file_stem().unwrap_or_default().to_string_lossy();
    TemplateEntry {
        id: format!("{extension}/{stem}"),
        name: declared.name.clone(),
        description: declared.description.clone(),
        translated: declared.translated.clone(),
    }
}

/// The document of a template, in a language (`fr-CA`) when it has it: a folder, or a `.dkw` file.
///
/// # Errors
///
/// A sentence for the person when there is no such template.
pub(super) fn template(extensions: &[Extension], id: &str, language: &str) -> Result<PathBuf, String> {
    let none = || format!("There is no template {id}. Check that its extension is on.");
    let is_it = |extension: &&Extension| extension.is_on && extension.templates.iter().any(|one| one.id == id);
    let folder = PathBuf::from(&extensions.iter().find(is_it).ok_or_else(none)?.folder);
    let text = std::fs::read_to_string(folder.join(MANIFEST)).map_err(|_| none())?;
    let manifest = Manifest::read(&text)?;
    let declared = manifest.templates.iter().find(|one| template_of(one, &manifest.id).id == id).ok_or_else(none)?;
    let place = folder.join(&declared.path);
    let short = language.split(['-', '_']).next().unwrap_or_default();
    let named = [language, short, "en"].into_iter().filter(|one| !one.is_empty());
    let mut candidates =
        named.flat_map(|one| [place.join(one), place.join(format!("{one}.dkw"))]).chain([place.clone()]);
    candidates.find(|one| one.is_file() || one.join("document.md").is_file()).ok_or_else(none)
}
