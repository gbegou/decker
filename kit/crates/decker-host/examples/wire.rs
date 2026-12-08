//! Writes the TypeScript types of the messages between a window and the sessions.
//!
//! ```text
//! cargo run -p decker-host --example wire
//! ```

use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `CARGO_MANIFEST_DIR` is the folder of this crate, known when it is compiled.
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/ui/src/wire");
    // Start from nothing, so that the file of a type that no longer exists goes away.
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    decker_host::wire::write(&folder)?;
    println!("{}", folder.display());
    Ok(())
}
