//! Where dictionaries are looked for, and which one a language gets.
//!
//! Three places, in this order: the person's folder (`<config>/decker/dictionaries/`),
//! the folders of the system (LibreOffice's, Hunspell's), then the dictionaries built into
//! decker. decker reads the first two and never writes in them.

use std::path::{Path, PathBuf};

use crate::builtin::{self, BuiltIn};

/// The folders dictionaries are read from, besides the built-in ones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folders {
    /// The person's own folder, `<config>/decker/dictionaries`.
    pub person: Option<PathBuf>,
    /// The folders of the computer, read only.
    pub system: Vec<PathBuf>,
}

/// A dictionary chosen for a language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A `.dic` file (with its `.aff` beside it) of a folder.
    File(PathBuf),
    /// One of the dictionaries built into the program.
    BuiltIn(&'static BuiltIn),
}

impl Source {
    /// A text that names the source: the path of the file, or `built-in` and the name.
    pub fn describe(&self) -> String {
        match self {
            Source::File(path) => path.to_string_lossy().into_owned(),
            Source::BuiltIn(built_in) => format!("built-in {}", built_in.name),
        }
    }
}

/// The folder decker keeps its settings in: `~/.config/decker` on Linux,
/// `~/Library/Application Support/decker` on macOS, `%APPDATA%\decker` on Windows.
/// `None` when the system does not say where the person's home is.
///
/// The environment variable `DECKER_SETTINGS_FOLDER`, when it is set and not empty, names the
/// folder instead. Tests and demonstrations use it to keep the real settings of the person
/// who runs them untouched.
pub fn settings_folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("DECKER_SETTINGS_FOLDER").filter(|folder| !folder.is_empty()) {
        return Some(PathBuf::from(folder));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home.map(|home| home.join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home.map(|home| home.join(".config")))
    };
    base.map(|base| base.join("decker"))
}

impl Folders {
    /// The usual folders of this computer: the person's and the system's.
    pub fn standard() -> Folders {
        Folders { person: settings_folder().map(|folder| folder.join("dictionaries")), system: system_folders() }
    }

    /// The `.dic` files found in the folders, the person's first. A folder one level
    /// down is searched too, as LibreOffice's extensions keep theirs.
    fn files(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for folder in self.person.iter().chain(self.system.iter()) {
            for path in entries(folder) {
                if path.is_dir() {
                    found.extend(entries(&path));
                } else {
                    found.push(path);
                }
            }
        }
        found.retain(|path| {
            path.extension().is_some_and(|extension| extension == "dic") && path.with_extension("aff").is_file()
        });
        found
    }

    /// The dictionary a language tag gets, or `None` when there is none.
    ///
    /// The first of these names found wins, the person's folder before the system's before
    /// the built-in ones: the tag with its region (`fr_CA`), the language alone (`fr`), the
    /// language's usual region (`en_US`), then any region of the language. So `fr-CA` takes
    /// `fr_CA` if there is one, else `fr`; and a language with no dictionary at all gets
    /// none.
    pub fn choose(&self, tag: &str) -> Option<Source> {
        let (language, region) = split_tag(tag)?;
        let mut names = Vec::new();
        // A variant first (`en-GB-oxendict` takes `en_GB_oxendict`), then without it.
        if let (Some(region), Some(variant)) = (&region, variant_of(tag)) {
            names.push(format!("{language}_{region}_{variant}"));
        }
        names.extend(region.map(|region| format!("{language}_{region}")));
        names.push(language.clone());
        names.push(format!("{language}_{}", usual_region(&language)));
        let available: Vec<(String, Source)> = self
            .files()
            .into_iter()
            .map(|path| (stem_of(&path), Source::File(path)))
            .chain(builtin::all().iter().map(|built_in| (built_in.name.to_lowercase(), Source::BuiltIn(built_in))))
            .collect();
        let same = |name: &str, wanted: &str| name.eq_ignore_ascii_case(wanted);
        for wanted in &names {
            if let Some((_, source)) = available.iter().find(|(name, _)| same(name, wanted)) {
                return Some(source.clone());
            }
        }
        let prefix = format!("{language}_");
        available.into_iter().find(|(name, _)| name.starts_with(&prefix)).map(|(_, source)| source)
    }
}

/// The variant of a tag, in small letters: `oxendict` of `en-GB-oxendict`. A variant is a
/// part after the language of five to eight letters or digits, or of four starting with a
/// digit (BCP 47); `None` without one.
fn variant_of(tag: &str) -> Option<String> {
    let is_variant = |part: &&str| {
        let alphanumeric = part.chars().all(|c| c.is_ascii_alphanumeric());
        alphanumeric
            && ((5..=8).contains(&part.len()) || (part.len() == 4 && part.starts_with(|c: char| c.is_ascii_digit())))
    };
    tag.split(['-', '_']).skip(1).find(is_variant).map(str::to_lowercase)
}

/// Cuts a tag into a lowercase language and, if there is one, an uppercase region.
/// `None` for what does not start with a language, and for `zxx` (no language).
pub fn split_tag(tag: &str) -> Option<(String, Option<String>)> {
    let mut parts = tag.split(['-', '_']);
    let language = parts.next().unwrap_or_default().to_lowercase();
    if !(2..=3).contains(&language.len()) || !language.chars().all(|c| c.is_ascii_lowercase()) || language == "zxx" {
        return None;
    }
    let region = parts.find(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()));
    Some((language, region.map(str::to_uppercase)))
}

/// The region whose dictionary a language gets when none is asked for.
fn usual_region(language: &str) -> String {
    match language {
        "en" => "US".to_string(),
        "pt" => "BR".to_string(),
        other => other.to_uppercase(),
    }
}

