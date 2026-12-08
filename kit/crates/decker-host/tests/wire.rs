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

/// Walks the types a message is made of and notes, for every name a TypeScript file is
/// written under, the Rust types that have it.
#[derive(Default)]
struct Names {
    /// The Rust types found under each TypeScript name.
    found: BTreeMap<String, Vec<&'static str>>,
    /// The types walked already. Types hold one another in circles (a note holds
    /// blocks, a block holds notes): without this the walk would never end.
    seen: std::collections::HashSet<std::any::TypeId>,
}

impl ts_rs::TypeVisitor for Names {
    fn visit<T: ts_rs::TS + 'static + ?Sized>(&mut self) {
        // `insert` says whether the type is new to the set.
        if !self.seen.insert(std::any::TypeId::of::<T>()) {
            return;
        }
        // Types without a file of their own (numbers, lists) cannot clash.
        if T::output_path().is_some() {
            let rust = std::any::type_name::<T::WithoutGenerics>();
            let known = self.found.entry(T::ident(&ts_rs::Config::new())).or_default();
            if !known.contains(&rust) {
                known.push(rust);
            }
        }
        T::visit_dependencies(self);
        T::visit_generics(self);
    }
}

#[test]
fn no_two_types_that_travel_have_the_same_name() {
    // TypeScript files are named after the type alone: two Rust types called `Page` in
    // two crates would be written to the same file, and one would silently win.
    use ts_rs::TypeVisitor;
    let mut names = Names::default();
    names.visit::<decker_host::Call>();
    names.visit::<decker_host::Reply>();
    names.visit::<decker_host::Push>();
    let clashes: Vec<_> = names.found.iter().filter(|(_, rust)| rust.len() > 1).collect();
    assert!(clashes.is_empty(), "rename one of each: {clashes:?}");
    assert!(names.found.len() > 50, "the walk went through the types");
}
