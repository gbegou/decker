//! The archive: a folder written as a zip file, and a zip file unpacked into a folder.
//!
//! What goes in is exactly what is in the folder of the document (`document.md`,
//! pictures, bibliography, notations, fonts, macros, drawings, and `.git` with the
//! versions), so that unpacking gives back the folder and the session works on it as it
//! does on any folder. Left out: what is only the working folder's own business (the
//! recovery copies, the files beside a file being replaced, the lock files of git, what a
//! file manager litters).
//!
//! Three choices make a saved file a good citizen:
//!
//! - **The same folder gives the same bytes.** Entries are written in sorted order with a
//!   fixed date, so saving a document that did not change makes a file identical to the
//!   one before: a synchronizing program has nothing new to send.
//! - **Pictures and the history are stored, text is deflated.** A picture or a git object
//!   is compressed already; compressing it again costs time and gains nothing.
//! - **Saving never leaves half a file.** The archive is written to a file beside the
//!   target, flushed to the disk, and only then renamed over the target in one step. A
//!   crash or a full disk leaves the old file whole.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use decker_disk::gits::{self, Taken};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::ContainerError;
use crate::kind::{
    header, names_chapters, read_header, said_format, Kind, CHAPTERS_FORMAT, FIRST_FORMAT, FORMAT, HEADER_ENTRY,
};
use crate::listing::{listing_with, CopiedText, Entry};
use crate::recover::starts_as_ours;
use crate::stamp::bytes_stamp;

/// The endings of files that are compressed already: stored as they are.
const STORED: [&str; 24] = [
    "png", "jpg", "jpeg", "gif", "webp", "pdf", "zip", "gz", "bz2", "xz", "7z", "mp3", "mp4", "m4a", "mov", "webm",
    "mkv", "ogg", "woff", "woff2", "docx", "pptx", "xlsx", "dkw",
];

/// How many times a rename over the target is tried before giving up: on Windows a program
/// that watches the folder (a synchronizer, a virus scanner) may hold the file for a moment.
const RENAME_TRIES: u32 = 8;

/// How much larger than the file itself the unpacked folder may be, before the file is taken
/// for a trap: a few kilobytes made to fill the disk of who opens them (a "zip bomb"). Text
/// packs ten or twenty times, tables of numbers a little more, pictures not at all.
const MOST_TIMES: u64 = 200;

/// What an unpacked folder may always hold, whatever the size of the file: a small file of
/// very regular data (a long table of zeros) is no trap. (Less in the tests, which cannot
/// each write so much.)
const ALWAYS_ALLOWED: u64 = if cfg!(test) { 8 } else { 256 } * 1024 * 1024;

/// How deep the folders of a document may be inside one another. A name with thousands of
/// folders is made to break the program that reads it, never by a person.
pub(crate) const DEEPEST: usize = 64;

/// How many files and folders a file may name, a folder counted each time something is in it: a small file may name
/// millions of empty ones. The history of a document has some three small files for each version.
pub(crate) const MOST_NAMES: usize = if cfg!(test) { 20_000 } else { 2_000_000 };

/// How many bytes a file of a size may unpack into (see [`MOST_TIMES`]).
pub(crate) fn most_unpacked(size: u64) -> u64 {
    ALWAYS_ALLOWED.max(size.saturating_mul(MOST_TIMES))
}

/// How an entry is compressed.
fn method(name: &str) -> CompressionMethod {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending.to_lowercase()).unwrap_or_default();
    if STORED.contains(&ending.as_str()) || name.starts_with(".git/objects/") {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    }
}

/// The file written beside a target while it is made: hidden, and named after the program
/// that makes it, so that two programs do not meet in one file.
fn beside(target: &Path) -> PathBuf {
    let name = target.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    target.with_file_name(format!(".{name}.{}.decker-tmp", std::process::id()))
}

