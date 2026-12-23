//! The program of decker Library. Everything is in the library beside it (`lib.rs`);
//! this file only starts it.

// On Windows, a release build opens no console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Where the program starts.
fn main() {
    decker_library_lib::run();
}
