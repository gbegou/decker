//! What of a document's history is believed, and where it may be shared.
//!
//! A document comes from anybody, and its `.git` folder with it. The settings of git in there can name programs to
//! start, other folders, other servers. libgit2 is therefore given a clean copy of them, made anew at each opening
//! with the few that decker uses ([`decker_disk::gits::tidy`]); the file in the folder stays as it is, for whoever uses
//! git on it.
//!
//! The address of the shared place comes with the document too. Nothing is asked of it before the person has seen it:
//! see [`agree`].

use std::collections::BTreeSet;
use std::io::Read as _;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use git2::{ConfigLevel, Repository};
use tempfile::TempDir;

use crate::HistoryError;

/// The addresses the person typed or agreed to since the program started, and those the host says they agreed to
/// before.
static AGREED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Notes that the person typed this address of a shared place, or saw it and agreed to it: documents may be sent
/// there and received from there, whatever document names it.
pub fn agree(address: &str) {
    AGREED.lock().unwrap_or_else(PoisonError::into_inner).insert(address.trim().to_string());
}

/// Whether the person agreed to an address.
pub(crate) fn is_agreed(address: &str) -> bool {
    AGREED.lock().unwrap_or_else(PoisonError::into_inner).contains(address)
}

/// Whether an address is one of the web (`https://…`), which can be agreed to for good: a folder of this computer is
/// agreed to while the program runs, since a document could name one later that holds something else.
pub fn is_web(address: &str) -> bool {
    address.trim().to_ascii_lowercase().starts_with("https://")
}

/// Whether an address is that of this very computer without encryption: for who runs a server of their own.
fn is_own_server(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("http://") else { return false };
    let host = rest.split('/').next().unwrap_or_default();
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    !host.contains('@') && ["127.0.0.1", "localhost"].contains(&name)
}

/// Whether a place is a folder of this computer rather than an address. `ext::program` is neither: git starts it.
pub(crate) fn is_folder(place: &str) -> bool {
    // Addresses are `https://host/…`, or `user@host:path` for ssh.
    !place.contains("://") && !place.contains("::") && !(place.contains('@') && place.contains(':'))
}

/// Refuses an address decker does not share with.
///
/// # Errors
///
/// [`HistoryError::Address`].
pub(crate) fn verify(address: &str) -> Result<(), HistoryError> {
    if is_web(address) || is_folder(address) || is_own_server(address) {
        return Ok(());
    }
    Err(HistoryError::Address(address.to_string()))
}

/// The repository of a folder, read with a clean copy of its settings, which lives as long as the folder given with it.
///
/// # Errors
///
/// [`HistoryError::Inside`] when the folder's `.git` leads to the history of another folder; [`HistoryError::Git`] or
/// [`HistoryError::Io`] when it cannot be read.
pub(crate) fn open(folder: &Path) -> Result<(Repository, TempDir), HistoryError> {
    let repository = Repository::open(folder)?;
    if !is_own(folder, &repository) {
        return Err(HistoryError::Inside(repository.path().display().to_string()));
    }
    let clean = clean(&repository)?;
    // The settings may have named another folder: its files would go in the versions, and a version brought back would
    // be written there.
    repository.set_workdir(folder, false)?;
    Ok((repository, clean))
}

/// Puts a clean copy of the settings of a repository in the place of its own, in memory.
pub(crate) fn clean(repository: &Repository) -> Result<TempDir, HistoryError> {
    let place = tempfile::tempdir().map_err(|source| io(&std::env::temp_dir(), source))?;
    let settings = place.path().join("config");
    std::fs::write(&settings, decker_disk::gits::tidy(&settings_of(repository)))
        .map_err(|source| io(&settings, source))?;
    // A history can have settings of one of its folders, in a file of their own.
    let none = place.path().join("none");
    std::fs::write(&none, "").map_err(|source| io(&none, source))?;
    // The object is the one the repository reads: what is put in it is what libgit2 finds from now on.
    let mut config = repository.config()?;
    config.add_file(&settings, ConfigLevel::Local, true)?;
    config.add_file(&none, ConfigLevel::Worktree, true)?;
    Ok(place)
}

/// The settings of a repository as its file has them; empty when it cannot be read.
fn settings_of(repository: &Repository) -> String {
    let file = repository.commondir().join("config");
    if !file.is_file() {
        return String::new();
    }
    let mut text = Vec::new();
    // What cannot be read is as if it were not there: the versions are read without it.
    let _ = std::fs::File::open(&file)
        .and_then(|file| file.take(decker_disk::gits::LONGEST_SETTINGS).read_to_end(&mut text));
    String::from_utf8_lossy(&text).into_owned()
}

/// Whether a history is that of the folder. git can keep it elsewhere, for a folder that is a second one of a
/// repository (`git worktree`) or a part of another (a submodule): that place then names the folder back. One that
/// does not is the history of something else.
fn is_own(folder: &Path, repository: &Repository) -> bool {
    let here = folder.join(".git");
    let same =
        |one: &Path, other: &Path| matches!((one.canonicalize(), other.canonicalize()), (Ok(a), Ok(b)) if a == b);
    if here.is_symlink() {
        return false;
    }
    if here.is_dir() {
        return same(repository.commondir(), &here);
    }
    let named = std::fs::read_to_string(repository.path().join("gitdir"));
    let is_second = named.is_ok_and(|named| same(Path::new(named.trim()), &here));
    let settings = git2::Config::open(&repository.path().join("config"));
    let back = settings.and_then(|settings| settings.get_path("core.worktree"));
    is_second || back.is_ok_and(|back| same(&repository.path().join(back), folder))
}

/// An error of the disk about a path.
fn io(path: &Path, source: std::io::Error) -> HistoryError {
    HistoryError::Io { path: path.display().to_string(), source }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_is_shared_with_the_web_or_a_folder_and_nothing_else() {
        let taken =
            ["https://a.org/x.git", "HTTPS://a.org/x", "/shared/paper", "C:\\Shared\\paper", "http://localhost:80/x"];
        for taken in taken {
            assert!(verify(taken).is_ok(), "{taken}");
        }
        let refused = [
            "file:///home/ana/private",
            "ext::sh -c evil",
            "http://a.org/x",
            "http://localhost@evil.org/x",
            "http://localhost.evil.org/x",
            "ssh://git@a.org/x",
            "git@a.org:x",
            "git://a.org/x",
        ];
        for refused in refused {
            assert!(verify(refused).is_err(), "{refused}");
        }
        assert!(is_web("https://a.org") && !is_web("/shared") && !is_web("http://localhost/x"));
    }
}
