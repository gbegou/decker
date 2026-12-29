//! Sharing a document: sending its versions to a place, receiving those of others.
//!
//! The *shared place* is what git calls a remote, under the usual name `origin`. It is
//! either an address on a git host (`https://…`) or a folder every co-author can
//! reach. Working with others goes by turns:
//!
//! 1. [`Versions::fetch`] brings the versions of the others into the folder's history,
//!    without touching the files.
//! 2. [`Versions::incoming`] says whether they have something we do not, and since which
//!    version: the texts of the two are what shows it as tracked changes.
//! 3. [`Versions::their_files`] says what they did to the pictures and the other files.
//! 4. Once the document and its files have their changes, [`Versions::conclude`] saves a version
//!    that has both histories behind it.
//! 5. [`Versions::send`] gives the result to the others.

use std::path::{Component, Path, PathBuf};

use decker_disk::gits::is_gits;
use git2::{AutotagOption, Cred, CredentialType, ErrorCode, FetchOptions, Oid, PushOptions, RemoteCallbacks};
use git2::{Remote, Repository};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::trouble::{Doing, DECLINED};
use crate::trusted::is_folder;
use crate::versions::{signature_of, version_of};
use crate::{HistoryError, Signer, Version, VersionId, Versions};

/// The name git gives the shared place.
const SHARED: &str = "origin";

/// The name of the shared place in a folder that is a copy of something else already: a person who works with git has
/// their own `origin`, which stays as it is.
const BESIDE: &str = "decker";

/// What opens a shared place that asks who is there: a user name and an access token
/// (git hosts give those in their settings) or a password. Both empty for a place
/// that asks nothing; the keys git itself keeps on this computer are then tried.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Access {
    /// The user name.
    pub name: String,
    /// The access token, or the password.
    pub secret: String,
}

/// What the others have that we do not: the result of [`Versions::incoming`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    /// Their latest version.
    pub version: Version,
    /// The id of the last version both sides have: where the two copies started to differ.
    pub common: VersionId,
}

impl Versions {
    /// The place this document is shared with; `None` when it is not shared.
    pub fn shared_with(&self) -> Option<String> {
        self.address_of(self.remote())
    }

    /// The address git knows under a name.
    fn address_of(&self, name: &str) -> Option<String> {
        self.repository.find_remote(name).ok()?.url().map(str::to_string)
    }

