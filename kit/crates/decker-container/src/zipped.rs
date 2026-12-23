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
//!   one before: a synchronising program has nothing new to send.
//! - **Pictures and the history are stored, text is deflated.** A picture or a git object
//!   is compressed already; compressing it again costs time and gains nothing.
//! - **Saving never leaves half a file.** The archive is written to a file beside the
//!   target, flushed to the disk, and only then renamed over the target in one step. A
//!   crash or a full disk leaves the old file whole.

use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::ContainerError;
use crate::kind::{header, read_header, Kind, FORMAT, HEADER_ENTRY};

/// The endings of files that are compressed already: stored as they are.
const STORED: [&str; 24] = [
    "png", "jpg", "jpeg", "gif", "webp", "pdf", "zip", "gz", "bz2", "xz", "7z", "mp3", "mp4", "m4a", "mov", "webm",
    "mkv", "ogg", "woff", "woff2", "docx", "pptx", "xlsx", "dkw",
];

/// How many times a rename over the target is tried before giving up: on Windows a program
/// that watches the folder (a synchroniser, a virus scanner) may hold the file for a moment.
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
const DEEPEST: usize = 64;

/// A file or a folder of the working folder, as the archive names it.
pub(crate) struct Entry {
    /// The name in the archive: the path from the folder, with `/` on every system.
    pub name: String,
    /// Where it is on the disk.
    pub path: PathBuf,
    /// Whether it is a folder.
    pub is_dir: bool,
    /// What it holds, when that is not what is on the disk: see [`MainText`].
    pub text: Option<String>,
}

/// The text of a document or a presentation as the person sees it, to put in a copy in the place of
/// the text on the disk. "Save as" copies work that was never saved this way, and writes
/// nothing where the document came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainText {
    /// The file of the text in the folder that is copied (`document.md`; a folder may name it
    /// otherwise, `chapter.md`). It stays out of the copy.
    pub read_from: String,
    /// The name of the file of the text in the copy: the one an opening looks for.
    pub name: String,
    /// The text.
    pub text: String,
}

impl Entry {
    /// How many bytes it unpacks into.
    fn size(&self) -> u64 {
        if self.is_dir {
            return 0;
        }
        if let Some(text) = &self.text {
            return text.len() as u64;
        }
        std::fs::metadata(&self.path).map(|found| found.len()).unwrap_or(0)
    }
}

/// How many bytes a file of a size may unpack into (see [`MOST_TIMES`]).
fn most_unpacked(size: u64) -> u64 {
    ALWAYS_ALLOWED.max(size.saturating_mul(MOST_TIMES))
}

/// Whether a name (a path from the folder, with `/`) stays out of the archive.
fn left_out(name: &str) -> bool {
    let last = name.rsplit('/').next().unwrap_or(name);
    let recovery = last.starts_with('.') && last.ends_with(".recovery");
    // `.document.md.saving` is the text on its way to `document.md`: one stays when the
    // program was stopped between the two (see `folder.rs` of decker-session).
    let saving = last.starts_with('.') && last.ends_with(".saving");
    let beside = saving || last.ends_with(".decker-new") || last.ends_with(".decker-tmp");
    let litter = matches!(last, ".DS_Store" | "Thumbs.db" | "desktop.ini");
    let git_lock = name.starts_with(".git/") && last.ends_with(".lock");
    // The name of the first entry belongs to the archive itself.
    recovery || beside || litter || git_lock || name == HEADER_ENTRY
}

/// Every file and folder of a folder that goes in the archive, in sorted order, folders
/// before what they hold. Links are not followed and not kept.
pub(crate) fn listing(folder: &Path) -> Result<Vec<Entry>, ContainerError> {
    let mut found = Vec::new();
    walk(folder, "", &mut found)?;
    Ok(found)
}

/// The [`listing`] of a folder to copy, with the text of the person in the place of the one on
/// the disk.
pub(crate) fn listing_with(folder: &Path, main: Option<&MainText>) -> Result<Vec<Entry>, ContainerError> {
    // The folder may have been moved away under the program: the text is still worth a copy.
    let mut entries = if main.is_some() && !folder.exists() { Vec::new() } else { listing(folder)? };
    if let Some(main) = main {
        entries.retain(|entry| entry.name != main.read_from && entry.name != main.name);
        // Where the sorted order has it, so that saving the copy later gives the same bytes.
        let first = |entry: &Entry| entry.name.split('/').next().unwrap_or_default().to_string();
        let rank = entries.iter().position(|entry| first(entry) > main.name).unwrap_or(entries.len());
        let path = folder.join(&main.name);
        entries.insert(rank, Entry { name: main.name.clone(), path, is_dir: false, text: Some(main.text.clone()) });
    }
    Ok(entries)
}

