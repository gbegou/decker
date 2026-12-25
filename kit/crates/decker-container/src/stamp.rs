//! Whether a folder changed since it was last looked at: a number made from what goes in the
//! archive (see `listing.rs`), which is another as soon as something is.

use crate::error::ContainerError;
use crate::listing::{listing, Entry};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::UNIX_EPOCH;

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

/// The number of some bytes: another as soon as they are.
pub(crate) fn bytes_stamp(bytes: &[u8]) -> u64 {
    let mut hash = Fnv::new();
    hash.write(bytes);
    hash.0
}

/// A number that changes when the names, sizes or dates of the files of a folder do: quick
/// to compute, and it says "nothing changed" for sure when it is the same as before.
pub(crate) fn quick_stamp(folder: &Path) -> Result<u64, ContainerError> {
    let mut hash = Fnv::new();
    for entry in listing(folder)?.iter().filter(|entry| counts(entry)) {
        let data = std::fs::metadata(&entry.path).map_err(|source| ContainerError::io(&entry.path, source))?;
        let when =
            data.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        hash.write(entry.name.as_bytes());
        hash.write(&data.len().to_le_bytes());
        hash.write(&when.to_le_bytes());
    }
    Ok(hash.0)
}

/// Whether an entry counts as the person's. The pages of the last build do not (`places.rs` of
/// `decker-session`): they are written after a save, and would leave each document unsaved.
fn counts(entry: &Entry) -> bool {
    !entry.is_dir && entry.name != "chapters/.places"
}

/// A number that changes when the names or the content of the files of a folder do: the
/// checksum of every file is read, so it is slower than [`quick_stamp`], and it says
/// "nothing changed" even when a program only wrote the same bytes again.
pub(crate) fn content_stamp(folder: &Path) -> Result<u64, ContainerError> {
    let mut hash = Fnv::new();
    for entry in listing(folder)?.iter().filter(|entry| counts(entry)) {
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