    /// The name git has here for the shared place.
    fn remote(&self) -> &'static str {
        if self.repository.find_remote(BESIDE).is_ok() {
            BESIDE
        } else {
            SHARED
        }
    }

    /// Whether the person knows the place the document is shared with: they typed it, or agreed to it
    /// ([`crate::agree`]). Nothing is sent there or asked from there before.
    pub fn is_agreed(&self) -> bool {
        self.shared_with().is_some_and(|place| crate::trusted::is_agreed(&place))
    }

    /// Says where the document is shared, as the person typed it: an address on a git host, or the path of a
    /// folder. A folder that is not a shared place yet is made one (an empty "bare"
    /// repository: one that only holds history, without the files beside it). A folder that has another `origin`
    /// keeps it: the place is then noted beside it.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Address`] for an address of another kind; [`HistoryError::Git`] when the folder cannot
    /// be made, or the place cannot be written in the settings of the repository.
    pub fn share_with(&mut self, place: &str) -> Result<(), HistoryError> {
        let place = place.trim();
        crate::trusted::verify(place)?;
        if is_folder(place) && Repository::open(place).is_err() {
            crate::versions::new_repository(Path::new(place), true)?;
        }
        let name = if self.address_of(SHARED).is_none_or(|origin| origin == place) { SHARED } else { BESIDE };
        if self.address_of(name).is_some_and(|before| before != place) {
            // What the earlier place had says nothing about this one.
            for reference in self.repository.references_glob(&format!("refs/remotes/{name}/*"))? {
                reference?.delete()?;
            }
        }
        // In the file of the folder: the settings the repository is read with are a copy.
        let mut settings = git2::Config::open(&self.repository.commondir().join("config"))?;
        settings.set_str(&format!("remote.{name}.url"), place)?;
        settings.set_str(&format!("remote.{name}.fetch"), &format!("+refs/heads/*:refs/remotes/{name}/*"))?;
        if name == SHARED && self.address_of(BESIDE).is_some() {
            settings.remove(&format!("remote.{BESIDE}.url"))?;
            settings.remove(&format!("remote.{BESIDE}.fetch"))?;
        }
        self.settings = crate::trusted::clean(&self.repository)?;
        crate::trusted::agree(place);
        Ok(())
    }

    /// Whether the shared place has a version of the document, as far as this folder knows.
    pub fn is_sent(&self) -> bool {
        self.their_latest().is_ok_and(|theirs| theirs.is_some())
    }

    /// The shared place, once it is sure that the person knows it.
    fn agreed_place(&self) -> Result<Remote<'_>, HistoryError> {
        let place = self.shared_with().ok_or(HistoryError::NotShared)?;
        crate::trusted::verify(&place)?;
        if !crate::trusted::is_agreed(&place) {
            return Err(HistoryError::NotAgreed(place));
        }
        self.repository.find_remote(self.remote()).map_err(|_| HistoryError::NotShared)
    }

    /// Brings the versions of the shared place into the history of this folder. No
    /// file of the folder changes.
    ///
    /// # Errors
    ///
    /// [`HistoryError::NotShared`], [`HistoryError::Access`], or [`HistoryError::Git`]
    /// when the place cannot be reached.
    pub fn fetch(&self, key: &Access) -> Result<(), HistoryError> {
        self.fetch_for(Doing::Receiving, key)
    }

    /// Does what [`Versions::fetch`] says, for what `doing` names in an error.
    fn fetch_for(&self, doing: Doing, key: &Access) -> Result<(), HistoryError> {
        let mut remote = self.agreed_place()?;
        let mut options = FetchOptions::new();
        options.remote_callbacks(callbacks(key)).download_tags(AutotagOption::None);
        // No names given: what the settings of the shared place say is fetched, that
        // is every line of work of the others.
        remote.fetch(&[] as &[&str], Some(&mut options), None).map_err(|error| refused(doing, error))?;
        Ok(())
    }

    /// What the others have that we do not, as of the last [`Versions::fetch`]; `None`
    /// when they have nothing new.
    ///
    /// # Errors
    ///
    /// [`HistoryError::NothingYet`] before our first version;
    /// [`HistoryError::Unrelated`] when their document is not ours.
    pub fn incoming(&self) -> Result<Option<Incoming>, HistoryError> {
        let ours = self.latest()?;
        let Some(theirs) = self.their_latest()? else { return Ok(None) };
        // They have nothing new when their latest version is ours or is behind it.
        if ours == theirs || self.repository.graph_descendant_of(ours, theirs)? {
            return Ok(None);
        }
        let common = self.repository.merge_base(ours, theirs).map_err(|_| HistoryError::Unrelated)?;
        Ok(Some(Incoming {
            version: version_of(&self.repository.find_commit(theirs)?),
            common: VersionId(common.to_string()),
        }))
    }

    /// Saves the folder as a version that follows both our latest version and
    /// `theirs`: the history records that their work was received.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Git`] when the version cannot be written.
    pub fn conclude(&self, theirs: &VersionId, note: &str, signer: &Signer) -> Result<Version, HistoryError> {
        let ours = self.repository.find_commit(self.latest()?)?;
        let theirs = self.commit(theirs)?;
        let mut files = self.changed_files()?;
        // What came from them goes in, whatever it is: a version that follows theirs without it would undo it.
        let common = self.repository.merge_base(ours.id(), theirs.id())?;
        let before = self.repository.find_commit(common)?.tree()?;
        for change in self.repository.diff_tree_to_tree(Some(&before), Some(&theirs.tree()?), None)?.deltas() {
            let path =
                change.new_file().path().or(change.old_file().path()).filter(|path| self.place_of(path).is_some());
            files.extend(path.map(|path| path.to_string_lossy().replace('\\', "/")));
        }
        let tree = self.tree_with(&files)?;
        let signature = signature_of(signer)?;
        // A commit with two parents is what git calls a merge.
        let id = self.repository.commit(Some("HEAD"), &signature, &signature, note.trim(), &tree, &[&ours, &theirs])?;
        Ok(version_of(&self.repository.find_commit(id)?))
    }

    /// Sends our versions to the shared place.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Behind`] when the others have versions we did not receive: they
    /// would be lost. [`HistoryError::NothingYet`], [`HistoryError::NotShared`],
    /// [`HistoryError::Access`], [`HistoryError::Git`].
    pub fn send(&self, key: &Access) -> Result<(), HistoryError> {
        let ours = self.latest()?;
        self.fetch_for(Doing::Sending, key)?;
        if let Some(theirs) = self.their_latest()? {
            if ours != theirs && !self.repository.graph_descendant_of(ours, theirs)? {
                return Err(HistoryError::Behind);
            }
        }
        let branch = self.branch()?;
        let mut remote = self.agreed_place()?;
        let mut options = PushOptions::new();
        let mut callbacks = callbacks(key);
        // The server can take the connection and refuse the versions: git then says it here only.
        callbacks.push_update_reference(|_, refusal| refusal.map_or(Ok(()), |why| Err(not_taken(why))));
        options.remote_callbacks(callbacks);
        // "Our line of work becomes the line of the same name over there."
        let lines = format!("refs/heads/{branch}:refs/heads/{branch}");
        remote.push(&[lines.as_str()], Some(&mut options)).map_err(|error| refused(Doing::Sending, error))?;
        // git notes what the shared place now has, so that the next comparison knows
        // without asking it again.
        self.repository.reference(&format!("refs/remotes/{}/{branch}", self.remote()), ours, true, "sent")?;
        Ok(())
    }

    /// Makes `folder` a copy of the document shared at `place`, with its history: how
    /// a co-author starts.
    ///
    /// # Errors
    ///
    /// [`HistoryError::NothingSent`] when there is no document there yet; the folder is then as it was.
    /// [`HistoryError::Access`], or [`HistoryError::Git`] when the place cannot be
    /// reached or the folder is not empty.
    pub fn join(place: &str, folder: &Path, key: &Access) -> Result<Versions, HistoryError> {
        crate::trusted::verify(place.trim())?;
        let mut options = FetchOptions::new();
        options.remote_callbacks(callbacks(key));
        let mut builder = git2::build::RepoBuilder::new();
        builder.fetch_options(options);
        // The files are written only once the copy keeps their very bytes (see
        // `exact_bytes`): the clone itself writes none.
        let mut nothing = git2::build::CheckoutBuilder::new();
        nothing.dry_run();
        builder.with_checkout(nothing);
        let was_there = folder.exists();
        let repository = builder.clone(place.trim(), folder).map_err(|error| refused(Doing::Joining, error))?;
        if repository.is_empty()? {
            drop(repository);
            // The clone takes an empty folder only: all that is in it now, it made.
            let made = if was_there { folder.join(".git") } else { folder.to_path_buf() };
            std::fs::remove_dir_all(&made)
                .map_err(|source| HistoryError::Io { path: made.display().to_string(), source })?;
            return Err(HistoryError::NothingSent);
        }
        crate::versions::exact_bytes(&repository)?;
        let settings = crate::trusted::clean(&repository)?;
        repository.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))?;
        crate::trusted::agree(place);
        Ok(Versions { repository, folder: folder.to_path_buf(), main: crate::versions::MAIN.to_string(), settings })
    }

    /// A text file of the document shared at `place`, read without keeping a copy: what the document is called is
    /// known before the person says where theirs goes. `None` when it has no such text.
    ///
    /// # Errors
    ///
    /// Those of [`Versions::join`].
    pub fn peek(place: &str, file: &str, key: &Access) -> Result<Option<String>, HistoryError> {
        crate::trusted::verify(place.trim())?;
        let mut options = FetchOptions::new();
        options.remote_callbacks(callbacks(key));
        if !is_folder(place.trim()) {
            // The latest version is enough. A folder is copied fast, and git knows no short copy of one.
            options.depth(1);
        }
        let area = tempfile::tempdir().map_err(|source| HistoryError::Io { path: String::new(), source })?;
        let mut builder = git2::build::RepoBuilder::new();
        builder.fetch_options(options).bare(true);
        let copied = builder.clone(place.trim(), area.path());
        let repository = copied.map_err(|error| refused(Doing::Joining, error))?;
        if repository.is_empty()? {
            return Err(HistoryError::NothingSent);
        }
        let files = repository.head()?.peel_to_tree()?;
        let Ok(entry) = files.get_path(Path::new(file)) else { return Ok(None) };
        let object = entry.to_object(&repository)?;
        Ok(object.as_blob().and_then(|blob| std::str::from_utf8(blob.content()).ok()).map(str::to_string))
    }

    /// The id of our latest version.
    pub(crate) fn latest(&self) -> Result<Oid, HistoryError> {
        let head = self.repository.head().map_err(|_| HistoryError::NothingYet)?;
        head.target().ok_or(HistoryError::NothingYet)
    }

    /// The name of our line of work (`main`, `master`): what git calls the branch.
    fn branch(&self) -> Result<String, HistoryError> {
        let head = self.repository.head().map_err(|_| HistoryError::NothingYet)?;
        head.shorthand().map(str::to_string).ok_or(HistoryError::NothingYet)
    }

    /// The id of the latest version of the shared place, as last fetched; `None` when
    /// it has none.
    pub(crate) fn their_latest(&self) -> Result<Option<Oid>, HistoryError> {
        let name = format!("refs/remotes/{}/{}", self.remote(), self.branch()?);
        Ok(self.repository.find_reference(&name).ok().and_then(|reference| reference.target()))
    }

    /// Where a file of a version goes in the folder; `None` for a name that leads out of it, through a link
    /// too, or into git's own files.
    pub(crate) fn place_of(&self, path: &Path) -> Option<PathBuf> {
        let mut place = self.folder.clone();
        for part in path.components() {
            let Component::Normal(name) = part else { return None };
            let is_link = |place: &Path| place.symlink_metadata().is_ok_and(|about| about.is_symlink());
            place.push(name);
            if is_link(&place) || is_gits(&name.to_string_lossy()) || name.to_string_lossy().contains('\\') {
                return None;
            }
        }
        Some(place)
    }
}

