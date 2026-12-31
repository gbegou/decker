//! The list of Pythons, on computers made of folders.

use super::*;

/// Writes a file and the folders it is in.
fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
    std::fs::write(path, text).expect("a file");
}

/// A computer in a folder, with nothing on it.
fn computer(root: &Path, windows: bool) -> Computer {
    Computer {
        windows,
        home: Some(root.join("home")),
        beside: root.join("doc"),
        pyenv: Some(root.join("home/.pyenv")),
        ..Computer::default()
    }
}

/// The kind, the name, the version and whether it can be chosen, of each line.
fn lines(computer: &Computer) -> Vec<(PythonKind, String, String, bool)> {
    let list = computer.list(&Tried::default());
    list.into_iter().map(|one| (one.kind, one.name, one.version.unwrap_or_default(), one.problem.is_none())).collect()
}

/// A line that is expected.
fn line(kind: PythonKind, name: &str, version: &str, can: bool) -> (PythonKind, String, String, bool) {
    (kind, name.to_string(), version.to_string(), can)
}

#[test]
fn conda_environments_are_found_without_starting_them_on_windows_and_elsewhere() {
    for windows in [true, false] {
        let place = tempfile::tempdir().expect("a folder");
        let root = place.path();
        let python = if windows { "python.exe" } else { "bin/python" };
        let environment = |folder: PathBuf, version: &str| {
            put(&folder.join(python), "not a program");
            put(&folder.join(format!("conda-meta/python-{version}-h1_0_cpython.json")), "{}");
            put(&folder.join("conda-meta/python-dateutil-2.9.0-py_0.json"), "{}");
        };
        let base = root.join("home/anaconda3");
        environment(base.clone(), "3.12.4");
        std::fs::create_dir_all(base.join("condabin")).expect("a folder");
        environment(base.join("envs/thesis"), "3.13.1");
        environment(base.join("envs/old"), "3.8.19");
        // One conda was told to make somewhere else, named only in its own list, and one that is gone.
        environment(root.join("elsewhere/flow"), "3.11.0");
        // An environment without Python is not listed.
        put(&base.join("envs/r-only/conda-meta/history"), "");
        let known = [root.join("elsewhere/flow"), root.join("gone"), base.clone()];
        let known: Vec<String> = known.iter().map(|path| path.to_string_lossy().into_owned()).collect();
        put(&root.join("home/.conda/environments.txt"), &known.join("\r\n"));

        let mut computer = computer(root, windows);
        let conda = PythonKind::Conda;
        let expected = [
            line(conda, "flow", "3.11.0", true),
            line(conda, "base", "3.12.4", true),
            line(conda, "old", "3.8.19", false),
            line(conda, "thesis", "3.13.1", true),
        ];
        assert_eq!(lines(&computer), expected);
        let old = computer.list(&Tried::default()).remove(2);
        assert_eq!(old.problem.as_deref(), Some("Macros need Python 3.10 or newer."));
        // The one decker was started from comes first.
        computer.conda = vec![base.join("envs/thesis")];
        assert_eq!(lines(&computer)[0], expected[3]);
        // Installed for everybody.
        computer.home = None;
        computer.conda = Vec::new();
        computer.conda_parents = vec![root.join("home")];
        assert_eq!(lines(&computer), [expected[1].clone(), expected[2].clone(), expected[3].clone()]);
    }
}

#[test]
fn a_virtual_environment_beside_the_document_is_listed_and_never_started() {
    let place = tempfile::tempdir().expect("a folder");
    let root = place.path();
    let mark = root.join("started");
    let program = root.join("doc/.venv/bin/python");
    put(&program, &format!("#!/bin/sh\ntouch '{}'\n", mark.display()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("made a program");
    }
    put(&root.join("doc/.venv/pyvenv.cfg"), "home = /usr/bin\nversion_info = 3.12.3.final.0\n");
    put(&root.join("doc/venv/bin/python"), "");
    put(&root.join("doc/venv/pyvenv.cfg"), "home = /usr/bin\n");
    let computer = computer(root, false);
    let venv = PythonKind::Venv;
    assert_eq!(lines(&computer), [line(venv, ".venv", "3.12.3", true), line(venv, "venv", "", true)]);
    assert!(!mark.exists());
}

#[cfg(unix)]
#[test]
fn a_virtual_environment_whose_python_is_gone_is_said_to_be_broken() {
    let place = tempfile::tempdir().expect("a folder");
    let root = place.path();
    put(&root.join("doc/.venv/pyvenv.cfg"), "version = 3.12.3\n");
    std::fs::create_dir_all(root.join("doc/.venv/bin")).expect("a folder");
    std::os::unix::fs::symlink(root.join("gone"), root.join("doc/.venv/bin/python")).expect("a link");
    let list = computer(root, false).list(&Tried::default());
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].problem.as_deref(), Some("The Python it was made from is gone."));
    assert_eq!(list[0].version.as_deref(), Some("3.12.3"));
}

