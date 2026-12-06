//! Recovery copies of written documents: while a document has changes
//! not saved, its text is kept every little while in `recovery/` of the
//! app's settings folder (never in the document's own file). Saving or
//! closing the document deletes the copy; a copy found later is what was
//! lost when decker stopped, and is offered back.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A recovery copy: the document it is of, and when it was written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recovery {
    /// Its name in `recovery/`.
    pub key: String,
    pub title: String,
    /// The document's file, and whether the user had chosen it (else a
    /// working folder of the temporary directory).
    pub file: String,
    pub placed: bool,
    /// Seconds since 1970.
    pub time: u64,
}

fn folder(config: &Path) -> PathBuf {
    config.join("recovery")
}

/// The name of a document's copy: a hash of its file's path (FNV-1a, the
/// same from one run to the next).
pub fn key(file: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in file.to_string_lossy().bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Keeps the text of a document.
pub fn write(config: &Path, file: &Path, placed: bool, title: &str, text: &str) -> std::io::Result<()> {
    let dir = folder(config);
    std::fs::create_dir_all(&dir)?;
    let key = key(file);
    let recovery = Recovery {
        key: key.clone(),
        title: title.to_string(),
        file: file.to_string_lossy().into_owned(),
        placed,
        time: now(),
    };
    // The text first: a description always has its text.
    std::fs::write(dir.join(format!("{key}.md")), text)?;
    let json = serde_json::to_string_pretty(&recovery).map_err(std::io::Error::other)?;
    std::fs::write(dir.join(format!("{key}.json")), json)
}

/// Deletes the copy of a document, if there is one.
pub fn remove(config: &Path, file: &Path) {
    forget(config, &key(file));
}

pub fn forget(config: &Path, key: &str) {
    let dir = folder(config);
    let _ = std::fs::remove_file(dir.join(format!("{key}.json")));
    let _ = std::fs::remove_file(dir.join(format!("{key}.md")));
}

/// The copy named `key` and its text.
pub fn read(config: &Path, key: &str) -> Option<(Recovery, String)> {
    let dir = folder(config);
    let recovery: Recovery =
        serde_json::from_str(&std::fs::read_to_string(dir.join(format!("{key}.json"))).ok()?).ok()?;
    let text = std::fs::read_to_string(dir.join(format!("{key}.md"))).ok()?;
    Some((recovery, text))
}

/// The copy of a document's file, if there is one.
pub fn find(config: &Path, file: &Path) -> Option<Recovery> {
    read(config, &key(file)).map(|(r, _)| r)
}

/// All the copies, the latest first.
pub fn list(config: &Path) -> Vec<Recovery> {
    let mut out: Vec<Recovery> = std::fs::read_dir(folder(config))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let key = name.strip_suffix(".json")?;
            read(config, key).map(|(r, _)| r)
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.time));
    out
}

/// When a file was last written, in seconds since 1970.
pub fn modified(file: &Path) -> u64 {
    std::fs::metadata(file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_are_kept_found_and_deleted() {
        let config = std::env::temp_dir().join(format!("decker-recovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&config);
        let file = Path::new("/docs/report/paper.md");
        assert_eq!(key(file), key(Path::new("/docs/report/paper.md")));
        assert_ne!(key(file), key(Path::new("/docs/other/paper.md")));
        write(&config, file, true, "Report", "# Text\n").unwrap();
        write(&config, Path::new("/tmp/x/Untitled/paper.md"), false, "Untitled", "draft").unwrap();
        let found = find(&config, file).unwrap();
        assert_eq!(
            (found.title.as_str(), found.placed, found.file.as_str()),
            ("Report", true, "/docs/report/paper.md")
        );
        assert_eq!(read(&config, &found.key).unwrap().1, "# Text\n");
        assert_eq!(list(&config).len(), 2);
        remove(&config, file);
        assert!(find(&config, file).is_none());
        assert_eq!(list(&config).len(), 1);
        let _ = std::fs::remove_dir_all(&config);
    }
}
