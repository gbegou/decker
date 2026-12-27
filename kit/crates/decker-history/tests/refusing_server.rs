//! Sending versions to a server that lets us in and refuses them.
//!
//! The server is a real one: git's own (`git http-backend`) on a bare repository, behind a few
//! lines of HTTP on this computer. The library decker uses runs no hook when it writes to a
//! folder, so only a server shows what happens when one refuses.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use decker_history::{Access, HistoryError, Signer, Versions};

/// Reads the body of a request, sent whole or in chunks.
fn body_of(input: &mut impl BufRead, length: usize, chunked: bool) -> Vec<u8> {
    let mut body = vec![0; length];
    input.read_exact(&mut body).expect("the body");
    if !chunked {
        return body;
    }
    loop {
        let mut size = String::new();
        input.read_line(&mut size).expect("a size");
        let size = usize::from_str_radix(size.trim(), 16).expect("a size in hexadecimal");
        // Each chunk ends with an end of line, the last (empty) one too.
        let mut chunk = vec![0; size + 2];
        input.read_exact(&mut chunk).expect("a chunk");
        body.extend_from_slice(&chunk[..size]);
        if size == 0 {
            return body;
        }
    }
}

/// Answers one request with what git answers.
fn answer(mut stream: TcpStream, root: &Path) {
    let mut input = BufReader::new(stream.try_clone().expect("the other side"));
    let mut first = String::new();
    if input.read_line(&mut first).unwrap_or(0) == 0 {
        return;
    }
    let mut words = first.split_whitespace();
    let (method, address) = (words.next().expect("a method"), words.next().expect("an address"));
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    let (mut length, mut chunked, mut kind) = (0, false, String::new());
    loop {
        let mut line = String::new();
        input.read_line(&mut line).expect("a header");
        let Some((name, value)) = line.trim().split_once(':') else { break };
        match name.to_lowercase().as_str() {
            "content-length" => length = value.trim().parse().expect("a number"),
            "transfer-encoding" => chunked = value.contains("chunked"),
            "content-type" => kind = value.trim().to_string(),
            _ => {}
        }
    }
    let body = body_of(&mut input, length, chunked);
    let mut git = Command::new("git")
        .arg("http-backend")
        .envs([("REQUEST_METHOD", method), ("PATH_INFO", path), ("QUERY_STRING", query), ("CONTENT_TYPE", &kind)])
        // The name of who sends: git takes no versions from a person without one.
        .envs([("REMOTE_USER", "ana"), ("GIT_HTTP_EXPORT_ALL", "1"), ("CONTENT_LENGTH", &body.len().to_string())])
        .env("GIT_PROJECT_ROOT", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("git is installed");
    git.stdin.take().expect("its input").write_all(&body).expect("given");
    let said = git.wait_with_output().expect("answered").stdout;
    // git writes the headers, an empty line, then the body, whose length is ours to say.
    let end = said.windows(4).position(|four| four == b"\r\n\r\n").expect("headers") + 4;
    let head = format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n", said.len() - end);
    stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&said)).expect("answered");
}

/// Serves the repositories of a folder; gives the address. The thread ends with the test.
fn serve(root: PathBuf) -> String {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("http://{}", door.local_addr().expect("its address"));
    std::thread::spawn(move || {
        for stream in door.incoming().flatten() {
            answer(stream, &root);
        }
    });
    address
}

/// The version a repository has last, as git says it; empty for none.
fn last_version(repository: &Path) -> String {
    let said = Command::new("git").arg("-C").arg(repository).args(["for-each-ref", "--format=%(objectname)"]).output();
    String::from_utf8(said.expect("git is installed").stdout).expect("text").trim().to_string()
}

#[test]
fn versions_a_server_refuses_are_not_said_to_be_sent() {
    let place = tempfile::tempdir().expect("a folder");
    let (folder, shared) = (place.path().join("ana"), place.path().join("shared"));
    std::fs::create_dir(&folder).expect("made");
    let made = Command::new("git").args(["init", "-q", "--bare"]).arg(&shared).status().expect("git is installed");
    assert!(made.success());
    let hook = shared.join("hooks/pre-receive");
    std::fs::create_dir_all(shared.join("hooks")).expect("made");
    std::fs::write(&hook, "#!/bin/sh\necho 'policy 42 says no' >&2\nexit 1\n").expect("written");
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).expect("made to run");
    let address = serve(place.path().to_path_buf());

    std::fs::write(folder.join("document.md"), "One.\n").expect("written");
    let mut versions = Versions::start(&folder).expect("started");
    let signer = Signer { name: "Ana".into(), email: String::new() };
    let first = versions.save("First", &signer).expect("saved").expect("a version");
    versions.share_with(&format!("{address}/shared")).expect("noted");

    let refused = versions.send(&Access::default()).expect_err("the server refused");
    assert!(matches!(refused, HistoryError::Git { .. }), "{refused:?}");
    assert_eq!(
        refused.to_string(),
        "Could not send your changes: the server did not accept them. Ask the owner of the shared document what it \
         refuses, then try again."
    );
    assert_eq!(last_version(&shared), "", "the server has nothing");

    // The rule gone, the same versions are sent: the refusal was not noted as a success.
    std::fs::remove_file(&hook).expect("removed");
    versions.send(&Access::default()).expect("sent");
    assert_eq!(last_version(&shared), first.id.0);
}
