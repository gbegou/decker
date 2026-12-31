//! Which Python runs the macros, whether it is fit, and where decker's own copy of the Python
//! package is.
//!
//! The person's own interpreter is used, never one that decker ships (`docs/dev/python.md`,
//! section 6), so that the libraries they installed (numpy, matplotlib, pandas) are there for
//! their macros. It is looked for in this order: the setting of the person, the environment
//! variable `DECKER_PYTHON`, a `.venv` folder in the document's folder, the Python of conda
//! (`CONDA_PREFIX`, `CONDA_PYTHON_EXE`), then `python3` and `python` on the `PATH` (`python.exe`,
//! then `py -3` on Windows). The first that is Python 3.10 or newer is taken;
//! an interpreter the person *chose* is never replaced by another when it does not work, the
//! reason is told instead.
//!
//! The `decker_kit` package is the one that comes with the app, put first on `PYTHONPATH`: the person
//! installs nothing, and the package always matches the program.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};

use decker_session::Settings;

use super::types::Interpreter;

/// The name of the package.
pub(crate) const PACKAGE: &str = "decker_kit";

/// The oldest Python macros run on.
const OLDEST: (u32, u32) = (3, 10);

/// A way to start Python: a program and the arguments that come first (`py` with `-3`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Program {
    /// The program.
    pub path: PathBuf,
    /// What comes before the script.
    pub args: Vec<String>,
}

impl Program {
    /// A command that starts it, with the `decker_kit` package on its path when there is one.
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

/// The folders, relative to the folder of the running program, where the installed apps keep
/// the Python package (the folder that *holds* `decker_kit`). This list is the one place that knows
/// the layout of every installer (`docs/dev/installer.md`):
///
/// - `python`: Windows (the installer puts `python\` beside the program) and a plain build;
/// - `../lib/decker/python`: Linux (`/usr/bin/decker` and `/usr/lib/decker/python`);
/// - `../Resources/python`: macOS (inside each `.app`, the program is in `Contents/MacOS`).
const INSTALLED_LAYOUTS: [&str; 3] = ["python", "../lib/decker/python", "../Resources/python"];

/// Where the package may be, in order of preference, for a program that sits in `program_folder`:
/// the installed layouts, then a `python` folder in any folder above it (a checkout's `target`).
fn candidates_beside(program_folder: &Path) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = INSTALLED_LAYOUTS.iter().map(|beside| program_folder.join(beside)).collect();
    candidates.extend(program_folder.ancestors().take(6).map(|up| up.join("python")));
    candidates
}

/// The folder that holds the `decker_kit` package of the app, when it can be found: in order,
/// `DECKER_PYTHONPATH`, the installed layouts beside the running program
/// ([`INSTALLED_LAYOUTS`]), and the `python` folder of a checkout of the repository (for those
/// who build decker from its sources).
pub(crate) fn package_folder() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = std::env::var_os("DECKER_PYTHONPATH").map(PathBuf::from).into_iter().collect();
    // The file itself, not a link to it (`/usr/local/bin/decker` on a Mac).
    let own = std::env::current_exe().map(|exe| decker_session::full_path(&exe));
    if let Some(folder) = own.ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) {
        candidates.extend(candidates_beside(&folder));
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python"));
    candidates.into_iter().find(|folder| folder.join(PACKAGE).join("__init__.py").is_file())
}

/// The decker that answers on a command line (`decker host`), for the macros that open another document: the program
/// that runs, or the one beside it or in decker Write on a Mac. `None` when it is told already (`DECKER_BIN`) or when a
/// test runs, whose macros look for it themselves.
pub(super) fn own_program() -> Option<PathBuf> {
    if std::env::var_os("DECKER_BIN").is_some() {
        return None;
    }
    let own = decker_session::full_path(&std::env::current_exe().ok()?);
    let name = if cfg!(windows) { "decker.exe" } else { "decker" };
    let folder = own.parent()?;
    let on_a_mac = "../../../decker Write.app/Contents/MacOS/decker";
    [folder.join(name), folder.join(on_a_mac)].into_iter().find(|program| program.is_file())
}

