//! What a script needs of an open presentation that a person at the canvas does not: several
//! commands as one step of undo that can be taken back whole.
//!
//! The same as for a document (`open/script.rs`): a script (the Python package, or a macro run
//! from decker Stage) edits through the same commands as a window. A step groups what it
//! sends: the person sees one "Undo" for the whole script, and a script that fails undoes
//! everything it did.

use super::OpenPresentation;
use crate::history::OpenStep;

impl OpenPresentation {
    /// Starts a step: the commands run until [`OpenPresentation::end_step`] are one step of
    /// undo called `name`.
    ///
    /// # Errors
    ///
    /// A sentence, when a step is open already: steps do not nest here (the Python package
    /// counts its own nesting and sends one step for the outermost).
    pub fn begin_step(&mut self, name: &str) -> Result<(), String> {
        if let Some(OpenStep { name: open, .. }) = &self.step {
            return Err(format!("A step is open already (\"{open}\"): end it before beginning another."));
        }
        let saved = self.saving.saved_text(self.revision, || self.text().ok());
        self.step = Some(OpenStep { mark: self.history.depth(), name: name.to_string(), saved });
        Ok(())
    }

    /// Ends the open step. `keep` makes one step of undo of what was done since it began;
    /// without it, all of that is undone, and cannot be redone. Says whether the
    /// presentation changed (so that its pages are drawn again).
    ///
    /// # Errors
    ///
    /// A sentence, when no step is open or when undoing fails (a bug of decker).
    pub fn end_step(&mut self, keep: bool) -> Result<bool, String> {
        let Some(OpenStep { mark, name, saved }) = self.step.take() else { return Err("No step is open.".to_string()) };
        if keep {
            self.history.join_since(mark, &name);
            return Ok(false);
        }
        let mut changed = false;
        // A person who pressed Undo meanwhile may have taken some of the step away already:
        // the loop stops when the history is back at the mark.
        while self.history.depth() > mark {
            match self.undo() {
                Ok(true) => changed = true,
                Ok(false) => break,
                Err(error) => return Err(error.to_string()),
            }
        }
        self.history.forget_redo();
        // The document is as it was: one that was saved still is.
        if let Some(saved) = saved {
            let text = self.text().map_err(|error| error.to_string())?;
            self.saving.taken_back(&saved, self.revision, &text);
        }
        Ok(changed)
    }

    /// Whether the open step holds a change: what an undo will take back once it has ended.
    pub fn step_changed(&self) -> bool {
        self.step.as_ref().is_some_and(|step| self.history.depth() > step.mark)
    }

    /// Whether a step is open.
    pub fn in_step(&self) -> bool {
        self.step.is_some()
    }
}
