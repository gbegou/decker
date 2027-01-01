//! What the apps share on the Rust side.
//!
//! A window (written in TypeScript) and the sessions (in Rust) talk in messages:
//!
//! - the window makes a [`Call`] and gets a [`Reply`]: "open this folder", "the person
//!   pressed this key", "what can complete `@fi`?";
//! - a session sends a [`Push`] when it has something to show: pages, the caret.
//!
//! A session holds a document, a Typst project (`project.rs`) or a presentation
//! (`slides.rs`); [`Reply::Opened`] says which ([`OpenedKind`]). A drawing of a document
//! is opened as a presentation of one slide (`drawing.rs`).
//!
//! [`Host`] keeps the open sessions of an app and answers the calls. It knows nothing
//! of how messages travel: a Tauri app passes them through Tauri, the development
//! server through a web socket, a test calls [`Host::call`] directly. That is why the
//! four apps and the tests share this one crate.
//!
//! The TypeScript types of the messages are written from the Rust types
//! (`cargo run -p decker-host --example wire`), so the two sides cannot drift apart:
//! see [`wire`].

mod address;
mod assistants;
mod bank;
mod bibliography;
mod chapter;
mod clipboard;
mod compare;
mod comparison;
pub mod diagnosis;
mod drawing;
mod exchange;
mod extensions;
mod files;
mod follow;
pub mod frame;
mod going_on;
mod host;
mod inside;
mod left_at;
mod library;
mod macros;
mod manager;
mod messages;
mod notations;
pub mod pipes;
mod project;
mod questions;
mod reuse;
mod saving;
mod scripting;
mod scripting_slides;
mod sharing;
mod slides;
mod small_views;
mod spelling;
mod spelling_slides;
mod talk;
pub mod typesetter;
mod versions;
pub mod webview;
pub mod wire;
mod word;

pub use address::address_to_open;
pub use chapter::{place_of, OpenedChapter};
pub use clipboard::{LatexFormula, RichCopy};
pub use comparison::Compared;
pub use decker_container::Area;
pub use extensions::{Extension, ExtensionScope, InLanguage, TemplateEntry};
pub use follow::Followed;
pub use host::Host;
pub use inside::OpenedPlace;
pub use macros::{
    random_word, Interpreter, MacroCode, MacroConsent, MacroEntry, MacroExample, MacroList, MacroScope, PythonEntry,
    PythonKind, PythonList, PythonOffer,
};
pub use manager::{
    Citing, Done as ErrandDone, Errand, Gift, ManagerCall, ManagerOptions, ManagerReply, Neighbors, OpenPlace, Shown,
    TextsHere,
};
pub use messages::{Bank, Call, DrawingsAsked, ExportFormat, Now, OpenedKind, OutlineEntry, Push, Reply, SessionId};
pub use notations::{completed as completed_notations, to_import as notations_to_import};
pub use reuse::OtherPresentation;
pub use scripting::{fingerprint, schema_fingerprint, Measures, PROTOCOL};
pub use sharing::Received;
pub use talk::PdfTalk;
pub use versions::{text_in, TextIn, VersionList};
