//! `decker doctor`: checks an installation, one line for each thing decker needs.

use decker_host::diagnosis::{doctor, Check, Health};

/// Runs the command. Fails when something decker cannot do without is missing; what is only
/// useful (a dictionary, Python) is a problem.
pub fn run() -> Result<(), String> {
    let checks = doctor();
    for check in &checks {
        println!("{}", Check::line(check));
    }
    let missing = checks.iter().filter(|check| check.health == Health::Broken).count();
    if missing > 0 {
        return Err(format!("{missing} of these need fixing"));
    }
    Ok(())
}
