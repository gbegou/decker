//! `decker doctor`: whether decker is installed as it should be on this computer.
//!
//! It looks at what decker needs around it: its programs beside each other, the web view that
//! draws the apps, a folder it can write its settings in, dictionaries, fonts, the kinds of
//! files opened with a double-click, Python for the macros. The diagnostics hold the same
//! list, so a broken installation shows in a report of a problem.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use decker_container::{Area, Waiting};
use decker_session::Settings;
use decker_spell::Source;
use decker_typeset::Engine;

use super::facts::{asked, registry};
use crate::macros::python;

/// How one thing stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    /// As it should be.
    Good,
    /// Something is missing that decker works without.
    Missing,
    /// decker, or one of its apps, cannot work.
    Broken,
}

/// One thing looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// What was looked at.
    pub what: &'static str,
    /// How it stands.
    pub health: Health,
    /// What was found, and what to do about it when something is wrong.
    pub found: String,
}

impl Check {
    /// A check that found what it wanted.
    fn good(what: &'static str, found: impl Into<String>) -> Check {
        Check { what, health: Health::Good, found: found.into() }
    }

    /// A check that did not find something decker can do without.
    fn missing(what: &'static str, found: impl Into<String>) -> Check {
        Check { what, health: Health::Missing, found: found.into() }
    }

    /// A check that found something decker needs in no state to serve.
    fn broken(what: &'static str, found: impl Into<String>) -> Check {
        Check { what, health: Health::Broken, found: found.into() }
    }

    /// The check as a line: `[ok] fonts: 12 families`. The home folder is shortened.
    pub fn line(&self) -> String {
        super::private::clean(&format!("{} {}: {}", self.mark(), self.what, self.found))
    }

    /// The same line in the language of the person, for the terminal. A report of a problem has the English one:
    /// it is sent to the people who make decker.
    pub fn told(&self) -> String {
        // First what was found, then with what was looked at before it: "fonts" alone may be the name of a folder, and is
        // not in the translations.
        let found = decker_words::told(&format!("{}: {}", self.what, decker_words::told(&self.found)));
        super::private::clean(&format!("{} {found}", decker_words::told(self.mark())))
    }

    /// How the thing stands, at the start of the line.
    fn mark(&self) -> &'static str {
        match self.health {
            Health::Good => "[ok]",
            Health::Missing => "[missing]",
            Health::Broken => "[BROKEN]",
        }
    }
}

/// Looks at the installation. It takes a second or two: Python and small programs of the
/// system are started.
pub fn doctor() -> Vec<Check> {
    vec![
        programs(),
        web_view(),
        settings_folder(),
        working_folders(),
        unsaved_work(&Area::standard()),
        dictionaries(),
        fonts(),
        file_kinds(),
        macros(),
    ]
}

/// How many documents have work kept that was never saved, and where. Their names are not said here:
/// this goes in the diagnostics a person sends. [`decker_container::Waiting`] has them.
fn unsaved_work(area: &Area) -> Check {
    /// What is looked at.
    const WHAT: &str = "unsaved work";
    let waiting = Waiting::all(area);
    let folders: BTreeSet<_> = waiting.iter().filter_map(|one| one.place.parent()).collect();
    let folders: Vec<String> = folders.into_iter().map(|folder| folder.display().to_string()).collect();
    let found = match waiting.len() {
        0 => "none kept".to_string(),
        1 => format!("kept for 1 document, in {}: open the document to have it back", folders.join(", ")),
        count => format!("kept for {count} documents, in {}: open a document to have it back", folders.join(", ")),
    };
    Check::good(WHAT, found)
}

/// The program of decker, and on Windows the small one beside it that a terminal starts
/// (`kit/crates/decker-terminal`).
fn programs() -> Check {
    /// What is looked at.
    const WHAT: &str = "programs";
    let Ok(own) = std::env::current_exe() else {
        return Check::missing(WHAT, "the system does not say where this program is");
    };
    let installed_on_windows = own.file_name().is_some_and(|name| name.eq_ignore_ascii_case("deckerw.exe"));
    if installed_on_windows && !own.with_file_name("decker.exe").is_file() {
        return Check::missing(WHAT, "decker.exe is not there: `decker` does not work in a terminal; install it again");
    }
    Check::good(WHAT, format!("one for everything, {}", own.display()))
}

