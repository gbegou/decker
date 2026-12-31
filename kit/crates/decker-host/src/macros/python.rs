//! Which Python runs the macros, whether it is fit, and where decker's own copy of the Python
//! package is.
//!
//! The first of these that is Python 3.10 or newer is used:
//!
//! 1. the one chosen for this document, then the one chosen for all (`Settings::python_for`, `Settings::python`), then
//!    the one the environment variable `DECKER_PYTHON` names. One that was *chosen* is never replaced by another when
//!    it does not work: the reason is said instead;
//! 2. decker's own (`component.rs`), so that macros run where nobody installed Python;
//! 3. a virtual environment beside the document, only once the person trusts the macros of that document: it may come
//!    from somebody else, and its `python` may be any program;
//! 4. the conda environment decker was started from, then `python3` and `python` on the `PATH`, then any other that
//!    the list of `pythons.rs` has.
//!
//! The `decker_kit` package is the one that comes with the app, put first on `PYTHONPATH`: the person
//! installs nothing, and the package always matches the program.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use decker_session::Settings;

use super::pythons::Computer;
use super::types::{Interpreter, PythonKind};

/// The name of the package.
pub(crate) const PACKAGE: &str = "decker_kit";

/// The oldest Python macros run on.
const OLDEST: (u32, u32) = (3, 10);

/// How long a Python has to say its version. The first start of a conda on Windows takes some seconds, while an
/// antivirus reads it.
const PATIENCE: Duration = Duration::from_secs(20);

/// A Python, and how it is started.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Program {
    /// The program.
    pub path: PathBuf,
    /// Whether it is decker's own, which must behave the same on every computer.
    pub own: bool,
}

impl Program {
    /// A command that starts it, with the `decker_kit` package on its path when there is one.
    pub(crate) fn command(&self, package: Option<&Path>) -> Command {
        let mut command = Command::new(&self.path);
        without_console(&mut command);
        let mut paths: Vec<PathBuf> = package.map(Path::to_path_buf).into_iter().collect();
        if self.own {
            // What the person set up for their own Python is made for another version.
            command.env_remove("PYTHONHOME").env_remove("PYTHONPATH").env("PYTHONNOUSERSITE", "1");
        } else if package.is_some() {
            paths.extend(std::env::split_paths(&std::env::var_os("PYTHONPATH").unwrap_or_default()));
        }
        if let Some(joined) = std::env::join_paths(&paths).ok().filter(|_| !paths.is_empty()) {
            command.env("PYTHONPATH", joined);
        }
        command
    }
}

/// Keeps Windows from opening a black window for a program that writes text, as it does when an app with windows of
/// its own starts one.
fn without_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        /// `CREATE_NO_WINDOW` of the Windows API.
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
    }
    let _ = command;
}

