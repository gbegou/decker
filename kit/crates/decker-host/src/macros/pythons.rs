//! The Pythons of this computer, for the list a person chooses from.
//!
//! The list is made as VS Code makes its own: from what files say, without starting anything where that is enough. A
//! conda environment names its Python in `conda-meta`, a virtual environment in `pyvenv.cfg`, pyenv in the names of
//! its folders. Only the Pythons of the system are started to know their version, all at once, and each is known for
//! the life of the program.
//!
//! A virtual environment beside a document is listed and never started here: the folder may come from somebody else,
//! and its `python` may be any program. Choosing it in the list is what says that it is the person's.
//!
//! Where to look is a value, [`Computer`], so that the tests can make one of folders of their own, with the layout of
//! Windows on Linux too.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::python::{answer, too_old, Program, Tried};
use super::types::{PythonEntry, PythonKind};

/// What decker's own Python is called in the folder of each installer, and in [`own_folder`].
const OWN: &str = "python-runtime";

/// The file that says the version of decker's own Python (`kit/installer/python.mjs` writes it).
const OWN_VERSION: &str = "VERSION";

/// The names of the folders that conda and its relatives are installed in.
const CONDAS: [&str; 7] =
    ["anaconda3", "miniconda3", "miniforge3", "mambaforge", "Anaconda3", "Miniconda3", "micromamba"];

/// Where Pythons may be on a computer.
#[derive(Debug, Clone, Default)]
pub(crate) struct Computer {
    /// Whether programs are where Windows puts them: `python.exe` at the top of an environment, not `bin/python`.
    pub windows: bool,
    /// The folder of the person.
    pub home: Option<PathBuf>,
    /// The folder of decker's own Python, when the installer brought one.
    pub own: Option<PathBuf>,
    /// The folder a document is in, where a `.venv` may be.
    pub beside: PathBuf,
    /// The conda environment decker was started from, and the Python of the conda that made it.
    pub conda: Vec<PathBuf>,
    /// The folders conda may be installed in, besides that of the person.
    pub conda_parents: Vec<PathBuf>,
    /// The folder of pyenv.
    pub pyenv: Option<PathBuf>,
    /// The folders where programs are looked for, those of `PATH` first.
    pub programs: Vec<PathBuf>,
    /// Pythons that something else names: the launcher of Windows.
    pub named: Vec<PathBuf>,
}

