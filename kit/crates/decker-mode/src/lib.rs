//! Which app the program is this time, from how it was started.
//!
//! One program is every app. What it was started with says which one, in this order:
//!
//! 1. **a word**: `decker write paper.dkw`, `decker library notations`;
//! 2. **its name**: a link named `decker-write` is decker Write (`/usr/bin/decker-write` on Linux,
//!    the program inside `decker Write.app` on a Mac, `decker-write.exe` on Windows);
//! 3. **a file** and no word: `decker paper.dkw` opens decker Write, `decker talk.dks` decker Stage;
//! 4. anything else is the command line (`decker export ...`).
//!
//! It is a crate of its own, with nothing to load, because two programs ask: decker itself, and on
//! Windows the small one that a terminal starts (`decker-terminal`).

use std::ffi::{OsStr, OsString};
use std::path::Path;

/// The file that makes a folder a document. (`decker_session::DOCUMENT_FILE`; a test of `decker`
/// checks that the names here are those of the crates that own them.)
pub const DOCUMENT_FILE: &str = "document.md";

/// The file that makes a folder a presentation.
pub const PRESENTATION_FILE: &str = "presentation.toml";

/// The endings of the files each app opens. `.toml` is a file of notations.
const ENDINGS: [(&str, App); 6] = [
    ("dkw", App::Write),
    ("dks", App::Stage),
    ("dkl", App::Stage),
    ("pdf", App::Talk),
    ("bib", App::Library),
    ("toml", App::Library),
];

/// The commands of the command line: `decker info` is one, even beside a document named `info`. (A
/// test of `decker-cli` checks that these are the ones it has.)
pub const COMMANDS: [&str; 25] = [
    "typeset",
    "export",
    "import",
    "check",
    "copy",
    "pack",
    "unpack",
    "info",
    "serve",
    "host",
    "bibliography",
    "notations",
    "recover",
    "versions",
    "compare",
    "share",
    "send",
    "receive",
    "join",
    "merge",
    "review",
    "diagnose",
    "doctor",
    "mcp",
    "help",
];

/// The two kinds of libraries, as decker Library is told which to show.
const LIBRARIES: [&str; 2] = ["bibliography", "notations"];

/// One of the apps of decker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    /// decker Write: documents.
    Write,
    /// decker Stage: presentations.
    Stage,
    /// decker Talk: presenting.
    Talk,
    /// decker Library: the bibliography, the notations and the pictures.
    Library,
}

impl App {
    /// Every app.
    pub const ALL: [App; 4] = [App::Write, App::Stage, App::Talk, App::Library];

    /// The word that starts it, which is also the folder of its page and of its icons, and the
    /// name of its first window.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            App::Write => "write",
            App::Stage => "stage",
            App::Talk => "talk",
            App::Library => "library",
        }
    }

    /// The name of its program, in the log and for the desktop.
    #[must_use]
    pub fn program(self) -> &'static str {
        match self {
            App::Write => "decker-write",
            App::Stage => "decker-stage",
            App::Talk => "decker-talk",
            App::Library => "decker-library",
        }
    }

    /// The name the system knows the app by: the folder of its web view's data, the bundle of a Mac.
    #[must_use]
    pub fn identifier(self) -> &'static str {
        match self {
            App::Write => "org.decker.write",
            App::Stage => "org.decker.stage",
            App::Talk => "org.decker.talk",
            App::Library => "org.decker.library",
        }
    }

    /// Its name, as a person reads it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            App::Write => "decker Write",
            App::Stage => "decker Stage",
            App::Talk => "decker Talk",
            App::Library => "decker Library",
        }
    }

    /// What a person is told who asks a program built without the windows for the app.
    #[must_use]
    pub fn not_in_this_version(self) -> String {
        format!("Could not open {}. This version has only the command line.", self.name())
    }

    /// The app a word names.
    fn of_word(word: &str) -> Option<App> {
        App::ALL.into_iter().find(|app| app.word() == word)
    }

    /// The app that opens a file or a folder, told by its name and by what a folder holds; `None`
    /// when no app opens it.
    #[must_use]
    pub fn of_path(path: &Path) -> Option<App> {
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
        if name == DOCUMENT_FILE || path.join(DOCUMENT_FILE).is_file() {
            return Some(App::Write);
        }
        if name == PRESENTATION_FILE || path.join(PRESENTATION_FILE).is_file() {
            return Some(App::Stage);
        }
        let end = path.extension()?;
        ENDINGS.into_iter().find(|(known, _)| end.eq_ignore_ascii_case(known)).map(|(_, app)| app)
    }
}

/// An app to start, and with what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// Which of the four apps the program is to be.
    pub app: App,
    /// What it is started with: the arguments without the word that named the app.
    pub arguments: Vec<OsString>,
}

/// What an option starts with: it names no file.
const OPTION: &str = "-";

