//! The versions of a folder: saving one, listing them, reading and restoring one.
//!
//! A version is a git commit of the document's folder, made and read with the library libgit2,
//! so git need not be installed. The person never sees the word: they save a version with a
//! note, compare with one, go back to one. Whoever knows git finds an ordinary repository.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use git2::{ObjectType, Oid, Repository, RepositoryInitOptions, Signature, Sort};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::trouble::Doing;

/// The files of decker that are no part of a document: the copy written while saving, the recovery
/// copy (see `decker-session`, `recovery.rs`) and the pages of the last build (`places.rs` there), on
/// which two people would not agree. They are named in the `.gitignore` of a folder when its versions
/// are started, for who uses git on it.
pub(crate) const IGNORED: &str = "# Written by decker: its working copies are not part of the document.\n\
                       .*.saving\n.*.recovery\n.*.recovery.held\nchapters/.places\n";

/// How the file of the text is called, unless it is said otherwise.
pub(crate) const MAIN: &str = "document.md";

/// The e-mail address that signs versions when the person gave none. git wants one;
/// `.invalid` is a domain reserved for addresses that lead nowhere.
const NO_EMAIL: &str = "unknown@decker.invalid";

/// Why something about versions could not be done.
#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    /// git refused something in the folder, or the server something of the sharing. What is
    /// said is ours (`trouble.rs`); git's own words are in the log.
    #[error("{}", crate::trouble::sentence(*.doing, .source))]
    Git {
        /// What was being done.
        doing: Doing,
        /// What git said.
        source: git2::Error,
    },
    /// A file could not be read or written.
    #[error("{}", decker_disk::refused(.path, .source))]
    Io {
        /// The file.
        path: String,
        /// What the system said.
        source: std::io::Error,
    },
    /// The folder is inside a git repository that is not its own: its versions are
    /// those of that repository, which decker leaves alone.
    #[error("This folder is part of the git repository at {0}. Its versions are kept there, with git.")]
    Inside(String),
    /// There is no version with this id.
    #[error("Version {0} does not exist.")]
    NoVersion(String),
    /// Something about sharing needs a version, and none was saved yet.
    #[error("There is no version to share yet. Save a version first.")]
    NothingYet,
    /// The address of the shared place came with the document, and the person has not said that it is theirs.
    #[error("This document came with the address {0}. Check it in the Versions panel before you send or receive.")]
    NotAgreed(String),
    /// The address is of a kind decker does not share with.
    #[error("Could not use the address {0}. Use one that starts with https://, or a folder.")]
    Address(String),
    /// The document is not shared: it was given no place to be sent to.
    #[error("This document is not shared yet. Choose where to share it first.")]
    NotShared,
    /// The shared place has versions this folder has not received.
    #[error("Someone else sent changes. Receive them first, then send yours.")]
    Behind,
    /// The place to join is there, and has no document: whoever shares one has not sent it.
    #[error(
        "Nothing has been sent to this address yet. Ask the person who shares the document to click Send, then try again."
    )]
    NothingSent,
    /// The shared place holds a document that has nothing in common with this one.
    #[error("The address holds another document. Choose another address.")]
    Unrelated,
    /// The shared place asks who is there: a user name and an access token (or
    /// password) are needed, or those given were refused.
    #[error("The server refused the user name or the access token. Check them, then try again.")]
    Access,
}

impl HistoryError {
    /// An error of git while doing something; its own words go to the log.
    pub(crate) fn of_git(doing: Doing, source: git2::Error) -> HistoryError {
        crate::trouble::note(doing, &source);
        HistoryError::Git { doing, source }
    }
}

/// An error of git about the versions of the folder: what `?` makes of it.
impl From<git2::Error> for HistoryError {
    fn from(source: git2::Error) -> HistoryError {
        HistoryError::of_git(Doing::Versions, source)
    }
}

/// The identity of a version: the id of its commit, as 40 letters and digits.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct VersionId(pub String);

