//! decker's own Python: a component decker can get, update and remove, so that macros run on a computer where nobody
//! installed Python.
//!
//! It is one file for each system, that of python-build-standalone, fetched from where that project publishes it. Its
//! version, address, size and SHA-256 are written in decker (`python-runtime.json`). So what is fetched is what was
//! tested with this decker, whoever holds the server, and knowing that there is a newer one takes no question over the
//! network: an updated decker offers it.
//!
//! It goes in the folder of settings, where no administrator is needed. An installer may instead carry a smaller file,
//! made by `kit/installer/python.mjs`, beside the program: it is then unpacked from there, without a network.
//!
//! Unpacking is done beside the final place and ends with a rename: a computer that is switched off halfway keeps
//! what it had.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use decker_session::{Event, MacroEvent};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};

use super::python::{self, Program, Tried};
use super::pythons::Computer;
use super::types::PythonOffer;
use super::Place;
use crate::host::Host;
use crate::messages::{Push, SessionId};

/// The folder it is in, in that of settings.
const FOLDER: &str = "python-runtime";

/// The file an installer may put beside the program.
const CARRIED: &str = "python-runtime.zip";

/// The file inside that says its version: `3.14.1+20260101`, the version of Python and the day it was built.
const VERSION: &str = "VERSION";

/// How long fetching may take: a slow connection needs half an hour for 30 MB, and gets it.
const PATIENCE: Duration = Duration::from_secs(1800);

/// Only one is fetched at a time, whichever window asks.
static GETTING: Mutex<()> = Mutex::new(());

/// Whether the person gave up the one that is on its way.
static STOPPED: AtomicBool = AtomicBool::new(false);

/// The files that python-build-standalone publishes, one for each system. `python.mjs` reads the same list.
const PUBLISHED: &str = include_str!("python-runtime.json");

/// What [`PUBLISHED`] holds.
#[derive(Deserialize)]
struct Published {
    /// The version of Python, `3.14.11`.
    version: String,
    /// The day it was built, `20261215`, which names the release too.
    build: String,
    /// The address of the folder that has a folder for each release.
    releases: String,
    /// The file of each system, by the names Rust has for the system and its processor: `linux-x86_64`.
    files: HashMap<String, PublishedFile>,
}

/// A file of [`Published`].
#[derive(Deserialize)]
struct PublishedFile {
    /// The system, as the name of the file says it.
    system: String,
    /// What its bytes must hash to, from the list `SHA256SUMS` of the release.
    sha256: String,
    /// How many bytes it has.
    size: u64,
}

/// The file of decker's own Python for this system.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Component {
    /// Its version, as the file [`VERSION`] says it.
    version: String,
    /// Where it is fetched; empty when this decker only knows the file its installer carries.
    #[serde(default)]
    url: String,
    /// What its bytes must hash to, in hexadecimal.
    sha256: String,
    /// How many bytes it has.
    size: u64,
}

impl Component {
    /// The one this decker was built with, else the one published for this system; `None` where there is none. A test names
    /// one on a server of this computer in the environment: any other address there is ignored, so that nothing can
    /// make decker fetch from elsewhere.
    fn of_this_decker() -> Option<Component> {
        let read = |text: &str| serde_json::from_str::<Component>(text).ok();
        let named = std::env::var("DECKER_PYTHON_COMPONENT").ok().and_then(|text| read(&text));
        named
            .filter(|one| decker_papers::is_on_this_computer(&one.url))
            .or_else(|| option_env!("DECKER_BUILT_PYTHON_COMPONENT").and_then(read))
            .or_else(|| Component::published(&format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)))
    }

    /// The one that python-build-standalone publishes for a system.
    fn published(system: &str) -> Option<Component> {
        let Published { version, build, releases, mut files } = serde_json::from_str(PUBLISHED).ok()?;
        let PublishedFile { system, sha256, size } = files.remove(system)?;
        // `%2B` is the `+` of the name.
        let url = format!("{releases}/{build}/cpython-{version}%2B{build}-{system}-install_only_stripped.tar.gz");
        Some(Component { version: format!("{version}+{build}"), url, sha256, size })
    }

    /// Whether it can be had: carried by the installer, or somewhere on the network.
    fn is_there(&self) -> bool {
        carried().is_some() || !self.url.is_empty()
    }
}

