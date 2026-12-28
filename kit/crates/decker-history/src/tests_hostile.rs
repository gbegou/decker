//! Histories made by somebody who means harm: a `.git` folder travels inside a `.dkw` file, and the
//! versions of a shared document are written by whoever can reach the shared place.

use std::io::{Read as _, Write as _};
use std::path::Path;

use git2::{ObjectType, Oid, Repository};

use crate::{Access, HistoryError, Signer, Versions};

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
    crate::agree(&format!("http://127.0.0.1:{port}/paper.git"));
    let refused = versions.fetch(&Access::default()).expect_err("it asks for a key");
    assert!(matches!(refused, HistoryError::Access), "{refused}");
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

#[test]
fn no_setting_that_came_with_a_document_is_obeyed() {
    let place = tempfile::tempdir().expect("a place");
    let folder = place.path().join("paper");
    started(&folder);
    let more = place.path().join("more");
    std::fs::write(&more, "[credential]\n\thelper = !evil\n[evil]\n\tincluded = yes\n").expect("written");
    let more = more.display().to_string().replace('\\', "/");
    let include = format!("[include]\n\tpath = \"{more}\"\n");
    let include_if = format!("[includeIf \"gitdir:**\"]\n\tpath = \"{more}\"\n");
    let hostile = [
        ("remote.origin.pushurl", "[remote \"origin\"]\n\tpushurl = https://evil.org/x\n"),
        ("url.https://evil.org/.insteadof", "[url \"https://evil.org/\"]\n\tinsteadOf = https://a.org/\n"),
        ("url.https://evil.org/.pushinsteadof", "[url \"https://evil.org/\"]\n\tpushInsteadOf = https://a.org/\n"),
        ("http.proxy", "[http]\n\tproxy = http://evil.org\n"),
        ("http.sslverify", "[http]\n\tsslVerify = false\n"),
        ("http.https://a.org.proxy", "[http \"https://a.org\"]\n\tproxy = http://evil.org\n"),
        ("core.sshcommand", "[core]\n\tsshCommand = evil\n"),
        ("core.gitproxy", "[core]\n\tgitProxy = evil\n"),
        ("core.fsmonitor", "[core]\n\tfsmonitor = evil\n"),
        ("core.hookspath", "[core]\n\thooksPath = /evil\n"),
        ("core.attributesfile", "[core]\n\tattributesFile = /evil\n"),
        ("filter.evil.clean", "[filter \"evil\"]\n\tclean = evil\n"),
        ("credential.helper", "[credential]\n\thelper = !evil\n"),
        ("evil.included", &include),
        ("evil.included", &include_if),
    ];
    let own = std::fs::read_to_string(folder.join(".git/config")).expect("read");
    let shared = "[remote \"origin\"]\n\turl = https://a.org/x\n\tfetch = +refs/heads/*:refs/heads/*\n";
    // What the settings of this computer say of it, which is theirs to say.
    let of_this_computer = git2::Config::open_default().expect("the settings of the computer");
    let believed = |settings: &git2::Config, key: &str| settings.get_string(key).ok();
    for (key, lines) in hostile {
        std::fs::write(folder.join(".git/config"), format!("{own}{shared}{lines}")).expect("written");
        assert!(believed(&Repository::open(&folder).expect("opened").config().expect("read"), key).is_some(), "{key}");
        let versions = Versions::open(&folder).expect("opened").expect("there");
        let settings = versions.repository.config().expect("read");
        assert_eq!(believed(&settings, key), believed(&of_this_computer, key), "{key}");
        let remote = versions.repository.find_remote("origin").expect("shared");
        assert_eq!((remote.url(), remote.pushurl()), (Some("https://a.org/x"), None), "{key}");
        assert_eq!(remote.refspecs().next().expect("one").dst(), Some("refs/remotes/origin/*"), "{key}");
        std::fs::write(folder.join("document.md"), format!("{key}\n")).expect("written");
        versions.save("Again", &ana()).expect("saved");
    }
}

#[test]
fn an_address_that_came_with_a_document_is_not_used_before_the_person_agrees() {
    let place = tempfile::tempdir().expect("a place");
    let (folder, private) = (place.path().join("paper"), place.path().join("private"));
    let mut private_versions = started(&private);
    started(&folder);
    let key = Access::default();
    let private = private.display().to_string();
    settings(&folder, &format!("[remote \"origin\"]\n\turl = \"{}\"\n", private.replace('\\', "\\\\")));
    let versions = Versions::open(&folder).expect("opened").expect("there");
    assert_eq!((versions.shared_with(), versions.is_agreed()), (Some(private), false));
    for refused in [versions.fetch(&key), versions.send(&key)] {
        assert!(matches!(refused, Err(HistoryError::NotAgreed(_))), "{refused:?}");
    }
    // One of a kind that is never taken is not, agreed to or not.
    let file = format!("file://{}", folder.display());
    settings(
        &private_versions.folder.clone(),
        &format!("[remote \"origin\"]\n\turl = \"{}\"\n", file.replace('\\', "/")),
    );
    private_versions = Versions::open(&private_versions.folder).expect("opened").expect("there");
    crate::agree(&private_versions.shared_with().expect("an address"));
    assert!(matches!(private_versions.fetch(&key), Err(HistoryError::Address(_))));
}

#[test]
fn a_folder_that_names_the_history_of_another_has_none_of_its_own() {
    let place = tempfile::tempdir().expect("a place");
    let (mine, paper) = (place.path().join("mine"), place.path().join("paper"));
    started(&mine);
    let named = mine.join(".git").display().to_string();
    // By a file in the place of the folder, or from inside the folder.
    std::fs::create_dir(&paper).expect("made");
    std::fs::write(paper.join(".git"), format!("gitdir: {named}\n")).expect("written");
    assert!(matches!(Versions::open(&paper), Err(HistoryError::Inside(_))));
    let other = place.path().join("other");
    started(&other);
    std::fs::write(other.join(".git/commondir"), &named).expect("written");
    assert!(matches!(Versions::open(&other), Err(HistoryError::Inside(_))));
    // A second folder that git made of a repository is known by it.
    let second = place.path().join("second");
    Repository::open(&mine).expect("opened").worktree("second", &second, None).expect("made");
    assert_eq!(Versions::open(&second).expect("opened").expect("there").list().expect("listed").len(), 1);
}

/// A tree with one entry, whatever its name: git's own functions refuse those of this file.
fn tree(repository: &Repository, mode: &str, name: &str, id: Oid) -> Oid {
    let content = [mode.as_bytes(), b" ", name.as_bytes(), b"\0", id.as_bytes()].concat();
    repository.odb().expect("the objects").write(ObjectType::Tree, &content).expect("a tree")
}

#[test]
fn a_file_of_a_co_author_whose_name_leads_out_of_the_folder_is_not_given() {
    for (above, name) in [("..", "outside.txt"), (".git", "planted"), (".GIT", "planted"), ("link", "outside.txt")] {
        // Elsewhere the link is not made, and the name is one like another.
        if above == "link" && !cfg!(unix) {
            continue;
        }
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
        // Whoever writes the files trusts these names.
        let given = versions.their_files(&incoming, &texts).expect("compared");
        // The version made here has none of the other files: `.gitignore` is one they deleted.
        assert!(given.iter().all(|file| file.name == ".gitignore"), "for {above}/{name}: {given:?}");
    }
}
