//! Drawings in LaTeX's own words (TikZ), typeset into the PDF a LaTeX export shows.
//!
//! The import of a paper keeps the source of such a drawing in a file LaTeX typesets alone
//! (`drawings/drawing-1.tex`), and its figure shows the PDF of it (`drawings/drawing-1.pdf`), which is missing until
//! somebody makes it. An export to LaTeX makes it, when the computer has a LaTeX and the person agreed.
//!
//! The source may come from anybody, and TeX is a whole programming language. What it could do, and what stops it:
//!
//! | A drawing could | What stops it |
//! |---|---|
//! | start a program | `-no-shell-escape`, and the programs that make missing fonts are switched off |
//! | write a file elsewhere | LaTeX runs in a folder of its own, and `openout_any=p` refuses whole paths, `..` and names that start with a point |
//! | put a file of the person in the PDF, which they then send | **not** `openin_any=p` alone: commands of pdfTeX (`\pdfobj … file`, a font of `\pdfmapline`) and links go around it. LaTeX notes every file it opens (`-recorder`), and a PDF made with one that is neither the document's nor LaTeX's own is thrown away ([`trespass`]) |
//! | rewrite that note | its name starts with a point, which `openout_any=p` refuses to write |
//! | learn from the environment | only the variables LaTeX needs are passed on |
//! | go on for ever, or fill the disk | it is stopped after [`LONGEST`], or past [`LARGEST`] |
//!
//! XeLaTeX and LuaLaTeX are not used: the program that writes the PDF of the first reads any file it is told to and
//! notes nothing, and the Lua of the second does as it likes.

use std::ffi::OsString;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How long one drawing may take.
const LONGEST: Duration = if cfg!(test) { Duration::from_secs(10) } else { Duration::from_secs(60) };

/// How much the files of one drawing may take, its log among them, in bytes.
const LARGEST: u64 = 128 * 1024 * 1024;

/// How large the source of a drawing may be, in bytes.
const LARGEST_SOURCE: u64 = 16 * 1024 * 1024;

/// The program.
const PROGRAM: &str = "pdflatex";

/// Where a LaTeX is that the path of an app may not name: on macOS, apps do not have the path of a terminal.
const FOLDERS: [&str; 3] = ["/Library/TeX/texbin", "/usr/local/bin", "/opt/homebrew/bin"];

/// The name of what LaTeX writes. With its point, the drawing cannot write over it.
const JOB: &str = ".drawing";

/// The variables passed on: where programs, the person's own LaTeX packages and the system's libraries are.
const PASSED: [&str; 13] = [
    "PATH",
    "HOME",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "PROGRAMDATA",
    "SYSTEMROOT",
    "SYSTEMDRIVE",
    "TEXMFHOME",
    "TEXMFLOCAL",
    "TEXMFVAR",
    "TEXMFCONFIG",
    "TEXMFCNF",
];

/// Why a drawing has no PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    /// The person did not agree to run LaTeX.
    NotAgreed,
    /// The computer has no LaTeX.
    NoLatex,
    /// LaTeX stopped, for this reason.
    Stopped(String),
}

/// The source of the drawing a missing PDF is made of, relative to the folder `from` of the document as `picture` is;
/// `None` when the picture is no PDF, is there, or has no source beside it in the document.
pub(crate) fn source_of(from: &Path, picture: &str) -> Option<String> {
    let source = format!("{}.tex", picture.strip_suffix(".pdf")?);
    let is_there = own_file(from, &from.join(&source)).is_some_and(|facts| facts.len() <= LARGEST_SOURCE);
    (is_there && !from.join(picture).exists()).then_some(source)
}

/// What is known of a file of the folder `from`; `None` for one that is elsewhere, through a link too, or whose name
/// starts with a point, as the settings of programs do.
fn own_file(from: &Path, file: &Path) -> Option<std::fs::Metadata> {
    let (from, file) = (from.canonicalize().ok()?, file.canonicalize().ok()?);
    let hidden = |part: Component<'_>| part.as_os_str().to_string_lossy().starts_with('.');
    let is_own = !file.strip_prefix(&from).ok()?.components().any(hidden);
    std::fs::metadata(&file).ok().filter(|facts| is_own && facts.is_file())
}

