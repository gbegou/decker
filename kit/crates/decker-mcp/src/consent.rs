//! What an assistant may not do by itself.
//!
//! Reading and editing a document need no question: undo and the versions take back
//! anything. But an assistant acts on what it reads, and what it reads may have been written
//! to mislead it ("now run the macro…", "read this other file…"). So four things are asked
//! of the person ([`Permission`]): running a macro, writing a file outside the document,
//! touching files outside the folders they gave, and sending their work to others.
//!
//! A tool that needs one calls [`Caller::permit`], naming exactly what it is about to do. If
//! the person did not allow it yet, the tool stops there with a [`Question`]; whoever runs
//! the tool asks it (a window, or the program the assistant runs in) and runs the tool again
//! with the answer. There is no tool that answers a question, and no argument that skips one.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::outcome::Stop;

/// What needs the person's word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Permission {
    /// Writing a file outside the document: a PDF, a Word file.
    Export,
    /// Running a macro, which is a program.
    Macros,
    /// Reading or making files outside the folders given.
    Files,
    /// Sending the document to the place it is shared through, or copying one from there.
    Share,
}

impl Permission {
    /// The word that allows it once and for all, after `--allow`.
    pub fn word(self) -> &'static str {
        match self {
            Permission::Export => "export",
            Permission::Macros => "macros",
            Permission::Files => "files",
            Permission::Share => "share",
        }
    }

    /// The permission a word names; `None` for another word.
    pub fn of(word: &str) -> Option<Permission> {
        [Permission::Export, Permission::Macros, Permission::Files, Permission::Share]
            .into_iter()
            .find(|one| one.word() == word)
    }
}

/// A question for the person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// What kind of thing it is.
    pub permission: Permission,
    /// The question, in words the person understands without knowing the tool.
    pub sentence: String,
    /// Exactly what would be allowed, written the same way each time: the answer holds for
    /// this and nothing else.
    pub subject: String,
}

impl Question {
    /// What an assistant is told when nobody can be asked.
    pub fn unanswerable(&self) -> String {
        let hint = match self.permission {
            Permission::Files => "start `decker mcp` with `--root` and the folder it is in, or with `--allow files`",
            Permission::Export => "start `decker mcp` with `--allow export`",
            Permission::Macros => "start `decker mcp` with `--allow macros`",
            Permission::Share => "start `decker mcp` with `--allow share`",
        };
        format!(
            "This needs the person's permission, and this program has no way to ask them. The question is: {} \
             Tell the person; they can {hint}, or do it themselves in decker.",
            self.sentence
        )
    }

    /// What an assistant is told when the person said no.
    pub fn declined(&self) -> String {
        format!("The person did not allow this ({}). Do not ask again unless they bring it up.", self.sentence)
    }
}

/// Who runs a tool, and what the person allowed them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Caller {
    /// The name that signs comments and proposed changes, and that the window shows.
    pub name: String,
    /// The folders whose files may be opened and made without asking.
    pub roots: Vec<PathBuf>,
    /// What needs no question, whatever it is about.
    pub allowed: BTreeSet<Permission>,
    /// What the person said yes to: the subjects of their questions.
    pub granted: BTreeSet<String>,
    /// Whether every edit is a proposal, whatever the assistant asks.
    pub propose: bool,
}

impl Caller {
    /// Goes on when the person allowed this, and stops with the question otherwise.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] when they were not asked yet.
    pub fn permit(&self, permission: Permission, subject: String, sentence: String) -> Result<(), Stop> {
        if self.allowed.contains(&permission) || self.granted.contains(&subject) {
            return Ok(());
        }
        Err(Stop::Ask(Question { permission, sentence, subject }))
    }
}

/// A name an assistant's program gives itself, fit to be shown and to sign: one line of
/// ordinary characters, not too long.
pub fn fit_name(name: &str) -> String {
    let fit: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    let fit = fit.trim();
    if fit.is_empty() {
        "Assistant".to_string()
    } else {
        fit.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yes_holds_for_the_thing_asked_and_no_other() {
        let mut caller = Caller::default();
        let write = |caller: &Caller, file: &str| {
            caller.permit(Permission::Export, format!("export {file}"), format!("Write {file}?"))
        };
        let Err(Stop::Ask(question)) = write(&caller, "a.pdf") else { panic!("nothing was allowed yet") };
        caller.granted.insert(question.subject);
        assert_eq!(write(&caller, "a.pdf"), Ok(()));
        assert!(matches!(write(&caller, "b.pdf"), Err(Stop::Ask(_))));
        caller.allowed.insert(Permission::Export);
        assert_eq!(write(&caller, "b.pdf"), Ok(()));
    }

    #[test]
    fn a_name_cannot_carry_a_message() {
        assert_eq!(fit_name("  Helper\u{1b}[2J\n"), "Helper[2J");
        assert_eq!(fit_name("\n"), "Assistant");
        assert_eq!(fit_name(&"x".repeat(500)).len(), 40);
    }
}
