//! decker's own Python: what is unpacked, and what is left when something goes wrong. The Python of these tests is a
//! script that says a version, but for `scripts` that Windows cannot start: there only the refusals are tried.

use super::*;

/// The zip file of a Python that says it is `version`, and what a decker built with it knows of it.
fn made(place: &Path, version: &str) -> (PathBuf, Component) {
    let file = place.join("made.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).expect("a file"));
    let program = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
    let name = if cfg!(windows) { "python.exe" } else { "bin/python3" };
    zip.start_file(name, program).expect("a member");
    write!(zip, "#!/bin/sh\necho {}\n", shown(version)).expect("written");
    zip.start_file(VERSION, zip::write::SimpleFileOptions::default()).expect("a member");
    zip.write_all(version.as_bytes()).expect("written");
    zip.finish().expect("a zip");
    let bytes = std::fs::read(&file).expect("it is there");
    let sha256 = Sha256::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    (file, Component { version: version.to_string(), url: String::new(), sha256, size: bytes.len() as u64 })
}

/// A server of one file on this computer; gives its address.
fn serve(answer: Vec<u8>) -> String {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
    let address = format!("http://{}/python.zip", listener.local_addr().expect("an address"));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let _ = stream.read(&mut [0; 4096]);
            let _ = stream.write_all(&answer);
        }
    });
    address
}

/// The names in a folder.
fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).expect("a folder").flatten();
    let mut names: Vec<String> = entries.map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[cfg(unix)]
#[test]
fn it_is_fetched_checked_unpacked_and_replaced_by_a_newer_one() {
    let place = tempfile::tempdir().expect("a folder");
    let settings = place.path().join("settings");
    let tried = Tried::default();
    let (file, mut one) = made(place.path(), "3.14.1+20260101");
    let bytes = std::fs::read(&file).expect("it is there");
    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len());
    one.url = serve([head.as_bytes(), &bytes].concat());
    let mut told = Vec::new();
    let program = get(&one, None, &settings, &tried, &mut |done| {
        told.push(done);
        true
    })
    .expect("fetched");
    assert_eq!(program, settings.join("python-runtime/bin/python3"));
    assert_eq!(told.last(), Some(&one.size));
    assert_eq!(installed(&settings.join(FOLDER)).as_deref(), Some("3.14.1+20260101"));

    // A newer one, which the installer carried.
    let (file, two) = made(place.path(), "3.14.2+20260301");
    get(&two, Some(&file), &settings, &tried, &mut |_| true).expect("unpacked");
    assert_eq!(installed(&settings.join(FOLDER)).as_deref(), Some("3.14.2+20260301"));
    assert_eq!(names(&settings), ["python-runtime"], "nothing else is left");
}

#[test]
fn what_is_not_the_file_expected_is_refused_and_what_was_there_stays() {
    let place = tempfile::tempdir().expect("a folder");
    let settings = place.path().join("settings");
    std::fs::create_dir_all(settings.join(FOLDER)).expect("a folder");
    std::fs::write(settings.join(FOLDER).join(VERSION), "3.13.0+1").expect("written");
    let tried = Tried::default();
    let (file, good) = made(place.path(), "3.14.1+20260101");
    let refused = |component: &Component, carried: Option<&Path>| {
        let why = get(component, carried, &settings, &tried, &mut |_| true).expect_err("it is refused");
        assert_eq!(names(&settings), ["python-runtime"]);
        assert_eq!(installed(&settings.join(FOLDER)).as_deref(), Some("3.13.0+1"));
        why
    };
    // One the person gave up.
    let gave_up = get(&good, Some(&file), &settings, &tried, &mut |_| false);
    assert_eq!(gave_up, Err(String::from("Canceled.")));
    // Another file of the same length.
    let other = Component { sha256: "0".repeat(64), ..good.clone() };
    assert!(refused(&other, Some(&file)).contains("checksum"));
    // One cut short.
    let bytes = std::fs::read(&file).expect("it is there");
    let head = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n";
    let cut = Component { url: serve([head.as_bytes(), &bytes[..40]].concat()), ..good.clone() };
    assert!(refused(&cut, None).contains("connection was lost"));
    // A server without the file, and no server at all.
    let missing =
        Component { url: serve(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec()), ..good.clone() };
    assert!(refused(&missing, None).contains("answer 404"));
    let nobody = Component { url: String::from("http://127.0.0.1:1/python.zip"), ..good };
    assert!(refused(&nobody, None).contains("Check the network connection"));
}

#[cfg(unix)]
#[test]
fn a_published_archive_is_unpacked_without_what_no_macro_uses() {
    let place = tempfile::tempdir().expect("a folder");
    let file = place.path().join("made.tar.gz");
    let gzip =
        flate2::write::GzEncoder::new(std::fs::File::create(&file).expect("a file"), flate2::Compression::fast());
    let mut archive = tar::Builder::new(gzip);
    let mut add = |name: &str, mode: u32| {
        let text: &[u8] = b"#!/bin/sh\necho 3.14.1\n";
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(mode);
        archive.append_data(&mut header, name, text).expect("a member");
    };
    add("python/bin/python3.14", 0o755);
    for name in ["lib/libpython3.14.so.1.0", "lib/tcl9.0/init.tcl", "include/python3.14/Python.h", "share/man/a.1"] {
        add(&format!("python/{name}"), 0o644);
    }
    add("python/lib/python3.14/site-packages/pip/share", 0o644);
    let mut link = tar::Header::new_gnu();
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_size(0);
    archive.append_link(&mut link, "python/bin/python3", "python3.14").expect("a link");
    archive.into_inner().expect("written").finish().expect("written");

    let bytes = std::fs::read(&file).expect("it is there");
    let sha256 = Sha256::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    let version = String::from("3.14.1+20260101");
    let one = Component { version: version.clone(), url: String::new(), sha256, size: bytes.len() as u64 };
    let settings = place.path().join("settings");
    let program = get(&one, Some(&file), &settings, &Tried::default(), &mut |_| true).expect("unpacked");
    let own = settings.join(FOLDER);
    assert_eq!(program, own.join("bin/python3"));
    assert_eq!(installed(&own), Some(version));
    assert_eq!(names(&own), [VERSION, "bin", "lib"]);
    assert_eq!(names(&own.join("lib")), ["python3.14"]);
    assert!(own.join("lib/python3.14/site-packages/pip/share").is_file(), "the files of pip are its own business");
}

#[test]
fn there_is_a_published_file_for_each_system_of_decker() {
    for system in ["windows-x86_64", "linux-x86_64", "macos-aarch64", "macos-x86_64"] {
        let one = Component::published(system).expect(system);
        assert!(one.url.starts_with("https://github.com/astral-sh/") && one.url.contains("%2B"), "{}", one.url);
        assert_eq!(one.sha256.len(), 64);
    }
    assert_eq!(Component::published("plan9-mips"), None);
}