/// An error of git while talking to a shared place, as ours: a refusal to let us in is
/// told apart, so that the window can ask for a key, and so are changes sent meanwhile.
fn refused(doing: Doing, error: git2::Error) -> HistoryError {
    match error.code() {
        ErrorCode::Auth => HistoryError::Access,
        ErrorCode::NotFastForward => HistoryError::Behind,
        _ => HistoryError::of_git(doing, error),
    }
}

/// Why the server did not take our versions, from its one line of text: someone sent theirs in
/// the meantime ("fetch first"), or a rule of the place refuses them.
fn not_taken(why: &str) -> git2::Error {
    let meanwhile = ["non-fast-forward", "fetch first", "stale"].iter().any(|piece| why.contains(piece));
    let code = if meanwhile { ErrorCode::NotFastForward } else { ErrorCode::GenericError };
    git2::Error::new(code, git2::ErrorClass::Reference, format!("{DECLINED}: {why}"))
}

/// What git calls back while it talks to a shared place: here, only "who are you?".
fn callbacks(key: &Access) -> RemoteCallbacks<'static> {
    let key = key.clone();
    // git asks again when a key is refused: each key is given once, then it is told no.
    let mut asked = 0;
    let mut callbacks = RemoteCallbacks::new();
    callbacks.credentials(move |address, user, allowed| {
        asked += 1;
        if !allowed.contains(CredentialType::USER_PASS_PLAINTEXT) || asked > 2 {
            return Err(git2::Error::new(ErrorCode::Auth, git2::ErrorClass::Http, "no key fits"));
        }
        if asked == 1 && !key.secret.is_empty() {
            return Cred::userpass_plaintext(&key.name, &key.secret);
        }
        // The keys git itself keeps (its "credential helper"), if git is set up here. The settings name a program
        // to start: those of this computer are read, never those of the folder, which came with the document.
        let kept = crate::keeper::kept(&git2::Config::open_default()?, address, user);
        let (name, secret) =
            kept.ok_or_else(|| git2::Error::new(ErrorCode::Auth, git2::ErrorClass::Http, "no key is kept"))?;
        Cred::userpass_plaintext(&name, &secret)
    });
    callbacks
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Access, Versions};
    use crate::{HistoryError, Signer, TheirFile};

    /// A person with this name.
    fn signer(name: &str) -> Signer {
        Signer { name: name.into(), email: String::new() }
    }

    /// Writes the document of a folder.
    fn write(folder: &Path, text: &str) {
        std::fs::write(folder.join("document.md"), text).expect("written");
    }

    #[test]
    fn an_address_that_leads_nowhere_is_said_without_gits_words() {
        let place = tempfile::tempdir().expect("a folder");
        let key = Access::default();
        let nowhere = place.path().join("nowhere").display().to_string();
        let said = |result: Result<(), HistoryError>| result.expect_err("refused").to_string();

        let joined = Versions::join(&nowhere, &place.path().join("copy"), &key).map(|_| ());
        assert_eq!(
            said(joined),
            "Could not open the shared document: nothing was found at this address. Check the address, or ask for \
             access to it."
        );
        let folder = place.path().join("ana");
        std::fs::create_dir(&folder).expect("made");
        write(&folder, "One.\n");
        let mut ana = Versions::start(&folder).expect("started");
        ana.save("First", &signer("Ana")).expect("saved");
        assert!(said(ana.share_with("strange://nowhere/paper")).contains("Use one that starts with https://"));
        ana.share_with(&nowhere).expect("noted");
        std::fs::remove_dir_all(&nowhere).expect("it went away");
        let (fetched, sent) = (said(ana.fetch(&key)), said(ana.send(&key)));
        assert!(fetched.starts_with("Could not receive the changes: nothing was found at this address."), "{fetched}");
        assert!(sent.starts_with("Could not send your changes: nothing was found at this address."), "{sent}");
    }

    #[test]
    fn versions_the_server_does_not_take_are_told_apart() {
        let of = |why: &str| super::refused(super::Doing::Sending, super::not_taken(why));
        assert!(matches!(of("fetch first"), HistoryError::Behind));
        assert_eq!(
            of("protected branch hook declined").to_string(),
            "Could not send your changes: the server did not accept them. Ask the owner of the shared document what \
             it refuses, then try again."
        );
    }

    #[test]
    fn joining_before_anything_was_sent_says_so_and_leaves_the_folder_as_it_was() {
        let place = tempfile::tempdir().expect("a folder");
        let of = |name: &str| place.path().join(name);
        let (shared, other) = (of("shared").display().to_string(), of("other").display().to_string());
        let key = Access::default();
        std::fs::create_dir(of("ana")).expect("made");
        write(&of("ana"), "One.\n");
        let mut ana = Versions::start(&of("ana")).expect("started");
        ana.save("First", &signer("Ana")).expect("saved");
        ana.share_with(&shared).expect("shared");
        assert!(!ana.is_sent());

        let early = Versions::join(&shared, &of("ben"), &key).err();
        assert!(matches!(early, Some(HistoryError::NothingSent)) && !of("ben").exists());
        std::fs::create_dir(of("ben")).expect("made");
        assert!(Versions::join(&shared, &of("ben"), &key).is_err());
        assert!(matches!(Versions::peek(&shared, "document.md", &key), Err(HistoryError::NothingSent)));
        assert_eq!(std::fs::read_dir(of("ben")).expect("there").count(), 0);
        ana.send(&key).expect("sent");
        assert!(ana.is_sent());
        assert_eq!(Versions::peek(&shared, "document.md", &key).expect("read").as_deref(), Some("One.\n"));
        assert_eq!(Versions::peek(&shared, "notes.md", &key).expect("read"), None);
        Versions::join(&shared, &of("ben"), &key).expect("joined");

        // Another place has nothing yet, whatever the first one had.
        ana.share_with(&other).expect("shared elsewhere");
        assert!(!ana.is_sent());
        ana.share_with(&shared).expect("shared here again");
        ana.fetch(&key).expect("fetched");
        assert!(ana.is_sent());
    }

    #[test]
    fn a_folder_that_has_an_origin_keeps_it_when_the_document_is_shared_elsewhere() {
        let place = tempfile::tempdir().expect("a folder");
        let of = |name: &str| place.path().join(name).display().to_string();
        let folder = place.path().join("ana");
        std::fs::create_dir(&folder).expect("made");
        write(&folder, "One.\n");
        let mut ana = Versions::start(&folder).expect("started");
        ana.save("First", &signer("Ana")).expect("saved");
        ana.share_with(&of("origin")).expect("shared");
        ana.share_with(&of("other")).expect("shared elsewhere");
        ana.send(&Access::default()).expect("sent");
        // git itself reads the same: the origin is untouched, and nothing went there.
        let own = git2::Repository::open(&folder).expect("a repository");
        assert_eq!(own.find_remote("origin").expect("there").url(), Some(of("origin").as_str()));
        assert!(git2::Repository::open(of("origin")).expect("there").is_empty().expect("read"));
        let again = Versions::open(&folder).expect("read").expect("there");
        assert_eq!((again.shared_with(), again.is_sent()), (Some(of("other")), true));

        ana.share_with(&of("origin")).expect("shared with the origin again");
        assert_eq!((ana.shared_with(), ana.is_sent()), (Some(of("origin")), false));
    }

    #[test]
    fn two_people_share_a_document_through_a_folder() {
        let place = tempfile::tempdir().expect("a folder");
        let (ana_folder, shared, ben_folder) =
            (place.path().join("ana"), place.path().join("shared"), place.path().join("ben"));
        std::fs::create_dir(&ana_folder).expect("made");
        let key = Access::default();

        // Ana writes, saves a version and shares it.
        write(&ana_folder, "One.\n");
        let mut ana = Versions::start(&ana_folder).expect("started");
        assert!(matches!(ana.send(&key), Err(HistoryError::NothingYet)));
        ana.save("First", &signer("Ana")).expect("saved");
        assert!(matches!(ana.send(&key), Err(HistoryError::NotShared)));
        ana.share_with(&shared.display().to_string()).expect("shared");
        assert_eq!(ana.shared_with(), Some(shared.display().to_string()));
        ana.send(&key).expect("sent");

        // Ben joins, changes the text and adds a picture, and sends.
        let ben = Versions::join(&shared.display().to_string(), &ben_folder, &key).expect("joined");
        assert_eq!(std::fs::read_to_string(ben_folder.join("document.md")).expect("read"), "One.\n");
        write(&ben_folder, "One.\n\nTwo, by Ben.\n");
        std::fs::create_dir(ben_folder.join("figures")).expect("made");
        std::fs::write(ben_folder.join("figures/plot.png"), b"a picture").expect("written");
        ben.save("A second paragraph", &signer("Ben")).expect("saved");
        ben.send(&key).expect("sent");

        // Meanwhile Ana changed her copy: she cannot send before receiving.
        write(&ana_folder, "One, by Ana.\n");
        ana.save("Edited", &signer("Ana")).expect("saved");
        assert!(matches!(ana.send(&key), Err(HistoryError::Behind)));

        ana.fetch(&key).expect("fetched");
        let incoming = ana.incoming().expect("compared").expect("Ben has something");
        assert_eq!(incoming.version.author, "Ben");
        let text = |id| String::from_utf8(ana.file_at(id, "document.md").expect("read").expect("there")).expect("text");
        assert_eq!(
            (text(&incoming.common), text(&incoming.version.id)),
            ("One.\n".into(), "One.\n\nTwo, by Ben.\n".into())
        );
        let texts = std::collections::BTreeSet::from(["document.md".to_string()]);
        // The picture is told; the document is not, and nothing is written.
        let files = ana.their_files(&incoming, &texts).expect("compared");
        let picture = TheirFile {
            name: "figures/plot.png".into(),
            base: None,
            theirs: Some(b"a picture".to_vec()),
            joined: None,
        };
        assert_eq!(files, [picture]);
        assert!(!ana_folder.join("figures").exists());
        assert!(ana.received_since_sent().expect("walked").is_empty());

        // The caller writes the merged document; the version has both behind it.
        write(&ana_folder, "One, by Ana.\n\nTwo, by Ben.\n");
        ana.conclude(&incoming.version.id, "Received from Ben", &signer("Ana")).expect("concluded");
        assert_eq!(ana.incoming().expect("compared"), None);
        let received = ana.received_since_sent().expect("walked");
        assert_eq!((received.len(), &received[0].theirs), (1, &incoming.version.id));
        assert_eq!(ana.list().expect("listed").len(), 4);
        ana.send(&key).expect("sent");
        assert!(ana.received_since_sent().expect("walked").is_empty());

        // Ben receives it all: he had nothing new, so there is nothing to choose.
        ben.fetch(&key).expect("fetched");
        let back = ben.incoming().expect("compared").expect("Ana has something");
        assert_eq!(text(&back.version.id), "One, by Ana.\n\nTwo, by Ben.\n");
        assert_eq!(text(&back.common), "One.\n\nTwo, by Ben.\n");
    }

    #[test]
    fn the_lines_of_a_text_both_changed_are_joined_unless_they_are_the_same() {
        let place = tempfile::tempdir().expect("a folder");
        let (ana_folder, shared, ben_folder) =
            (place.path().join("ana"), place.path().join("shared"), place.path().join("ben"));
        std::fs::create_dir(&ana_folder).expect("made");
        let key = Access::default();
        let put = |folder: &Path, first: &str, last: &str| {
            std::fs::write(folder.join("data.csv"), format!("{first}\n2\n3\n4\n{last}\n")).expect("written");
        };
        put(&ana_folder, "1", "5");
        let mut ana = Versions::start(&ana_folder).expect("started");
        ana.save("First", &signer("Ana")).expect("saved");
        ana.share_with(&shared.display().to_string()).expect("shared");
        ana.send(&key).expect("sent");
        let ben = Versions::join(&shared.display().to_string(), &ben_folder, &key).expect("joined");
        put(&ben_folder, "1", "5 by Ben");
        ben.save("Ben", &signer("Ben")).expect("saved");
        ben.send(&key).expect("sent");
        let joined = |first: &str, last: &str| {
            put(&ana_folder, first, last);
            ana.save("Ana", &signer("Ana")).expect("saved");
            ana.fetch(&key).expect("fetched");
            let incoming = ana.incoming().expect("compared").expect("Ben has something");
            let files = ana.their_files(&incoming, &std::collections::BTreeSet::new()).expect("compared");
            files[0].joined.clone().map(|text| String::from_utf8(text).expect("a text"))
        };
        assert_eq!(joined("1 by Ana", "5").as_deref(), Some("1 by Ana\n2\n3\n4\n5 by Ben\n"));
        assert_eq!(joined("1", "5 by Ana"), None);
    }
}
