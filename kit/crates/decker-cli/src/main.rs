//! The `decker` command line: typesets, converts and checks documents and presentations
//! without opening an app.
//!
//! *Only the version is printed so far: the commands come with the stages of the rebuild
//! (the first one, typesetting a document, in stage 3).*

/// Where the program starts.
fn main() {
    // `env!` reads a value when the program is compiled; Cargo sets this one to the
    // version written in Cargo.toml.
    println!("decker {}", env!("CARGO_PKG_VERSION"));
}
