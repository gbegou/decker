//! Gives the program the commit it was built from, for the diagnostics: `DECKER_COMMIT`.
//!
//! Without git, or outside a checkout (a source archive), it is empty and the diagnostics
//! say "unknown commit".

use std::process::Command;

/// What `git` answers, without the end of line; empty when it cannot be asked.
fn git(arguments: &[&str]) -> String {
    let answer = Command::new("git").args(arguments).output();
    let text = answer.ok().filter(|answer| answer.status.success()).map(|answer| answer.stdout).unwrap_or_default();
    String::from_utf8_lossy(&text).trim().to_string()
}

/// Asks for the commit, and to be run again when it changes.
fn main() {
    println!("cargo:rustc-env=DECKER_COMMIT={}", git(&["rev-parse", "--short=9", "HEAD"]));
    // `HEAD` changes when another branch is taken, its log with every commit.
    for name in ["HEAD", "logs/HEAD"] {
        let path = git(&["rev-parse", "--path-format=absolute", "--git-path", name]);
        if std::path::Path::new(&path).exists() {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}
