//! `decker doctor`: checks an installation, one line for each thing decker needs.
//!
//! The checks are those of `decker_host::diagnosis`, which also go in the report of a problem.

use decker_container::{Area, Waiting};
use decker_host::diagnosis::{doctor, Check, Health};

/// Runs the command. Fails when something decker cannot do without is missing; what is only
/// useful (a dictionary, Python) is a problem.
pub fn run() -> Result<(), String> {
    let checks = doctor();
    for check in &checks {
        println!("{}", Check::told(check));
        // Only here: a report of a problem, which has the same lines in English, is sent to others.
        if check.what == "unsaved work" {
            for one in Waiting::all(&Area::standard()) {
                let named = one.document.unwrap_or(one.place);
                println!("       {}", named.display());
            }
        }
    }
    let missing = checks.iter().filter(|check| check.health == Health::Broken).count();
    if missing > 0 {
        return Err(format!("{missing} of these need fixing"));
    }
    Ok(())
}