/// Adds what is in `folder` (named `prefix` in the archive) to `found`.
fn walk(folder: &Path, prefix: &str, found: &mut Vec<Entry>) -> Result<(), ContainerError> {
    let read = std::fs::read_dir(folder).map_err(|source| ContainerError::io(folder, source))?;
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        let Ok(kind) = entry.file_type() else { continue };
        if left_out(&name) || kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            found.push(Entry { name: name.clone(), path: entry.path(), is_dir: true, text: None });
            walk(&entry.path(), &format!("{name}/"), found)?;
        } else if kind.is_file() {
            found.push(Entry { name, path: entry.path(), is_dir: false, text: None });
        }
    }
    Ok(())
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
    pack_through(folder, target, kind, None, |file| file)
}

/// [`pack`], with the text of the person in the place of the one in the folder: "Save as".
///
/// # Errors
///
/// As [`pack`].
pub fn pack_with(folder: &Path, target: &Path, kind: Kind, main: &MainText) -> Result<(), ContainerError> {
    pack_through(folder, target, kind, Some(main), |file| file)
}

/// [`pack`], with the written bytes passing through `wrap` on their way to the file: the
/// tests use it to make the disk fail half way.
pub(crate) fn pack_through<W: Write + Seek>(
    folder: &Path,
    target: &Path,
    kind: Kind,
    main: Option<&MainText>,
    wrap: impl FnOnce(File) -> W,
) -> Result<(), ContainerError> {
    let temporary = beside(target);
    let started = std::time::Instant::now();
    let done =
        listing_with(folder, main).and_then(|entries| write_and_replace(&entries, target, &temporary, kind, wrap));
    if done.is_err() {
        // Nothing more to do if even this fails: the stray file is hidden and is replaced
        // by the next save.
        let _ = std::fs::remove_file(&temporary);
    }
    let result = if done.is_ok() { "done" } else { "failed" };
    log::debug!("packed {}: {result} in {:.1} ms", target.display(), started.elapsed().as_secs_f64() * 1e3);
    done
}

/// The steps of [`pack_through`]: write the temporary file, flush it, put it in place.
fn write_and_replace<W: Write + Seek>(
    entries: &[Entry],
    target: &Path,
    temporary: &Path,
    kind: Kind,
    wrap: impl FnOnce(File) -> W,
) -> Result<(), ContainerError> {
    let rights = std::fs::metadata(target).ok().map(|there| there.permissions());
    if rights.as_ref().is_some_and(std::fs::Permissions::readonly) {
        // Putting another file in its place would go round what the person (or whoever
        // manages their files) decided. Windows refuses it by itself.
        let why = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "the file is read-only");
        return Err(ContainerError::io(target, why));
    }
    if let Some(deep) = entries.iter().find(|entry| entry.name.split('/').count() > DEEPEST) {
        let why = std::io::Error::new(std::io::ErrorKind::InvalidInput, "its folders are too deep");
        return Err(ContainerError::io(&deep.path, why));
    }
    let file = File::create(temporary).map_err(|source| ContainerError::io(temporary, source))?;
    let of_target = |error| match error {
        ContainerError::Io { source, .. } => ContainerError::io(target, source),
        other => other,
    };
    write_archive(entries, kind, true, wrap(file)).map_err(of_target)?;
    // What is written must open again: data so regular that it packs like a trap is stored as it is.
    let packed = std::fs::metadata(temporary).map_err(|source| ContainerError::io(temporary, source))?.len();
    if entries.iter().map(Entry::size).sum::<u64>() > most_unpacked(packed) {
        let file = File::create(temporary).map_err(|source| ContainerError::io(temporary, source))?;
        write_archive(entries, kind, false, file).map_err(of_target)?;
    }
    // The bytes are on the disk, not only in the memory of the system, before the old file
    // goes: otherwise a power cut could leave the new name on empty content.
    File::options()
        .write(true)
        .open(temporary)
        .and_then(|file| file.sync_all())
        .map_err(|source| ContainerError::io(temporary, source))?;
    if let Some(rights) = rights {
        // Who may read the file was decided on the file that goes: the new one keeps it. A disk
        // that knows no such rights is no reason not to save.
        let _ = std::fs::set_permissions(temporary, rights);
    }
    replace(temporary, target)
}