impl Computer {
    /// This computer, for a document in the folder `beside`.
    pub(crate) fn here(beside: &Path) -> Computer {
        let folder = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        let home = folder(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
        let mut programs: Vec<PathBuf> =
            std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
        programs.extend(usual_folders(folder("LOCALAPPDATA"), folder("ProgramFiles")));
        let conda_parents = if cfg!(windows) {
            [folder("LOCALAPPDATA"), folder("ProgramData"), Some(PathBuf::from("C:\\"))].into_iter().flatten().collect()
        } else {
            vec![PathBuf::from("/opt"), PathBuf::from("/usr/local"), PathBuf::from("/opt/homebrew")]
        };
        Computer {
            windows: cfg!(windows),
            pyenv: folder("PYENV_ROOT").or_else(|| home.as_ref().map(|home| home.join(".pyenv"))),
            home,
            own: own_folder(),
            beside: beside.to_path_buf(),
            conda: folder("CONDA_PREFIX")
                .into_iter()
                .chain(folder("CONDA_PYTHON_EXE").map(|program| prefix_of(&program)))
                .collect(),
            conda_parents,
            programs,
            named: Vec::new(),
        }
    }

    /// The program of the Python kept in a folder; `None` when there is none. One whose link leads nowhere is given
    /// all the same: the list says what is wrong with it.
    pub(crate) fn program_in(&self, folder: &Path) -> Option<PathBuf> {
        let places: &[&str] =
            if self.windows { &["python.exe", "Scripts/python.exe"] } else { &["bin/python", "bin/python3"] };
        places.iter().map(|inside| folder.join(inside)).find(|path| path.symlink_metadata().is_ok())
    }

    /// The program of decker's own Python.
    pub(crate) fn own_program(&self) -> Option<PathBuf> {
        self.program_in(self.own.as_deref()?).filter(|path| path.is_file())
    }

    /// The virtual environments beside the document.
    pub(crate) fn beside_document(&self) -> Vec<PathBuf> {
        [".venv", "venv"].iter().filter_map(|name| self.program_in(&self.beside.join(name))).collect()
    }

    /// The Python of the conda environment decker was started from. An app started from the Start menu has none; one
    /// started from an Anaconda Prompt has.
    pub(crate) fn active_conda(&self) -> Vec<PathBuf> {
        self.conda.iter().filter_map(|folder| self.program_in(folder)).filter(|path| path.is_file()).collect()
    }

    /// The Pythons in the folders of programs, `PATH` first: `python3`, `python`, then those named after their
    /// version.
    pub(crate) fn on_path(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for folder in &self.programs {
            // `.` on the PATH is wherever decker was started, and pyenv puts scripts there that choose for themselves.
            if !folder.is_absolute() || folder.ends_with("shims") {
                continue;
            }
            let names: &[&str] = if self.windows { &["python.exe", "python3.exe"] } else { &["python3", "python"] };
            found.extend(names.iter().map(|name| folder.join(name)).filter(|path| path.is_file()));
            if self.windows {
                continue;
            }
            let mut versions: Vec<PathBuf> =
                inside(folder).into_iter().filter(|path| is_named_after_version(path) && path.is_file()).collect();
            // `python3.13` before `python3.9`.
            versions.sort_by_key(|path| std::cmp::Reverse(numbers(&path.to_string_lossy().replace("python", "."))));
            found.append(&mut versions);
        }
        found.retain(|path| !is_only_a_sign(path));
        found
    }

    /// The conda environments: the active one, those `environments.txt` names, and those of each conda installed.
    fn conda_environments(&self) -> Vec<PathBuf> {
        let mut folders = self.conda.clone();
        if let Some(home) = &self.home {
            let known = std::fs::read_to_string(home.join(".conda/environments.txt")).unwrap_or_default();
            folders.extend(known.lines().map(str::trim).filter(|line| !line.is_empty()).map(PathBuf::from));
            folders.extend(inside(&home.join(".conda/envs")));
        }
        let parents = self.home.iter().chain(&self.conda_parents);
        for root in parents.flat_map(|parent| CONDAS.iter().map(|name| parent.join(name))) {
            folders.push(root.clone());
            folders.extend(inside(&root.join("envs")));
        }
        folders
    }

    /// The Pythons pyenv installed, on Windows too, where its folder is another.
    fn pyenv_versions(&self) -> Vec<PathBuf> {
        let Some(pyenv) = &self.pyenv else { return Vec::new() };
        let mut folders = [inside(&pyenv.join("versions")), inside(&pyenv.join("pyenv-win/versions"))].concat();
        folders.sort_by_key(|folder| std::cmp::Reverse(numbers(&name_of(folder))));
        folders
    }

    /// Every Python found, each once, in the order of the list: decker's own, those beside the document, conda's,
    /// pyenv's, the system's.
    fn programs_found(&self) -> Vec<PathBuf> {
        let environments = self.conda_environments().into_iter().chain(self.pyenv_versions());
        let mut found: Vec<PathBuf> = self.own_program().into_iter().chain(self.beside_document()).collect();
        found.extend(environments.filter_map(|folder| self.program_in(&folder)));
        found.extend(self.on_path());
        found.extend(self.named.iter().filter(|path| path.is_file() && !is_only_a_sign(path)).cloned());
        let mut seen = HashSet::new();
        found.retain(|path| seen.insert(identity(path)));
        found
    }

    /// The list a person chooses from. `tried` remembers the versions of those that had to be started.
    pub(crate) fn list(&self, tried: &Tried) -> Vec<PythonEntry> {
        let programs = self.programs_found();
        // Each in a thread of its own: starting Python takes a tenth of a second, and a whole one the first time.
        std::thread::scope(|scope| {
            let asked: Vec<_> = programs.into_iter().map(|path| scope.spawn(move || self.entry(path, tried))).collect();
            asked.into_iter().filter_map(|one| one.join().ok()).collect()
        })
    }

    /// The line of a Python.
    fn entry(&self, path: PathBuf, tried: &Tried) -> PythonEntry {
        let (kind, name) = self.kind_of(&path);
        let said = self.version_said(&path, kind);
        let (version, problem) = if !path.is_file() {
            (said, Some(String::from("The Python it was made from is gone.")))
        } else if let Some(version) = said {
            let problem = too_old(&version);
            (Some(version), problem)
        } else if kind == PythonKind::Venv {
            // Not started: see the top of the file.
            (None, None)
        } else {
            match tried.version_alone(&Program { path: path.clone(), own: kind == PythonKind::Own }) {
                Some(version) => {
                    let problem = too_old(&version);
                    (Some(version), problem)
                }
                None => (None, Some(String::from("It does not start."))),
            }
        };
        PythonEntry { path: path.to_string_lossy().into_owned(), name, version, kind, problem }
    }

    /// What kind of Python a program is, from where it is, and the name of its environment.
    pub(crate) fn kind_of(&self, program: &Path) -> (PythonKind, String) {
        let folder = prefix_of(program);
        if self.own.as_deref() == Some(folder.as_path()) {
            return (PythonKind::Own, String::new());
        }
        if folder.join("pyvenv.cfg").is_file() {
            return (PythonKind::Venv, name_of(&folder));
        }
        if folder.join("conda-meta").is_dir() {
            // The environment conda itself is in is called `base`, whatever its folder.
            let is_base = folder.join("condabin").is_dir();
            return (PythonKind::Conda, if is_base { String::from("base") } else { name_of(&folder) });
        }
        if self.pyenv.as_ref().is_some_and(|pyenv| folder.starts_with(pyenv)) {
            return (PythonKind::Pyenv, name_of(&folder));
        }
        (PythonKind::System, String::new())
    }

    /// The version that files say, when they do.
    fn version_said(&self, program: &Path, kind: PythonKind) -> Option<String> {
        let folder = prefix_of(program);
        match kind {
            PythonKind::Own => {
                std::fs::read_to_string(folder.join(OWN_VERSION)).ok().map(|text| text.trim().to_string())
            }
            PythonKind::Venv => {
                let text = std::fs::read_to_string(folder.join("pyvenv.cfg")).ok()?;
                let of = |line: &str| {
                    let (key, value) = line.split_once('=')?;
                    // `venv` writes `version`, `virtualenv` and `uv` write `version_info`, some with `.final.0`.
                    matches!(key.trim(), "version" | "version_info").then(|| first_three(value.trim()))
                };
                text.lines().find_map(of)
            }
            PythonKind::Conda => inside(&folder.join("conda-meta")).iter().find_map(|file| {
                // `python-3.12.4-h5148396_1.json`, not `python-dateutil-2.9.0-…`.
                let rest = name_of(file).strip_prefix("python-")?.to_string();
                rest.starts_with(|first: char| first.is_ascii_digit())
                    .then(|| rest.split('-').next().unwrap_or_default().to_string())
            }),
            PythonKind::Pyenv => {
                Some(name_of(&folder)).filter(|name| name.starts_with(|first: char| first.is_ascii_digit()))
            }
            PythonKind::System => None,
        }
    }
}

/// The folder of decker's own Python: the one `DECKER_OWN_PYTHON` names, for tests and for those who build decker, else
/// where the installers put it, as for the package (`INSTALLED_LAYOUTS` of `python.rs`). On a Mac only decker Write
/// has it.
pub(crate) fn own_folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("DECKER_OWN_PYTHON") {
        return Some(PathBuf::from(folder)).filter(|folder| folder.is_dir());
    }
    let program = decker_session::full_path(&std::env::current_exe().ok()?);
    let mut folders = own_places(program.parent()?);
    if cfg!(target_os = "macos") {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        folders.extend(
            [PathBuf::from("/"), home]
                .map(|root| root.join("Applications/decker Write.app/Contents/Resources").join(OWN)),
        );
    }
    folders.into_iter().find(|folder| folder.is_dir()).map(|folder| decker_session::full_path(&folder))
}

