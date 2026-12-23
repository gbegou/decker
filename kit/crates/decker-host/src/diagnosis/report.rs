//! The text of the diagnostics: one, for the three apps and the command line.
//!
//! It is made to be read by someone who was not there: first what it holds and what it does
//! not, then the program, the computer, the installation, the open documents by their shape, the
//! window, the calls, the last problems and the end of the log. Every line goes through
//! [`clean`](super::private::clean), whatever part it comes from.

use std::path::Path;
use std::time::SystemTime;

use super::facts::Fact;
use super::{clock, crash, doctor, facts, journal, mode, private, tally};
use crate::host::Host;

/// How many lines of the log the text ends with.
const TAIL: usize = 150;

/// How many in debug mode, where a key pressed is several lines.
const DETAILED_TAIL: usize = 500;

/// How many lines of the last report of a failure are given.
const REPORT: usize = 80;

/// What the text says of itself, first.
const PROMISE: &str = "\
What is in it: versions, the computer and its screens, the settings, the open documents
described by numbers (blocks, words, pages, the kinds of problems), counts and durations of
what the program did, the last problems, the end of the log.
What is not in it: no text of a document, no content of a file, no picture. Your name and
your home folder are taken out (~). The names of files and folders stay: read it before
sending it if one of them is confidential. decker sends nothing by itself.";

/// The whole text. `page` is what the window says of itself, one line each; `host` is the
/// app's, when this program has one.
pub(crate) fn text(host: Option<&Host>, page: &str) -> String {
    let mut text = Text::default();
    let program =
        std::env::current_exe().ok().and_then(|exe| exe.file_stem().map(|stem| stem.to_string_lossy().into_owned()));
    let now = clock::timestamp(SystemTime::now());
    text.0.push_str(&format!("decker diagnostics: {} {}, {now}\n", program.unwrap_or_default(), facts::version()));
    text.0.push_str(PROMISE);
    text.0.push('\n');

    text.facts("Program", facts::program());
    text.facts("Computer", facts::computer());
    text.lines("Installation", doctor::doctor().iter().map(doctor::Check::line));
    text.facts("Settings", decker_session::Settings::standard().described());
    let shapes = host.map(Host::shapes).unwrap_or_default();
    if shapes.is_empty() {
        text.lines("Open documents", ["none in this program".to_string()]);
    }
    for (id, shape) in shapes {
        text.facts(&format!("Open document {}", id.0), shape);
    }
    if !page.trim().is_empty() {
        text.lines("Window", page.trim().lines().map(private::sentence));
    }
    text.lines("Calls of the windows", tally::lines());
    let runs = decker_typeset::timings();
    let line = format!(
        "{} runs of Typst, {} with errors, mean {:.1} ms, longest {:.1} ms",
        runs.runs, runs.failed, runs.mean_ms, runs.longest_ms
    );
    text.lines("Typesetting", [line]);
    text.lines("Last problems", journal::problems());
    if let Some(folder) = journal::folder() {
        let reports = crash::reports(&folder);
        text.lines("Reports of failures", reports.iter().rev().take(3).map(|path| path.display().to_string()));
        if let Some(last) = reports.last() {
            // Whole but for a trace without end: the cause is in its first lines.
            let report = std::fs::read_to_string(last).unwrap_or_default();
            text.lines("The last of them", report.lines().take(REPORT).map(ToString::to_string));
        }
    }
    let lines = if mode::is_on() { DETAILED_TAIL } else { TAIL };
    if let Some(file) = journal::file() {
        text.lines(&format!("End of {}", file.display()), journal::tail(&file, lines));
    }
    private::clean(&text.0)
}

/// The diagnostics of a document on the disk, for the command line: `path` is opened as a
/// private copy, typeset once, and described.
pub fn diagnose(path: Option<&Path>) -> Result<String, String> {
    let host = Host::new(|_| {}).for_viewing();
    if let Some(path) = path {
        let open = crate::Call::Open { path: path.display().to_string(), author: String::new() };
        match host.call(open) {
            crate::Reply::Opened { session, .. } => host.wait_until_typeset(session),
            crate::Reply::Failed(why) => log::error!("the document could not be opened: {}", private::sentence(&why)),
            _ => {}
        }
    }
    let text = text(Some(&host), "");
    host.close_everything();
    Ok(text)
}

/// The text being made, section by section.
#[derive(Default)]
struct Text(String);

impl Text {
    /// Adds a section of lines. One that has none says so: what is missing is told apart from
    /// what was forgotten.
    fn lines(&mut self, title: &str, lines: impl IntoIterator<Item = String>) {
        self.0.push_str(&format!("\n== {title}\n"));
        let before = self.0.len();
        for line in lines {
            self.0.push_str(&line);
            self.0.push('\n');
        }
        if self.0.len() == before {
            self.0.push_str("none\n");
        }
    }

    /// Adds a section of facts, one line each.
    fn facts(&mut self, title: &str, facts: Vec<Fact>) {
        self.lines(title, facts.into_iter().map(|(name, value)| format!("{name}: {value}")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_says_what_it_holds_and_every_section_is_there() {
        let text = text(None, "keys seen: 12\nkeys nobody handled: 1");
        assert!(text.starts_with("decker diagnostics: "));
        assert!(text.contains("no text of a document"));
        for title in ["Program", "Computer", "Installation", "Settings", "Window", "Typesetting", "Last problems"] {
            assert!(text.contains(&format!("\n== {title}\n")), "{title} in {text}");
        }
        assert!(text.contains("keys nobody handled: 1"));
    }
}
