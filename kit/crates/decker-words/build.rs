//! Puts the files of translations of the windows (`apps/ui/src/words/languages/*.po`) in the program. A
//! language is added by its file alone, so they are found in their folder.

use std::fmt::Write;
use std::path::{Path, PathBuf};

/// Writes `languages.rs`, the list of the languages with their files.
fn main() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/ui/src/words/languages");
    println!("cargo::rerun-if-changed={}", folder.display());
    let entries = std::fs::read_dir(&folder).expect("the folder of the translations");
    let mut files: Vec<PathBuf> = entries.map(|entry| entry.expect("a file").path()).collect();
    files.retain(|file| file.extension().is_some_and(|ending| ending == "po"));
    files.sort();
    let mut list = String::from("&[\n");
    for file in files {
        println!("cargo::rerun-if-changed={}", file.display());
        let language = file.file_stem().expect("a name").to_string_lossy().into_owned();
        writeln!(list, "    ({language:?}, include_str!({:?})),", file.display().to_string()).expect("written");
    }
    list.push(']');
    let out = std::env::var("OUT_DIR").expect("set by Cargo");
    std::fs::write(Path::new(&out).join("languages.rs"), list).expect("written");
}