/// Whether this computer has the program.
pub(crate) fn has_latex() -> bool {
    let named = std::env::var_os("PATH").unwrap_or_default();
    let ending = std::env::consts::EXE_SUFFIX;
    let mut folders = std::env::split_paths(&named).chain(FOLDERS.iter().map(PathBuf::from));
    folders.any(|folder| folder.join(format!("{PROGRAM}{ending}")).is_file())
}

/// The PDF of the drawing in the file `source` of the folder `from`.
pub(crate) fn typeset(from: &Path, source: &str) -> Result<Vec<u8>, Refused> {
    typeset_with(PROGRAM, from, source)
}

/// As [`typeset`], with this program.
fn typeset_with(program: &str, from: &Path, source: &str) -> Result<Vec<u8>, Refused> {
    let stopped = |error: std::io::Error| Refused::Stopped(error.to_string());
    let folder = Folder::new().map_err(stopped)?;
    std::fs::copy(from.join(source), folder.0.join("drawing.tex")).map_err(stopped)?;
    // Files of the document (a table of values, a package) are found by their names.
    let beside = from.join(source).parent().unwrap_or(from).to_path_buf();
    let inputs = places(&[&folder.0, &beside, from]);
    let mut child = start(program, |command| {
        command
            .args(["-interaction=nonstopmode", "-halt-on-error", "-no-shell-escape", "-recorder"])
            // Without files of its own (`\nofiles`): their names would start with a point.
            .args([&format!("-jobname={JOB}"), "\\nofiles\\input{drawing.tex}"])
            .current_dir(&folder.0)
            .env("TEXINPUTS", &inputs)
            .spawn()
    })?;
    let done = wait(&mut child, &folder.0)?;
    let written = |ending: &str| folder.0.join(format!("{JOB}.{ending}"));
    // What it read is looked at first: the reason it gives could hold words of a file.
    let read = std::fs::read(written("fls")).unwrap_or_default();
    let own = start("kpsewhich", |command| command.arg("-expand-path=$TEXMF").stdout(Stdio::piped()).output())?;
    let own: Vec<PathBuf> = std::env::split_paths(String::from_utf8_lossy(&own.stdout).trim()).collect();
    if let Some(elsewhere) = trespass(&String::from_utf8_lossy(&read), &folder.0, from, &own) {
        return Err(Refused::Stopped(format!("it reads {elsewhere}, which is no file of the document")));
    }
    match std::fs::read(written("pdf")) {
        Ok(pdf) if done && !read.is_empty() => Ok(pdf),
        _ => Err(Refused::Stopped(reason(&written("log")))),
    }
}

/// Starts a program of LaTeX by its name, or from the folders where it usually is, as `run` says, with few variables.
fn start<T>(program: &str, run: impl Fn(&mut Command) -> std::io::Result<T>) -> Result<T, Refused> {
    let usual = FOLDERS.iter().map(|folder| Path::new(folder).join(program)).filter(|path| path.is_file());
    for path in std::iter::once(PathBuf::from(program)).chain(usual) {
        let mut command = Command::new(path);
        command.env_clear();
        command.envs(PASSED.iter().filter_map(|name| Some((name, std::env::var_os(name)?))));
        // No program is started, for a font that is missing neither.
        command.envs([("shell_escape", "f"), ("shell_escape_commands", "")]);
        command
            .envs(["MKTEXPK", "MKTEXTFM", "MKTEXMF", "MKTEXTEX", "MKTEXFMT", "MKOCP", "MKOFM"].map(|make| (make, "0")));
        command.envs([("openin_any", "p"), ("openout_any", "p")]);
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            // No black window beside the app.
            const NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(NO_WINDOW);
        }
        match run(&mut command) {
            Ok(started) => return Ok(started),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(Refused::Stopped(error.to_string())),
        }
    }
    Err(Refused::NoLatex)
}

/// Waits for LaTeX to end, and says whether it was content. It starts no other program, so there is none to stop with it.
fn wait(child: &mut Child, folder: &Path) -> Result<bool, Refused> {
    let start = Instant::now();
    let why = loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status.success()),
            Ok(None) if start.elapsed() > LONGEST => break format!("it took more than {} seconds", LONGEST.as_secs()),
            Ok(None) if size_of(folder) > LARGEST => break String::from("it writes too much"),
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(error) => break error.to_string(),
        }
    };
    // It may just have ended: then there is nothing to stop.
    let _ = child.kill();
    let _ = child.wait();
    Err(Refused::Stopped(why))
}