/// A version of a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
pub struct Version {
    /// Its identity.
    pub id: VersionId,
    /// What the person wrote about it when saving it.
    pub note: String,
    /// The name of who saved it.
    pub author: String,
    /// When, as an ISO 8601 date and time in UTC (`2026-12-07T14:30:00Z`).
    pub date: String,
}

/// Who saves a version.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Signer {
    /// Their name; "Unknown" is written when it is empty.
    pub name: String,
    /// Their e-mail address; may be empty.
    pub email: String,
}

/// The versions of a folder.
pub struct Versions {
    /// The git repository of the folder.
    pub(crate) repository: Repository,
    /// The folder whose files are kept; the repository is its `.git`.
    pub(crate) folder: PathBuf,
    /// The name of the file of the text: see [`Versions::with_text`].
    pub(crate) main: String,
    /// Where the settings the repository is read with are: see [`crate::trusted`].
    pub(crate) settings: tempfile::TempDir,
}

/// Makes the versions keep and give back the very bytes of the files, whatever git's settings
/// of this computer say.
///
/// Git for Windows sets `core.autocrlf` for the whole computer, and the library decker keeps
/// versions with reads that setting: a version brought back (or a shared document joined)
/// then had Windows line ends in `document.md`, which the session reads as a different text.
/// decker reads every repository with "no conversion" ([`decker_disk::gits::tidy`]); it is set in the
/// folder's own settings too when decker makes them, for whoever uses git there.
pub(crate) fn exact_bytes(repository: &Repository) -> Result<(), HistoryError> {
    repository.config()?.set_bool("core.autocrlf", false)?;
    Ok(())
}

/// Leaves the files of [`IGNORED`] out for decker itself, whatever the `.gitignore` says: the person
/// may have one of their own.
fn leave_ours_out(repository: &Repository) -> Result<(), HistoryError> {
    repository.add_ignore_rule(IGNORED)?;
    Ok(())
}

/// A new repository in a folder, `bare` for a shared place that only holds history. What git
/// itself copies into each new one from a folder of this computer, a dozen sample scripts, is
/// left out: they went into every `.dkw` file, for nobody.
pub(crate) fn new_repository(folder: &Path, bare: bool) -> Result<Repository, HistoryError> {
    let mut choices = RepositoryInitOptions::new();
    choices.external_template(false).bare(bare);
    Ok(Repository::init_opts(folder, &choices)?)
}

impl Versions {
    /// The versions of a folder; `None` when none was ever saved there (the folder is
    /// not a git repository).
    ///
    /// # Errors
    ///
    /// [`HistoryError::Git`] when the folder is a repository that git cannot read.
    pub fn open(folder: &Path) -> Result<Option<Versions>, HistoryError> {
        if !folder.join(".git").exists() {
            return Ok(None);
        }
        let (repository, settings) = crate::trusted::open(folder)?;
        leave_ours_out(&repository)?;
        Ok(Some(Versions { repository, folder: folder.to_path_buf(), main: MAIN.to_string(), settings }))
    }

    /// Starts keeping versions of a folder, or opens them if they were started
    /// already. Nothing is saved yet: see [`Versions::save`].
    ///
    /// # Errors
    ///
    /// [`HistoryError::Inside`] when the folder is inside another repository;
    /// [`HistoryError::Git`] or [`HistoryError::Io`] when the folder cannot be written.
    pub fn start(folder: &Path) -> Result<Versions, HistoryError> {
        if let Some(versions) = Versions::open(folder)? {
            return Ok(versions);
        }
        // `discover` looks in the folders above too.
        if let Ok(above) = Repository::discover(folder) {
            let place = above.workdir().unwrap_or(above.path()).display().to_string();
            return Err(HistoryError::Inside(place));
        }
        let repository = new_repository(folder, false)?;
        exact_bytes(&repository)?;
        leave_ours_out(&repository)?;
        // Its first line also tells that every file of the folder is the document's: see `own.rs`.
        let ignore = folder.join(".gitignore");
        // The lines of the person stay.
        let between = if ignore.exists() { "\n" } else { "" };
        let opened = std::fs::OpenOptions::new().create(true).append(true).open(&ignore);
        opened
            .and_then(|mut file| write!(file, "{between}{IGNORED}"))
            .map_err(|source| HistoryError::Io { path: ignore.display().to_string(), source })?;
        let settings = crate::trusted::clean(&repository)?;
        Ok(Versions { repository, folder: folder.to_path_buf(), main: MAIN.to_string(), settings })
    }