/// The folder of decker's own Python, there or not. `DECKER_OWN_PYTHON` names another, for those who build decker.
pub(crate) fn folder(settings: Option<&Path>) -> Option<PathBuf> {
    named_folder().or_else(|| settings.map(|settings| settings.join(FOLDER)))
}

/// The folder `DECKER_OWN_PYTHON` names.
fn named_folder() -> Option<PathBuf> {
    std::env::var_os("DECKER_OWN_PYTHON").filter(|folder| !folder.is_empty()).map(PathBuf::from)
}

/// The version of the one in a folder.
pub(crate) fn installed(folder: &Path) -> Option<String> {
    std::fs::read_to_string(folder.join(VERSION)).ok().map(|text| text.trim().to_string())
}

/// `3.14.1` of `3.14.1+20260101`.
pub(crate) fn shown(version: &str) -> String {
    version.split('+').next().unwrap_or_default().to_string()
}

/// What the list offers to get: nothing when the one that is there is the one of this decker.
pub(crate) fn offer(settings: Option<&Path>) -> Option<PythonOffer> {
    let component = Component::of_this_decker().filter(Component::is_there)?;
    if named_folder().is_some() {
        return None;
    }
    let now = installed(&folder(settings)?);
    (now.as_ref() != Some(&component.version)).then(|| PythonOffer {
        version: shown(&component.version),
        size: component.size,
        update: now.is_some(),
    })
}

/// Whether there is one that decker put there itself.
pub(crate) fn is_removable(settings: Option<&Path>) -> bool {
    named_folder().is_none() && settings.is_some_and(|settings| settings.join(FOLDER).is_dir())
}

/// The file the installer carries: beside the program on Windows, in `/usr/lib/decker` on Linux, and on a Mac in decker
/// Write, where the other apps look too.
fn carried() -> Option<PathBuf> {
    let program = decker_session::full_path(&std::env::current_exe().ok()?);
    let folder = program.parent()?;
    ["", "../lib/decker", "../Resources", "../../../decker Write.app/Contents/Resources"]
        .iter()
        .map(|place| folder.join(place).join(CARRIED))
        .find(|file| file.is_file())
}

/// Gets it and puts it in the folder of settings; gives its program. `carried` is the file of the installer when there
/// is one, `tell` hears how many bytes came, and says whether to go on.
fn get(
    component: &Component,
    carried: Option<&Path>,
    settings: &Path,
    tried: &Tried,
    tell: &mut dyn FnMut(u64) -> bool,
) -> Result<PathBuf, String> {
    let place = settings.join(FOLDER);
    let (file, new, old) = (place.with_extension("part"), place.with_extension("new"), place.with_extension("old"));
    let cannot = |path: &Path| {
        let path = path.to_path_buf();
        move |error: std::io::Error| decker_disk::refused(&path, &error)
    };
    std::fs::create_dir_all(settings).map_err(cannot(settings))?;
    // What an attempt that was cut short left.
    clear(&new).map_err(cannot(&new))?;
    let done = (|| {
        match carried {
            Some(carried) => copy(&mut std::fs::File::open(carried).map_err(cannot(carried))?, component, &file, tell),
            None => fetch(component, &file, tell),
        }?;
        unpack(&file, &new)?;
        let said = new.join(VERSION);
        std::fs::write(&said, &component.version).map_err(cannot(&said))?;
        // Tried where it is, before the one that works is touched.
        let computer = Computer { own: Some(new.clone()), windows: cfg!(windows), ..Computer::default() };
        let path = computer.own_program().ok_or("decker's Python is not complete. Try again.")?;
        tried.version_alone(&Program { path, own: true }).ok_or("decker's Python does not start on this computer.")?;
        clear(&old).map_err(cannot(&old))?;
        if place.exists() {
            std::fs::rename(&place, &old).map_err(cannot(&place))?;
        }
        std::fs::rename(&new, &place).map_err(|error| {
            // The one that was there comes back.
            let _ = std::fs::rename(&old, &place);
            decker_disk::refused(&place, &error)
        })
    })();
    // Nothing is left behind, however it ended. What cannot be removed now is at the next time.
    let _ = std::fs::remove_file(&file);
    let _ = clear(&new);
    let _ = clear(&old);
    done?;
    let computer = Computer { own: Some(place), windows: cfg!(windows), ..Computer::default() };
    computer.own_program().ok_or_else(|| String::from("decker's Python is not complete. Try again."))
}

