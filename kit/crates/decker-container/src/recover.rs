//! Taking what is whole out of a damaged file.
//!
//! A `.dkw` or `.dks` file is an archive of many members: the text, each picture, the versions. A
//! download that stopped, a memory stick pulled out or a bad disk hurts one of them, or cuts the end off,
//! and the others are whole. Opening such a file is refused, because work saved over it would make the
//! loss final; [`recover`] writes another file beside it, with everything that can still be read, and says
//! what is missing.
//!
//! An archive lists its members at its end, and says the name and the size of each again just before it.
//! While the list is there it is followed; in a file cut short, the members are found one after the other
//! from the start.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

use zip::ZipArchive;

use crate::area::Area;
use crate::error::ContainerError;
use crate::kind::{read_header, Kind, HEADER_ENTRY};
use crate::zipped::{most_unpacked, pack, DEEPEST, MOST_NAMES};

/// The four bytes before each member of an archive.
const SIGNATURE: [u8; 4] = *b"PK\x03\x04";

/// The files that hold text: half of one is still worth keeping, which half of a picture is not.
const TEXTS: [&str; 6] = ["md", "toml", "bib", "csv", "txt", "typ"];

/// What was taken out of a damaged file. Printed, it says what the person has to know.
///
/// ```
/// use decker_container::Recovered;
///
/// let done = Recovered {
///     file: "Paper (recovered).dkw".into(),
///     lost: vec!["figures/tank.png".into(), ".git/objects/ab/cd".into()],
///     hurt: vec![],
///     cut: false,
/// };
/// assert_eq!(
///     done.to_string(),
///     "What could be read was saved in Paper (recovered).dkw. Lost: figures/tank.png, a part of the versions."
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovered {
    /// The new file.
    pub file: PathBuf,
    /// The members that could not be read at all, by name.
    pub lost: Vec<String>,
    /// The texts of which a part was kept: they may stop early, or have a few wrong characters.
    pub hurt: Vec<String>,
    /// Whether the archive was cut: nobody knows then what came after the cut.
    pub cut: bool,
}

impl Recovered {
    /// What the person has to know, in sentences.
    fn sentences(&self) -> String {
        let mut out = format!("What could be read was saved in {}.", self.file.display());
        let mut lost: Vec<&str> = self.lost.iter().map(String::as_str).filter(|name| !is_history(name)).collect();
        if self.lost.iter().any(|name| is_history(name)) {
            lost.push("a part of the versions");
        }
        if !lost.is_empty() {
            out.push_str(&format!(" Lost: {}.", lost.join(", ")));
        }
        if !self.hurt.is_empty() {
            out.push_str(&format!(" Damaged, to read again with care: {}.", self.hurt.join(", ")));
        }
        if self.cut {
            out.push_str(" The end of the file is missing: other files, such as pictures, may be missing too.");
        }
        out
    }
}

impl std::fmt::Display for Recovered {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.sentences())
    }
}

/// Whether a member belongs to the history of versions.
fn is_history(name: &str) -> bool {
    name.starts_with(".git/")
}

/// Whether a file starts as a decker file does, whatever happened to the rest of it. An empty file counts:
/// it is what a copy that failed leaves under the name of the document.
pub(crate) fn starts_as_ours(file: &Path) -> bool {
    let mut start = Vec::new();
    let read = File::open(file).and_then(|file| file.take(64).read_to_end(&mut start));
    let Some(name) = start.get(30..30 + HEADER_ENTRY.len()) else {
        // Too short to say: its own name says what it was.
        let common = start.len().min(SIGNATURE.len());
        return read.is_ok() && start[..common] == SIGNATURE[..common] && Kind::of_path(file).is_some();
    };
    start.starts_with(&SIGNATURE) && name == HEADER_ENTRY.as_bytes()
}

/// The name for what is recovered from a file: `Paper (recovered).dkw`, beside it.
pub fn recovered_name(file: &Path) -> PathBuf {
    let name =
        |path: Option<&std::ffi::OsStr>| path.map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    file.with_file_name(format!("{} (recovered).{}", name(file.file_stem()), name(file.extension())))
}