    /// Whether the folder differs from its last version: a file was changed, added or
    /// removed. Always `true` before the first version.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Git`] when the folder cannot be compared.
    pub fn changed(&self) -> Result<bool, HistoryError> {
        if self.repository.head().is_err() {
            return Ok(true);
        }
        Ok(!self.changed_files()?.is_empty())
    }

    /// Saves the folder as it is now as a version, with a note. `None` when nothing
    /// changed since the last version: no empty version is made.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Git`] when the version cannot be written.
    pub fn save(&self, note: &str, signer: &Signer) -> Result<Option<Version>, HistoryError> {
        if !self.changed()? {
            return Ok(None);
        }
        let files = self.changed_files()?;
        let tree = self.tree_with(&files)?;

        let signature = signature_of(signer)?;
        // The version before this one, if there is one, is its parent.
        let parent = self.repository.head().ok().and_then(|head| head.peel_to_commit().ok());
        let parents: Vec<&git2::Commit> = parent.iter().collect();
        let id = self.repository.commit(Some("HEAD"), &signature, &signature, note.trim(), &tree, &parents)?;
        log::info!("version {id} saved, {} files changed", files.len());
        Ok(Some(version_of(&self.repository.find_commit(id)?)))
    }

    /// The versions, the latest first.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Git`] when the history cannot be read.
    pub fn list(&self) -> Result<Vec<Version>, HistoryError> {
        // Before the first version there is nothing to walk from.
        if self.repository.head().is_err() {
            return Ok(Vec::new());
        }
        let mut walk = self.repository.revwalk()?;
        walk.push_head()?;
        // By date, and among those of the same second the one made from another before it.
        walk.set_sorting(Sort::TIME | Sort::TOPOLOGICAL)?;
        let mut versions = Vec::new();
        for id in walk {
            versions.push(version_of(&self.repository.find_commit(id?)?));
        }
        Ok(versions)
    }

    /// A file as it was in a version; `None` when that version had no such file.
    /// `path` is relative to the folder, with `/` between the names.
    ///
    /// # Errors
    ///
    /// [`HistoryError::NoVersion`] when there is no such version.
    pub fn file_at(&self, version: &VersionId, path: &str) -> Result<Option<Vec<u8>>, HistoryError> {
        let tree = self.commit(version)?.tree()?;
        let Ok(entry) = tree.get_path(Path::new(path)) else { return Ok(None) };
        let object = entry.to_object(&self.repository)?;
        // A "blob" is the content of a file; a folder is a tree, and has no content.
        Ok(object.as_blob().map(|blob| blob.content().to_vec()))
    }

