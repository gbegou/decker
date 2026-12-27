//! Drawings in LaTeX's own words (TikZ), typeset into the PDF a LaTeX export shows.
//!
//! The import of a paper keeps the source of such a drawing in a file LaTeX typesets alone
//! (`drawings/drawing-1.tex`), and its figure shows the PDF of it (`drawings/drawing-1.pdf`), which is missing until
//! somebody makes it. An export to LaTeX makes it, when the computer has a LaTeX.
//!
//! The source may come from anybody: LaTeX runs in a folder of its own, may start no program, and may write, or open by
//! a full name, no file outside. It is stopped after [`LONGEST`].

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long one drawing may take.
const LONGEST: Duration = Duration::from_secs(60);

/// The programs tried, one after the other: a drawing may need the fonts of the second. Not LuaLaTeX, whose Lua may write
/// files anywhere, whatever it is told.
const PROGRAMS: [&str; 2] = ["pdflatex", "xelatex"];

/// Where a LaTeX is that the path of an app may not name: on macOS, apps do not have the path of a terminal.
const FOLDERS: [&str; 3] = ["/Library/TeX/texbin", "/usr/local/bin", "/opt/homebrew/bin"];

/// Why a drawing has no PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The computer has no LaTeX.
    NoLatex,
    /// LaTeX stopped, for this reason.
    Stopped(String),
}

/// The source of the drawing a missing PDF is made of, relative to the folder `from` of the document as `picture` is;
/// `None` when the picture is no PDF, is there, or has no source beside it.
pub(crate) fn source_of(from: &Path, picture: &str) -> Option<String> {
    let source = format!("{}.tex", picture.strip_suffix(".pdf")?);
    (!from.join(picture).exists() && from.join(&source).is_file()).then_some(source)
}

/// The PDF of the drawing in the file `source` of the folder `from`.
pub(crate) fn typeset(from: &Path, source: &str) -> Result<Vec<u8>, Refused> {
    typeset_with(&PROGRAMS, from, source)
}

/// As [`typeset`], with these programs.
fn typeset_with(programs: &[&str], from: &Path, source: &str) -> Result<Vec<u8>, Refused> {
    let mut why = Refused::NoLatex;
    for program in programs {
        match run(program, from, source) {
            Ok(pdf) => return Ok(pdf),
            // What the first says of the drawing is what a person has to mend.
            Err(Refused::Stopped(said)) if why == Refused::NoLatex => why = Refused::Stopped(said),
            Err(_) => {}
        }
    }
    Err(why)
}

/// A program started by its name, or from the folders where it usually is.
fn found(program: &str) -> impl Iterator<Item = PathBuf> + '_ {
    let usual = FOLDERS.iter().map(move |folder| Path::new(folder).join(program)).filter(|path| path.is_file());
    std::iter::once(PathBuf::from(program)).chain(usual)
}

/// Runs a program on a drawing, in a folder of its own.
fn run(program: &str, from: &Path, source: &str) -> Result<Vec<u8>, Refused> {
    let stopped = |error: std::io::Error| Refused::Stopped(error.to_string());
    let folder = Folder::new().map_err(stopped)?;
    std::fs::copy(from.join(source), folder.0.join("drawing.tex")).map_err(stopped)?;
    let mut child = None;
    for path in found(program) {
        let mut command = Command::new(path);
        command
            .args(["-interaction=nonstopmode", "-halt-on-error", "-no-shell-escape", "drawing.tex"])
            .current_dir(&folder.0)
            // Files of the document (a table of values, a package) are found by their names; the last, empty place is
            // that of LaTeX's own.
            .env("TEXINPUTS", places(&[&folder.0, from.join(source).parent().unwrap_or(from), from]))
            .env("openin_any", "p")
            .env("openout_any", "p")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            // No black window beside the app.
            const NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(NO_WINDOW);
        }
        match command.spawn() {
            Ok(started) => {
                child = Some(started);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(stopped(error)),
        }
    }
    let mut child = child.ok_or(Refused::NoLatex)?;
    let start = Instant::now();
    let done = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if start.elapsed() < LONGEST => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) | Err(_) => {
                // It may just have ended: then there is nothing to stop.
                let _ = child.kill();
                let _ = child.wait();
                return Err(Refused::Stopped(format!("it took more than {} seconds", LONGEST.as_secs())));
            }
        }
    };
    match std::fs::read(folder.0.join("drawing.pdf")) {
        Ok(pdf) if done => Ok(pdf),
        _ => Err(Refused::Stopped(reason(&folder.0.join("drawing.log")))),
    }
}

