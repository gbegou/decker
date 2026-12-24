//! `decker recover`: takes what is whole out of a damaged `.dkw` or `.dks` file.
//!
//! ```text
//! $ decker recover paper.dkw
//! What could be read was saved in paper (recovered).dkw. Lost: figures/tank.png.
//! ```

use std::path::PathBuf;

use decker_container::{recover, recovered_name, Area};

/// The arguments of `decker recover`.
#[derive(clap::Args)]
pub struct Arguments {
    /// Damaged `.dkw` or `.dks` file; it is not changed
    file: PathBuf,
    /// Output file [default: beside the damaged one, with ` (recovered)` after its name]
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// Runs the command.
pub fn run(arguments: &Arguments) -> Result<(), String> {
    let target = arguments.output.clone().unwrap_or_else(|| recovered_name(&arguments.file));
    let done = recover(&Area::standard(), &arguments.file, &target).map_err(|error| error.to_string())?;
    println!("{done}");
    Ok(())
}
