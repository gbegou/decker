//! Build script: lists the Typst packages of `packages/preview/<name>/<version>/…` so that
//! the engine can serve `@preview/<name>:<version>` from the program itself.
//!
//! It writes `packages.rs` in the build folder: a table of `(name, version, path, bytes)`
//! that `src/packages.rs` includes.

use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Writes the table of packages.
fn main() -> Result<(), Box<dyn Error>> {
    let root = Path::new(&std::env::var("CARGO_MANIFEST_DIR")?).join("packages/preview");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut table = String::from("&[\n");
    for name in folders(&root)? {
        for version in folders(&name)? {
            let mut files = Vec::new();
            walk(&version, &mut files)?;
            files.sort();
            for file in files {
                let inside = file.strip_prefix(&version)?.to_string_lossy().replace('\\', "/");
                let (name, version) = (file_name(&name), file_name(&version));
                let path = file.display().to_string();
                writeln!(table, "    ({name:?}, {version:?}, \"/{inside}\", include_bytes!({path:?})),")?;
            }
        }
    }
    table.push_str("]\n");
    std::fs::write(Path::new(&std::env::var("OUT_DIR")?).join("packages.rs"), table)?;
    Ok(())
}

/// The folders inside a folder, in alphabetical order.
fn folders(folder: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

/// The last part of a path, as text.
fn file_name(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Every file under a folder.
fn walk(folder: &Path, out: &mut Vec<PathBuf>) -> Result<(), Box<dyn Error>> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}
