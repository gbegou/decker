//! The Typst packages decker comes with: CeTZ, cetz-plot and what they import.
//!
//! A source says `#import "@preview/cetz:0.5.2"`; the world serves the package from the
//! table below, which the build script made from `packages/preview/` (see `build.rs`).
//! Nothing is ever fetched: a package that is not in the table is refused with a message
//! that says so.

use typst::diag::{FileError, PackageError};
use typst::syntax::package::PackageSpec;

/// Every file of every bundled package: name, version, path inside the package, content.
static BUNDLED: &[(&str, &str, &str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/packages.rs"));

/// The bundled packages as `name:version`, each once, in alphabetical order.
pub fn bundled() -> Vec<String> {
    let mut found: Vec<String> = BUNDLED.iter().map(|(name, version, _, _)| format!("{name}:{version}")).collect();
    found.sort();
    found.dedup();
    found
}

/// A file of a package: its content, or why it cannot be given.
pub(crate) fn read(spec: &PackageSpec, path: &str) -> Result<&'static [u8], FileError> {
    if spec.namespace != "preview" {
        return Err(not_bundled(spec));
    }
    let version = spec.version.to_string();
    let mut known = false;
    for (name, number, inside, bytes) in BUNDLED {
        if *name == spec.name.as_str() && *number == version {
            known = true;
            if *inside == path {
                return Ok(bytes);
            }
        }
    }
    if known {
        Err(FileError::NotFound(path.into()))
    } else {
        Err(not_bundled(spec))
    }
}

/// The refusal for a package that is not bundled.
fn not_bundled(spec: &PackageSpec) -> FileError {
    let message = format!(
        "the package {spec} is not included in decker, and decker never downloads packages; included: {}",
        bundled().join(", ")
    );
    FileError::Package(PackageError::Other(Some(message.into())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_packages_of_figures_are_bundled() {
        assert_eq!(bundled(), ["cetz-plot:0.1.4", "cetz:0.5.2", "oxifmt:1.0.0"]);
    }
}