/// The name of a dictionary file without its extension, in lowercase with `_`.
fn stem_of(path: &Path) -> String {
    path.file_stem().map(|stem| stem.to_string_lossy().replace('-', "_").to_lowercase()).unwrap_or_default()
}

/// The paths inside a folder; empty when it cannot be read.
fn entries(folder: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = read.flatten().map(|entry| entry.path()).collect();
    // Sorted, so that the same folder always gives the same choice.
    paths.sort();
    paths
}

/// The folders where the system keeps Hunspell dictionaries, those that exist.
fn system_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "windows") {
        for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(base) = std::env::var_os(variable) {
                folders.push(Path::new(&base).join("LibreOffice").join("share").join("extensions"));
            }
        }
    } else if cfg!(target_os = "macos") {
        folders.extend(home.map(|home| home.join("Library").join("Spelling")));
        folders.push("/Library/Spelling".into());
        folders.push("/Applications/LibreOffice.app/Contents/Resources/extensions".into());
    } else {
        for folder in [
            "/usr/share/hunspell",
            "/usr/share/myspell",
            "/usr/share/myspell/dicts",
            "/usr/lib/libreoffice/share/extensions",
        ] {
            folders.push(folder.into());
        }
    }
    folders.retain(|folder| folder.is_dir());
    folders
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with empty-but-valid dictionaries named `names`, one of them in a subfolder.
    fn dictionaries(name: &str, names: &[&str]) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("decker-spell-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("extension")).unwrap();
        for stem in names {
            std::fs::write(folder.join(format!("{stem}.aff")), "SET UTF-8\n").unwrap();
            std::fs::write(folder.join(format!("{stem}.dic")), "1\nWelt\n").unwrap();
        }
        folder
    }

    /// The file stem of the chosen dictionary, or `built-in` and its name.
    fn chosen(folders: &Folders, tag: &str) -> Option<String> {
        folders.choose(tag).map(|source| match source {
            Source::File(path) => path.file_stem().unwrap().to_string_lossy().into_owned(),
            Source::BuiltIn(built_in) => format!("built-in {}", built_in.name),
        })
    }

    #[test]
    fn a_tag_gets_its_region_then_the_language_then_the_usual_region_then_any() {
        let folder = dictionaries("choose", &["en_GB", "pt_PT", "pt_BR", "de_DE_frami"]);
        let folders = Folders { person: Some(folder.clone()), system: vec![] };
        assert_eq!(chosen(&folders, "en-GB").as_deref(), Some("en_GB"));
        assert_eq!(chosen(&folders, "pt").as_deref(), Some("pt_BR"));
        assert_eq!(chosen(&folders, "pt-AO").as_deref(), Some("pt_BR"));
        assert_eq!(chosen(&folders, "de-CH").as_deref(), Some("de_DE_frami"));
        assert_eq!(chosen(&folders, "it"), None);
        // The built-in French has no region: a French of Canada falls back to it.
        assert_eq!(chosen(&folders, "fr-CA").as_deref(), Some("built-in fr"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_person_comes_before_the_system_before_the_built_in() {
        let person = dictionaries("person", &["fr"]);
        let system = dictionaries("system", &["fr", "es_ES"]);
        let both = Folders { person: Some(person.clone()), system: vec![system.clone()] };
        assert_eq!(both.choose("fr"), Some(Source::File(person.join("fr.dic"))));
        let only_system = Folders { person: None, system: vec![system.clone()] };
        assert_eq!(only_system.choose("fr"), Some(Source::File(system.join("fr.dic"))));
        assert_eq!(Folders::default().choose("fr").map(|source| source.describe()), Some("built-in fr".to_string()));
        assert_eq!(chosen(&only_system, "es-MX").as_deref(), Some("es_ES"));
        std::fs::remove_dir_all(person).unwrap();
        std::fs::remove_dir_all(system).unwrap();
    }

    #[test]
    fn a_file_without_its_affix_file_is_not_a_dictionary() {
        let folder = dictionaries("lonely", &[]);
        std::fs::write(folder.join("nl_NL.dic"), "1\nwater\n").unwrap();
        let folders = Folders { person: Some(folder.clone()), system: vec![] };
        assert_eq!(chosen(&folders, "nl"), None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn english_has_built_in_dictionaries_for_five_regions() {
        let folders = Folders { person: None, system: vec![] };
        for (tag, name) in [
            ("en", "en_US"),
            ("en-US", "en_US"),
            ("en-GB", "en_GB"),
            ("en-GB-oxendict", "en_GB_oxendict"),
            ("en-CA", "en_CA"),
            ("en-AU", "en_AU"),
            ("en-NZ", "en_US"),
        ] {
            assert_eq!(chosen(&folders, tag), Some(format!("built-in {name}")), "{tag}");
        }
        assert_eq!(variant_of("en-GB-oxendict").as_deref(), Some("oxendict"));
        assert_eq!(variant_of("de-CH-1901").as_deref(), Some("1901"));
        assert_eq!(variant_of("sr-Latn-RS"), None, "a script is not a variant");
    }

    #[test]
    fn no_language_has_no_dictionary() {
        assert_eq!(Folders::default().choose("zxx"), None);
        assert_eq!(Folders::default().choose("not a tag"), None);
    }

    #[test]
    fn tags_are_cut_into_language_and_region() {
        assert_eq!(split_tag("en-GB"), Some(("en".to_string(), Some("GB".to_string()))));
        assert_eq!(split_tag("FR_ca"), Some(("fr".to_string(), Some("CA".to_string()))));
        assert_eq!(split_tag("sr-Latn"), Some(("sr".to_string(), None)));
        assert_eq!(split_tag("zxx"), None);
    }
}