/// Writes a folder as a decker file, never leaving half a file (see the top of this
/// module). An existing file at `target` is replaced.
///
/// # Errors
///
/// [`ContainerError::Io`] when the folder cannot be read or the file cannot be written; the
/// file that was there is then left as it was.
pub fn pack(folder: &Path, target: &Path, kind: Kind) -> Result<(), ContainerError> {
    pack_through(folder, target, kind, &[], |file| file).map(|_| ())
}

/// [`pack`], with the texts of the person in the place of those in the folder: "Save as".
///
/// # Errors
///
/// As [`pack`].
pub fn pack_with(folder: &Path, target: &Path, kind: Kind, texts: &[CopiedText]) -> Result<(), ContainerError> {
    pack_through(folder, target, kind, texts, |file| file).map(|_| ())
}

/// [`pack`], with the written bytes passing through `wrap` on their way to the file: the
/// tests use it to make the disk fail half way. Gives the [`members_stamp`] of what was written.
pub(crate) fn pack_through<W: Write + Seek>(
    folder: &Path,
    target: &Path,
    kind: Kind,
    texts: &[CopiedText],
    wrap: impl FnOnce(File) -> W,
) -> Result<Option<u64>, ContainerError> {
    let temporary = beside(target);
    let started = std::time::Instant::now();
    let done =
        listing_with(folder, texts).and_then(|entries| write_and_replace(&entries, target, &temporary, kind, wrap));
    if done.is_err() {
        // Nothing more to do if even this fails: the stray file is hidden and is replaced
        // by the next save.
        let _ = std::fs::remove_file(&temporary);
    }
    let result = if done.is_ok() { "done" } else { "failed" };
    log::debug!("packed {}: {result} in {:.1} ms", target.display(), started.elapsed().as_secs_f64() * 1e3);
    done
}

/// The steps of [`pack_through`]: write the temporary file, flush it, put it in place. What is
/// refused is said of `target`: the person never heard of the temporary file.
fn write_and_replace<W: Write + Seek>(
    entries: &[Entry],
    target: &Path,
    temporary: &Path,
    kind: Kind,
    wrap: impl FnOnce(File) -> W,
) -> Result<Option<u64>, ContainerError> {
    let rights = std::fs::metadata(target).ok().map(|there| there.permissions());
    if rights.as_ref().is_some_and(std::fs::Permissions::readonly) {
        // Putting another file in its place would go round what the person (or whoever
        // manages their files) decided. Windows refuses it by itself.
        let why = decker_disk::read_only();
        return Err(ContainerError::io(target, why));
    }
    if let Some(deep) = entries.iter().find(|entry| entry.name.split('/').count() > DEEPEST) {
        let why = std::io::Error::new(std::io::ErrorKind::InvalidInput, "its folders are too deep");
        return Err(ContainerError::io(&deep.path, why));
    }
    let file = File::create(temporary).map_err(|source| ContainerError::io(target, source))?;
    let of_target = |error| match error {
        ContainerError::Io { source, .. } => ContainerError::io(target, source),
        other => other,
    };
    write_archive(entries, kind, true, wrap(file)).map_err(of_target)?;
    // What is written must open again: data so regular that it packs like a trap is stored as it is.
    let packed = std::fs::metadata(temporary).map_err(|source| ContainerError::io(target, source))?.len();
    if entries.iter().map(Entry::size).sum::<u64>() > most_unpacked(packed) {
        let file = File::create(temporary).map_err(|source| ContainerError::io(target, source))?;
        write_archive(entries, kind, false, file).map_err(of_target)?;
    }
    // The bytes are on the disk, not only in the memory of the system, before the old file
    // goes: otherwise a power cut could leave the new name on empty content.
    File::options()
        .write(true)
        .open(temporary)
        .and_then(|file| file.sync_all())
        .map_err(|source| ContainerError::io(target, source))?;
    if let Some(rights) = rights {
        // Who may read the file was decided on the file that goes: the new one keeps it. A disk
        // that knows no such rights is no reason not to save.
        let _ = std::fs::set_permissions(temporary, rights);
    }
    // Before it has its name: from then on, someone else may put another in its place.
    let members = members_stamp(temporary);
    replace(target, || std::fs::rename(temporary, target))?;
    Ok(members)
}

