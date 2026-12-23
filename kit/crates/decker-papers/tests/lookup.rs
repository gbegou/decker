//! The question about a DOI, asked of a server of the test: no test of decker asks anything
//! outside this computer.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{channel, Receiver};
use std::thread;

use decker_papers::identifier::Identifier;
use decker_papers::lookup::{fetch, LookupError, Registry};

/// A server that answers one request with `answer`, and tells the lines it was sent.
fn server(answer: &'static str) -> (Registry, Receiver<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    let (tell, told) = channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a visitor");
        let lines = BufReader::new(stream.try_clone().expect("the same stream")).lines().map_while(Result::ok);
        let asked: Vec<String> = lines.take_while(|line| !line.is_empty()).collect();
        let _ = tell.send(asked);
        let _ = stream.write_all(answer.as_bytes());
    });
    (Registry::on_this_computer(&address).expect("this computer"), told)
}

/// The DOI of the tests.
fn doi() -> Identifier {
    Identifier::Doi("10.5555/tides.1".to_string())
}

#[test]
fn the_doi_is_sent_and_nothing_about_the_person() {
    let (registry, told) = server(
        "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.citationstyles.csl+json\r\nContent-Length: 17\r\n\r\n{\"title\":\"Tides\"}",
    );
    assert_eq!(fetch(&registry, &doi()).as_deref(), Ok("{\"title\":\"Tides\"}"));
    let asked = told.recv().expect("asked");
    assert_eq!(asked[0], "GET /10.5555/tides.1 HTTP/1.1");
    let mut names: Vec<String> =
        asked[1..].iter().filter_map(|line| Some(line.split_once(':')?.0.to_lowercase())).collect();
    names.sort();
    assert_eq!(names, ["accept", "accept-encoding", "host", "user-agent"], "{asked:?}");
    assert!(asked.iter().any(|line| line.eq_ignore_ascii_case("user-agent: decker")), "{asked:?}");
}

#[test]
fn a_doi_nobody_registered_is_said_so() {
    let (registry, _told) = server("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
    assert_eq!(fetch(&registry, &doi()), Err(LookupError::Unknown("10.5555/tides.1".to_string())));
}

#[test]
fn a_page_instead_of_a_record_is_no_record() {
    let (registry, _told) = server("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 6\r\n\r\n<html>");
    assert!(matches!(fetch(&registry, &doi()), Err(LookupError::Unknown(_))));
}

#[test]
fn a_registry_in_trouble_and_no_network_are_told_apart() {
    let (registry, _told) = server("HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n");
    assert!(matches!(fetch(&registry, &doi()), Err(LookupError::Refused(_))));
    // A port nobody listens on: it was taken and given back.
    let free = TcpListener::bind("127.0.0.1:0").and_then(|listener| listener.local_addr()).expect("a port");
    let nobody = Registry::on_this_computer(&format!("http://{free}")).expect("this computer");
    assert_eq!(fetch(&nobody, &doi()), Err(LookupError::Offline));
}