/// Writes what can still be read of the damaged `file` as the new file `target`. `file` is not changed.
///
/// # Errors
///
/// [`ContainerError::Taken`] when `target` is there; [`ContainerError::Damaged`] when nothing can be read;
/// [`ContainerError::NotDecker`] when the file never was a decker file; [`ContainerError::Io`].
pub fn recover(area: &Area, file: &Path, target: &Path) -> Result<Recovered, ContainerError> {
    if target.exists() {
        return Err(ContainerError::Taken { path: target.display().to_string() });
    }
    if !starts_as_ours(file) && crate::peek(file).is_err() {
        return Err(ContainerError::NotDecker { path: file.display().to_string() });
    }
    let size = std::fs::metadata(file).map_err(|source| ContainerError::io(file, source))?.len();
    let root = area.scratch("scratch");
    let tree = root.join("recovered");
    let mut taking = Taking {
        folder: &tree,
        left: most_unpacked(size),
        names: MOST_NAMES,
        kind: None,
        lost: Vec::new(),
        hurt: Vec::new(),
        kept: 0,
    };
    let done = std::fs::create_dir_all(&tree)
        .map_err(|source| ContainerError::io(&tree, source))
        .and_then(|()| taking.all(file))
        .and_then(|cut| {
            if taking.kept == 0 {
                let why = String::from("nothing in it can be read");
                return Err(ContainerError::Damaged { path: file.display().to_string(), why });
            }
            let kind = taking.kind(file);
            taking.main_text(kind)?;
            pack(&tree, target, kind)?;
            log::info!("recovered {}: {} members, {} lost", file.display(), taking.kept, taking.lost.len());
            Ok(Recovered { file: target.to_path_buf(), lost: taking.lost, hurt: taking.hurt, cut })
        });
    let _ = std::fs::remove_dir_all(&root);
    done
}

/// The members being taken out of a file.
struct Taking<'a> {
    /// Where they go.
    folder: &'a Path,
    /// How many bytes may still be written: a damaged file may be a trap as well as any other.
    left: u64,
    /// How many files and folders may still be made.
    names: usize,
    /// What the file says it holds.
    kind: Option<Kind>,
    /// The members lost, by name.
    lost: Vec<String>,
    /// The texts kept in part.
    hurt: Vec<String>,
    /// How many members were taken.
    kept: usize,
}