    /// Brings a version back: the files of the folder become those of that version. A
    /// file added in a later version goes away (it is still in that later version); a
    /// file that was never part of a version is left where it is. The history is not
    /// changed: saving afterwards makes a new version that says the same as the old
    /// one.
    ///
    /// # Errors
    ///
    /// [`HistoryError::NoVersion`] when there is no such version; [`HistoryError::Git`]
    /// when a file cannot be written.
    pub fn restore(&self, version: &VersionId) -> Result<(), HistoryError> {
        log::info!("version {} brought back", version.0);
        let tree = self.commit(version)?.tree()?;
        let mut options = git2::build::CheckoutBuilder::new();
        // `force` writes the files of the version over those of the folder.
        options.force();
        let own = self.files_to_restore(&tree)?;
        if let Some(files) = &own {
            // Only these, and git's list for the next commit stays as the person left it.
            options.disable_pathspec_match(true).update_index(false);
            files.iter().for_each(|name| {
                options.path(name);
            });
        }
        if own.as_ref().is_none_or(|files| !files.is_empty()) {
            // No name at all would be every file.
            self.repository.checkout_tree(tree.as_object(), Some(&mut options))?;
        }
        if own.is_some() {
            return Ok(());
        }
        // The index of git now holds the old version; it is set back to the last one,
        // so that the folder reads as "changed since the last version".
        if let Ok(head) = self.repository.head().and_then(|head| head.peel(ObjectType::Commit)) {
            self.repository.reset(&head, git2::ResetType::Mixed, None)?;
        }
        Ok(())
    }

    /// Brings back one file of a version, as [`Versions::restore`] does for all. One that the version
    /// does not have stays as it is.
    ///
    /// # Errors
    ///
    /// Those of [`Versions::restore`].
    pub fn restore_file(&self, version: &VersionId, path: &str) -> Result<(), HistoryError> {
        log::info!("{path} brought back from version {}", version.0);
        let tree = self.commit(version)?.tree()?;
        let mut options = git2::build::CheckoutBuilder::new();
        // The path is a name, not a pattern: a file may be called `[1].md`.
        options.force().disable_pathspec_match(true).update_index(false).path(path);
        self.repository.checkout_tree(tree.as_object(), Some(&mut options))?;
        Ok(())
    }

    /// Writes the files of a version into another folder, which is empty: to look at the
    /// version while the folder stays as it is.
    ///
    /// # Errors
    ///
    /// [`HistoryError::NoVersion`] when there is no such version; [`HistoryError::Git`]
    /// when a file cannot be written.
    pub fn write_to(&self, version: &VersionId, folder: &Path) -> Result<(), HistoryError> {
        let tree = self.commit(version)?.tree()?;
        let mut options = git2::build::CheckoutBuilder::new();
        // The list of files of the next version stays that of the folder.
        options.force().recreate_missing(true).update_index(false).target_dir(folder);
        self.repository.checkout_tree(tree.as_object(), Some(&mut options))?;
        Ok(())
    }

    /// The folder these are the versions of.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The commit of a version.
    pub(crate) fn commit(&self, version: &VersionId) -> Result<git2::Commit<'_>, HistoryError> {
        let missing = || HistoryError::NoVersion(version.0.clone());
        let id = Oid::from_str(&version.0).map_err(|_| missing())?;
        self.repository.find_commit(id).map_err(|_| missing())
    }
}

/// Where the versions of a folder are kept, when it is not by decker: the place of the
/// git repository the folder is part of. `None` for a folder that has, or can have,
/// versions of its own.
pub fn kept_elsewhere(folder: &Path) -> Option<String> {
    if folder.join(".git").exists() {
        return None;
    }
    let above = Repository::discover(folder).ok()?;
    Some(above.workdir().unwrap_or(above.path()).display().to_string())
}

/// The signature git writes in a version for this person, dated now.
pub(crate) fn signature_of(signer: &Signer) -> Result<Signature<'static>, HistoryError> {
    let name = if signer.name.trim().is_empty() { "Unknown" } else { signer.name.trim() };
    let email = if signer.email.trim().is_empty() { NO_EMAIL } else { signer.email.trim() };
    Ok(Signature::now(name, email)?)
}

/// A commit as a version.
pub(crate) fn version_of(commit: &git2::Commit) -> Version {
    let author = commit.author();
    Version {
        id: VersionId(commit.id().to_string()),
        note: commit.message().unwrap_or_default().trim().to_string(),
        author: author.name().unwrap_or_default().to_string(),
        date: iso(commit.time().seconds()),
    }
}

