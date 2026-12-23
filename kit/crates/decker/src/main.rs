//! The program `decker`: everything is in the library beside it (`lib.rs`).

// On Windows, a release build opens no console window behind an app. A command typed in a terminal
// goes through the small `decker.exe` (the crate `decker-terminal`), which has the console.
#![cfg_attr(all(feature = "apps", not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

/// Where the program starts.
fn main() -> ExitCode {
    if decker::start() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
