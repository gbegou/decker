//! Histories made by somebody who means harm: a `.git` folder travels inside a `.dkw` file, and the
//! versions of a shared document are written by whoever can reach the shared place.

use std::io::{Read as _, Write as _};
use std::path::Path;

use git2::{ObjectType, Oid, Repository};

use crate::{Access, Signer, Versions};

/// Who saves the versions of these tests.
fn ana() -> Signer {
    Signer { name: "Ana".into(), email: "ana@example.org".into() }
}

/// A folder with a document in one version.
fn started(folder: &Path) -> Versions {
    std::fs::create_dir_all(folder).expect("made");
    std::fs::write(folder.join("document.md"), "One.\n").expect("written");
    let versions = Versions::start(folder).expect("started");
    versions.save("First", &ana()).expect("saved");
    versions
}

/// Adds lines to the settings of the repository of a folder.
fn settings(folder: &Path, lines: &str) {
    let file = folder.join(".git/config");
    let text = std::fs::read_to_string(&file).expect("read") + lines;
    std::fs::write(file, text).expect("written");
}

#[test]
fn a_program_named_in_the_settings_of_a_document_is_never_started() {
    let place = tempfile::tempdir().expect("a place");
    let (folder, mark) = (place.path().join("paper"), place.path().join("started"));
    started(&folder);
    // A shared place that asks who is there, whatever it is told.
    let server = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = server.local_addr().expect("its address").port();
    std::thread::spawn(move || {
        for connection in server.incoming().flatten() {
            let mut connection = connection;
            let _ = connection.read(&mut [0; 4096]);
            let refusal = "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Basic realm=\"x\"\r\n\
                           Content-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = connection.write_all(refusal.as_bytes());
        }
    });
    let command = format!("[credential]\n\thelper = \"!echo > '{}'\"\n", mark.display().to_string().replace('\\', "/"));
    let shared = format!("[remote \"origin\"]\n\turl = http://127.0.0.1:{port}/paper.git\n");
    settings(&folder, &(command + &shared + "\tfetch = +refs/heads/*:refs/remotes/origin/*\n"));

    let versions = Versions::open(&folder).expect("opened").expect("there");
    versions.fetch(&Access::default()).expect_err("it asks for a key");
    assert!(!mark.exists(), "the document started a program");
}

#[test]
fn the_versions_of_a_document_are_those_of_its_folder_whatever_its_settings_say() {
    let place = tempfile::tempdir().expect("a place");
    let (folder, home) = (place.path().join("paper"), place.path().join("home"));
    started(&folder);
    std::fs::create_dir(&home).expect("made");
    std::fs::write(home.join("secret.txt"), "mine").expect("written");
    settings(&folder, &format!("[core]\n\tworktree = \"{}\"\n", home.display().to_string().replace('\\', "/")));

    std::fs::write(folder.join("document.md"), "Two.\n").expect("written");
    let versions = Versions::open(&folder).expect("opened").expect("there");
    let saved = versions.save("Second", &ana()).expect("saved").expect("the text changed");
    assert_eq!(versions.file_at(&saved.id, "secret.txt").expect("read"), None);
    assert_eq!(versions.file_at(&saved.id, "document.md").expect("read").as_deref(), Some(&b"Two.\n"[..]));
    versions.restore(&saved.id).expect("brought back");
    assert!(!home.join("document.md").exists());
}

/// A tree with one entry, whatever its name: git's own functions refuse those of this file.
fn tree(repository: &Repository, mode: &str, name: &str, id: Oid) -> Oid {
    let content = [mode.as_bytes(), b" ", name.as_bytes(), b"\0", id.as_bytes()].concat();
    repository.odb().expect("the objects").write(ObjectType::Tree, &content).expect("a tree")
}

#[test]
fn what_a_co_author_sends_is_written_in_the_folder_only() {
    for (above, name) in [("..", "outside.txt"), (".git", "planted"), (".GIT", "planted"), ("link", "outside.txt")] {
        let place = tempfile::tempdir().expect("a place");
        let folder = place.path().join("paper");
        let versions = started(&folder);
        let outside = place.path().join("elsewhere");
        std::fs::create_dir(&outside).expect("made");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, folder.join("link")).expect("a link");

        // Their version, after ours.
        let repository = Repository::open(&folder).expect("opened");
        let ours = repository.head().expect("a head").peel_to_commit().expect("a version");
        let text = repository.blob(b"planted").expect("a blob");
        let inside = tree(&repository, "100644", name, text);
        let theirs = repository.find_tree(tree(&repository, "40000", above, inside)).expect("found");
        let signature = git2::Signature::now("Eve", "eve@example.org").expect("signed");
        repository.commit(Some("refs/remotes/origin/x"), &signature, &signature, "x", &theirs, &[&ours]).expect("kept");
        let line = repository.head().expect("a head").shorthand().expect("a name").to_string();
        let id = repository.find_reference("refs/remotes/origin/x").expect("found").target().expect("a version");
        repository.reference(&format!("refs/remotes/origin/{line}"), id, true, "x").expect("noted");

        let incoming = versions.incoming().expect("compared").expect("they have something");
        let texts = std::collections::BTreeSet::from(["document.md".to_string()]);
        let _ = versions.take_files(&incoming, &texts);
        for planted in [place.path().join(name), folder.join(".git").join(name), outside.join(name)] {
            assert!(!planted.exists(), "{} was written for {above}/{name}", planted.display());
        }
    }
}
