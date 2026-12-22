//! "Present" in decker Stage: decker Talk presents the presentation being edited.
//!
//! Talk is a program of its own, installed beside Stage (the same folder on Windows and
//! Linux, `decker Talk.app` beside `decker Stage.app` on a Mac). Stage starts it with the
//! session to present (`--follow 3 --from 12`) and its standard input and output joined to
//! Stage's host (`decker_host::pipes`): Talk's windows then work on Stage's very session, so
//! the unsaved changes are presented and an edit made in Stage during the talk shows there.
//! When the talk ends Talk tells Stage the slide it stopped at (a `Presented` request, which
//! the window of the presentation shows) and goes.
//!
//! When Talk cannot be found, the command says where it looked, and the window presents in
//! its own simple present mode instead.

use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use decker_host::pipes::{serve_child, Relay};
use decker_host::Host;
use tauri::State;

/// The name of Talk's program in its folder.
fn talk_program() -> String {
    format!("decker-talk{}", std::env::consts::EXE_SUFFIX)
}

/// Where Talk may be, given where Stage's program is: beside it, or in the bundle of
/// `decker Talk.app` beside `decker Stage.app`.
fn places(stage: &Path) -> Vec<PathBuf> {
    let mut places = Vec::new();
    if let Some(folder) = stage.parent() {
        places.push(folder.join(talk_program()));
        // decker Stage.app/Contents/MacOS/decker-stage → decker Talk.app/Contents/MacOS/decker-talk
        if let Some(apps) = folder.parent().and_then(Path::parent).and_then(Path::parent) {
            places.push(apps.join("decker Talk.app").join("Contents").join("MacOS").join(talk_program()));
        }
    }
    places
}

/// Starts decker Talk on a session of this app, from a slide. Fails, with where it looked,
/// when Talk is not installed beside Stage.
// Tauri hands the state over by value: that is how its commands are written.
#[allow(clippy::needless_pass_by_value)]
#[tauri::command]
pub fn present_with_talk(
    host: State<'_, Host>,
    relay: State<'_, Relay>,
    session: u32,
    slide: Option<u64>,
) -> Result<(), String> {
    let stage = std::env::current_exe().map_err(|error| error.to_string())?;
    let looked = places(&stage);
    let Some(talk) = looked.iter().find(|place| place.is_file()) else {
        let places: Vec<String> = looked.iter().map(|place| place.display().to_string()).collect();
        return Err(format!("decker Talk was not found beside decker Stage (looked for {}).", places.join(", ")));
    };
    let mut command = Command::new(talk);
    command.arg("--follow").arg(session.to_string());
    if let Some(slide) = slide {
        command.arg("--from").arg(slide.to_string());
    }
    // The debug mode of this run is Talk's too (the one the person switched on, it finds itself).
    if decker_host::diagnosis::debug_is_on() {
        command.arg("--debug");
    }
    log::info!("starting {} on s{session}", talk.display());
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("decker Talk could not be started: {error}"))?;
    let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
        return Err("decker Talk could not be started: its pipes are missing.".to_string());
    };
    serve_child(host.inner().clone(), relay.inner(), BufReader::new(output), input);
    // The program is waited for when it ends, so that it leaves nothing behind.
    std::thread::spawn(move || log::info!("decker Talk ended: {:?}", child.wait()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talk_is_looked_for_beside_stage_and_in_the_mac_bundle() {
        let found = places(Path::new("/Applications/decker Stage.app/Contents/MacOS/decker-stage"));
        assert_eq!(
            found[0],
            PathBuf::from(format!("/Applications/decker Stage.app/Contents/MacOS/{}", talk_program()))
        );
        assert_eq!(found[1], PathBuf::from(format!("/Applications/decker Talk.app/Contents/MacOS/{}", talk_program())));
    }
}
