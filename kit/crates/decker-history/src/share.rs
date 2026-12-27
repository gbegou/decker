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
//! 3. [`Versions::take_files`] brings their pictures and other files.
//! 4. Once the document shows their changes, [`Versions::conclude`] saves a version
//!    that has both histories behind it.
//! 5. [`Versions::send`] gives the result to the others.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use decker_disk::gits::is_gits;
use git2::{AutotagOption, Cred, CredentialType, Delta, ErrorCode, FetchOptions, Oid, PushOptions, RemoteCallbacks};
use git2::{Remote, Repository, Tree};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::trouble::{Doing, DECLINED};
use crate::trusted::is_folder;
use crate::versions::{signature_of, version_of};
use crate::{HistoryError, Signer, Version, VersionId, Versions};

/// The name git gives the shared place.
const SHARED: &str = "origin";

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
        let remote = self.repository.find_remote(SHARED).ok()?;
        remote.url().map(str::to_string)
    }

    /// Whether the person knows the place the document is shared with: they typed it, or agreed to it
    /// ([`crate::agree`]). Nothing is sent there or asked from there before.
    pub fn is_agreed(&self) -> bool {
        self.shared_with().is_some_and(|place| crate::trusted::is_agreed(&place))
    }

    /// Says where the document is shared, as the person typed it: an address on a git host, or the path of a
    /// folder. A folder that is not a shared place yet is made one (an empty "bare"
    /// repository: one that only holds history, without the files beside it).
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
        // In the file of the folder: the settings the repository is read with are a copy.
        let mut settings = git2::Config::open(&self.repository.commondir().join("config"))?;
        settings.set_str(&format!("remote.{SHARED}.url"), place)?;
        settings.set_str(&format!("remote.{SHARED}.fetch"), &format!("+refs/heads/*:refs/remotes/{SHARED}/*"))?;
        self.settings = crate::trusted::clean(&self.repository)?;
        crate::trusted::agree(place);
        Ok(())
    }

    /// The shared place, once it is sure that the person knows it.
    fn agreed_place(&self) -> Result<Remote<'_>, HistoryError> {
        let place = self.shared_with().ok_or(HistoryError::NotShared)?;
        crate::trusted::verify(&place)?;
        if !crate::trusted::is_agreed(&place) {
            return Err(HistoryError::NotAgreed(place));
        }
        self.repository.find_remote(SHARED).map_err(|_| HistoryError::NotShared)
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

    /// Brings into the folder the files the others changed, added or removed since the
    /// version both sides have, except the files in `texts`: the document and its chapters,
    /// whose changes are shown as tracked changes instead. A file that we changed too is left as we have it; the names
    /// of those files are returned.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Io`] when a file cannot be written.
    pub fn take_files(&self, incoming: &Incoming, texts: &BTreeSet<String>) -> Result<Vec<String>, HistoryError> {
        let base = self.commit(&incoming.common)?.tree()?;
        let theirs = self.commit(&incoming.version.id)?.tree()?;
        let ours = self.repository.find_commit(self.latest()?)?.tree()?;
        let mut kept = Vec::new();
        // What changed between the common version and theirs, file by file.
        let changes = self.repository.diff_tree_to_tree(Some(&base), Some(&theirs), None)?;
        for change in changes.deltas() {
            let Some(path) = change.new_file().path().or(change.old_file().path()) else { continue };
            let name = path.to_string_lossy().replace('\\', "/");
            if texts.contains(&name) {
                continue;
            }
            // The id of a file's content is the same in two versions when the file is.
            if id_in(&ours, path) != id_in(&base, path) {
                kept.push(name);
                continue;
            }
            // A co-author's program may name anything: `../notes`, or the settings of git itself.
            let Some(place) = self.place_of(path) else {
                log::warn!("a file of the co-authors has a name that leads out of the folder: left out");
                continue;
            };
            let io = |source| HistoryError::Io { path: place.display().to_string(), source };
            if change.status() == Delta::Deleted {
                // Gone already is as good as removed.
                let _ = std::fs::remove_file(&place);
            } else if let Some(content) = self.file_at(&incoming.version.id, &name)? {
                if let Some(parent) = place.parent() {
                    std::fs::create_dir_all(parent).map_err(io)?;
                }
                std::fs::write(&place, content).map_err(io)?;
            }
        }
        Ok(kept)
    }

    /// Saves the folder as a version that follows both our latest version and
    /// `theirs`: the history records that their work was received.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Git`] when the version cannot be written.
    pub fn conclude(&self, theirs: &VersionId, note: &str, signer: &Signer) -> Result<Version, HistoryError> {
        let mut index = self.repository.index()?;
        index.add_all(["*"], git2::IndexAddOption::DEFAULT, None)?;
        index.update_all(["*"], None)?;
        index.write()?;
        let tree = self.repository.find_tree(index.write_tree()?)?;
        let signature = signature_of(signer)?;
        let ours = self.repository.find_commit(self.latest()?)?;
        let theirs = self.commit(theirs)?;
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
        self.repository.reference(&format!("refs/remotes/{SHARED}/{branch}"), ours, true, "sent")?;
        Ok(())
    }

    /// Makes `folder` a copy of the document shared at `place`, with its history: how
    /// a co-author starts.
    ///
    /// # Errors
    ///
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
        let repository = builder.clone(place.trim(), folder).map_err(|error| refused(Doing::Joining, error))?;
        crate::versions::exact_bytes(&repository)?;
        let settings = crate::trusted::clean(&repository)?;
        repository.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))?;
        crate::trusted::agree(place);
        Ok(Versions { repository, folder: folder.to_path_buf(), settings })
    }

    /// The id of our latest version.
    fn latest(&self) -> Result<Oid, HistoryError> {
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
    fn their_latest(&self) -> Result<Option<Oid>, HistoryError> {
        let name = format!("refs/remotes/{SHARED}/{}", self.branch()?);
        Ok(self.repository.find_reference(&name).ok().and_then(|reference| reference.target()))
    }

    /// Where a file of a version goes in the folder; `None` for a name that leads out of it, through a link
    /// too, or into git's own files.
    fn place_of(&self, path: &Path) -> Option<PathBuf> {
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

/// The id of the content of a file in a tree; `None` when the tree has no such file.
fn id_in(tree: &Tree, path: &Path) -> Option<Oid> {
    tree.get_path(path).ok().map(|entry| entry.id())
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
        Cred::credential_helper(&git2::Config::open_default()?, address, user)
            .map_err(|_| git2::Error::new(ErrorCode::Auth, git2::ErrorClass::Http, "no key is kept"))
    });
    callbacks
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Access, Versions};
    use crate::{HistoryError, Signer};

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
        // The picture comes; the document is left to the caller.
        assert_eq!(ana.take_files(&incoming, &texts).expect("taken"), Vec::<String>::new());
        assert_eq!(std::fs::read(ana_folder.join("figures/plot.png")).expect("read"), b"a picture");
        assert_eq!(std::fs::read_to_string(ana_folder.join("document.md")).expect("read"), "One, by Ana.\n");

        // The caller writes the merged document; the version has both behind it.
        write(&ana_folder, "One, by Ana.\n\nTwo, by Ben.\n");
        ana.conclude(&incoming.version.id, "Received from Ben", &signer("Ana")).expect("concluded");
        assert_eq!(ana.incoming().expect("compared"), None);
        assert_eq!(ana.list().expect("listed").len(), 4);
        ana.send(&key).expect("sent");

        // Ben receives it all: he had nothing new, so there is nothing to choose.
        ben.fetch(&key).expect("fetched");
        let back = ben.incoming().expect("compared").expect("Ana has something");
        assert_eq!(text(&back.version.id), "One, by Ana.\n\nTwo, by Ben.\n");
        assert_eq!(text(&back.common), "One.\n\nTwo, by Ben.\n");
    }
}