/// Renames the new file over the old one, trying again a few times: a program that watches
/// the folder may hold the old one for a moment.
fn replace(temporary: &Path, target: &Path) -> Result<(), ContainerError> {
    let mut tries = 0;
    loop {
        match std::fs::rename(temporary, target) {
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
    zip.write_all(header(kind).as_bytes()).map_err(io)?;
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

/// Opens an archive and reads its first entry: what the file is, without unpacking it.
fn open_archive(file: &Path) -> Result<(ZipArchive<File>, Kind), ContainerError> {
    let not_decker = || ContainerError::NotDecker { path: file.display().to_string() };
    let source = File::open(file).map_err(|source| ContainerError::io(file, source))?;
    let mut archive = ZipArchive::new(source).map_err(|error| ContainerError::zip(file, &error))?;
    if archive.is_empty() {
        return Err(not_decker());
    }
    let mut first = archive.by_index(0).map_err(|error| ContainerError::zip(file, &error))?;
    if first.name() != HEADER_ENTRY {
        return Err(not_decker());
    }
    let mut text = String::new();
    // A header is a few words: a longer first entry is something else.
    first.by_ref().take(256).read_to_string(&mut text).map_err(|_| not_decker())?;
    drop(first);
    let (format, kind) = read_header(&text).ok_or_else(not_decker)?;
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
    let mut left = most;
    for index in 1..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| ContainerError::zip(file, &error))?;
        let Some(inside) = entry.enclosed_name() else {
            return Err(damaged(format!("the entry {} leads out of the folder", entry.name())));
        };
        if inside.components().count() > DEEPEST {
            return Err(damaged("its folders are too deep".to_string()));
        }
        let target = folder.join(inside);
        if entry.is_dir() {
            std::fs::create_dir_all(&target).map_err(|source| ContainerError::io(&target, source))?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|source| ContainerError::io(parent, source))?;
        }
        let mut out = File::create(&target).map_err(|source| ContainerError::io(&target, source))?;
        // One byte more than allowed is asked for: getting it says that there is too much.
        let wrote = std::io::copy(&mut (&mut entry).take(left.saturating_add(1)), &mut out);
        let wrote = wrote.map_err(|source| unpacking_failed(file, &target, source))?;
        left = left.checked_sub(wrote).ok_or_else(|| damaged("it unpacks into far too much".to_string()))?;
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

/// A small, fast, non-cryptographic hash (FNV-1a): it only has to notice that something
/// changed, not to resist anyone.
struct Fnv(u64);

impl Fnv {
    /// The hash of nothing.
    fn new() -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }

    /// Mixes bytes in.
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// A number that changes when the names, sizes or dates of the files of a folder do: quick
/// to compute, and it says "nothing changed" for sure when it is the same as before.
pub(crate) fn quick_stamp(folder: &Path) -> Result<u64, ContainerError> {
    let mut hash = Fnv::new();
    for entry in listing(folder)?.iter().filter(|entry| !entry.is_dir) {
        let data = std::fs::metadata(&entry.path).map_err(|source| ContainerError::io(&entry.path, source))?;
        let when =
            data.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        hash.write(entry.name.as_bytes());
        hash.write(&data.len().to_le_bytes());
        hash.write(&when.to_le_bytes());
    }
    Ok(hash.0)
}

/// A number that changes when the names or the content of the files of a folder do: the
/// checksum of every file is read, so it is slower than [`quick_stamp`], and it says
/// "nothing changed" even when a program only wrote the same bytes again.
pub(crate) fn content_stamp(folder: &Path) -> Result<u64, ContainerError> {
    let mut hash = Fnv::new();
    for entry in listing(folder)?.iter().filter(|entry| !entry.is_dir) {
        let mut file = File::open(&entry.path).map_err(|source| ContainerError::io(&entry.path, source))?;
        let mut checksum = crc32fast::Hasher::new();
        let mut chunk = vec![0; 64 * 1024];
        loop {
            let read = file.read(&mut chunk).map_err(|source| ContainerError::io(&entry.path, source))?;
            if read == 0 {
                break;
            }
            checksum.update(&chunk[..read]);
        }
        hash.write(entry.name.as_bytes());
        hash.write(&checksum.finalize().to_le_bytes());
    }
    Ok(hash.0)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        zip.write_all(header(Kind::Document).as_bytes()).expect("write");
        zip.start_file("../outside.txt", SimpleFileOptions::default()).expect("start");
        zip.write_all(b"x").expect("write");
        zip.finish().expect("finish");
        let error = unpack(&evil, &place.path().join("into")).expect_err("refused");
        assert!(matches!(error, ContainerError::Damaged { .. }), "{error}");
        assert!(!place.path().join("outside.txt").exists());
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

        let failed = pack_through(from.path(), &file, Kind::Document, None, |inner| Failing { inner, left: 150 });
        assert!(failed.is_err());
        assert_eq!(std::fs::read(&file).expect("read"), before, "the old file is whole");
        let names: Vec<_> = std::fs::read_dir(place.path()).expect("dir").flatten().collect();
        assert_eq!(names.len(), 1, "no half file is left beside it: {names:?}");
        peek(&file).expect("and it still opens");
    }
}