/// Where the installers put decker's own Python, for a program in `folder`: beside it on Windows, then as on Linux, in
/// the bundle of decker Write on a Mac, and in that bundle for the other apps beside it.
fn own_places(folder: &Path) -> Vec<PathBuf> {
    ["", "../lib/decker", "../Resources", "../../../decker Write.app/Contents/Resources"]
        .iter()
        .map(|place| folder.join(place).join(OWN))
        .collect()
}

/// Folders where Python is usually installed and that `PATH` may lack: an app started from the desktop of a Mac does
/// not have the `PATH` of a terminal.
fn usual_folders(local: Option<PathBuf>, shared: Option<PathBuf>) -> Vec<PathBuf> {
    if cfg!(windows) {
        let parents = [local.map(|folder| folder.join("Programs").join("Python")), shared];
        let folders = parents.into_iter().flatten().flat_map(|parent| inside(&parent));
        return folders.filter(|folder| name_of(folder).starts_with("Python3")).collect();
    }
    let mut folders: Vec<PathBuf> =
        ["/usr/local/bin", "/opt/homebrew/bin", "/usr/bin"].iter().map(PathBuf::from).collect();
    let frameworks = Path::new("/Library/Frameworks/Python.framework/Versions");
    folders.extend(inside(frameworks).into_iter().map(|version| version.join("bin")));
    folders
}

