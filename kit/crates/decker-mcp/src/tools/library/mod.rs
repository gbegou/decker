//! The tools for the person's libraries: their `.bib` file and their notation file, whether a
//! document is open or not.
//!
//! An assistant reads a library and the papers attached to it, and proposes: an entry, values
//! of fields, a summary, a notation. It never writes in a library. What it proposes waits in the
//! library's window until the person takes it, field by field ([`decker_session::Proposals`]).
//! So these tools need no question for a change; they need one to read a file the person did not
//! name (another library than theirs, a PDF to attach).
//!
//! | File | Tools |
//! |---|---|
//! | `mod.rs` | finding the library; `research_profile` |
//! | `read.rs` | `search_library`, `read_entries`, `read_paper` |
//! | `propose.rs` | `propose_entry`, `propose_notation` |

mod propose;
mod read;

use std::path::PathBuf;

use decker_science::bib::{count_keywords, near_duplicates};
use decker_session::{LibraryKind, OpenLibrary, Profile, Settings};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{Effect, Tool};
use crate::access;
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{refuse, Outcome, Stop};

/// How many keywords are listed.
const KEYWORDS: usize = 400;

/// The tools of this folder.
pub(super) fn tools() -> Vec<Tool> {
    let mut tools = read::tools();
    tools.push(Tool::new(
        "research_profile",
        "Read research profile",
        Effect::Reads,
        "What the person looks for in a paper, in their words, and the keywords of their library. Read it before \
         you write a summary or propose keywords.",
        |desk: &Desk, caller: &Caller, asked: Which| {
            let profile = desk.host().library_settings().profile();
            // Without a library there are no keywords, and the profile is still there.
            let library = opened(desk, caller, asked.library.as_deref(), LibraryKind::Bibliography);
            Ok(Outcome::text(described(&profile, library.as_ref().ok())))
        },
    ));
    tools.extend(propose::tools());
    tools
}

/// Which library.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Which {
    /// A library file; the person's own when left out.
    #[serde(default)]
    library: Option<String>,
}

/// The library a tool is about: a file, or the person's own, which needs no question since they
/// named it in decker themselves.
fn opened(desk: &Desk, caller: &Caller, library: Option<&str>, kind: LibraryKind) -> Result<OpenLibrary, Stop> {
    let own = desk.host().library_settings().library(kind);
    let path: PathBuf = match library.map(str::trim).filter(|written| !written.is_empty()) {
        Some(written) => {
            let path = access::resolve(caller, written)?;
            if own.as_ref().and_then(|own| decker_session::existing_path(own).ok()).as_ref() != Some(&path) {
                access::permit(caller, &path, "read the library")?;
            }
            path
        }
        None => own.ok_or_else(|| {
            refuse(
                "The person has not chosen a library yet. They can in decker Library; or give `library`, the path of a \
                 .bib file.",
            )
        })?,
    };
    Ok(OpenLibrary::open(&path, kind)?)
}

/// The profile and the keywords, in words.
pub(crate) fn described(profile: &Profile, library: Option<&OpenLibrary>) -> String {
    let mut text = if profile.text.is_empty() {
        "The person has not written a research profile (decker Library, Research profile). Ask them what they look \
         for if it matters, or write a summary that any researcher of the field could use."
            .to_string()
    } else {
        format!("What the person looks for in a paper:\n\n{}", profile.text)
    };
    for focus in &profile.focus {
        text.push_str(&format!("\n\nFor papers about \"{}\": {}", focus.keyword, focus.text));
    }
    let Some(source) = library.and_then(OpenLibrary::bibliography) else { return text };
    let counts = count_keywords(source.entries());
    let listed: Vec<String> =
        counts.iter().take(KEYWORDS).map(|(keyword, count)| format!("{keyword} ({count})")).collect();
    if listed.is_empty() {
        text.push_str("\n\nThe library has no keywords yet.");
    } else {
        text.push_str(&format!(
            "\n\nThe keywords of the library, with how many entries have each: {}.",
            listed.join(", ")
        ));
    }
    let alike: Vec<String> = near_duplicates(&counts).iter().map(|group| group.join(" / ")).collect();
    if !alike.is_empty() {
        text.push_str(&format!("\nWritten in several ways (the first is the most used): {}.", alike.join("; ")));
    }
    text
}

/// The settings that name the libraries and hold the proposals.
fn settings(desk: &Desk) -> Settings {
    desk.host().library_settings()
}