impl Taking<'_> {
    /// Takes every member of the file; gives whether its end is missing.
    fn all(&mut self, file: &Path) -> Result<bool, ContainerError> {
        let open = || File::open(file).map(BufReader::new).map_err(|source| ContainerError::io(file, source));
        let Ok(mut archive) = ZipArchive::new(open()?) else {
            self.one_after_the_other(&mut open()?).map_err(|source| ContainerError::io(file, source))?;
            return Ok(true);
        };
        for rank in 0..archive.len() {
            let name = archive.name_for_index(rank).unwrap_or_default().to_string();
            match archive.by_index(rank) {
                Ok(mut member) if !name.ends_with('/') => {
                    let size = member.size();
                    self.member(&name, &mut member, Some(size), None)?;
                }
                Ok(_) => {}
                Err(_) => self.lost.push(name),
            }
        }
        if self.kept == 0 {
            // The list itself is wrong, and sends elsewhere: the members are there without it.
            self.lost.clear();
            self.one_after_the_other(&mut open()?).map_err(|source| ContainerError::io(file, source))?;
        }
        Ok(false)
    }

    /// Takes the members of an archive without its list, from the start.
    fn one_after_the_other(&mut self, file: &mut (impl Read + Seek)) -> std::io::Result<()> {
        let mut at = 0;
        while let Some(start) = next_member(file, at)? {
            file.seek(SeekFrom::Start(start))?;
            let Some(found) = Found::read(file)? else {
                at = start + 1;
                continue;
            };
            let data = file.stream_position()?;
            at = data + found.packed.unwrap_or(0);
            if found.name.ends_with('/') {
                continue;
            }
            let packed = file.by_ref().take(found.packed.unwrap_or(u64::MAX));
            let taken = match (found.method, found.packed) {
                (0, Some(size)) => self.member(&found.name, &mut { packed }, Some(size), found.checksum),
                (8, _) => {
                    let mut plain = flate2::read::DeflateDecoder::new(packed);
                    self.member(&found.name, &mut plain, found.size, found.checksum)
                }
                _ => {
                    self.lost.push(found.name);
                    Ok(())
                }
            };
            taken.map_err(|error| std::io::Error::other(error.to_string()))?;
        }
        Ok(())
    }

    /// Takes one member, of `size` bytes when that is known, whose bytes come from `content` and are to have a checksum (when
    /// `content` does not verify it by itself).
    fn member(
        &mut self,
        name: &str,
        content: &mut dyn Read,
        size: Option<u64>,
        checksum: Option<u32>,
    ) -> Result<(), ContainerError> {
        if name == HEADER_ENTRY {
            let mut text = String::new();
            let _ = content.take(256).read_to_string(&mut text);
            self.kind = read_header(&text).map(|(_, kind)| kind);
            return Ok(());
        }
        let Some(target) = self.inside(name) else {
            self.lost.push(name.to_string());
            return Ok(());
        };
        self.names = self.names.checked_sub(name.split('/').count()).ok_or_else(|| ContainerError::Damaged {
            path: name.to_string(),
            why: String::from("it holds far too many files"),
        })?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|source| ContainerError::io(parent, source))?;
        }
        let refused = |source| ContainerError::io(&target, source);
        let mut out = File::create(&target).map_err(refused)?;
        let (mut hasher, mut wrote, mut whole) = (crc32fast::Hasher::new(), 0_u64, true);
        let mut buffer = vec![0; 64 * 1024];
        loop {
            // An error here is the damage: what came before it is kept or not, below.
            let Ok(count) = content.read(&mut buffer) else {
                whole = false;
                break;
            };
            if count == 0 {
                break;
            }
            wrote += count as u64;
            self.left = self.left.checked_sub(count as u64).ok_or_else(|| ContainerError::Damaged {
                path: name.to_string(),
                why: String::from("it unpacks into far too much"),
            })?;
            hasher.update(&buffer[..count]);
            out.write_all(&buffer[..count]).map_err(refused)?;
        }
        drop(out);
        if whole
            && size.is_none_or(|size| wrote == size)
            && checksum.is_none_or(|checksum| checksum == hasher.finalize())
        {
            self.kept += 1;
            return Ok(());
        }
        self.damaged(name, &target, size.is_none_or(|size| wrote < size))
    }

    /// Keeps what there is of a damaged text; leaves out anything else.
    fn damaged(&mut self, name: &str, target: &Path, is_short: bool) -> Result<(), ContainerError> {
        let ending = name.rsplit_once('.').map(|(_, ending)| ending.to_lowercase()).unwrap_or_default();
        let refused = |source| ContainerError::io(target, source);
        let text = std::fs::read(target).map_err(refused)?;
        if text.is_empty() || is_history(name) || !TEXTS.contains(&ending.as_str()) {
            std::fs::remove_file(target).map_err(refused)?;
            self.lost.push(name.to_string());
            return Ok(());
        }
        let mut text = String::from_utf8_lossy(&text).into_owned();
        if is_short && ending == "toml" {
            // A table cut in its middle cannot be read: the text stops before it.
            text.truncate(text.rfind("\n[").map_or(0, |at| at + 1));
        }
        std::fs::write(target, text).map_err(refused)?;
        self.hurt.push(name.to_string());
        self.kept += 1;
        Ok(())
    }

    /// Where a member goes, when its name stays inside the folder.
    fn inside(&self, name: &str) -> Option<PathBuf> {
        let path = Path::new(name);
        let plain = path.components().all(|part| matches!(part, Component::Normal(_)));
        let fits = path.components().count() <= DEEPEST && !name.contains(['\\', '\0']) && !name.is_empty();
        (plain && fits).then(|| self.folder.join(path))
    }

    /// What the file holds: what it says, or what is in it, or what its name says.
    fn kind(&self, file: &Path) -> Kind {
        self.kind
            .or_else(|| self.folder.join(Kind::Document.main()).exists().then_some(Kind::Document))
            .or_else(|| self.folder.join(Kind::Presentation.main()).exists().then_some(Kind::Presentation))
            .or_else(|| Kind::of_path(file))
            .unwrap_or(Kind::Document)
    }

    /// Makes sure that the text is there, be it empty: without it nothing opens, and the pictures and the
    /// versions could not be reached.
    fn main_text(&mut self, kind: Kind) -> Result<(), ContainerError> {
        let main = self.folder.join(kind.main());
        if main.exists() {
            return Ok(());
        }
        if !self.lost.iter().any(|name| name == kind.main()) {
            self.lost.push(kind.main().to_string());
        }
        std::fs::write(&main, "").map_err(|source| ContainerError::io(&main, source))
    }
}

/// Where the next member starts, from `from` on.
fn next_member(file: &mut (impl Read + Seek), from: u64) -> std::io::Result<Option<u64>> {
    file.seek(SeekFrom::Start(from))?;
    let (mut held, mut start) = (Vec::new(), from);
    let mut chunk = vec![0; 64 * 1024];
    loop {
        let count = file.read(&mut chunk)?;
        if count == 0 {
            return Ok(None);
        }
        held.extend_from_slice(&chunk[..count]);
        if let Some(at) = held.windows(SIGNATURE.len()).position(|four| four == SIGNATURE) {
            return Ok(Some(start + at as u64));
        }
        // A signature may be cut between two chunks.
        let done = held.len().saturating_sub(SIGNATURE.len() - 1);
        held.drain(..done);
        start += done as u64;
    }
}

