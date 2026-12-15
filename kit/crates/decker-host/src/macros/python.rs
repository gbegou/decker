//! Which Python runs the macros, whether it is fit, and where decker's own copy of the Python
//! package is.
//!
//! The person's own interpreter is used, never one that decker ships (`docs/dev/python.md`,
//! section 6), so that the libraries they installed (numpy, matplotlib, pandas) are there for
//! their macros. It is looked for in this order: the setting of the person, the environment
//! variable `DECKER_PYTHON`, a `.venv` folder in the document's folder, then `python3` and
//! `python` on the `PATH` (`py -3` on Windows). The first that is Python 3.10 or newer is taken;
//! an interpreter the person *chose* is never replaced by another when it does not work, the
//! reason is told instead.
//!
//! The `decker` package is the one that comes with the app, put first on `PYTHONPATH`: the person
//! installs nothing, and the package always matches the program.

use std::path::{Path, PathBuf};
use std::process::Command;

use decker_session::Settings;

use super::types::Interpreter;

/// The oldest Python macros run on.
const OLDEST: (u32, u32) = (3, 10);

/// A way to start Python: a program and the arguments that come first (`py` with `-3`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Program {
    /// The program.
    pub path: PathBuf,
    /// What comes before the script.
    pub args: Vec<String>,
}

impl Program {
    /// A command that starts it, with the decker package on its path when there is one.
    pub(crate) fn command(&self, package: Option<&Path>) -> Command {
        let mut command = Command::new(&self.path);
        command.args(&self.args);
        if let Some(package) = package {
            let existing = std::env::var_os("PYTHONPATH").unwrap_or_default();
            let mut paths = vec![package.to_path_buf()];
            paths.extend(std::env::split_paths(&existing));
            if let Ok(joined) = std::env::join_paths(paths) {
                command.env("PYTHONPATH", joined);
            }
        }
        command
    }
}

/// What looking for Python found.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Found {
    /// How to start it, when one was found that macros can use.
    pub program: Option<Program>,
    /// What to show the person.
    pub report: Interpreter,
}

/// The folder that holds the `decker` package of the app, when it can be found: in order, what
/// the app said (`given`), `DECKER_PYTHONPATH`, a `python` folder beside the program or in its
/// resources, and the `python` folder of a checkout of the repository (for those who build
/// decker from its sources).
pub(crate) fn package_folder(given: Option<&Path>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = given.map(Path::to_path_buf).into_iter().collect();
    candidates.extend(std::env::var_os("DECKER_PYTHONPATH").map(PathBuf::from));
    if let Some(folder) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) {
        for beside in ["python", "resources/python", "../Resources/python", "../lib/decker/python"] {
            candidates.push(folder.join(beside));
        }
        candidates.extend(folder.ancestors().take(6).map(|up| up.join("python")));
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python"));
    candidates.into_iter().find(|folder| folder.join("decker").join("__init__.py").is_file())
}

/// Looks for the Python macros run on, and checks it can import the package.
pub(crate) fn find(settings: &Settings, document: &Path, package: Option<&Path>) -> Found {
    let (candidates, chosen) = candidates(settings, document);
    let mut problem = None;
    for program in candidates {
        match probe(&program, package) {
            Ok(version) => {
                let report = Interpreter {
                    path: Some(program.path.to_string_lossy().into_owned()),
                    version: Some(version),
                    chosen,
                    problem: None,
                };
                return Found { program: Some(program), report };
            }
            Err(why) if chosen => return unfit(why, true),
            Err(why) => problem = problem.or(Some(why)),
        }
    }
    unfit(problem.unwrap_or_else(|| NOT_FOUND.to_string()), false)
}

/// The sentence for a computer with no Python at all.
const NOT_FOUND: &str = "No Python was found. Macros need Python 3.10 or newer: install it from python.org (or \
    with your system's package manager), then choose it in Macros, Python interpreter.";

/// A report of a Python that cannot run macros.
fn unfit(problem: String, chosen: bool) -> Found {
    Found { program: None, report: Interpreter { path: None, version: None, chosen, problem: Some(problem) } }
}

