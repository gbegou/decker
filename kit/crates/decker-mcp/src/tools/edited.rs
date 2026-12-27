//! What the editing tools answer: what changed, and what to do next.
//!
//! The answer names what was added by its id, and says at once what is wrong with the pages, so that
//! an assistant can go on without reading the document again.

use schemars::JsonSchema;
use serde::Serialize;

use super::see;
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::Stop;
use decker_host::OpenedPlace;

/// How many errors an edit reports; `check` lists the others.
const ERRORS: usize = 8;

/// Something that was added or changed.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub(super) struct Touched {
    /// The id the other tools name it by.
    pub id: u64,
    /// What it is, or how it starts.
    pub what: String,
}

/// What an edit did.
#[derive(Debug, Clone, PartialEq, Default, Serialize, JsonSchema)]
pub(super) struct Edited {
    /// What the step is called in the person's Edit menu.
    pub step: String,
    /// Whether the edits only show as changes the person will accept or refuse.
    pub proposed: bool,
    /// What was added.
    pub added: Vec<Touched>,
    /// What was changed.
    pub changed: Vec<Touched>,
    /// The ids of what was removed.
    pub removed: Vec<u64>,
    /// What cannot be shown as it is now: mend it with another edit, or `undo`.
    pub errors: Vec<String>,
    /// What to do next.
    pub next: String,
}

/// The name of a step of undo made for an assistant: who, then what.
pub(super) fn step_name(caller: &Caller, label: &str) -> String {
    let label = super::words::start_of(label);
    let label = if label.is_empty() { "edit" } else { &label };
    format!("{}: {label}", caller.name)
}

/// Whether a step of undo was made for this assistant.
pub(super) fn is_own_step(caller: &Caller, step: &str) -> bool {
    step.strip_prefix(caller.name.as_str()).is_some_and(|rest| rest.starts_with(": "))
}

impl Edited {
    /// Completes the answer once the edits are made: waits for the pages, and says what is
    /// wrong with them.
    pub(super) fn finished(mut self, desk: &Desk, opened: &OpenedPlace) -> Result<Edited, Stop> {
        let problems = see::problems(desk, opened)?;
        let errors: Vec<String> = problems.iter().filter(|one| one.is_error()).map(see::Problem::line).collect();
        self.errors = errors.iter().take(ERRORS).cloned().collect();
        self.next = if !self.errors.is_empty() {
            "Fix the errors above (`edit` again, or `undo`).".to_string()
        } else if self.proposed {
            "The person accepts or rejects the proposal in decker. Call `save` to keep it in the file.".to_string()
        } else {
            "Use `render` to look at the result; `save` when it is right.".to_string()
        };
        Ok(self)
    }
}
