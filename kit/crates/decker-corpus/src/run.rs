//! Running a check over every case of a folder.

use std::path::{Path, PathBuf};

use crate::case::{Case, CaseError};

/// The extension of a case file.
const EXTENSION: &str = "case";

/// The folder of the corpus: `tests/corpus` at the root of the workspace.
///
/// `CARGO_MANIFEST_DIR` is the folder of this crate, known when the crate is compiled; the
/// corpus is two levels above it.
pub fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus")
}

/// Reads the cases of a folder of the corpus, such as `"formulas/latex-to-typst"`, in the
/// order of their names. Files that are not cases (a `README.md`) are passed over.
///
/// # Errors
///
/// [`CaseError::Unreadable`] when the folder cannot be listed, and the errors of
/// [`Case::read`] for the first case that is wrong.
pub fn read_folder(folder: &str) -> Result<Vec<Case>, CaseError> {
    let dir = corpus_root().join(folder);
    let unreadable =
        |error: std::io::Error| CaseError::Unreadable { path: dir.display().to_string(), reason: error.to_string() };
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(unreadable)? {
        let path = entry.map_err(unreadable)?.path();
        if path.extension().is_some_and(|extension| extension == EXTENSION) {
            paths.push(path);
        }
    }
    paths.sort();
    // `collect` into a `Result` stops at the first error and returns it.
    paths.iter().map(|path| Case::read(path)).collect()
}

/// What running a folder gave: how many cases passed, and which are still marked pending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The number of cases that passed.
    pub passed: usize,
    /// The names of the cases marked `pending` (and failing, as their mark says).
    pub pending: Vec<String>,
}

/// Runs `check` on every case of a folder and panics, listing every failing case, if any
/// fails. This is what a test calls:
///
/// ```no_run
/// # fn convert(latex: &str) -> String { latex.to_string() }
/// #[test]
/// fn formulas_are_converted() {
///     decker_corpus::check_folder("formulas/latex-to-typst", |case| {
///         let typst = convert(case.part("latex")?);
///         if typst == case.part("typst")? { Ok(()) } else { Err(format!("got {typst}").into()) }
///     });
/// }
/// ```
///
/// `check` returns `Ok(())` when the case passes and an error saying what is wrong
/// otherwise. `Box<dyn Error>` is "any error type": it lets the check use `?` on a
/// [`CaseError`] and build its own message from a `String` with `.into()`.
///
/// A case marked `pending` is expected to fail: it is counted in [`Outcome::pending`], and
/// reported as a failure when it passes, so that its mark is removed.
///
/// # Panics
///
/// When the folder cannot be read, when it holds no case, or when a case fails. A panic is
/// how a Rust test fails.
pub fn check_folder(folder: &str, check: impl Fn(&Case) -> Result<(), Box<dyn std::error::Error>>) -> Outcome {
    let cases = match read_folder(folder) {
        Ok(cases) => cases,
        Err(error) => panic!("corpus folder `{folder}`: {error}"),
    };
    assert!(!cases.is_empty(), "corpus folder `{folder}` holds no case");
    let mut outcome = Outcome { passed: 0, pending: Vec::new() };
    let mut failures = Vec::new();
    for case in &cases {
        match (check(case), case.pending()) {
            (Ok(()), None) => outcome.passed += 1,
            (Err(_), Some(_)) => outcome.pending.push(case.name.clone()),
            (Err(error), None) => {
                failures.push(format!("{}: {}\n    {error}", case.name, first_line(&case.description)))
            }
            (Ok(()), Some(_)) => failures.push(format!("{}: passes now, remove its `pending` part", case.name)),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases of `{folder}` fail:\n\n{}\n",
        failures.len(),
        cases.len(),
        failures.join("\n\n")
    );
    outcome
}

/// The first line of a text.
fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}