/// The web view the apps are drawn with.
fn web_view() -> Check {
    /// What is looked at.
    const WHAT: &str = "web view";
    if cfg!(windows) {
        // Where Microsoft's installer notes the version: for the computer, then for the person.
        let client = "Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
        let places = ["HKLM\\SOFTWARE\\WOW6432Node\\", "HKLM\\SOFTWARE\\", "HKCU\\Software\\"];
        let version = places.iter().find_map(|place| registry(&format!("{place}{client}"), Some("pv")));
        return match version.filter(|version| version != "0.0.0.0") {
            Some(version) => Check::good(WHAT, format!("WebView2 {version}")),
            None => Check::broken(WHAT, "WebView2 is missing: the apps cannot open. Install it from Microsoft."),
        };
    }
    if cfg!(target_os = "macos") {
        return Check::good(WHAT, "WebKit, which comes with the system");
    }
    let known = asked("ldconfig", &["-p"]).or_else(|| asked("/sbin/ldconfig", &["-p"])).unwrap_or_default();
    match known.lines().find(|line| line.contains("libwebkit2gtk-4.1")) {
        Some(line) => Check::good(WHAT, line.split("=>").last().unwrap_or(line).trim()),
        None => Check::missing(
            WHAT,
            "WebKitGTK 4.1 is missing: the apps cannot open. Install it with the package \
         manager.",
        ),
    }
}

/// Whether a folder can be written: a small file is made in it and removed.
fn writable(folder: &Path) -> Result<(), String> {
    let probe = folder.join(format!(".decker-doctor-{}", std::process::id()));
    std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&probe, "x")).map_err(|error| error.to_string())?;
    std::fs::remove_file(&probe).map_err(|error| error.to_string())
}

/// The folder of the settings, the logs and the dictionaries of the person.
fn settings_folder() -> Check {
    /// What is looked at.
    const WHAT: &str = "settings folder";
    let Some(folder) = decker_spell::settings_folder() else {
        return Check::broken(WHAT, "no home folder: decker keeps no settings and no logs");
    };
    match writable(&folder) {
        Ok(()) => Check::good(WHAT, format!("{} is writable", folder.display())),
        Err(why) => Check::broken(WHAT, format!("{} is not writable ({why})", folder.display())),
    }
}

/// The place `.dkw` and `.dks` files are unpacked in while they are open.
fn working_folders() -> Check {
    /// What is looked at.
    const WHAT: &str = "working folders";
    let area = Area::standard();
    match writable(area.root()) {
        Ok(()) => {
            let left = std::fs::read_dir(area.root())
                .map_or(0, |entries| entries.flatten().filter(|one| one.path().is_dir()).count());
            Check::good(WHAT, format!("{} is writable; {left} in use or left over", area.root().display()))
        }
        Err(why) => {
            Check::broken(WHAT, format!("{} is not writable ({why}): decker cannot open files", area.root().display()))
        }
    }
}

/// The dictionaries, for a few languages.
fn dictionaries() -> Check {
    /// What is looked at.
    const WHAT: &str = "dictionaries";
    let folders = decker_spell::Folders::standard();
    let languages = ["en-US", "en-GB", "fr-FR", "de-DE", "es-ES"];
    let (found, absent): (Vec<_>, Vec<_>) = languages
        .into_iter()
        .map(|language| (language, folders.choose(language)))
        .partition(|(_, found)| found.is_some());
    // Those decker comes with, and those that are files of the computer, each with its file.
    let (own, files): (Vec<_>, Vec<_>) =
        found.into_iter().partition(|(_, source)| matches!(source, Some(Source::BuiltIn(_))));
    let named = |list: Vec<(&str, Option<Source>)>| {
        let name = |(language, source): (&str, Option<Source>)| match source {
            Some(Source::File(path)) => format!("{language} ({})", path.display()),
            _ => language.to_string(),
        };
        list.into_iter().map(name).collect::<Vec<_>>().join(", ")
    };
    let is_none = own.is_empty() && files.is_empty();
    // Whole sentences, one inside the other: each is translated by itself (see `Check::told`).
    let mut said = match (own.is_empty(), files.is_empty()) {
        (_, true) => format!("built in for {}", named(own)),
        (true, false) => format!("installed for {}", named(files)),
        (false, false) => {
            let (own, files) = (named(own), named(files));
            format!("built in for {own}, and installed for {files}")
        }
    };
    if !absent.is_empty() {
        let absent = named(absent);
        said = if is_none { format!("none for {absent}") } else { format!("{said}; none for {absent}") };
    }
    if is_none {
        Check::missing(WHAT, said)
    } else {
        Check::good(WHAT, said)
    }
}