/// The number of the list at the end of a decker file: the name, the size and the checksum of each
/// file in it. Another content gives another number, and the pictures need not be read to know it.
/// `None` when the file cannot be opened, `Some(0)` when it is no such file.
pub(crate) fn members_stamp(file: &Path) -> Option<u64> {
    let source = File::open(file).ok()?;
    let Ok(archive) = ZipArchive::new(source) else { return Some(0) };
    let start = archive.central_directory_start();
    let (mut source, mut list) = (archive.into_inner(), Vec::new());
    source.seek(SeekFrom::Start(start)).ok()?;
    source.read_to_end(&mut list).ok()?;
    Some(bytes_stamp(&list))
}

/// Puts the new file in the place of the old one, trying again a few times: a program that watches
/// the folder may hold the old one for a moment. `rename` does it once.
fn replace(target: &Path, mut rename: impl FnMut() -> std::io::Result<()>) -> Result<(), ContainerError> {
    let mut tries = 0;
    loop {
        match rename() {
            Ok(()) => return Ok(()),
            Err(source) if tries + 1 >= RENAME_TRIES => return Err(ContainerError::io(target, source)),
            Err(error) => {
                tries += 1;
                log::debug!("the file could not be put in place ({error}): trying again, {tries}");
                std::thread::sleep(std::time::Duration::from_millis(25 * u64::from(tries)));
            }
        }
    }
}

/// Writes the archive: the first entry, then every entry of the folder, compressed or as it is.
fn write_archive<W: Write + Seek>(entries: &[Entry], kind: Kind, compress: bool, out: W) -> Result<(), ContainerError> {
    let io = |source: std::io::Error| ContainerError::Io { path: String::new(), source };
    let failed = |source: zip::result::ZipError| match source {
        zip::result::ZipError::Io(error) => io(error),
        other => ContainerError::Damaged { path: String::new(), why: other.to_string() },
    };
    let mut zip = ZipWriter::new(out);
    let plain = SimpleFileOptions::default();
    zip.start_file(HEADER_ENTRY, plain.compression_method(CompressionMethod::Stored)).map_err(failed)?;
    zip.write_all(header(kind, format_of(entries, kind)).as_bytes()).map_err(io)?;
    for entry in entries {
        if entry.is_dir {
            zip.add_directory(format!("{}/", entry.name), plain).map_err(failed)?;
            continue;
        }
        if let Some(text) = &entry.text {
            let method = if compress { method(&entry.name) } else { CompressionMethod::Stored };
            zip.start_file(entry.name.as_str(), plain.compression_method(method)).map_err(failed)?;
            zip.write_all(text.as_bytes()).map_err(io)?;
            continue;
        }
        let mut source = File::open(&entry.path).map_err(|source| ContainerError::io(&entry.path, source))?;
        let size = source.metadata().map_err(|source| ContainerError::io(&entry.path, source))?.len();
        let method = if compress { method(&entry.name) } else { CompressionMethod::Stored };
        let options = plain.compression_method(method).large_file(size >= u64::from(u32::MAX));
        zip.start_file(entry.name.as_str(), options).map_err(failed)?;
        std::io::copy(&mut source, &mut zip).map_err(io)?;
    }
    zip.finish().map_err(failed)?;
    Ok(())
}

/// The format a folder needs. That of a document with chapters in files of their own is higher:
/// a decker that knows no such files would open it without its chapters. The others stay at the
/// first, so that every decker reads them. That of slides painted with the colors of their theme is
/// higher too.
fn format_of(entries: &[Entry], kind: Kind) -> u32 {
    let main = entries.iter().find(|entry| entry.name == kind.main());
    let text = main.and_then(|entry| entry.text.clone().or_else(|| std::fs::read_to_string(&entry.path).ok()));
    match text {
        Some(text) if kind == Kind::Document && names_chapters(&text) => CHAPTERS_FORMAT,
        Some(text) if kind != Kind::Document => said_format(&text).unwrap_or(FIRST_FORMAT),
        _ => FIRST_FORMAT,
    }
}

