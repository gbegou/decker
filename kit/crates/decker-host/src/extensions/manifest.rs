//! `extension.toml`: what an extension says of itself, and what it adds to decker, by kind.
//!
//! A kind is a list of tables: `[[macros]]`, `[[templates]]`. A table or a key that this decker does not know is
//! passed over, so that an extension can offer something to a newer decker and still work with this one.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use semver::{Version, VersionReq};
use serde::Deserialize;

use super::types::InLanguage;

/// The file that makes a folder an extension.
pub(super) const MANIFEST: &str = "extension.toml";

/// What the file says.
#[derive(Debug, Deserialize)]
pub(super) struct Manifest {
    /// What tells it from the others: lower case letters, digits and hyphens.
    pub id: String,
    /// Its name for a menu.
    pub name: String,
    /// What it is for.
    #[serde(default)]
    pub description: String,
    /// Its name and its description in other languages.
    #[serde(default)]
    pub translated: BTreeMap<String, InLanguage>,
    /// What its macros ask and print, in other languages: for each, the English texts and theirs.
    #[serde(default)]
    pub words: BTreeMap<String, BTreeMap<String, String>>,
    /// Its version: `1.0.0`.
    pub version: String,
    /// The versions of decker it works with: `">=0.1, <0.4"`; any when it does not say.
    decker: Option<String>,
    /// Who made it.
    #[serde(default)]
    pub author: String,
    /// Its license: `MIT`.
    #[serde(default)]
    pub license: String,
    /// What its macros work on; both when it does not say.
    works_on: Option<WorksOn>,
    /// Its macros, in the order of the menu.
    #[serde(default)]
    pub macros: Vec<DeclaredMacro>,
    /// The documents it offers to start from.
    #[serde(default)]
    pub templates: Vec<DeclaredTemplate>,
}

/// A macro of an extension. Its name and its description in English are in the macro itself.
#[derive(Debug, Deserialize)]
pub(super) struct DeclaredMacro {
    /// Its file, from the folder of the extension.
    pub file: String,
    /// Its name and its description in other languages.
    #[serde(default)]
    pub translated: BTreeMap<String, InLanguage>,
    /// Its keyboard shortcut: `Mod+Alt+G`, where `Mod` is Ctrl, or Cmd on a Mac.
    pub key: Option<String>,
    /// What it works on, when that is not what the others do.
    works_on: Option<WorksOn>,
}

/// A document to start from.
#[derive(Debug, Deserialize)]
pub(super) struct DeclaredTemplate {
    /// Its folder, from that of the extension, or its `.dkw` file.
    pub path: String,
    /// Its name for a menu.
    pub name: String,
    /// What it is for.
    #[serde(default)]
    pub description: String,
    /// Its name and its description in other languages.
    #[serde(default)]
    pub translated: BTreeMap<String, InLanguage>,
}

/// What macros work on.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum WorksOn {
    /// Documents.
    Documents,
    /// Presentations.
    Presentations,
}

impl Manifest {
    /// Reads the text of the file.
    ///
    /// # Errors
    ///
    /// Why the extension cannot be used, as a sentence for the person.
    pub(super) fn read(text: &str) -> Result<Manifest, String> {
        let manifest: Manifest =
            toml::from_str(text).map_err(|error| format!("Could not read {MANIFEST}: {}.", error.message()))?;
        let is_id =
            |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !is_id(&manifest.id) {
            return Err(format!("The id in {MANIFEST} can only have lower case letters, digits and hyphens."));
        }
        if Version::parse(&manifest.version).is_err() {
            return Err(format!("The version in {MANIFEST} must have three numbers, such as 1.0.0."));
        }
        let paths = manifest.macros.iter().map(|one| &one.file).chain(manifest.templates.iter().map(|one| &one.path));
        if let Some(outside) = paths.into_iter().find(|path| !stays_inside(Path::new(path))) {
            return Err(format!("{outside} is outside the extension's folder."));
        }
        manifest.suits(env!("CARGO_PKG_VERSION")).map(|()| manifest)
    }

    /// Whether it works with this version of decker.
    fn suits(&self, decker: &str) -> Result<(), String> {
        let Some(wanted) = &self.decker else { return Ok(()) };
        let wanted = VersionReq::parse(wanted)
            .map_err(|_| format!("The decker versions in {MANIFEST} are not readable. Write them as \">=0.1\"."))?;
        match Version::parse(decker) {
            Ok(now) if !wanted.matches(&now) => Err(format!("It works with decker {wanted}. This is decker {decker}.")),
            _ => Ok(()),
        }
    }

    /// Its macros for a presentation, or for a document.
    pub(super) fn macros_for(&self, presentation: bool) -> impl Iterator<Item = &DeclaredMacro> {
        let open = if presentation { WorksOn::Presentations } else { WorksOn::Documents };
        self.macros.iter().filter(move |one| one.works_on.or(self.works_on).is_none_or(|works_on| works_on == open))
    }
}

/// Whether a path is a file or a folder below where it starts.
fn stays_inside(path: &Path) -> bool {
    path.components().count() > 0 && path.components().all(|part| matches!(part, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABS: &str = "id = 'labs'\nname = 'Labs'\nversion = '1.0.0'\nworks_on = 'documents'\n";

    #[test]
    fn what_this_decker_does_not_know_is_passed_over() {
        let text = format!(
            "{LABS}homepage = 'x'\n[[macros]]\nfile = 'a.py'\nnew = 1\n[[macros]]\nfile = 'b.py'\nworks_on = \
             'presentations'\n[[themes]]\npath = 'dark'\n"
        );
        let labs = Manifest::read(&text).expect("read");
        assert_eq!(labs.macros_for(false).map(|one| one.file.as_str()).collect::<Vec<_>>(), ["a.py"]);
        assert_eq!(labs.macros_for(true).map(|one| one.file.as_str()).collect::<Vec<_>>(), ["b.py"]);
    }

    #[test]
    fn an_extension_that_cannot_be_used_says_why() {
        let why = |more: &str| Manifest::read(&format!("{LABS}{more}")).expect_err("refused");
        assert!(why("decker = '>=99'\n").contains("It works with decker >=99"));
        assert!(why("decker = 'new'\n").contains("not readable"));
        assert!(why("[[macros]]\nfile = '../a.py'\n").contains("outside"));
        assert!(why("[[templates]]\npath = '/etc'\nname = 'x'\n").contains("outside"));
        assert!(Manifest::read("id = 'My Labs'\nname = 'x'\nversion = '1.0.0'\n").expect_err("id").contains("id"));
        assert!(Manifest::read("id = 'labs'\nname = 'x'\nversion = '1'\n").expect_err("version").contains("three"));
        assert!(Manifest::read("id = 'labs'\n").expect_err("no name").contains("Could not read"));
        assert!(Manifest::read(&format!("{LABS}decker = '>=0.1, <99'\n")).is_ok());
    }
}