/// The fonts decker comes with.
fn fonts() -> Check {
    /// What is looked at.
    const WHAT: &str = "fonts";
    match Engine::new().font_families() {
        families if families.is_empty() => Check::broken(WHAT, "none: nothing can be typeset"),
        families => Check::good(WHAT, format!("{} font families included", families.len())),
    }
}

/// The programs the system opens `.dkw` and `.dks` files with.
fn file_kinds() -> Check {
    /// What is looked at.
    const WHAT: &str = "file types";
    let opened = |ending: &str, mime: &str| -> Option<String> {
        if cfg!(windows) {
            let kind = registry(&format!("HKCU\\Software\\Classes\\{ending}"), None)?;
            return registry(&format!("HKCU\\Software\\Classes\\{kind}\\shell\\open\\command"), None);
        }
        asked("xdg-mime", &["query", "default", mime])
    };
    if cfg!(target_os = "macos") {
        return Check::good(WHAT, "said by the apps themselves on macOS");
    }
    let document = opened(".dkw", "application/vnd.decker.write");
    let presentation = opened(".dks", "application/vnd.decker.stage");
    match (document, presentation) {
        (Some(document), Some(presentation)) => {
            Check::good(WHAT, format!(".dkw opens with {document}, .dks with {presentation}"))
        }
        _ => Check::missing(WHAT, "double-clicking a .dkw or .dks file does not open decker: reinstall it"),
    }
}

/// The Python that runs the macros.
fn macros() -> Check {
    /// What is looked at.
    const WHAT: &str = "macros";
    let package: Option<PathBuf> = python::package_folder();
    let here = python::ForDocument { key: Path::new("."), beside: Path::new(".") };
    let found = python::find(&Settings::standard(), &here, package.as_deref(), &python::Tried::default()).report;
    match (found.path, found.version, package) {
        (Some(path), version, Some(_)) => {
            Check::good(WHAT, format!("Python {} at {path}", version.unwrap_or_default()))
        }
        (Some(_), _, None) => {
            Check::missing(WHAT, "Python is installed, but the decker package of the apps is missing")
        }
        (None, _, _) => Check::missing(WHAT, found.problem.unwrap_or_else(|| "Python was not found".to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_cannot_be_made_is_said_not_to_be_writable() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(writable(&folder.path().join("new")), Ok(()));
        assert!(std::fs::read_dir(folder.path().join("new")).unwrap().next().is_none(), "nothing is left");
        std::fs::write(folder.path().join("file"), "").unwrap();
        assert!(writable(&folder.path().join("file").join("inside")).is_err());
    }

    #[test]
    fn unsaved_work_is_counted_and_its_documents_are_not_named() {
        let place = tempfile::tempdir().unwrap();
        let area = Area::at(&place.path().join("data").join("open"));
        assert_eq!(unsaved_work(&area).found, "none kept");
        for name in ["thesis", "letter"] {
            let text = place.path().join(name).join("document.md");
            std::fs::create_dir_all(place.path().join(name)).unwrap();
            std::fs::write(&text, "Saved.").unwrap();
            let mut kept = decker_container::KeptWork::beside(&area).place_of(&text).unwrap();
            kept.prepare().unwrap();
            std::fs::write(kept.path().join("document.md.recovery"), "More.").unwrap();
        }
        let said = unsaved_work(&area).found;
        assert!(said.starts_with("kept for 2 documents, in ") && said.contains("kept: open"), "{said}");
        assert!(!said.contains("thesis"), "{said}");
    }

    #[test]
    fn a_check_is_a_line() {
        assert_eq!(Check::good("fonts", "3 families").line(), "[ok] fonts: 3 families");
        assert_eq!(Check::broken("fonts", "none").line(), "[BROKEN] fonts: none");
        assert_eq!(fonts().health, Health::Good);
        assert_eq!(dictionaries().health, Health::Good, "the English dictionaries are built in");
    }
}