/// What to say of a file whose list of members cannot be read: the list is at the end, so a file that
/// starts as decker's do was cut short.
fn unlisted(file: &Path, error: &zip::result::ZipError) -> ContainerError {
    use std::io::ErrorKind::{InvalidData, InvalidInput, UnexpectedEof};
    // The library also finds the end of the file where it looks for more: that is the same damage.
    let is_disk = matches!(error, zip::result::ZipError::Io(source)
        if !matches!(source.kind(), InvalidData | InvalidInput | UnexpectedEof));
    let path = file.display().to_string();
    match ContainerError::zip(file, error) {
        _ if !is_disk && starts_as_ours(file) => {
            let empty = std::fs::metadata(file).is_ok_and(|about| about.len() == 0);
            let why = if empty { "it is empty" } else { "its end is missing or cannot be read" };
            ContainerError::Damaged { path, why: why.to_string() }
        }
        other => other,
    }
}

/// What to say of a decker file whose first entry cannot be read.
fn damaged_start(file: &Path) -> ContainerError {
    ContainerError::Damaged { path: file.display().to_string(), why: String::from("its start cannot be read") }
}

/// Opens an archive and reads its first entry: what the file is, without unpacking it.
fn open_archive(file: &Path) -> Result<(ZipArchive<File>, Kind), ContainerError> {
    let not_decker = || ContainerError::NotDecker { path: file.display().to_string() };
    let source = File::open(file).map_err(|source| ContainerError::io(file, source))?;
    let mut archive = ZipArchive::new(source).map_err(|error| unlisted(file, &error))?;
    if archive.is_empty() {
        return Err(not_decker());
    }
    let mut first = archive.by_index(0).map_err(|error| ContainerError::zip(file, &error))?;
    if first.name() != HEADER_ENTRY {
        drop(first);
        return Err(if starts_as_ours(file) { damaged_start(file) } else { not_decker() });
    }
    let mut text = String::new();
    // A header is a few words: a longer first entry is something else.
    first.by_ref().take(256).read_to_string(&mut text).map_err(|_| damaged_start(file))?;
    drop(first);
    let (format, kind) = read_header(&text).ok_or_else(|| damaged_start(file))?;
    if format > FORMAT {
        return Err(ContainerError::TooNew { path: file.display().to_string(), found: format });
    }
    Ok((archive, kind))
}

/// What a file is, read from its first entry without unpacking it.
///
/// # Errors
///
/// [`ContainerError::NotDecker`] when the file is not a decker file,
/// [`ContainerError::TooNew`] when a newer decker made it, [`ContainerError::Io`] when it
/// cannot be read.
pub fn peek(file: &Path) -> Result<Kind, ContainerError> {
    open_archive(file).map(|(_, kind)| kind)
}

/// Unpacks a decker file into `folder` (made if it is not there) and tells what it holds.
///
/// # Errors
///
/// As [`peek`]; also [`ContainerError::Damaged`] for an entry that cannot be read, whose
/// name leads out of the folder (`../`, an absolute path), or for a file that would unpack
/// into far more than any document holds.
pub fn unpack(file: &Path, folder: &Path) -> Result<Kind, ContainerError> {
    let size = std::fs::metadata(file).map_err(|source| ContainerError::io(file, source))?.len();
    unpack_at_most(file, folder, most_unpacked(size))
}