/// What is said of a member just before it.
struct Found {
    /// Its name.
    name: String,
    /// How it is compressed: 0, as it is; 8, deflated.
    method: u16,
    /// Its size, when it is said here.
    size: Option<u64>,
    /// Its size in the archive, when it is said here.
    packed: Option<u64>,
    /// Its checksum, when it is said here.
    checksum: Option<u32>,
}

impl Found {
    /// Reads the words before a member; `None` when the file ends in them, or they make no sense.
    fn read(file: &mut impl Read) -> std::io::Result<Option<Found>> {
        let Some(fixed) = exactly(file, 30)? else { return Ok(None) };
        let two = |at: usize| u16::from_le_bytes([fixed[at], fixed[at + 1]]);
        let four = |at: usize| u32::from_le_bytes([fixed[at], fixed[at + 1], fixed[at + 2], fixed[at + 3]]);
        let Some(name) = exactly(file, usize::from(two(26)))? else { return Ok(None) };
        let Some(extra) = exactly(file, usize::from(two(28)))? else { return Ok(None) };
        let (mut size, mut packed) = (u64::from(four(22)), u64::from(four(18)));
        if let Some(large) = large_sizes(&extra).filter(|_| four(18) == u32::MAX || four(22) == u32::MAX) {
            (size, packed) = large;
        }
        // The programs that write without going back say the sizes after the member. A member as it is has
        // then no end that can be told; a deflated one ends by itself, and its size is not verified.
        let later = two(6) & 0b1000 != 0;
        let name = String::from_utf8_lossy(&name).into_owned();
        Ok(Some(Found {
            name,
            method: two(8),
            size: (!later).then_some(size),
            packed: (!later).then_some(packed),
            checksum: (!later).then_some(four(14)),
        }))
    }
}

/// The size and the packed size of a member of more than four gigabytes, among what is added to its name.
fn large_sizes(extra: &[u8]) -> Option<(u64, u64)> {
    let mut rest = extra;
    while let [a, b, c, d, after @ ..] = rest {
        let length = usize::from(u16::from_le_bytes([*c, *d]));
        let (field, others) = after.split_at_checked(length)?;
        if u16::from_le_bytes([*a, *b]) == 1 {
            let number = |at: usize| Some(u64::from_le_bytes(field.get(at..at + 8)?.try_into().ok()?));
            return Some((number(0)?, number(8)?));
        }
        rest = others;
    }
    None
}

/// The next `count` bytes; `None` when the file ends before.
fn exactly(file: &mut impl Read, count: usize) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::with_capacity(count);
    file.by_ref().take(count as u64).read_to_end(&mut bytes)?;
    Ok((bytes.len() == count).then_some(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_file_does_not_fill_the_disk() {
        let home = tempfile::tempdir().expect("a folder");
        let file = home.path().join("trap.dkw");
        let mut archive = zip::ZipWriter::new(File::create(&file).expect("made"));
        let deflated = zip::write::SimpleFileOptions::default();
        archive.start_file(HEADER_ENTRY, deflated).expect("started");
        archive.write_all(b"decker").expect("written");
        archive.start_file("document.md", deflated).expect("started");
        let much = usize::try_from(most_unpacked(0)).expect("a size") + 1;
        archive.write_all(&vec![0; much]).expect("written");
        archive.finish().expect("closed");
        let target = home.path().join("back.dkw");
        let refused = recover(&Area::at(&home.path().join("area")), &file, &target).expect_err("refused");
        assert!(refused.to_string().contains("far too much"), "{refused}");
        assert!(!target.exists());

        let mut archive = zip::ZipWriter::new(File::create(&file).expect("made"));
        archive.start_file(HEADER_ENTRY, deflated).expect("started");
        archive.write_all(b"decker").expect("written");
        for rank in 0..MOST_NAMES / 8 {
            archive.start_file(format!("a/b/c/d/e/f/g/h/{rank}"), deflated).expect("started");
        }
        archive.finish().expect("closed");
        let refused = recover(&Area::at(&home.path().join("area")), &file, &target).expect_err("refused");
        assert!(refused.to_string().contains("too many files"), "{refused}");
    }
}
