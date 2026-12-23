//! `decker doctor`: whether decker is installed as it should be on this computer.
//!
//! It looks at what decker needs around it: its programs beside each other, the web view that
//! draws the apps, a folder it can write its settings in, dictionaries, fonts, the kinds of
//! files opened with a double-click, Python for the macros. The diagnostics hold the same
//! list, so a broken installation shows in a report of a problem.

use std::path::{Path, PathBuf};

use decker_session::Settings;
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
        let mark = match self.health {
            Health::Good => "ok",
            Health::Missing => "missing",
            Health::Broken => "BROKEN",
        };
        super::private::clean(&format!("[{mark}] {}: {}", self.what, self.found))
    }
}

/// Looks at the installation. It takes a second or two: Python and small programs of the
/// system are started.
pub fn doctor() -> Vec<Check> {
    vec![programs(), web_view(), config_folder(), working_folders(), dictionaries(), fonts(), file_kinds(), macros()]
}

/// The programs of decker, beside the one that runs.
fn programs() -> Check {
    /// What is looked at.
    const WHAT: &str = "programs";
    let Some(folder) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) else {
        return Check::missing(WHAT, "the system does not say where this program is");
    };
    let names = ["decker-write", "decker-stage", "decker-talk", "decker-library", "decker"];
    let absent: Vec<&str> = names
        .into_iter()
        .filter(|name| !folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)).is_file())
        .collect();
    if absent.is_empty() {
        Check::good(WHAT, format!("the four apps and the command line are in {}", folder.display()))
    } else {
        let why = "Stage needs Talk beside it to present with it, and Write and Stage need Library to open one";
        Check::missing(WHAT, format!("not in {}: {} ({why})", folder.display(), absent.join(", ")))
    }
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
fn config_folder() -> Check {
    /// What is looked at.
    const WHAT: &str = "settings folder";
    let Some(folder) = decker_spell::config_folder() else {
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
    let area = decker_container::Area::standard();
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
    let found: Vec<String> = found
        .into_iter()
        .filter_map(|(language, source)| source.map(|source| format!("{language} ({})", source.describe())))
        .collect();
    let mut said = found.join(", ");
    if !absent.is_empty() {
        let absent: Vec<&str> = absent.into_iter().map(|(language, _)| language).collect();
        said = format!("{said}; none for {}", absent.join(", "));
    }
    if found.is_empty() {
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
    let package: Option<PathBuf> = python::package_folder(None);
    let found =
        python::find(&Settings::standard(), Path::new("."), package.as_deref(), &python::Tried::default()).report;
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
    fn a_check_is_a_line() {
        assert_eq!(Check::good("fonts", "3 families").line(), "[ok] fonts: 3 families");
        assert_eq!(Check::broken("fonts", "none").line(), "[BROKEN] fonts: none");
        assert_eq!(fonts().health, Health::Good);
        assert_eq!(dictionaries().health, Health::Good, "the English dictionaries are built in");
    }
}