/// [`unpack`], refusing to write more than `most` bytes in all.
pub(crate) fn unpack_at_most(file: &Path, folder: &Path, most: u64) -> Result<Kind, ContainerError> {
    let started = std::time::Instant::now();
    let damaged = |why: String| ContainerError::Damaged { path: file.display().to_string(), why };
    let (mut archive, kind) = open_archive(file)?;
    std::fs::create_dir_all(folder).map_err(|source| ContainerError::io(folder, source))?;
    // What may still be written. The sizes the archive announces are not believed: what is
    // counted is what comes out.
    let (mut left, mut names) = (most, MOST_NAMES);
    let too_much = || damaged("it unpacks into far too much".to_string());
    for index in 1..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| ContainerError::zip(file, &error))?;
        let Some(inside) = entry.enclosed_name() else {
            return Err(damaged(format!("the entry {} leads out of the folder", entry.name())));
        };
        if inside.components().count() > DEEPEST {
            return Err(damaged("its folders are too deep".to_string()));
        }
        names = names.checked_sub(inside.components().count()).ok_or_else(too_much)?;
        let taken = gits::taken(&inside);
        if taken == Taken::Left || (gits::is_folder_of_git(&inside) && !entry.is_dir()) {
            log::warn!("{} was left in {}: a document has no use for it", inside.display(), file.display());
            continue;
        }
        let target = folder.join(inside);
        if entry.is_dir() {
            std::fs::create_dir_all(&target).map_err(|source| ContainerError::io(&target, source))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|source| ContainerError::io(parent, source))?;
        }
        if taken == Taken::Settings {
            let mut settings = Vec::new();
            let read = entry.by_ref().take(gits::LONGEST_SETTINGS).read_to_end(&mut settings);
            read.map_err(|source| unpacking_failed(file, &target, source))?;
            let settings = gits::tidy(&String::from_utf8_lossy(&settings));
            std::fs::write(&target, settings).map_err(|source| ContainerError::io(&target, source))?;
            continue;
        }
        let mut out = File::create(&target).map_err(|source| ContainerError::io(&target, source))?;
        // One byte more than allowed is asked for: getting it says that there is too much.
        let wrote = std::io::copy(&mut (&mut entry).take(left.saturating_add(1)), &mut out);
        let wrote = wrote.map_err(|source| unpacking_failed(file, &target, source))?;
        left = left.checked_sub(wrote).ok_or_else(too_much)?;
    }
    let entries = archive.len();
    log::debug!("unpacked {}: {entries} entries in {:.1} ms", file.display(), started.elapsed().as_secs_f64() * 1e3);
    Ok(kind)
}