/// How much the files of a folder take, in bytes. Each counts for something, even an empty one.
fn size_of(folder: &Path) -> u64 {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    files.map(|file| 4096 + file.metadata().map_or(0, |facts| facts.len())).sum()
}

/// The first file LaTeX read that it should not have: one neither of its folder `run`, nor of the document in `from`,
/// nor of its `own` folders. `noted` is what it noted of the files it opened.
fn trespass(noted: &str, run: &Path, from: &Path, own: &[PathBuf]) -> Option<String> {
    let is_taken = |file: &Path| {
        let up = file.components().any(|part| part == Component::ParentDir);
        let is_own = own.iter().any(|own| own.is_absolute() && file.starts_with(own));
        (is_own && !up) || own_file(run, file).is_some() || own_file(from, file).is_some()
    };
    let files = noted.lines().filter_map(|line| line.strip_prefix("INPUT "));
    let mut files = files.map(|file| run.join(file.trim_end_matches('\r')));
    files.find(|file| !is_taken(file)).map(|file| file.display().to_string())
}

/// Folders as the list LaTeX looks for files in, its own last (the empty place at the end). One whose name holds a sign
/// that means something in such a list is left out.
fn places(folders: &[&Path]) -> OsString {
    let end = if cfg!(windows) { ';' } else { ':' };
    let mut out = OsString::new();
    for folder in folders {
        // A relative name would be looked for in the folder LaTeX runs in.
        let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
        let name = folder.to_string_lossy();
        if name.contains([end, '$', '{', '}', ',']) || name.contains("//") {
            continue;
        }
        out.push(&folder);
        out.push(end.to_string());
    }
    if out.is_empty() {
        out.push(end.to_string());
    }
    out
}

