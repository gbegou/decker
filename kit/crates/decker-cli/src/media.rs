//! The files of an open presentation, for a page of `decker serve`: its videos.
//!
//! In the app, a video plays from Tauri's asset protocol. In a browser it plays from
//! `decker serve` itself, which answers a plain web request on the same port as its
//! web socket:
//!
//! ```text
//! GET /media/3/clips/tide.mp4     the file clips/tide.mp4 of the presentation open as session 3
//! ```
//!
//! Only a file inside the folder of a presentation open in the host is given
//! ([`Host::presentation_file`]): a path that leads out of it is answered "not found",
//! as is a session that is not a presentation. A request a page of another site makes
//! is refused, as the web socket refuses it. A part of a file (`Range: bytes=…`) is
//! given when asked, so that a video can be played from its middle.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::TcpStream;

use decker_host::{Host, SessionId};

/// The start of the address of a file.
pub const PREFIX: &str = "/media/";

/// What a request asks, read from its first lines.
#[derive(Debug, Default, PartialEq, Eq)]
struct Request {
    /// The address asked, after `GET `, as sent.
    target: String,
    /// The site of the page that asks (`Origin` or `Referer`); empty when none is said.
    from: Vec<String>,
    /// Whether the browser says the page that asks is of another site (`Sec-Fetch-Site`).
    cross_site: bool,
    /// The first byte asked and the last, when only a part is asked.
    range: Option<(u64, Option<u64>)>,
}

/// Whether a connection is a request for a file rather than a web socket: its first
/// bytes are `GET /media/`. They are only looked at, not taken from the connection.
pub fn is_file_request(stream: &TcpStream) -> bool {
    let wanted = format!("GET {PREFIX}");
    let mut first = vec![0; wanted.len()];
    // `peek` waits for the first bytes but leaves them for whoever reads next.
    matches!(stream.peek(&mut first), Ok(read) if read == first.len()) && first == wanted.as_bytes()
}

/// Answers a request for a file, then closes the connection.
pub fn answer(stream: TcpStream, host: &Host, is_local: impl Fn(&str) -> bool) -> Result<(), String> {
    let mut reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
    let request = read_request(&mut reader)?;
    let mut stream = stream;
    if request.from.iter().any(|site| !is_local(site)) || (request.cross_site && request.from.is_empty()) {
        return status(&mut stream, "403 Forbidden");
    }
    let found = file_named(&request.target).and_then(|(session, inside)| host.presentation_file(session, &inside));
    let Some(path) = found else { return status(&mut stream, "404 Not Found") };
    let mut file = File::open(&path).map_err(|error| error.to_string())?;
    let size = file.metadata().map_err(|error| error.to_string())?.len();
    let kind = kind_of(&path.extension().and_then(|ending| ending.to_str()).unwrap_or_default().to_lowercase());
    let (first, last) = match request.range {
        Some((first, last)) if first < size => (first, last.unwrap_or(size - 1).min(size - 1)),
        Some(_) => return status(&mut stream, "416 Range Not Satisfiable"),
        None => (0, size.saturating_sub(1)),
    };
    let length = if size == 0 { 0 } else { last.saturating_sub(first) + 1 };
    let head = match request.range {
        Some(_) => format!("206 Partial Content\r\nContent-Range: bytes {first}-{last}/{size}"),
        None => String::from("200 OK"),
    };
    let headers = format!(
        "HTTP/1.1 {head}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(headers.as_bytes()).map_err(|error| error.to_string())?;
    file.seek(SeekFrom::Start(first)).map_err(|error| error.to_string())?;
    std::io::copy(&mut file.take(length), &mut stream).map_err(|error| error.to_string())?;
    Ok(())
}

/// Sends an answer without a file.
fn status(stream: &mut TcpStream, status: &str) -> Result<(), String> {
    let answer = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    stream.write_all(answer.as_bytes()).map_err(|error| error.to_string())
}

/// Reads the first line of a request and its headers, up to the empty line.
fn read_request(reader: &mut impl BufRead) -> Result<Request, String> {
    let mut request = Request::default();
    let mut line = String::new();
    // A request is a few short lines; more than this is not one decker answers.
    for number in 0..64 {
        line.clear();
        reader.read_line(&mut line).map_err(|error| error.to_string())?;
        let line = line.trim_end();
        if line.is_empty() {
            return Ok(request);
        }
        if number == 0 {
            request.target = line.split(' ').nth(1).unwrap_or_default().to_string();
            continue;
        }
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "origin" | "referer" => request.from.push(site_of(value)),
            "sec-fetch-site" => request.cross_site = value == "cross-site",
            "range" => request.range = range(value),
            _ => {}
        }
    }
    Err(String::from("a request too long"))
}

/// The site of an address, without its path: `http://localhost:5173/talk?x` gives
/// `http://localhost:5173`.
fn site_of(address: &str) -> String {
    let (scheme, rest) = address.split_once("://").unwrap_or(("", address));
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if scheme.is_empty() {
        host.to_string()
    } else {
        format!("{scheme}://{host}")
    }
}

/// The part of a file asked by `bytes=10-20` or `bytes=10-`.
fn range(value: &str) -> Option<(u64, Option<u64>)> {
    let (first, last) = value.strip_prefix("bytes=")?.split_once('-')?;
    let last = if last.is_empty() { None } else { Some(last.parse().ok()?) };
    Some((first.parse().ok()?, last))
}

/// The session and the path inside its folder an address names: `/media/3/a%20b.mp4`
/// gives 3 and `a b.mp4`. `None` for another address.
fn file_named(target: &str) -> Option<(SessionId, String)> {
    let rest = target.strip_prefix(PREFIX)?;
    // What follows `?` or `#` is not part of the path.
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (session, inside) = rest.split_once('/')?;
    Some((SessionId(session.parse().ok()?), decoded(inside)?))
}

/// A path with its `%20`s turned back into the characters they stand for.
fn decoded(path: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        if first == b'%' {
            let hex = std::str::from_utf8(after.get(..2)?).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &after[2..];
        } else {
            bytes.push(first);
            rest = after;
        }
    }
    String::from_utf8(bytes).ok()
}

/// The type of a file by its ending, as a browser wants it said.
fn kind_of(ending: &str) -> &'static str {
    match ending {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "ogv" | "ogg" => "video/ogg",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_names_a_session_and_a_path() {
        assert_eq!(file_named("/media/3/clips/a%20b.mp4?t=1"), Some((SessionId(3), "clips/a b.mp4".into())));
        assert_eq!(file_named("/media/x/a.mp4"), None);
        assert_eq!(file_named("/other/3/a.mp4"), None);
        assert_eq!(file_named("/media/3/%zz"), None);
    }

    #[test]
    fn the_lines_of_a_request_are_read() {
        let text = "GET /media/1/a.mp4 HTTP/1.1\r\nHost: x\r\nRange: bytes=5-\r\nSec-Fetch-Site: cross-site\r\n\
                    Referer: http://localhost:5173/\r\n\r\n";
        let request = read_request(&mut text.as_bytes()).unwrap();
        assert_eq!(request.target, "/media/1/a.mp4");
        assert_eq!(request.range, Some((5, None)));
        assert!(request.cross_site);
        assert_eq!(request.from, ["http://localhost:5173"]);
        assert_eq!(site_of("null"), "null");
        assert_eq!(range("bytes=2-9"), Some((2, Some(9))));
        assert_eq!(range("items=2-9"), None);
    }
}