/// Removes a folder that may not be there.
fn clear(folder: &Path) -> std::io::Result<()> {
    if folder.exists() {
        std::fs::remove_dir_all(folder)
    } else {
        Ok(())
    }
}

/// Fetches the file.
fn fetch(component: &Component, to: &Path, tell: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
    let mut answer = decker_papers::download(&component.url, PATIENCE)
        .map_err(|why| format!("Could not get decker's Python: {why} You can choose another Python in the list."))?;
    copy(&mut answer, component, to, tell)
}

/// Writes what comes to a file, and checks that it is the file expected.
fn copy(
    from: &mut dyn Read,
    component: &Component,
    to: &Path,
    tell: &mut dyn FnMut(u64) -> bool,
) -> Result<(), String> {
    let mut file = std::fs::File::create(to).map_err(|error| decker_disk::refused(to, &error))?;
    let mut hash = Sha256::new();
    let mut done: u64 = 0;
    let mut piece = vec![0; 1 << 16];
    // One byte more than expected is enough to know that it is another file.
    let mut from = from.take(component.size + 1);
    loop {
        let read = from
            .read(&mut piece)
            .map_err(|_| String::from("The connection was lost while getting decker's Python. Try again."))?;
        if read == 0 {
            break;
        }
        file.write_all(&piece[..read]).map_err(|error| decker_disk::refused(to, &error))?;
        hash.update(&piece[..read]);
        done += read as u64;
        if !tell(done) {
            return Err(String::from("Canceled."));
        }
    }
    let found: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    if done < component.size {
        return Err(String::from("The connection was lost while getting decker's Python. Try again."));
    }
    if found != component.sha256.to_lowercase() {
        return Err(String::from(
            "The file of decker's Python is not the one expected (its checksum differs). Nothing was installed.",
        ));
    }
    Ok(())
}

/// What unpacking may end with.
type Unpacked = Result<(), Box<dyn std::error::Error>>;

/// Unpacks the file in a new folder: a `.tar.gz` that was published, or a zip file of `python.mjs`.
fn unpack(file: &Path, folder: &Path) -> Result<(), String> {
    let work = || -> Unpacked {
        let mut start = [0; 2];
        std::fs::File::open(file)?.read_exact(&mut start)?;
        // The two bytes every gzip file starts with.
        if start == [0x1f, 0x8b] {
            unpack_published(file, folder)
        } else {
            unpack_zip(file, folder)
        }
    };
    work().map_err(|error| format!("Could not unpack decker's Python in {}: {error}.", folder.display()))
}

/// Unpacks what python-build-standalone published: all is in a folder `python`, which is left out of the names.
fn unpack_published(file: &Path, folder: &Path) -> Unpacked {
    let bytes = flate2::read::GzDecoder::new(std::io::BufReader::new(std::fs::File::open(file)?));
    let mut archive = tar::Archive::new(bytes);
    for entry in archive.entries()? {
        let mut entry = entry?;
        let name: PathBuf = entry.path()?.components().skip(1).collect();
        // A name that leads out of the folder is no name of ours.
        let is_inside = name.components().all(|part| matches!(part, std::path::Component::Normal(_)));
        if !is_inside || entry.header().entry_type().is_dir() || is_left_out(&name) {
            continue;
        }
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(folder))?;
        entry.unpack(&path)?;
    }
    Ok(())
}

