//! Where apps are found, and who may come in.
//!
//! Each running app has a file in a folder of the person's (`run/`), which says where to
//! reach it: a Unix socket in the same folder, or a named pipe on Windows. Never a port: a
//! port can be reached by every user of the computer, and by any page open in a browser.
//!
//! The folder is what keeps others out. On Linux and macOS only the person can enter it (its
//! mode is 0700), so only their programs can read the file or reach the socket. On Windows the
//! folder is in the person's profile, which others cannot read; the pipe has a random name
//! and refuses other computers. In both cases the first line must repeat a random word from
//! the file.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use decker_host::{random_word, Area};
use interprocess::local_socket::{prelude::*, GenericFilePath, Listener, ListenerOptions, Stream};
use serde::{Deserialize, Serialize};

/// The folder, inside decker's own.
const FOLDER: &str = "run";

/// Where an app can be reached: what its file says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Address {
    /// The name of the socket or the pipe.
    pub name: String,
    /// The word to say first.
    pub token: String,
}

/// The files of an app, removed when it ends.
pub struct Note {
    /// The file that says where the app is.
    file: PathBuf,
}

impl Drop for Note {
    fn drop(&mut self) {
        // One that stays is removed by whoever finds nobody there (see `running`).
        let _ = std::fs::remove_file(&self.file);
    }
}

/// The folder where the apps of this person leave their files: in the folder the system
/// gives for such things (`XDG_RUNTIME_DIR`), else beside the working folders.
pub(super) fn folder() -> PathBuf {
    let own = std::env::var_os("DECKER_SETTINGS_FOLDER").is_some_and(|folder| !folder.is_empty());
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|folder| folder.is_absolute());
    match runtime.filter(|_| cfg!(unix) && !own) {
        Some(runtime) => runtime.join("decker").join(FOLDER),
        None => Area::standard().root().with_file_name(FOLDER),
    }
}

/// Makes the folder, for the person alone.
#[cfg(unix)]
pub(super) fn private(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    // One that was there may be open to others. Changing it fails when it is not the person's,
    // and then it is not used.
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
}

/// Makes the folder, inside the person's profile.
#[cfg(not(unix))]
pub(super) fn private(folder: &Path) -> io::Result<()> {
    std::fs::create_dir_all(folder)
}

/// Starts to listen, with the files in a folder, and leaves a file that says where.
///
/// # Errors
///
/// What the system says when the folder, the file or the socket cannot be made.
pub(super) fn listen_in(folder: &Path) -> io::Result<(Listener, Note, Address)> {
    private(folder)?;
    let token = random_word();
    // Part of another random word: the name of a pipe can be listed, the token must not be
    // guessed from it. Short, since the path of a socket has about a hundred letters at most.
    let word: String = random_word().chars().take(12).collect();
    let name = if cfg!(windows) {
        format!(r"\\.\pipe\decker-{word}")
    } else {
        folder.join(format!("{word}.sock")).to_string_lossy().into_owned()
    };
    let listener = ListenerOptions::new().name(name.as_str().to_fs_name::<GenericFilePath>()?).create_sync()?;
    let address = Address { name, token };
    let file = folder.join(format!("{word}.json"));
    // Written beside and renamed, so that nobody reads half of it.
    let beside = folder.join(format!("{word}.new"));
    let mut written = std::fs::File::create(&beside)?;
    written.write_all(serde_json::to_string(&address)?.as_bytes())?;
    drop(written);
    std::fs::rename(&beside, &file)?;
    Ok((listener, Note { file }, address))
}

/// The apps that say they are running.
pub fn running() -> Vec<Address> {
    running_in(&folder()).into_iter().map(|(_, address)| address).collect()
}

/// The apps that say so in a given folder.
pub(super) fn running_at(folder: &Path) -> Vec<Address> {
    running_in(folder).into_iter().map(|(_, address)| address).collect()
}

/// The files of a folder that say where an app is.
fn running_in(folder: &Path) -> Vec<(PathBuf, Address)> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut files: Vec<PathBuf> = entries.filter(|path| path.extension().is_some_and(|end| end == "json")).collect();
    files.sort();
    let read = |file: PathBuf| {
        let address = serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
        Some((file, address))
    };
    files.into_iter().filter_map(read).collect()
}

/// Connects to an app. Where nobody listens any more (the app crashed), its files are removed.
///
/// # Errors
///
/// What the system says when nobody answers.
pub fn knock(address: &Address) -> io::Result<Stream> {
    let connected = Stream::connect(address.name.as_str().to_fs_name::<GenericFilePath>()?);
    let gone = |error: &io::Error| matches!(error.kind(), io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound);
    if connected.as_ref().is_err_and(gone) {
        for (file, _) in running_in(&folder()).iter().filter(|(_, known)| known == address) {
            let _ = std::fs::remove_file(file);
            if cfg!(unix) {
                let _ = std::fs::remove_file(&address.name);
            }
        }
    }
    connected
}