/// The ways to start Python to try, in order, and whether the person chose the one tried.
fn candidates(settings: &Settings, document: &Path) -> (Vec<Program>, bool) {
    let plain = |path: PathBuf| Program { path, args: Vec::new() };
    if let Some(path) = settings.python() {
        return (vec![plain(path)], true);
    }
    if let Some(path) = std::env::var_os("DECKER_PYTHON").filter(|path| !path.is_empty()) {
        return (vec![plain(PathBuf::from(path))], true);
    }
    let mut found = Vec::new();
    for inside in [".venv/bin/python", ".venv/Scripts/python.exe"] {
        let path = document.join(inside);
        if path.is_file() {
            found.push(plain(path));
        }
    }
    let names: &[&str] = if cfg!(windows) { &["python", "python3"] } else { &["python3", "python"] };
    found.extend(names.iter().filter_map(|name| on_path(name)).map(plain));
    if cfg!(windows) {
        found.extend(on_path("py").map(|path| Program { path, args: vec!["-3".to_string()] }));
    }
    (found, false)
}

/// The file a program name stands for on the `PATH`.
fn on_path(name: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths).find_map(|folder| {
        let plain = folder.join(name);
        let exe = folder.join(format!("{name}.exe"));
        [plain, exe].into_iter().find(|path| path.is_file())
    })
}

/// Starts a Python to see its version and whether it imports the package. Gives the version,
/// or the sentence that says why it cannot run macros.
fn probe(program: &Program, package: Option<&Path>) -> Result<String, String> {
    let name = program.path.display();
    let output = program
        .command(package)
        .args(["-c", "import sys; print('%d.%d.%d' % sys.version_info[:3])"])
        .output()
        .map_err(|error| {
            format!("{name} cannot be started ({error}). Choose another in Macros, Python interpreter.")
        })?;
    if !output.status.success() {
        return Err(format!("{name} does not run as Python should. Choose another in Macros, Python interpreter."));
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let numbers: Vec<u32> = version.split('.').filter_map(|part| part.parse().ok()).collect();
    if numbers.len() < 2 || (numbers[0], numbers[1]) < OLDEST {
        return Err(format!(
            "{name} is Python {version}; macros need Python {}.{} or newer. Install a newer one and choose it in \
             Macros, Python interpreter.",
            OLDEST.0, OLDEST.1
        ));
    }
    let import = program.command(package).args(["-c", "import decker"]).output();
    match import {
        Ok(done) if done.status.success() => Ok(version),
        Ok(done) => {
            let said = String::from_utf8_lossy(&done.stderr);
            let last = said.lines().last().unwrap_or("").trim();
            Err(format!(
                "{name} (Python {version}) cannot import the decker package ({last}). decker's own copy was {}.",
                if package.is_some() {
                    "found but did not load"
                } else {
                    "not found: set DECKER_PYTHONPATH to the folder that holds `decker`, or `pip install decker-kit`"
                }
            ))
        }
        Err(error) => Err(format!("{name} cannot be started ({error}).")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_interpreter_is_explained_and_the_package_of_a_checkout_is_found() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        settings.set_python(Some(&folder.path().join("no-such-python"))).expect("written");
        let found = find(&settings, folder.path(), None);
        assert_eq!(found.program, None);
        assert!(found.report.chosen);
        assert!(found.report.problem.as_deref().is_some_and(|problem| problem.contains("no-such-python")), "{found:?}");
        assert!(package_folder(None).is_some_and(|folder| folder.join("decker").join("__init__.py").is_file()));
    }

    #[test]
    fn python_is_found_without_a_setting_when_there_is_one_on_the_path() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        let package = package_folder(None);
        let found = find(&settings, folder.path(), package.as_deref());
        // The machines that run the tests have a Python 3.10 or newer, as the Python tests need.
        assert_eq!(found.report.problem, None, "{found:?}");
        assert!(found.report.version.is_some_and(|version| version.starts_with("3.")));
    }
}
