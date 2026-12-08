//! The TypeScript types that are committed are those of the Rust types as they are.

use std::collections::BTreeMap;
use std::path::Path;

/// The files of a folder: their names and their text.
fn files(folder: &Path) -> BTreeMap<String, String> {
    let entries = std::fs::read_dir(folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
    entries
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Line ends are compared as `\n` whatever the system that checked the files out.
            (name, std::fs::read_to_string(entry.path()).unwrap_or_default().replace("\r\n", "\n"))
        })
        .collect()
}

#[test]
fn the_typescript_types_are_up_to_date() {
    let fresh = tempfile::tempdir().expect("a folder to write in");
    decker_host::wire::write(fresh.path()).expect("the types are written");
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/ui/src/wire");
    let (fresh, committed) = (files(fresh.path()), files(&committed));
    let names = |files: &BTreeMap<String, String>| files.keys().cloned().collect::<Vec<_>>();
    let how = "run `cargo run -p decker-host --example wire` and commit the result";
    assert_eq!(names(&fresh), names(&committed), "types were added or removed: {how}");
    for (name, text) in &fresh {
        assert!(committed[name] == *text, "{name} is out of date: {how}");
    }
}