impl Start {
    /// Reads how the program was started: its own name, then its arguments. `None` when it is not an
    /// app that is asked for.
    #[must_use]
    pub fn read(name: &OsStr, arguments: &[OsString]) -> Option<Start> {
        let at = arguments.iter().position(|argument| !argument.to_string_lossy().starts_with(OPTION));
        let word = at.and_then(|at| App::of_word(&arguments[at].to_string_lossy()).map(|app| (at, app)));
        if let Some((at, app)) = word {
            let rest = [&arguments[..at], &arguments[at + 1..]].concat();
            return Some(Start { app, arguments: rest });
        }
        if let Some(start) = Start::by_name(name, arguments) {
            return Some(start);
        }
        let first = arguments[at?].to_string_lossy();
        if COMMANDS.contains(&first.as_ref()) {
            return None;
        }
        App::of_path(Path::new(first.as_ref())).map(|app| Start { app, arguments: arguments.to_vec() })
    }

    /// The app whose name the program has. `decker-notations` is decker Library on the notations.
    fn by_name(name: &OsStr, arguments: &[OsString]) -> Option<Start> {
        let stem = Path::new(name).file_stem()?.to_str()?;
        let word = stem.strip_prefix("decker-")?;
        if let Some(app) = App::of_word(word) {
            return Some(Start { app, arguments: arguments.to_vec() });
        }
        LIBRARIES.contains(&word).then_some(())?;
        let arguments = std::iter::once(word.into()).chain(arguments.iter().cloned()).collect();
        Some(Start { app: App::Library, arguments })
    }

    /// Whether an option was given (`--debug`).
    #[must_use]
    pub fn has(&self, option: &str) -> bool {
        self.arguments.iter().any(|argument| argument == option)
    }

    /// What follows an option (`--from 12`).
    #[must_use]
    pub fn value_of(&self, option: &str) -> Option<String> {
        let at = self.arguments.iter().position(|argument| argument == option)?;
        self.arguments.get(at + 1).map(|value| value.to_string_lossy().into_owned())
    }

    /// The file or folder the app was started for: the first argument that is not an option, nor
    /// the value of one of `valued`. This is what the system passes when a file is opened from the
    /// file manager.
    #[must_use]
    pub fn document(&self, valued: &[&str]) -> Option<String> {
        let mut rest = self.arguments.iter().map(|argument| argument.to_string_lossy());
        while let Some(argument) = rest.next() {
            if valued.contains(&argument.as_ref()) {
                rest.next();
            } else if !argument.starts_with(OPTION) {
                return Some(argument.into_owned());
            }
        }
        None
    }

    /// The arguments that start the same app again, whatever the name of the program.
    #[must_use]
    pub fn again(&self) -> Vec<OsString> {
        std::iter::once(self.app.word().into()).chain(self.arguments.iter().cloned()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How the program reads a line typed in a terminal.
    fn read(line: &str) -> Option<(App, String)> {
        let mut words = line.split(' ').map(OsString::from);
        let name = words.next().unwrap();
        let start = Start::read(&name, &words.collect::<Vec<_>>())?;
        Some((start.app, start.arguments.join(OsStr::new(" ")).into_string().unwrap()))
    }

    /// An app and its arguments, as [`read`] gives them.
    fn app(app: App, arguments: &str) -> Option<(App, String)> {
        Some((app, arguments.to_string()))
    }

    #[test]
    fn a_word_names_the_app() {
        assert_eq!(read("decker write a.dkw"), app(App::Write, "a.dkw"));
        assert_eq!(read("decker --debug stage"), app(App::Stage, "--debug"));
        assert_eq!(read("decker talk --follow 3"), app(App::Talk, "--follow 3"));
        assert_eq!(read("decker library notations n.toml"), app(App::Library, "notations n.toml"));
    }

    #[test]
    fn the_name_of_the_program_names_the_app() {
        assert_eq!(read("/usr/bin/decker-write export"), app(App::Write, "export"));
        assert_eq!(read("decker-talk.exe a.pdf"), app(App::Talk, "a.pdf"));
        assert_eq!(read("decker-notations n.toml"), app(App::Library, "notations n.toml"));
        assert_eq!(read("decker-stage talk --follow 3"), app(App::Talk, "--follow 3"), "one app starts another");
        assert_eq!(read("decker-0.1.0 --version"), None, "a copy with a version in its name is no app");
    }

    #[test]
    fn a_file_alone_opens_in_its_app() {
        for (file, opens) in [
            ("a.dkw", App::Write),
            ("B.DKS", App::Stage),
            ("look.dkl", App::Stage),
            ("t.pdf", App::Talk),
            ("r.bib", App::Library),
            ("folder/document.md", App::Write),
        ] {
            assert_eq!(read(&format!("decker {file}")), app(opens, file));
        }
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(PRESENTATION_FILE), "").unwrap();
        assert_eq!(App::of_path(folder.path()), Some(App::Stage));
    }

    #[test]
    fn the_rest_is_the_command_line() {
        for line in [
            "decker",
            "decker --version",
            "decker export a.dkw --to word",
            "decker bibliography refs.bib",
            "decker nonsense",
        ] {
            assert_eq!(read(line), None, "{line}");
        }
    }

    #[test]
    fn the_document_is_not_the_value_of_an_option() {
        let start =
            Start { app: App::Talk, arguments: ["--follow", "3", "--debug", "a.pdf"].map(OsString::from).to_vec() };
        assert_eq!(start.document(&["--follow"]).as_deref(), Some("a.pdf"));
        assert_eq!(start.value_of("--follow").as_deref(), Some("3"));
        assert_eq!(start.again()[0], "talk");
    }
}