/// Seconds since 1970 as an ISO 8601 date and time in UTC: `2026-12-07T14:30:00Z`.
fn iso(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = date_of(days);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// The year, month and day of a number of days since 1 January 1970.
///
/// This is the usual computation "days to civil date" (Howard Hinnant's): it counts in
/// eras of 400 years, which all have the same number of days, from a year that starts
/// in March so that the leap day is the last of the year.
fn date_of(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ana, who saves the versions of these tests.
    fn ana() -> Signer {
        Signer { name: "Ana".into(), email: "ana@example.org".into() }
    }

    /// A folder with a document, its versions started.
    fn started(text: &str) -> (tempfile::TempDir, Versions) {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("document.md"), text).unwrap();
        let versions = Versions::start(folder.path()).unwrap();
        (folder, versions)
    }

    #[test]
    fn the_sample_scripts_of_git_are_not_put_in_every_document() {
        let (folder, _versions) = started("One.\n");
        let hooks = std::fs::read_dir(folder.path().join(".git/hooks"));
        let samples = hooks
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("pre-"));
        assert_eq!(samples.count(), 0);
    }

    #[test]
    fn versions_are_listed_latest_first_and_nothing_new_is_no_version() {
        let (folder, versions) = started("One.\n");
        assert!(versions.list().unwrap().is_empty());
        assert!(versions.changed().unwrap());

        let first = versions.save("  First draft \n", &ana()).unwrap().unwrap();
        assert_eq!((first.note.as_str(), first.author.as_str()), ("First draft", "Ana"));
        assert!(!versions.changed().unwrap());
        assert_eq!(versions.save("Again", &ana()).unwrap(), None);

        std::fs::write(folder.path().join("document.md"), "Two.\n").unwrap();
        let second = versions.save("Second", &Signer::default()).unwrap().unwrap();
        assert_eq!(second.author, "Unknown");
        let notes: Vec<_> = versions.list().unwrap().into_iter().map(|version| version.note).collect();
        assert_eq!(notes, ["Second", "First draft"]);
    }

    #[test]
    fn a_version_comes_back_with_its_very_line_ends_whatever_git_is_set_to() {
        let (folder, versions) = started("One.\n");
        let first = versions.save("First", &ana()).unwrap().unwrap();
        // What Git for Windows sets for the whole computer, here in the folder's repository.
        versions.repository.config().unwrap().set_bool("core.autocrlf", true).unwrap();
        std::fs::write(folder.path().join("document.md"), "Two.\n").unwrap();
        let versions = Versions::open(folder.path()).unwrap().unwrap();
        versions.restore(&first.id).unwrap();
        assert_eq!(std::fs::read_to_string(folder.path().join("document.md")).unwrap(), "One.\n");
    }

    #[test]
    fn one_file_is_brought_back_and_the_others_stay() {
        let (folder, versions) = started("One.\n");
        std::fs::create_dir(folder.path().join("chapters")).unwrap();
        let tank = folder.path().join("chapters/[tank].md");
        std::fs::write(&tank, "Deep.\n").unwrap();
        let first = versions.save("First", &ana()).unwrap().unwrap();
        std::fs::write(&tank, "Shallow.\n").unwrap();
        std::fs::write(folder.path().join("document.md"), "Two.\n").unwrap();
        versions.save("Second", &ana()).unwrap().unwrap();

        versions.restore_file(&first.id, "chapters/[tank].md").unwrap();
        assert_eq!(std::fs::read_to_string(&tank).unwrap(), "Deep.\n");
        assert_eq!(std::fs::read_to_string(folder.path().join("document.md")).unwrap(), "Two.\n");
        assert!(versions.changed().unwrap(), "it can be saved as a version");
        // To go back to what the last version has is no change.
        std::fs::write(&tank, "Shallow.\n").unwrap();
        assert!(!versions.changed().unwrap());
    }

    #[test]
    fn the_pages_of_the_last_build_are_in_no_version_even_with_an_ignore_file_of_the_person() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(".gitignore"), "*.log\n").unwrap();
        std::fs::create_dir(folder.path().join("chapters")).unwrap();
        std::fs::write(folder.path().join("chapters/tank.md"), "Deep.\n").unwrap();
        let versions = Versions::start(folder.path()).unwrap();
        std::fs::write(folder.path().join("chapters/.places"), "pages = 3\n").unwrap();
        let first = versions.save("First", &ana()).unwrap().unwrap();
        assert_eq!(versions.file_at(&first.id, "chapters/.places").unwrap(), None);
        assert!(versions.file_at(&first.id, "chapters/tank.md").unwrap().is_some());
        assert!(!versions.changed().unwrap());
    }

    #[test]
    fn a_version_keeps_its_files_and_brings_them_back() {
        let (folder, versions) = started("One.\n");
        std::fs::create_dir(folder.path().join("figures")).unwrap();
        std::fs::write(folder.path().join("figures/tank.svg"), "<svg/>").unwrap();
        let first = versions.save("With a picture", &ana()).unwrap().unwrap();

        std::fs::write(folder.path().join("document.md"), "Two.\n").unwrap();
        std::fs::remove_file(folder.path().join("figures/tank.svg")).unwrap();
        std::fs::write(folder.path().join("notes.txt"), "new").unwrap();
        versions.save("Without", &ana()).unwrap().unwrap();
        std::fs::write(folder.path().join("unsaved.txt"), "never in a version").unwrap();

        assert_eq!(versions.file_at(&first.id, "document.md").unwrap().unwrap(), b"One.\n");
        assert_eq!(versions.file_at(&first.id, "figures/tank.svg").unwrap().unwrap(), b"<svg/>");
        assert_eq!(versions.file_at(&first.id, "notes.txt").unwrap(), None);

        versions.restore(&first.id).unwrap();
        assert_eq!(std::fs::read_to_string(folder.path().join("document.md")).unwrap(), "One.\n");
        assert!(folder.path().join("figures/tank.svg").exists());
        // What a later version added is gone from the folder; what no version holds is
        // left alone. The folder now differs from the last version.
        assert!(!folder.path().join("notes.txt").exists());
        assert!(folder.path().join("unsaved.txt").exists());
        assert!(versions.changed().unwrap());
        assert_eq!(versions.list().unwrap().len(), 2);
    }

    #[test]
    fn the_working_copies_of_decker_are_not_part_of_a_version() {
        let (folder, versions) = started("One.\n");
        std::fs::write(folder.path().join(".document.md.recovery"), "unsaved").unwrap();
        std::fs::write(folder.path().join(".document.md.recovery.held"), "{}").unwrap();
        let first = versions.save("First", &ana()).unwrap().unwrap();
        assert_eq!(versions.file_at(&first.id, ".document.md.recovery").unwrap(), None);
        assert_eq!(versions.file_at(&first.id, ".document.md.recovery.held").unwrap(), None);
        assert!(!versions.changed().unwrap(), "a recovery copy is not a change");
    }

    #[test]
    fn a_folder_without_versions_has_none_and_an_unknown_version_is_said_so() {
        let folder = tempfile::tempdir().unwrap();
        assert!(Versions::open(folder.path()).unwrap().is_none());
        let versions = Versions::start(folder.path()).unwrap();
        let nowhere = VersionId("0".repeat(40));
        assert!(matches!(versions.file_at(&nowhere, "document.md"), Err(HistoryError::NoVersion(_))));
        assert!(matches!(versions.restore(&VersionId("not an id".into())), Err(HistoryError::NoVersion(_))));

        // A folder inside a repository is left to that repository.
        let inside = folder.path().join("chapter");
        std::fs::create_dir(&inside).unwrap();
        assert!(matches!(Versions::start(&inside), Err(HistoryError::Inside(_))));
    }

    #[test]
    fn dates_are_written_as_iso_8601() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso(1_796_653_799), "2026-12-07T14:29:59Z");
    }
}
