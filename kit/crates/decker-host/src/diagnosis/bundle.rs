//! The file of the diagnostics: one zip with all that helps to find the cause of a problem.
//!
//! "Save a diagnostics file…" and the end of "Record a problem" both write it: the text of the
//! diagnostics, the logs, the last reports of failures, the log of the recording if one was
//! made, and pictures of decker's windows when the person agreed to them. The pictures show the
//! document, so they are never put in without being asked for.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use super::facts::{platform, quiet, Frame};
use super::{crash, journal, mode};

/// What is kept of a recording between its start and the next one.
#[derive(Debug, Clone, Default)]
struct Recording {
    /// Whether it goes on.
    on: bool,
    /// Whether one was made, which the next file of diagnostics holds.
    made: bool,
    /// Whether the debug mode was on before it.
    debug_before: bool,
}

/// The recording of this program.
static RECORDING: Mutex<Recording> = Mutex::new(Recording { on: false, made: false, debug_before: false });

/// The state of the recording, locked for the caller.
fn recording() -> std::sync::MutexGuard<'static, Recording> {
    RECORDING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The folder the pictures of a recording wait in.
fn pictures_folder() -> Option<PathBuf> {
    journal::folder().map(|folder| folder.join("recording"))
}

/// Whether a problem is being recorded.
pub(crate) fn is_recording() -> bool {
    recording().on
}

/// The pictures the last recording took.
pub(crate) fn pictures() -> Vec<PathBuf> {
    let Some(entries) = pictures_folder().and_then(|folder| std::fs::read_dir(folder).ok()) else { return Vec::new() };
    let mut found: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    found.sort();
    found
}

/// Starts a recording: debug mode is on until it ends, and all that is logged also goes to a
/// file of its own.
pub(crate) fn start() {
    let mut recording = recording();
    if recording.on {
        return;
    }
    *recording = Recording { on: true, made: false, debug_before: mode::is_on() };
    drop(recording);
    if let Some(folder) = pictures_folder() {
        // What an earlier recording showed is not kept past the next one.
        let _ = std::fs::remove_dir_all(folder);
    }
    mode::apply(true);
    journal::record(true);
    log::info!("recording a problem: started");
}

/// Ends the recording: takes a picture of each window, and puts the debug mode back as it was.
pub(crate) fn stop() {
    if !recording().on {
        return;
    }
    let taken = take_pictures();
    log::info!("recording a problem: ended, {taken} pictures");
    journal::record(false);
    let mut recording = recording();
    recording.on = false;
    recording.made = true;
    mode::apply(recording.debug_before);
}

/// Takes a picture of each of decker's windows with a program of the system. Gives how many
/// were taken: none when the system has no such program.
fn take_pictures() -> usize {
    let (Some(platform), Some(folder)) = (platform(), pictures_folder()) else { return 0 };
    if std::fs::create_dir_all(&folder).is_err() {
        return 0;
    }
    let frames = (platform.windows)();
    let taken = |frame: &&Frame| {
        let safe: String =
            frame.window.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '-' }).collect();
        picture(frame, &folder.join(format!("{safe}.png")))
    };
    frames.iter().filter(taken).count()
}

/// Takes a picture of a part of the screen. Says whether the file was made.
fn picture(frame: &Frame, file: &Path) -> bool {
    let Frame { x, y, width, height, .. } = frame;
    let path = file.display().to_string();
    let mut command = if cfg!(windows) {
        let script = format!(
            "Add-Type -AssemblyName System.Drawing; \
             $b = New-Object System.Drawing.Bitmap {width}, {height}; \
             $g = [System.Drawing.Graphics]::FromImage($b); \
             $g.CopyFromScreen({x}, {y}, 0, 0, $b.Size); \
             $b.Save('{}', [System.Drawing.Imaging.ImageFormat]::Png)",
            path.replace('\'', "''")
        );
        let mut command = quiet("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
        command
    } else if cfg!(target_os = "macos") {
        let mut command = quiet("screencapture");
        command.args(["-x", "-R", &format!("{x},{y},{width},{height}"), &path]);
        command
    } else {
        let mut command = quiet("import");
        command.args(["-window", "root", "-crop", &format!("{width}x{height}+{x}+{y}"), "+repage", &path]);
        command
    };
    let done = command.output().is_ok_and(|output| output.status.success());
    done && file.is_file()
}

/// Writes the file of the diagnostics: a zip, or only the text when the path ends in `.txt`.
/// `with_pictures` says that the person agreed to put the pictures of the recording in.
pub(crate) fn save(path: &Path, text: &str, with_pictures: bool) -> Result<(), String> {
    let refused = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    if path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("txt")) {
        return std::fs::write(path, text).map_err(|error| refused(&error));
    }
    let mut zip = ZipWriter::new(File::create(path).map_err(|error| refused(&error))?);
    let mut put = |name: &str, bytes: &[u8]| -> Result<(), String> {
        // `large_file` is not wanted: the logs are capped far below 4 GB.
        zip.start_file(name, SimpleFileOptions::default()).map_err(|error| refused(&error))?;
        zip.write_all(bytes).map_err(|error| refused(&error))
    };
    put("diagnostics.txt", text.as_bytes())?;
    for file in files(with_pictures) {
        let name = file.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        // A log put aside meanwhile, a picture that could not be read: the rest still counts.
        if let Ok(bytes) = std::fs::read(&file) {
            put(&name, &bytes)?;
        }
    }
    zip.finish().map(|_| ()).map_err(|error| refused(&error))
}

/// The files the zip holds beside the text.
fn files(with_pictures: bool) -> Vec<PathBuf> {
    let mut files = journal::files();
    let Some(folder) = journal::folder() else { return files };
    files.extend(crash::reports(&folder).into_iter().rev().take(3));
    if recording().made {
        files.push(folder.join(journal::RECORDING));
        if with_pictures {
            files.extend(pictures());
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_a_zip_with_the_text_or_the_text_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.zip");
        save(&path, "the text", false).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&path).unwrap()).unwrap();
        let text = std::io::read_to_string(zip.by_name("diagnostics.txt").unwrap()).unwrap();
        assert_eq!(text, "the text");
        let path = folder.path().join("a.txt");
        save(&path, "the text", false).unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), "the text");
        assert!(save(&folder.path().join("none").join("a.zip"), "", false).is_err());
    }
}
