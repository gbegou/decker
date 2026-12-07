//! A session: one open file, alive on its own thread.
//!
//! The apps send it operations and questions; it applies them, keeps the undo history,
//! typesets when the document settles, runs the checks, saves recovery copies, and sends
//! back what changed in the view, with a revision number. It knows nothing of windows.
//!
//! *Not built yet: this crate is written in stage 4 of the rebuild (see
//! `docs/design/design.md`, section 16, and `docs/dev/progress.md`).*