/// What a command prints, when it ends well and in time; it is stopped otherwise.
pub(crate) fn answer(mut command: Command, patience: Duration) -> Option<String> {
    without_console(&mut command);
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let end = Instant::now() + patience;
    while child.try_wait().ok()?.is_none() {
        if Instant::now() > end {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // It ended: what it printed, a line or a few, waits in the pipe.
    let output = child.wait_with_output().ok().filter(|output| output.status.success())?;
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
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

/// What is known of the Pythons that were started. Starting one takes a tenth of a second to a whole one: it is done
/// once in the life of the program.
#[derive(Default)]
pub(crate) struct Tried {
    /// The version of those that can run macros, by the package they were tried with. One that cannot is not kept, so
    /// that it is seen when the person has put it right.
    fit: Mutex<HashMap<(Program, Option<PathBuf>), String>>,
    /// The version each said, as its file was then: a Python that is updated is asked again.
    said: Mutex<HashMap<(PathBuf, Option<SystemTime>), String>>,
}

impl Tried {
    /// The version of a Python that can run macros, or the sentence that says why it cannot.
    fn version(&self, program: &Program, package: Option<&Path>) -> Result<String, String> {
        let key = (program.clone(), package.map(Path::to_path_buf));
        let known = self.fit.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
        // One that was removed since is tried again, to say so.
        if let Some(version) = known.filter(|_| program.path.is_file()) {
            return Ok(version);
        }
        // Tried without the lock: two askers at once try it twice, and neither waits.
        let version = probe(program, package)?;
        self.fit.lock().unwrap_or_else(PoisonError::into_inner).insert(key, version.clone());
        Ok(version)
    }

    /// The version of a Python, whether it can run macros or not; `None` when it does not start.
    pub(crate) fn version_alone(&self, program: &Program) -> Option<String> {
        let changed = program.path.metadata().and_then(|file| file.modified()).ok();
        let key = (program.path.clone(), changed);
        let known = self.said.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
        if known.is_some() {
            return known;
        }
        let mut command = program.command(None);
        command.args(ASK_VERSION);
        let version = answer(command, PATIENCE).filter(|said| {
            said.starts_with(|first: char| first.is_ascii_digit()) && !said.contains(char::is_whitespace)
        })?;
        self.said.lock().unwrap_or_else(PoisonError::into_inner).insert(key, version.clone());
        Some(version)
    }
}

/// What makes a Python say its version and nothing else.
const ASK_VERSION: [&str; 2] = ["-c", "import sys; print('%d.%d.%d' % sys.version_info[:3])"];

/// Why a version is too old for macros; `None` when it is not.
pub(crate) fn too_old(version: &str) -> Option<String> {
    let numbers: Vec<u32> = version.split('.').filter_map(|part| part.parse().ok()).collect();
    let is_old = numbers.len() < 2 || (numbers[0], numbers[1]) < OLDEST;
    is_old.then(|| format!("Macros need Python {}.{} or newer.", OLDEST.0, OLDEST.1))
}

/// Which document macros are for, as the choice of a Python needs it.
pub(crate) struct ForDocument<'a> {
    /// What the choice for this document alone is kept under: its file, or its folder.
    pub key: &'a Path,
    /// The folder it is in, where a `.venv` may be.
    pub beside: &'a Path,
}

/// Looks for the Python macros run on, and checks it can import the package; `tried` remembers
/// those that can.
pub(crate) fn find(settings: &Settings, document: &ForDocument, package: Option<&Path>, tried: &Tried) -> Found {
    let computer = Computer::here(document.beside, settings.folder());
    let unfit = |problem: String, chosen: bool, for_document: bool| Found {
        program: None,
        report: Interpreter {
            path: None,
            version: None,
            kind: None,
            name: String::new(),
            chosen,
            for_document,
            problem: Some(problem),
        },
    };
    let fit = |program: Program, version: String, chosen: bool, for_document: bool| {
        let (kind, name) = computer.kind_of(&program.path);
        let path = Some(program.path.to_string_lossy().into_owned());
        let report =
            Interpreter { path, version: Some(version), kind: Some(kind), name, chosen, for_document, problem: None };
        Found { program: Some(program), report }
    };
    if let Some((path, for_document)) = chosen(settings, document.key) {
        let program = program_of(&computer, path);
        return match tried.version(&program, package) {
            Ok(version) => fit(program, version, true, for_document),
            Err(why) => unfit(why, true, for_document),
        };
    }
    let mut paths: Vec<PathBuf> = computer.own_program().into_iter().collect();
    if settings.macros_trusted(document.key) {
        paths.extend(computer.beside_document());
    }
    paths.extend(computer.active_conda());
    paths.extend(computer.on_path());
    let mut problem = None;
    for program in paths.into_iter().map(|path| program_of(&computer, path)) {
        match tried.version(&program, package) {
            Ok(version) => return fit(program, version, false, false),
            Err(why) => problem = problem.or(Some(why)),
        }
    }
    // The rest takes longer to find: conda where it is usually installed, pyenv.
    let others = computer.list(tried).into_iter().filter(|one| one.problem.is_none() && one.kind != PythonKind::Venv);
    for program in others.map(|one| program_of(&computer, PathBuf::from(one.path))) {
        if let Ok(version) = tried.version(&program, package) {
            return fit(program, version, false, false);
        }
    }
    unfit(problem.unwrap_or_else(|| NOT_FOUND.to_string()), false, false)
}

/// Whether a macro of this document runs without asking which Python is meant: one was chosen, or decker's own is there.
pub(crate) fn is_settled(settings: &Settings, document: &ForDocument) -> bool {
    chosen(settings, document.key).is_some()
        || Computer::here(document.beside, settings.folder()).own_program().is_some()
}

/// The Python that was chosen, and whether it was for this document alone.
fn chosen(settings: &Settings, key: &Path) -> Option<(PathBuf, bool)> {
    if let Some(path) = settings.python_for(key) {
        return Some((path, true));
    }
    let named = || std::env::var_os("DECKER_PYTHON").filter(|path| !path.is_empty()).map(PathBuf::from);
    settings.python().or_else(named).map(|path| (path, false))
}

/// A Python of this computer, which may be decker's own.
fn program_of(computer: &Computer, path: PathBuf) -> Program {
    let own = computer.own_program().is_some_and(|own| own == path);
    Program { path, own }
}

/// Checks that macros can run on a Python the person gives, as its program or as the folder of its environment, and
/// gives its program; else a sentence says why not.
pub(crate) fn usable(
    given: &Path,
    settings: &Settings,
    package: Option<&Path>,
    tried: &Tried,
) -> Result<PathBuf, String> {
    let computer = Computer::here(Path::new(""), settings.folder());
    // Typed from another folder, a path would mean something else the next time.
    let given = &std::path::absolute(given).unwrap_or_else(|_| given.to_path_buf());
    let path = if given.is_dir() { computer.program_in(given) } else { Some(given.to_path_buf()) };
    let Some(path) = path.filter(|path| path.is_file()) else {
        return Err(format!("There is no Python at {}. Choose the Python program.", given.display()));
    };
    tried.version(&program_of(&computer, path.clone()), package).map(|_| path)
}

/// The sentence for a computer with no Python at all.
const NOT_FOUND: &str = "Python was not found. Macros need Python 3.10 or newer. Install it from python.org (or \
 with the package manager of your system), then choose Macros ▸ Python interpreter.";

/// Starts a Python to see its version and whether it imports the package. Gives the version,
/// or the sentence that says why it cannot run macros.
fn probe(program: &Program, package: Option<&Path>) -> Result<String, String> {
    let name = program.path.display();
    let output = program.command(package).args(ASK_VERSION).output().map_err(|error| {
        let why = decker_disk::why(&program.path, &error);
        format!("Could not start {name}: {why}. Choose another in Macros ▸ Python interpreter.")
    })?;
    if !output.status.success() {
        return Err(format!("{name} is not a working Python. Choose another in Macros ▸ Python interpreter."));
    }
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if let Some(why) = too_old(&version) {
        return Err(format!("{name} is Python {version}. {why} Choose another in Macros ▸ Python interpreter."));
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

    /// A document that is this folder.
    fn alone(folder: &Path) -> ForDocument<'_> {
        ForDocument { key: folder, beside: folder }
    }

    #[test]
    fn a_missing_interpreter_is_explained_and_the_package_of_a_checkout_is_found() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        settings.set_python(Some(&folder.path().join("no-such-python"))).expect("written");
        let found = find(&settings, &alone(folder.path()), None, &Tried::default());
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
    fn a_python_chosen_for_a_document_is_used_for_that_one_and_one_beside_it_only_when_it_is_trusted() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        let (one, two) = (folder.path().join("one"), folder.path().join("two"));
        for place in [&one, &two] {
            std::fs::create_dir_all(place.join(".venv/bin")).expect("a folder");
        }
        settings.set_python(Some(&folder.path().join("for-all"))).expect("written");
        settings.set_python_for(&one, Some(&folder.path().join("for-one"))).expect("written");
        let find = |place: &Path| find(&settings, &alone(place), None, &Tried::default()).report;
        let said = |report: &Interpreter| report.problem.clone().unwrap_or_default();
        let (first, second) = (find(&one), find(&two));
        assert!(said(&first).contains("for-one") && first.for_document && first.chosen, "{first:?}");
        assert!(said(&second).contains("for-all") && !second.for_document && second.chosen, "{second:?}");
        settings.set_python_for(&one, None).expect("written");
        assert!(said(&find(&one)).contains("for-all"));
    }

    #[test]
    fn a_folder_is_enough_to_name_a_python_and_what_is_no_python_is_refused() {
        let folder = tempfile::tempdir().expect("a folder");
        let refused =
            |path: &Path| usable(path, &Settings::at(None), None, &Tried::default()).expect_err("it is no Python");
        assert!(refused(&folder.path().join("none")).contains("There is no Python at"));
        assert!(refused(folder.path()).contains("There is no Python at"));
        let inside = if cfg!(windows) { "python.exe" } else { "bin/python" };
        let python = folder.path().join(inside);
        std::fs::create_dir_all(python.parent().expect("a parent")).expect("a folder");
        std::fs::write(&python, "").expect("a file");
        assert!(refused(folder.path()).contains(&python.display().to_string()), "{}", refused(folder.path()));
    }

    #[test]
    fn python_is_found_without_a_setting_when_there_is_one_on_the_path() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = Settings::at(Some(folder.path().to_path_buf()));
        let package = package_folder();
        let tried = Tried::default();
        let found = find(&settings, &alone(folder.path()), package.as_deref(), &tried);
        // The machines that run the tests have a Python 3.10 or newer, as the Python tests need.
        assert_eq!(found.report.problem, None, "{found:?}");
        assert!(found.report.version.as_ref().is_some_and(|version| version.starts_with("3.")));
        // Asked again, it is known: nothing is started, which would take tens of milliseconds.
        let again = std::time::Instant::now();
        assert_eq!(find(&settings, &alone(folder.path()), package.as_deref(), &tried), found);
        assert!(again.elapsed() < std::time::Duration::from_millis(10), "{:?}", again.elapsed());
    }
}