/// What LaTeX says of the error that stopped it: the first line of its log that starts with `!`.
fn reason(log: &Path) -> String {
    // The log is in the letters of the source, whatever they are.
    let mut read = Vec::new();
    // Without a log, there is no reason to give.
    let _ = std::fs::File::open(log).and_then(|log| log.take(1 << 20).read_to_end(&mut read));
    let log = read;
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

    /// A document with a drawing of this text, in a folder beside a file `secret.txt` that is not of it.
    fn drawn(body: &str) -> (tempfile::TempDir, PathBuf) {
        let place = tempfile::tempdir().expect("a folder");
        let paper = place.path().join("paper");
        std::fs::create_dir_all(paper.join("drawings")).expect("made");
        std::fs::write(place.path().join("secret.txt"), "Private.").expect("written");
        std::fs::write(paper.join("words.tex"), "Words.").expect("written");
        let secret = place.path().join("secret.txt").display().to_string().replace('\\', "/");
        let body = body.replace("SECRET", &secret);
        let text = format!("\\documentclass{{article}}\n\\begin{{document}}\n{body}\n\\end{{document}}\n");
        std::fs::write(paper.join("drawings/a.tex"), text).expect("written");
        (place, paper)
    }

    /// What comes of such a drawing; `None` where there is no LaTeX.
    fn of(body: &str) -> Option<Result<Vec<u8>, Refused>> {
        if !has_latex() {
            eprintln!("skipped: no pdflatex here");
            return None;
        }
        let (_place, paper) = drawn(body);
        Some(typeset(&paper, "drawings/a.tex"))
    }

    #[test]
    fn without_a_latex_nothing_is_made() {
        let (_place, paper) = drawn("x");
        assert_eq!(source_of(&paper, "drawings/a.pdf").as_deref(), Some("drawings/a.tex"));
        assert_eq!((source_of(&paper, "drawings/a.png"), source_of(&paper, "b.pdf")), (None, None));
        assert_eq!(typeset_with("no-such-latex", &paper, "drawings/a.tex"), Err(Refused::NoLatex));
        std::fs::write(paper.join("drawings/a.pdf"), "x").expect("written");
        assert_eq!(source_of(&paper, "drawings/a.pdf"), None, "it is made");
        std::fs::write(paper.join("../b.tex"), "x").expect("written");
        assert_eq!(source_of(&paper, "../b.pdf"), None, "it is no file of the document");
    }

    #[test]
    fn latex_draws_with_the_files_beside_and_says_why_it_stops() {
        let Some(made) = of("\\input{words}") else { return };
        assert!(made.expect("a PDF").starts_with(b"%PDF"));
        let why = of("\\nosuchcommand").expect("LaTeX is there");
        assert_eq!(why, Err(Refused::Stopped(String::from("Undefined control sequence"))));
        let why = of("\\loop\\iftrue\\repeat").expect("LaTeX is there");
        assert_eq!(why, Err(Refused::Stopped(format!("it took more than {} seconds", LONGEST.as_secs()))));
        let much = "\\newwrite\\f\\immediate\\openout\\f=much \\def\\x{xxxxxxxxxxxxxxxx}\
                    \\edef\\x{\\x\\x\\x\\x\\x\\x\\x\\x}\\edef\\x{\\x\\x\\x\\x\\x\\x\\x\\x}\\edef\\x{\\x\\x\\x\\x\\x\\x\\x\\x}\
                    \\edef\\x{\\x\\x\\x\\x\\x\\x\\x\\x}\\loop\\immediate\\write\\f{\\x}\\iftrue\\repeat";
        assert_eq!(of(much).expect("LaTeX is there"), Err(Refused::Stopped(String::from("it writes too much"))));
    }

    #[test]
    fn a_file_that_is_not_of_the_document_goes_in_no_pdf() {
        let ways = [
            "\\input{SECRET}",
            "\\newread\\f\\openin\\f=SECRET \\read\\f to\\x \\x Text.",
            "\\immediate\\pdfobj stream file {SECRET}\\pdfcatalog{/X \\the\\pdflastobj\\space 0 R}Text.",
            "\\pdfmapline{=cmr10 CMR10 <SECRET}Text.",
            // The note of what was read, written over.
            "\\immediate\\pdfobj stream file {SECRET}\\newwrite\\f\\immediate\\openout\\f=\\jobname.fls \
             \\immediate\\write\\f{x}\\immediate\\closeout\\f Text.",
        ];
        for way in ways {
            let Some(made) = of(way) else { return };
            assert!(made.is_err(), "{way}");
        }
        let read = of("\\immediate\\pdfobj stream file {SECRET}Text.").expect("LaTeX is there");
        assert!(matches!(&read, Err(Refused::Stopped(why)) if why.contains("no file of the document")), "{read:?}");
    }

    #[test]
    #[cfg(unix)]
    fn a_link_of_the_document_to_another_file_is_not_followed() {
        if !has_latex() {
            return;
        }
        let (place, paper) = drawn("\\input{linked}");
        std::os::unix::fs::symlink(place.path().join("secret.txt"), paper.join("linked.tex")).expect("a link");
        assert!(typeset(&paper, "drawings/a.tex").is_err());
        std::os::unix::fs::symlink(place.path().join("secret.txt"), paper.join("drawings/b.tex")).expect("a link");
        assert_eq!(source_of(&paper, "drawings/b.pdf"), None);
    }

    #[test]
    fn a_drawing_writes_nothing_outside_and_starts_nothing() {
        for way in [
            "\\newwrite\\f\\immediate\\openout\\f=SECRET.new \\immediate\\write\\f{x}Text.",
            "\\immediate\\write18{touch SECRET.new}Text.",
            "\\input|\"touch SECRET.new\" Text.",
        ] {
            if !has_latex() {
                return;
            }
            let (place, paper) = drawn(way);
            let _ = typeset(&paper, "drawings/a.tex");
            assert!(!place.path().join("secret.txt.new").exists(), "{way}");
        }
    }

    #[test]
    fn what_latex_read_is_told_from_what_it_may_not() {
        let (place, paper) = drawn("x");
        let run = paper.join("drawings");
        let tree = place.path().join("texmf");
        std::fs::write(paper.join(".hidden"), "x").expect("written");
        let of = |line: &str| {
            trespass(&format!("PWD /x\nINPUT {line}\nOUTPUT /y\n"), &run, &paper, std::slice::from_ref(&tree))
        };
        let whole = |path: &Path| path.display().to_string();
        for taken in ["a.tex".into(), whole(&paper.join("words.tex")), whole(&tree.join("tex/tikz.sty"))] {
            assert_eq!(of(&taken), None, "{taken}");
        }
        let refused = [
            whole(&place.path().join("secret.txt")),
            "../../secret.txt".into(),
            whole(&tree.join("../secret.txt")),
            whole(&paper.join(".hidden")),
        ];
        for refused in refused {
            assert!(of(&refused).is_some(), "{refused}");
        }
    }
}