/// Folders as the list LaTeX looks for files in, its own last.
fn places(folders: &[&Path]) -> std::ffi::OsString {
    let mut out = std::ffi::OsString::new();
    for folder in folders {
        // A relative name would be looked for in the folder LaTeX runs in.
        let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
        out.push(folder);
        out.push(if cfg!(windows) { ";" } else { ":" });
    }
    out
}

/// What LaTeX says of the error that stopped it: the first line of its log that starts with `!`.
fn reason(log: &Path) -> String {
    // The log is in the letters of the source, whatever they are.
    let log = std::fs::read(log).unwrap_or_default();
    let log = String::from_utf8_lossy(&log);
    let line = log.lines().find_map(|line| line.strip_prefix("! "));
    line.map_or_else(|| String::from("LaTeX stopped without a reason"), |line| line.trim_end_matches('.').to_string())
}

/// A folder of this run, removed when it ends.
struct Folder(PathBuf);

impl Folder {
    /// A new folder in that of the system for files that do not last.
    fn new() -> std::io::Result<Folder> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        loop {
            let rank = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("decker-drawing-{}-{rank}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Folder(path)),
                // One left by a program that had this number.
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && rank < 10_000 => {}
                Err(error) => return Err(error),
            }
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // The system empties that folder: one that stays does no harm.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_latex_nothing_is_made() {
        let place = tempfile::tempdir().expect("a folder");
        std::fs::write(place.path().join("a.tex"), "x").expect("written");
        assert_eq!(source_of(place.path(), "a.pdf").as_deref(), Some("a.tex"));
        assert_eq!((source_of(place.path(), "a.png"), source_of(place.path(), "b.pdf")), (None, None));
        assert_eq!(typeset_with(&["no-such-latex"], place.path(), "a.tex"), Err(Refused::NoLatex));
        std::fs::write(place.path().join("a.pdf"), "x").expect("written");
        assert_eq!(source_of(place.path(), "a.pdf"), None, "it is made");
    }

    #[test]
    fn latex_draws_with_the_files_beside_and_says_why_it_stops() {
        if Command::new("pdflatex").arg("--version").output().is_err() {
            eprintln!("skipped: no pdflatex here");
            return;
        }
        let place = tempfile::tempdir().expect("a folder");
        std::fs::create_dir(place.path().join("drawings")).expect("made");
        let write = |name: &str, text: &str| std::fs::write(place.path().join(name), text).expect("written");
        let source =
            |body: &str| format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n");
        write("words.tex", "Words.");
        write("drawings/a.tex", &source("\\input{words}"));
        assert!(typeset_with(&["pdflatex"], place.path(), "drawings/a.tex").expect("a PDF").starts_with(b"%PDF"));
        write("drawings/a.tex", &source("\\nosuchcommand"));
        let why = typeset_with(&["pdflatex"], place.path(), "drawings/a.tex");
        assert_eq!(why, Err(Refused::Stopped(String::from("Undefined control sequence"))));
        // It writes no file outside its folder.
        let outside = place.path().join("outside.txt");
        let open = format!("\\newwrite\\f\\immediate\\openout\\f={}\\immediate\\write\\f{{x}}Text.", outside.display());
        write("drawings/a.tex", &source(&open));
        let _ = typeset(place.path(), "drawings/a.tex");
        assert!(!outside.exists());
    }
}
