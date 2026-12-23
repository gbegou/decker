//! "Present" in decker Stage: decker Talk presents the presentation being edited.
//!
//! Talk runs on its own, so that neither can take the other down: Stage starts the same program
//! again as decker Talk ([`decker_mcp::link::program`]), with the session to present
//! (`decker talk --follow 3 --from 12`) and its standard input and output joined to Stage's host
//! (`decker_host::pipes`): Talk's windows then work on Stage's very session, so the unsaved changes
//! are presented and an edit made in Stage during the talk shows there.
//! When the talk ends Talk tells Stage the slide it stopped at (a `Presented` request, which
//! the window of the presentation shows) and goes.
//!
//! When Talk cannot be started, the command says why, and the window presents in its own simple
//! present mode instead.

use std::io::BufReader;
use std::process::Stdio;

use decker_host::pipes::{serve_child, Relay};
use decker_host::Host;
use decker_mcp::link::program;
use tauri::State;

/// Starts decker Talk on a session of this app, from a slide.
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn present_with_talk(
    host: State<'_, Host>,
    relay: State<'_, Relay>,
    session: u32,
    slide: Option<u64>,
) -> Result<(), String> {
    let mut command = program::app("talk", "decker Talk")?;
    command.arg("--follow").arg(session.to_string());
    if let Some(slide) = slide {
        command.arg("--from").arg(slide.to_string());
    }
    // The debug mode of this run is Talk's too (the one the person switched on, it finds itself).
    if decker_host::diagnosis::debug_is_on() {
        command.arg("--debug");
    }
    log::info!("starting decker Talk on s{session}");
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start decker Talk: {error}"))?;
    let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
        return Err("Could not start decker Talk: its pipes are missing.".to_string());
    };
    serve_child(host.inner().clone(), relay.inner(), BufReader::new(output), input);
    // The program is waited for when it ends, so that it leaves nothing behind.
    std::thread::spawn(move || log::info!("decker Talk ended: {:?}", child.wait()));
    Ok(())
}