#[test]
fn the_versions_of_pyenv_are_listed_newest_first() {
    for (windows, inside, python) in [(false, "versions", "bin/python"), (true, "pyenv-win/versions", "python.exe")] {
        let place = tempfile::tempdir().expect("a folder");
        let versions = place.path().join("home/.pyenv").join(inside);
        for version in ["3.9.18", "3.13.0", "3.12.11"] {
            put(&versions.join(version).join(python), "");
        }
        let pyenv = PythonKind::Pyenv;
        assert_eq!(
            lines(&computer(place.path(), windows)),
            [
                line(pyenv, "3.13.0", "3.13.0", true),
                line(pyenv, "3.12.11", "3.12.11", true),
                line(pyenv, "3.9.18", "3.9.18", false)
            ]
        );
    }
}

#[cfg(unix)]
#[test]
fn a_python_of_the_system_is_started_once_and_listed_once() {
    use std::os::unix::fs::{symlink, PermissionsExt as _};
    let place = tempfile::tempdir().expect("a folder");
    let root = place.path();
    let programs = root.join("bin-of-system");
    let python = |name: &str, script: &str| {
        put(&programs.join(name), &format!("#!/bin/sh\n{script}\n"));
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(programs.join(name), mode).expect("made a program");
    };
    python("python3.12", &format!("echo x >> '{}'\necho 3.12.5", root.join("starts").display()));
    python("python3.9", "echo 3.9.2");
    python("python3.11", "exit 3");
    python("python3.12-config", "echo 1.0.0");
    symlink("python3.12", programs.join("python3")).expect("a link");
    let mut computer = computer(root, false);
    computer.programs = vec![PathBuf::from("."), programs.clone(), programs];
    let tried = Tried::default();
    let list = computer.list(&tried);
    let said: Vec<_> = list.iter().map(|one| (one.version.as_deref(), one.problem.as_deref())).collect();
    let old = Some("Macros need Python 3.10 or newer.");
    assert_eq!(said, [(Some("3.12.5"), None), (None, Some("It does not start.")), (Some("3.9.2"), old)]);
    computer.list(&tried);
    assert_eq!(std::fs::read_to_string(root.join("starts")).expect("started"), "x\n");
}

#[test]
fn deckers_own_python_is_first_and_known_in_the_layout_of_each_installer() {
    let place = tempfile::tempdir().expect("a folder");
    let root = place.path();
    put(&root.join("own/bin/python3"), "");
    put(&root.join("own/VERSION"), "3.14.1\n");
    put(&root.join("home/.pyenv/versions/3.13.0/bin/python"), "");
    let mut computer = computer(root, false);
    computer.own = Some(root.join("own"));
    let expected = [line(PythonKind::Own, "", "3.14.1", true), line(PythonKind::Pyenv, "3.13.0", "3.13.0", true)];
    assert_eq!(lines(&computer), expected);

    let layouts = [
        ("usr/bin", "usr/lib/decker/python-runtime"),
        ("decker", "decker/python-runtime"),
        ("decker Write.app/Contents/MacOS", "decker Write.app/Contents/Resources/python-runtime"),
        ("decker Stage.app/Contents/MacOS", "decker Write.app/Contents/Resources/python-runtime"),
    ];
    for (program, own) in layouts {
        let disk = tempfile::tempdir().expect("a folder");
        std::fs::create_dir_all(disk.path().join(program)).expect("a folder");
        std::fs::create_dir_all(disk.path().join(own)).expect("a folder");
        let found = own_places(&disk.path().join(program)).into_iter().find(|folder| folder.is_dir());
        let full = |path: PathBuf| std::fs::canonicalize(path).expect("it is there");
        assert_eq!(found.map(full), Some(full(disk.path().join(own))), "{program}");
    }
}

#[test]
fn the_list_of_the_launcher_and_the_signs_of_the_store_are_read() {
    let said = " -V:3.13 *        C:\\Users\\Ana Lima\\AppData\\Local\\Programs\\Python\\Python313\\python.exe\r\n \
                 -V:Continuum/3.12 C:\\anaconda3\\python.exe\r\n\r\nNothing else\r\n";
    let paths = launcher_paths(said);
    assert_eq!(paths.len(), 2);
    assert!(paths[0].to_string_lossy().starts_with("C:\\Users\\Ana Lima"));
    let place = tempfile::tempdir().expect("a folder");
    let apps = place.path().join("Microsoft/WindowsApps");
    put(&apps.join("python.exe"), "");
    let mut computer = computer(place.path(), true);
    computer.programs = vec![apps];
    assert!(lines(&computer).is_empty());
}