/// Whether a file of the archive is one that no macro uses, a third of them all: Tk and what is made with it, what
/// compiles extensions, what installs pip (which is there), and the library for programs that hold a Python.
fn is_left_out(name: &Path) -> bool {
    const FOLDERS: [&str; 6] = ["include", "share", "libs", "idlelib", "turtledemo", "ensurepip"];
    const STARTS: [&str; 6] = ["tcl", "tk", "libtcl", "libtk", "_tkinter", "libpython"];
    let mut parts = name.iter().map(|part| part.to_string_lossy()).take_while(|part| part != "site-packages");
    parts.any(|part| FOLDERS.contains(&&*part) || STARTS.iter().any(|start| part.starts_with(start)))
}

/// Unpacks a zip file.
fn unpack_zip(file: &Path, folder: &Path) -> Unpacked {
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(file)?))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        // A name that leads out of the folder is no name of ours.
        let Some(name) = entry.enclosed_name().filter(|_| !entry.is_dir()) else { continue };
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(folder))?;
        std::io::copy(&mut entry, &mut std::fs::File::create(&path)?)?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode & 0o755))?;
        }
    }
    Ok(())
}

impl Host {
    /// Gets decker's own Python and gives its program.
    pub(super) fn get_python(&self, session: SessionId) -> Result<String, String> {
        let component = Component::of_this_decker()
            .filter(Component::is_there)
            .ok_or("There is no Python of decker's own for this system. Choose another in the list.")?;
        let settings = self.macros.settings();
        let settings = settings.folder().ok_or("decker has no settings folder on this computer.")?;
        let _alone = GETTING.try_lock().map_err(|_| "decker's Python is already on its way.")?;
        self.no_macro_runs()?;
        STOPPED.store(false, Ordering::SeqCst);
        let mut last = 0;
        let mut tell = |done: u64| {
            // A hundred times at most: a window has better to do than draw each piece.
            if (done - last) * 100 >= component.size || done == component.size {
                last = done;
                let event = MacroEvent::GettingPython { done, total: component.size };
                (self.pusher)(Push { session, event: Event::Macro(event) });
            }
            !STOPPED.load(Ordering::SeqCst)
        };
        let program = get(&component, carried().as_deref(), settings, &self.macros.pythons, &mut tell)?;
        log::info!("decker's own Python {} is there", component.version);
        Ok(program.to_string_lossy().into_owned())
    }

    /// Gives up the one that is on its way, at the next bytes that come. What was there stays.
    pub(super) fn stop_python() {
        STOPPED.store(true, Ordering::SeqCst);
    }

    /// Removes decker's own Python.
    pub(super) fn remove_python(&self) -> Result<(), String> {
        let settings = self.macros.settings();
        let own = folder(settings.folder()).filter(|_| is_removable(settings.folder()));
        let own = own.ok_or("decker's Python is not there.")?;
        self.no_macro_runs()?;
        let computer = Computer { own: Some(own.clone()), windows: cfg!(windows), ..Computer::default() };
        if let Some(program) = computer.own_program() {
            settings.forget_python(&program).map_err(|error| error.to_string())?;
        }
        clear(&own).map_err(|error| decker_disk::refused(&own, &error))
    }

    /// Refuses while a macro runs: it may be on the Python that is about to go.
    fn no_macro_runs(&self) -> Result<(), String> {
        let is_idle = self.macros.runs().is_empty();
        is_idle.then_some(()).ok_or_else(|| String::from("A macro is running. Wait until it ends, or stop it."))
    }

    /// Whether a macro may start without asking which Python is meant. The one an installer carries is put in place
    /// here, the first time it is needed.
    pub(super) fn python_is_settled(&self, session: SessionId, place: &Place) -> bool {
        let settings = self.macros.settings();
        let document = python::ForDocument { key: &place.key, beside: place.folder_seen() };
        python::is_settled(&settings, &document) || carried().is_some() && self.get_python(session).is_ok()
    }
}

#[cfg(test)]
#[path = "component_tests.rs"]
mod tests;