/// What to say when an entry could not be unpacked: the archive is damaged when its bytes do
/// not make sense, and otherwise the disk refused the file being written.
fn unpacking_failed(file: &Path, target: &Path, source: std::io::Error) -> ContainerError {
    use std::io::ErrorKind::{InvalidData, InvalidInput, UnexpectedEof};
    if matches!(source.kind(), InvalidData | InvalidInput | UnexpectedEof) {
        return ContainerError::Damaged { path: file.display().to_string(), why: source.to_string() };
    }
    ContainerError::io(target, source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::listing;
    use crate::stamp::content_stamp;

    /// A working folder with a text, a picture, the history of a document and some litter.
    fn folder_with_things() -> tempfile::TempDir {
        let home = tempfile::tempdir().expect("a folder");
        let root = home.path();
        std::fs::create_dir_all(root.join("figures/dessin d'été.drawing")).expect("folders");
        std::fs::create_dir_all(root.join(".git/objects/ab")).expect("history");
        std::fs::create_dir_all(root.join("empty/inside")).expect("an empty folder");
        std::fs::write(root.join("document.md"), "Des mots, à la française.\n".repeat(200)).expect("text");
        std::fs::write(root.join("figures/réservoir 1.png"), [137, 80, 78, 71, 1, 2, 3]).expect("picture");
        std::fs::write(root.join("figures/dessin d'été.drawing/presentation.toml"), "x = 1\n").expect("drawing");
        std::fs::write(root.join(".git/objects/ab/cdef"), [1, 2, 3]).expect("object");
        std::fs::write(root.join(".git/index.lock"), "busy").expect("lock");
        std::fs::write(root.join(".document.md.recovery"), "unsaved").expect("recovery");
        std::fs::write(root.join("document.md.decker-new"), "half").expect("half");
        home
    }

    #[test]
    fn a_file_another_program_holds_for_a_moment_is_replaced_in_the_end() {
        let refused = || Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        let mut tries = 0;
        let held = |tries: &mut u32, free_at: u32| {
            *tries += 1;
            if *tries < free_at {
                refused()
            } else {
                Ok(())
            }
        };
        replace(Path::new("paper.dkw"), || held(&mut tries, 3)).expect("replaced");
        assert_eq!(tries, 3);
        // One held for good is told, after a number of tries.
        tries = 0;
        replace(Path::new("paper.dkw"), || held(&mut tries, u32::MAX)).expect_err("still held");
        assert_eq!(tries, RENAME_TRIES);
    }

    #[test]
    fn a_folder_is_packed_and_unpacked_with_everything_that_belongs_to_it() {
        let (from, place) = (folder_with_things(), tempfile::tempdir().expect("a place"));
        let file = place.path().join("Thèse n°1.dkw");
        pack(from.path(), &file, Kind::Document).expect("packed");
        assert_eq!(peek(&file).expect("peeked"), Kind::Document);

        let back = place.path().join("unpacked");
        assert_eq!(unpack(&file, &back).expect("unpacked"), Kind::Document);
        let names: Vec<_> = listing(&back).expect("listing").into_iter().map(|entry| entry.name).collect();
        assert_eq!(
            names,
            [
                ".git",
                ".git/objects",
                ".git/objects/ab",
                ".git/objects/ab/cdef",
                "document.md",
                "empty",
                "empty/inside",
                "figures",
                "figures/dessin d'été.drawing",
                "figures/dessin d'été.drawing/presentation.toml",
                "figures/réservoir 1.png"
            ]
        );
        assert_eq!(std::fs::read(back.join("figures/réservoir 1.png")).expect("read"), [137, 80, 78, 71, 1, 2, 3]);
        assert_eq!(
            std::fs::read(back.join("document.md")).expect("read"),
            std::fs::read(from.path().join("document.md")).expect("read")
        );
        assert_eq!(content_stamp(&back).expect("stamp"), content_stamp(from.path()).expect("stamp"));
    }

    #[test]
    fn the_same_folder_gives_the_same_bytes_and_pictures_are_stored() {
        let (from, place) = (folder_with_things(), tempfile::tempdir().expect("a place"));
        let (one, two) = (place.path().join("one.dkw"), place.path().join("two.dkw"));
        pack(from.path(), &one, Kind::Document).expect("packed");
        pack(from.path(), &two, Kind::Document).expect("packed");
        assert_eq!(std::fs::read(&one).expect("read"), std::fs::read(&two).expect("read"));
        let mut archive = ZipArchive::new(File::open(&one).expect("open")).expect("a zip");
        assert_eq!(archive.by_name(HEADER_ENTRY).expect("first").compression(), CompressionMethod::Stored);
        assert_eq!(
            archive.by_name("figures/réservoir 1.png").expect("picture").compression(),
            CompressionMethod::Stored
        );
        assert_eq!(archive.by_name(".git/objects/ab/cdef").expect("object").compression(), CompressionMethod::Stored);
        let text = archive.by_name("document.md").expect("text");
        assert_eq!(text.compression(), CompressionMethod::Deflated);
        assert!(text.compressed_size() < text.size() / 4);
    }

    #[test]
    fn a_file_that_is_not_a_decker_file_is_refused_with_a_sentence() {
        let place = tempfile::tempdir().expect("a place");
        let plain = place.path().join("notes.dkw");
        std::fs::write(&plain, "just words").expect("written");
        assert!(matches!(peek(&plain), Err(ContainerError::NotDecker { .. })));
        let other = place.path().join("other.dkw");
        let mut zip = ZipWriter::new(File::create(&other).expect("create"));
        zip.start_file("hello.txt", SimpleFileOptions::default()).expect("start");
        zip.finish().expect("finish");
        assert!(matches!(peek(&other), Err(ContainerError::NotDecker { .. })));
        let newer = place.path().join("newer.dkw");
        let mut zip = ZipWriter::new(File::create(&newer).expect("create"));
        zip.start_file(HEADER_ENTRY, SimpleFileOptions::default()).expect("start");
        zip.write_all(b"decker-file 9 document\n").expect("write");
        zip.finish().expect("finish");
        let error = peek(&newer).expect_err("too new").to_string();
        assert!(error.contains("newer version of decker"), "{error}");
        assert!(matches!(peek(&place.path().join("missing.dkw")), Err(ContainerError::Io { .. })));
    }

    #[test]
    fn an_entry_that_leads_out_of_the_folder_is_refused() {
        let place = tempfile::tempdir().expect("a place");
        let evil = place.path().join("evil.dkw");
        let mut zip = ZipWriter::new(File::create(&evil).expect("create"));
        zip.start_file(HEADER_ENTRY, SimpleFileOptions::default()).expect("start");
        zip.write_all(header(Kind::Document, crate::kind::FIRST_FORMAT).as_bytes()).expect("write");
        zip.start_file("../outside.txt", SimpleFileOptions::default()).expect("start");
        zip.write_all(b"x").expect("write");
        zip.finish().expect("finish");
        let error = unpack(&evil, &place.path().join("into")).expect_err("refused");
        assert!(matches!(error, ContainerError::Damaged { .. }), "{error}");
        assert!(!place.path().join("outside.txt").exists());
    }

    /// A file with these members.
    fn file_of(place: &Path, members: impl Iterator<Item = (String, &'static str)>) -> PathBuf {
        let file = place.join("evil.dkw");
        let mut zip = ZipWriter::new(File::create(&file).expect("create"));
        let first = (HEADER_ENTRY.to_string(), header(Kind::Document, crate::kind::FIRST_FORMAT));
        for (name, text) in std::iter::once(first).chain(members.map(|(name, text)| (name, text.to_string()))) {
            zip.start_file(name, SimpleFileOptions::default()).expect("start");
            zip.write_all(text.as_bytes()).expect("write");
        }
        zip.finish().expect("finish");
        file
    }

    #[test]
    fn orders_to_git_are_not_unpacked() {
        let place = tempfile::tempdir().expect("a place");
        let members = [
            (".git/config", "[credential]\n\thelper = !evil\n[remote \"origin\"]\n\turl = https://a.org/x\n"),
            (".git/hooks/post-checkout", "evil"),
            (".GIT/config", "evil"),
            ("a.drawing/.git", "gitdir: /evil"),
            ("document.md", "Text."),
        ];
        let file = file_of(place.path(), members.into_iter().map(|(name, text)| (name.to_string(), text)));
        let into = place.path().join("into");
        unpack(&file, &into).expect("unpacked");
        let settings = std::fs::read_to_string(into.join(".git/config")).expect("read");
        assert!(settings.contains("https://a.org/x") && !settings.contains("evil"), "{settings}");
        for left in [".git/hooks", ".GIT/config", "a.drawing/.git"] {
            // Where `.GIT` is `.git`, that file is the one read above.
            let there = into.join(left);
            assert!(!there.exists() || std::fs::read_to_string(&there).is_ok_and(|text| text == settings), "{left}");
        }
        assert_eq!(std::fs::read_to_string(into.join("document.md")).expect("read"), "Text.");
    }

    #[test]
    fn a_file_of_a_great_many_names_is_refused() {
        let place = tempfile::tempdir().expect("a place");
        let file = file_of(place.path(), (0..MOST_NAMES / 8).map(|rank| (format!("a/b/c/d/e/f/g/h/{rank}"), "")));
        let error = unpack(&file, &place.path().join("into")).expect_err("refused").to_string();
        assert!(error.contains("far too much"), "{error}");
    }

    /// A writer that fails once it has written a number of bytes: a full disk.
    struct Failing {
        /// The file.
        inner: File,
        /// How many bytes it still takes.
        left: usize,
    }

    impl Write for Failing {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if self.left == 0 {
                return Err(std::io::Error::other("the disk is full"));
            }
            let part = bytes.len().min(self.left);
            self.left -= part;
            self.inner.write(&bytes[..part])
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.inner.flush()
        }
    }

    impl Seek for Failing {
        fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(to)
        }
    }

    #[test]
    fn a_save_that_fails_half_way_leaves_the_old_file_whole_and_no_stray_file() {
        let (from, place) = (folder_with_things(), tempfile::tempdir().expect("a place"));
        let file = place.path().join("paper.dkw");
        pack(from.path(), &file, Kind::Document).expect("packed");
        let before = std::fs::read(&file).expect("read");
        std::fs::write(from.path().join("document.md"), "Other words.\n").expect("changed");

        let failed = pack_through(from.path(), &file, Kind::Document, &[], |inner| Failing { inner, left: 150 });
        assert!(failed.is_err());
        assert_eq!(std::fs::read(&file).expect("read"), before, "the old file is whole");
        let names: Vec<_> = std::fs::read_dir(place.path()).expect("dir").flatten().collect();
        assert_eq!(names.len(), 1, "no half file is left beside it: {names:?}");
        peek(&file).expect("and it still opens");
    }

    #[test]
    fn a_document_with_chapters_in_files_says_so_to_a_decker_that_knows_none() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let (from, file) = (place.path().join("thesis"), place.path().join("thesis.dkw"));
        std::fs::create_dir(&from).expect("made");
        let first = |text: &str| {
            std::fs::write(from.join("document.md"), text).expect("written");
            pack(&from, &file, Kind::Document).expect("packed");
            let mut archive = ZipArchive::new(File::open(&file).expect("opened")).expect("an archive");
            let mut said = String::new();
            archive.by_index(0).expect("the first entry").read_to_string(&mut said).expect("read");
            said
        };
        assert_eq!(first("# Tank\n"), "decker-file 1 document\n");
        assert_eq!(first("::: {.chapter file=\"chapters/tank.md\"}\n:::\n"), "decker-file 2 document\n");
        assert_eq!(peek(&file).expect("read"), Kind::Document);

        // What an older version says of it, and this one of the next.
        let mut zip = ZipWriter::new(File::create(&file).expect("made"));
        zip.start_file(HEADER_ENTRY, SimpleFileOptions::default()).expect("started");
        zip.write_all(header(Kind::Document, FORMAT + 1).as_bytes()).expect("written");
        zip.finish().expect("written");
        let refused = peek(&file).expect_err("too new").to_string();
        let format = FORMAT + 1;
        let why = format!(
            "was saved by a newer version of decker (format {format}). Update decker, then open the file again."
        );
        assert!(refused.ends_with(&why), "{refused}");
    }

    #[test]
    fn a_presentation_has_the_format_its_text_says() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let (from, file) = (place.path().join("talk"), place.path().join("talk.dks"));
        std::fs::create_dir(&from).expect("made");
        let first = |text: &str| {
            std::fs::write(from.join("presentation.toml"), text).expect("written");
            pack(&from, &file, Kind::Presentation).expect("packed");
            let mut archive = ZipArchive::new(File::open(&file).expect("opened")).expect("an archive");
            let mut said = String::new();
            archive.by_index(0).expect("the first entry").read_to_string(&mut said).expect("read");
            said
        };
        for plain in ["width = 960.0\n", "title = \"a\"\nformat = 3\n", "formats = 3\n", ""] {
            assert_eq!(first(plain), "decker-file 1 presentation\n", "{plain}");
        }
        for said in ["format = 3\nwidth = 960.0\n", "# A talk\n\nformat=3\n"] {
            assert_eq!(first(said), "decker-file 3 presentation\n", "{said}");
        }
    }
}
