//! A session: one open file, alive on its own thread.
//!
//! The apps send it operations and questions; it applies them, keeps the undo history,
//! typesets when the document settles, runs the checks, saves recovery copies, and sends
//! back what changed in the view, with a revision number. It knows nothing of windows.
//!
//! *Being built (stage 4 of the rebuild, see `docs/dev/progress.md`).*

mod check;
mod clock;
mod companions;
mod complete;
mod count;
mod folder;
mod history;
mod open;
mod view;
mod worker;

pub use check::{check, Checked};
pub use companions::{Bibliography, Companions};
pub use complete::{after_at, describe_block, in_formula, Offer, Offered};
pub use count::{count, count_block, Counts};
pub use folder::{Folder, FolderError, DOCUMENT_FILE};
pub use history::{History, Stepped};
pub use open::{Delta, Done, OpenDocument, Outside};
pub use view::{Page, View};
pub use worker::{Event, Request, Session};