/// The Pythons the launcher of Windows knows (`py -0p`), which reads them in the registry. Empty anywhere else.
pub(crate) fn of_the_launcher() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let mut command = Command::new("py");
    command.arg("-0p");
    answer(command, Duration::from_secs(3)).map(|text| launcher_paths(&text)).unwrap_or_default()
}

/// The paths in what `py -0p` prints: ` -V:3.12 *        C:\Python312\python.exe`.
fn launcher_paths(text: &str) -> Vec<PathBuf> {
    let path = |line: &str| {
        // A path starts at its drive and may have spaces: it is all that follows.
        let at = line.find(":\\")?.checked_sub(1)?;
        Some(PathBuf::from(line[at..].trim())).filter(|path| path.to_string_lossy().ends_with(".exe"))
    };
    text.lines().filter_map(path).collect()
}

/// The folder of the environment a program is in: `/env` for `/env/bin/python`, `C:\env` for `C:\env\python.exe` and
/// for `C:\env\Scripts\python.exe`.
fn prefix_of(program: &Path) -> PathBuf {
    let folder = program.parent().unwrap_or(program);
    let is_inside = matches!(name_of(folder).as_str(), "bin" | "Scripts");
    folder.parent().filter(|_| is_inside).unwrap_or(folder).to_path_buf()
}

/// What makes two paths the same Python: the file they lead to, but for a virtual environment, whose program is often a
/// link to that of another Python.
fn identity(program: &Path) -> PathBuf {
    let folder = prefix_of(program);
    if folder.join("pyvenv.cfg").is_file() {
        return decker_session::full_path(&folder);
    }
    decker_session::full_path(program)
}

/// Whether a file is a sign that Python can be installed, which offers to do so when it is started: that of the
/// Microsoft Store, an empty file, and that of macOS when Apple's tools are not there.
fn is_only_a_sign(path: &Path) -> bool {
    let is_store = path.components().any(|part| part.as_os_str() == "WindowsApps")
        && path.metadata().map_or(true, |file| file.len() == 0);
    let tools = ["/Library/Developer/CommandLineTools/usr/bin/python3", "/Applications/Xcode.app"];
    let is_apple = cfg!(target_os = "macos") && path.starts_with("/usr/bin");
    is_store || is_apple && !tools.iter().any(|tool| Path::new(tool).exists())
}

/// Whether a file is named after its version, `python3.12`, and is not one of its tools, `python3.12-config`.
fn is_named_after_version(path: &Path) -> bool {
    let name = name_of(path);
    let version = name.strip_prefix("python3.").unwrap_or_default();
    !version.is_empty() && version.chars().all(|sign| sign.is_ascii_digit())
}

/// What is in a folder, by name; nothing when it cannot be read.
fn inside(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    paths
}

/// The last part of a path.
fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The numbers of a version, to put the newest first.
fn numbers(version: &str) -> Vec<u32> {
    version.split('.').filter_map(|part| part.parse().ok()).collect()
}

/// `3.12.3` of `3.12.3.final.0`.
fn first_three(version: &str) -> String {
    version.split('.').take(3).collect::<Vec<_>>().join(".")
}

#[cfg(test)]
#[path = "pythons_tests.rs"]
mod tests;