/// The Pythons that were tried and can run macros, with their version, by how they are started
/// and the package they were tried with. Trying one starts it twice, which takes a tenth of a
/// second to a whole one: it is done once in the life of the program. One that cannot run macros
/// is not kept, so that it is seen when the person has put it right.
#[derive(Default)]
pub(crate) struct Tried(Mutex<HashMap<(Program, Option<PathBuf>), String>>);

impl Tried {
    /// The version of a Python that can run macros, or the sentence that says why it cannot.
    fn version(&self, program: &Program, package: Option<&Path>) -> Result<String, String> {
        let key = (program.clone(), package.map(Path::to_path_buf));
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
        // One that was removed since is tried again, to say so.
        if let Some(version) = known.filter(|_| program.path.is_file()) {
            return Ok(version);
        }
        // Tried without the lock: two askers at once try it twice, and neither waits.
        let version = probe(program, package)?;
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(key, version.clone());
        Ok(version)
    }
}

/// Looks for the Python macros run on, and checks it can import the package; `tried` remembers
/// those that can.
pub(crate) fn find(settings: &Settings, document: &Path, package: Option<&Path>, tried: &Tried) -> Found {
    let (candidates, chosen) = candidates(settings, document);
    let mut problem = None;
    for program in candidates {
        match tried.version(&program, package) {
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
const NOT_FOUND: &str = "Python was not found. Macros need Python 3.10 or newer. Install it from python.org (or \
 with the package manager of your system), then choose Macros ▸ Python interpreter.";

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
    found.extend(
        conda_pythons(std::env::var_os("CONDA_PREFIX"), std::env::var_os("CONDA_PYTHON_EXE")).into_iter().map(plain),
    );
    let names: &[&str] = if cfg!(windows) { &["python", "python3"] } else { &["python3", "python"] };
    found.extend(names.iter().filter_map(|name| on_path(name)).map(plain));
    if cfg!(windows) {
        found.extend(on_path("py").map(|path| Program { path, args: vec!["-3".to_string()] }));
    }
    (found, false)
}

/// The Pythons of conda (Anaconda, Miniconda) that the environment of the app points to: the
/// active environment (`CONDA_PREFIX`; `python.exe` at its root on Windows, `bin/python`
/// elsewhere) and the base installation (`CONDA_PYTHON_EXE`). An app started from the Start
/// menu has neither on its `PATH`, but one started from an Anaconda Prompt has both variables.
/// Only files that exist are given.
fn conda_pythons(prefix: Option<std::ffi::OsString>, base: Option<std::ffi::OsString>) -> Vec<PathBuf> {
    let inside = if cfg!(windows) { "python.exe" } else { "bin/python" };
    let active = prefix.filter(|prefix| !prefix.is_empty()).map(|prefix| PathBuf::from(prefix).join(inside));
    let base = base.filter(|path| !path.is_empty()).map(PathBuf::from);
    active.into_iter().chain(base).filter(|path| path.is_file()).collect()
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
            let why = decker_disk::why(&program.path, &error);
            format!("Could not start {name}: {why}. Choose another in Macros ▸ Python interpreter.")
        })?;
    if !output.status.success() {
        return Err(format!("{name} is not a working Python. Choose another in Macros ▸ Python interpreter."));
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let numbers: Vec<u32> = version.split('.').filter_map(|part| part.parse().ok()).collect();
    if numbers.len() < 2 || (numbers[0], numbers[1]) < OLDEST {
        return Err(format!(
            "{name} is Python {version}; macros need Python {}.{} or newer. Install a newer version, then choose \
             Macros ▸ Python interpreter.",
            OLDEST.0, OLDEST.1
        ));
    }
    let import = program.command(package).args(["-c", "import decker_kit"]).output();
    match import {
        Ok(done) if done.status.success() => Ok(version),
        Ok(done) => {
            let said = String::from_utf8_lossy(&done.stderr);
            let last = said.lines().last().unwrap_or("").trim();
            Err(format!(
                "{name} (Python {version}) could not import the decker_kit package ({last}). The copy included in \
                 decker was {}.",
                if package.is_some() {
                    "found but did not load"
                } else {
                    "not found: set DECKER_PYTHONPATH to the folder that holds `decker_kit`, or `pip install decker-kit`"
                }
            ))
        }
        Err(error) => Err(format!("Could not start {name}: {}.", decker_disk::why(&program.path, &error))),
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
        let found = find(&settings, folder.path(), None, &Tried::default());
        assert_eq!(found.program, None);
        assert!(found.report.chosen);
        assert!(found.report.problem.as_deref().is_some_and(|problem| problem.contains("no-such-python")), "{found:?}");
        assert!(package_folder().is_some_and(|folder| folder.join("decker_kit").join("__init__.py").is_file()));
    }

    #[test]
    fn the_package_is_found_in_the_layout_of_each_installer() {
        // (where the program sits, where the installer puts the package), under one prefix.
        let layouts = [
            ("usr/bin", "usr/lib/decker/python"),
            ("decker", "decker/python"),
            ("decker Write.app/Contents/MacOS", "decker Write.app/Contents/Resources/python"),
        ];
        for (program, package) in layouts {
            let prefix = tempfile::tempdir().expect("a folder");
            let program = prefix.path().join(program);
            std::fs::create_dir_all(&program).expect("a folder");
            let package = prefix.path().join(package);
            std::fs::create_dir_all(package.join("decker_kit")).expect("a folder");
            std::fs::write(package.join("decker_kit").join("__init__.py"), "").expect("a file");
            let found =
                candidates_beside(&program).into_iter().find(|folder| folder.join("decker_kit/__init__.py").is_file());
            // The candidates are written with `..`; compare the folders they name.
            let found = found.and_then(|folder| std::fs::canonicalize(folder).ok());
            assert_eq!(found, std::fs::canonicalize(&package).ok(), "{program:?}");
        }
    }

    #[test]
    fn the_python_of_a_conda_environment_is_found_from_its_variables() {
        let folder = tempfile::tempdir().expect("a folder");
        let inside = if cfg!(windows) { "python.exe" } else { "bin/python" };
        let python = folder.path().join(inside);
        std::fs::create_dir_all(python.parent().expect("a parent")).expect("a folder");
        std::fs::write(&python, "").expect("a file");
        let prefix = Some(folder.path().as_os_str().to_owned());
        assert_eq!(conda_pythons(prefix, None), vec![python.clone()]);
        // The base installation, and variables that are empty or point nowhere.
        assert_eq!(conda_pythons(None, Some(python.as_os_str().to_owned())), vec![python]);
        assert!(conda_pythons(Some("".into()), Some(folder.path().join("none").into())).is_empty());
    }

    #[test]
    fn python_is_found_without_a_setting_when_there_is_one_on_the_path() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        let package = package_folder();
        let tried = Tried::default();
        let found = find(&settings, folder.path(), package.as_deref(), &tried);
        // The machines that run the tests have a Python 3.10 or newer, as the Python tests need.
        assert_eq!(found.report.problem, None, "{found:?}");
        assert!(found.report.version.as_ref().is_some_and(|version| version.starts_with("3.")));
        // Asked again, it is known: nothing is started, which would take tens of milliseconds.
        let again = std::time::Instant::now();
        assert_eq!(find(&settings, folder.path(), package.as_deref(), &tried), found);
        assert!(again.elapsed() < std::time::Duration::from_millis(10), "{:?}", again.elapsed());
    }
}
