//! The tools that make, save and close documents, take edits back, and keep versions.
//!
//! What these tools refuse matters as much as what they do, since the person's work is at stake:
//!
//! - `create_document` never replaces a file;
//! - `undo` takes back only the assistant's own steps (`edited::is_own_step`), never the person's;
//! - `restore_version` keeps the state it replaces as a version too;
//! - `close_document` with edits not saved asks what to do with them.
//!
//! When the document is the one in a window of the person (`Desk::is_shown`), the person makes and closes
//! documents, not the assistant.

use decker_doc::Metadata;
use decker_history::{Signer, Version, VersionId, Versions};
use decker_host::{Call, OpenedKind, OpenedPlace, Reply};
use schemars::JsonSchema;
use serde::Deserialize;

use super::edited::is_own_step;
use super::look::{block_text, ROOM};
use super::references::folder_of;
use super::{Effect, Tool};
use crate::access;
use crate::consent::Caller;
use crate::desk::{shown, Desk};
use crate::outcome::{refuse, Answer, Outcome, Stop};

/// How many versions are listed.
const VERSIONS: usize = 30;

/// The arguments of `create_document`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Creating {
    /// The path of the new file: `.dks` for a presentation, `.dkw` for a document.
    document: String,
    /// The title.
    title: String,
    /// The language of a document, as a code: `en-GB`, `fr`. It sets the paper too.
    #[serde(default)]
    language: String,
    /// For a presentation: the path of another (`.dks`, `.dkl`, `.pptx`) whose layouts and
    /// themes it starts with.
    #[serde(default)]
    layouts_from: Option<String>,
}

/// The document a tool works on.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct One {
    /// The path of the document or presentation.
    document: String,
}

/// The arguments of `undo`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Undoing {
    /// The path of the document or presentation.
    document: String,
    /// Whether to make again what was undone, instead of undoing.
    #[serde(default)]
    redo: bool,
}

/// The arguments of `close_document`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Closing {
    /// The path of the document or presentation.
    document: String,
    /// What to do with edits that are not saved.
    #[serde(default)]
    unsaved: Option<Unsaved>,
}

/// What to do with edits that are not saved.
#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Unsaved {
    /// Save them.
    Save,
    /// Lose them.
    Drop,
}

/// The arguments of `versions`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Looking {
    /// The path of the document or presentation.
    document: String,
    /// The id of a version: says what changed since it. Left out: lists the versions.
    #[serde(default)]
    changes_since: Option<String>,
}

/// The arguments of `save_version`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Keeping {
    /// The path of the document or presentation.
    document: String,
    /// What this version is, in a few words: "Before the talk is cut to 10 minutes".
    note: String,
}

/// The arguments of `restore_version`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Restoring {
    /// The path of the document or presentation.
    document: String,
    /// The id of the version, which `versions` lists.
    version: String,
}

/// The tools of this file.
pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "create_document",
            "Create document",
            Effect::Changes,
            "Makes a new document (.dkw) or presentation (.dks) and opens it. It never replaces a file.",
            create,
        ),
        Tool::new(
            "save",
            "Save",
            Effect::Changes,
            "Writes the edits to the file of the document.",
            |desk, caller, asked: One| {
                let opened = desk.find(caller, &asked.document)?;
                save(desk, &opened)?;
                Ok(Outcome::text("Saved."))
            },
        ),
        Tool::new(
            "undo",
            "Undo",
            Effect::Changes,
            "Takes back your last edit, all of one call at a time, or makes it again. It never takes back what the person \
             did.",
            undo,
        ),
        Tool::new(
            "versions",
            "Versions",
            Effect::Reads,
            "Lists the versions kept of a document, or says what changed since one of them.",
            versions,
        ),
        Tool::new(
            "save_version",
            "Save version",
            Effect::Changes,
            "Saves the document and keeps this state as a version to compare with and to come back to. Do it before \
             large changes.",
            keep_version,
        ),
        Tool::new(
            "restore_version",
            "Restore version",
            Effect::Overwrites,
            "Puts the whole document back as it was in a version. The state before is kept as a version too, so this \
             can be taken back the same way. Only when the person asks for it.",
            restore,
        ),
        Tool::new(
            "close_document",
            "Close document",
            Effect::Changes,
            "Closes a document this server opened. With edits that are not saved, say what to do with them.",
            close,
        ),
    ]
}

/// Whom the versions an assistant keeps are signed by.
pub(super) fn signer(caller: &Caller) -> Signer {
    Signer { name: caller.name.clone(), email: String::new() }
}

/// Saves the document and keeps a version of it.
fn keep_version(desk: &Desk, caller: &Caller, asked: Keeping) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    let call = Call::SaveVersion { session: opened.session, note: asked.note, signer: signer(caller) };
    let kept = desk.call(call)?;
    let id = match &kept {
        Reply::Versions(list) => list.versions.first().map(|version| version.id.0.clone()),
        _ => None,
    };
    Ok(Outcome::text(format!("Kept as version {}.", id.unwrap_or_default())))
}

/// Puts a document back as it was in a version.
fn restore(desk: &Desk, caller: &Caller, asked: Restoring) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    let version = VersionId(asked.version);
    desk.call(Call::RestoreVersion { session: opened.session, version, signer: signer(caller) })?;
    Ok(Outcome::text("The document is as it was then. All ids have changed: call `outline`."))
}

/// Makes a new document or presentation, and opens it.
fn create(desk: &Desk, caller: &Caller, asked: Creating) -> Answer {
    if desk.is_shown() {
        return Err(refuse("A new document is made in the app by the person."));
    }
    let path = access::resolve(caller, &asked.document)?;
    let ending = path.extension().map(|end| end.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ending != "dks" && ending != "dkw" {
        return Err(refuse("The path must end in .dks for a presentation or .dkw for a document."));
    }
    access::permit(caller, &path, "make")?;
    if path.exists() {
        return Err(refuse(format!("{} is there already: `open_document` opens it.", shown(caller, &path))));
    }
    let (file, title) = (path.display().to_string(), asked.title);
    let from = asked.layouts_from.map(|from| super::bring::other(caller, &from)).transpose()?;
    if from.is_some() && ending != "dks" {
        return Err(refuse("`layouts_from` is for presentations: the path must end in .dks."));
    }
    desk.call(if let Some(from) = from {
        Call::CreateWithLayouts { path: file, title, layouts: from.display().to_string(), locale: String::new() }
    } else if ending == "dks" {
        Call::CreatePresentation { path: file, title, theme: "Theme".to_string(), locale: String::new() }
    } else {
        Call::Create { path: file, title, locale: asked.language, exam: false, template: None }
    })?;
    desk.find(caller, &asked.document)?;
    Ok(Outcome::text(format!("{} is made and open. `outline` shows what it starts with.", shown(caller, &path))))
}

/// Whether a document has edits that are not saved.
fn is_modified(desk: &Desk, opened: &OpenedPlace) -> Result<bool, Stop> {
    if opened.kind == OpenedKind::Presentation {
        desk.read_presentation(opened.session, |open| open.is_modified())
    } else {
        desk.read_document(opened.session, |open| open.is_modified())
    }
}

/// Saves a document, and makes sure it was.
pub(super) fn save(desk: &Desk, opened: &OpenedPlace) -> Result<(), Stop> {
    desk.call(Call::Save { session: opened.session })?;
    if is_modified(desk, opened)? {
        return Err(refuse("The document could not be saved: its folder cannot be written."));
    }
    Ok(())
}

/// Undoes the last step, or makes it again, when it is the assistant's own.
fn undo(desk: &Desk, caller: &Caller, asked: Undoing) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    let (redo, own) = (asked.redo, caller.clone());
    let word = if redo { "redo" } else { "undo" };
    let allowed = move |step: Option<&str>| match step {
        None => Err(format!("There is nothing to {word}.")),
        Some(step) if is_own_step(&own, step) => Ok(step.to_string()),
        Some(step) => Err(format!("The last step is the person's (\"{step}\"): only they {word} it.")),
    };
    let step = if opened.kind == OpenedKind::Presentation {
        desk.change_presentation(opened.session, move |open| {
            let step = allowed(if redo { open.redo_name() } else { open.undo_name() })?;
            let changed = if redo { open.redo() } else { open.undo() };
            Ok((step, changed.map_err(|error| error.to_string())?))
        })?
    } else {
        desk.change_document(opened.session, move |open| {
            let step = allowed(if redo { open.redo_name() } else { open.undo_name() })?;
            let done = if redo { open.redo(None) } else { open.undo(None) };
            Ok((step, done.map_err(|error| error.to_string())?))
        })?
    };
    Ok(Outcome::text(format!("{} \"{step}\".", if redo { "Made again:" } else { "Undone:" })))
}

/// Closes a document this server opened.
fn close(desk: &Desk, caller: &Caller, asked: Closing) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    if desk.is_shown() {
        return Err(refuse("This document is open in the person's window: they close it."));
    }
    if is_modified(desk, &opened)? {
        match asked.unsaved {
            None => {
                return Err(refuse("There are edits that are not saved: set `unsaved` to \"save\" or \"drop\"."));
            }
            Some(Unsaved::Save) => save(desk, &opened)?,
            Some(Unsaved::Drop) => {
                desk.call(Call::Reload { session: opened.session })?;
            }
        }
    }
    desk.call(Call::Close { session: opened.session })?;
    Ok(Outcome::text("Closed."))
}

/// Lists the versions, or says what changed since one.
fn versions(desk: &Desk, caller: &Caller, asked: Looking) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    if let Some(version) = asked.changes_since {
        return changes(desk, &opened, VersionId(version));
    }
    let Reply::Versions(list) = desk.call(Call::Versions { session: opened.session })? else {
        return Err(refuse("The versions could not be read."));
    };
    if let Some(why) = list.elsewhere {
        return Ok(Outcome::text(format!("The versions of this document are kept elsewhere: {why}")));
    }
    if list.versions.is_empty() {
        return Ok(Outcome::text("No version is kept yet: `save_version` keeps one."));
    }
    let line =
        |version: &Version| format!("{} — {} — {} — {}", version.id.0, version.date, version.author, version.note);
    let mut lines: Vec<String> = list.versions.iter().take(VERSIONS).map(line).collect();
    if list.versions.len() > VERSIONS {
        lines.push(format!("… and {} older.", list.versions.len() - VERSIONS));
    }
    Ok(Outcome::text(lines.join("\n")))
}

/// What changed in a document since a version.
fn changes(desk: &Desk, opened: &OpenedPlace, version: VersionId) -> Answer {
    let folder = folder_of(desk, opened)?;
    let said = |error: decker_history::HistoryError| refuse(error.to_string());
    let kept = Versions::open(&folder).map_err(said)?.ok_or_else(|| refuse("No version is kept yet."))?;
    let slides = opened.kind == OpenedKind::Presentation;
    let name = if slides { decker_session::PRESENTATION_FILE } else { decker_session::DOCUMENT_FILE };
    let earlier = decker_host::text_in(&kept, &version, name).map_err(said)?;
    let earlier = earlier.ok_or_else(|| refuse("There is no such version: `versions` lists them."))?.text;
    let text = if slides {
        desk.read_presentation(opened.session, move |open| {
            let acronyms = open.companions().acronyms();
            let read = decker_slides::format::read(&earlier, &acronyms).map_err(|error| error.to_string())?;
            Ok::<_, String>(slide_changes(&read, open.presentation()))
        })??
    } else {
        desk.read_document(opened.session, move |open| {
            let acronyms = open.companions().acronyms();
            let read = decker_doc::format::read(&earlier, &acronyms).map_err(|error| error.to_string())?;
            let marked = decker_doc::diff(&read, open.document(), &decker_doc::edit::Stamp::default());
            Ok::<_, String>(block_changes(&marked, &read.meta, &open.document().meta))
        })??
    };
    Ok(Outcome::text(text))
}

/// The blocks of a comparison that differ, as `read` shows them: words that were added are
/// marked `{.insertion …}`, words that were removed `{.deletion …}`.
fn block_changes(marked: &decker_doc::Document, before: &Metadata, after: &Metadata) -> String {
    let mut out = String::new();
    if before != after {
        out.push_str("The title block changed.\n\n");
    }
    for block in marked.blocks() {
        let text = block_text(block);
        let changed = block.attrs.revision.is_some() || text.contains("{.insertion") || text.contains("{.deletion");
        if !changed {
            continue;
        }
        if out.len() + text.len() > ROOM {
            out.push_str("… and more after this.");
            break;
        }
        // The ids are those of the comparison, not of the document.
        let text = text.split_once("] ").map_or(text.as_str(), |(_, text)| text);
        let mark = match block.attrs.revision.as_ref().map(|revision| revision.change) {
            Some(decker_text::Change::Inserted) => "Added: ",
            Some(decker_text::Change::Deleted) => "Removed: ",
            None => "Changed: ",
        };
        out.push_str(&format!("{mark}{text}\n\n"));
    }
    if out.is_empty() {
        return "Nothing changed since.".to_string();
    }
    out.trim_end().to_string()
}

/// The slides that differ between two states of a presentation. Ids are not kept in the file:
/// slides are matched by what they hold, then by their titles.
fn slide_changes(before: &decker_slides::Presentation, after: &decker_slides::Presentation) -> String {
    let seen = |slide: &decker_slides::Slide| {
        let mut fields = decker_slides::format::slide_fields(slide);
        let elements: Vec<serde_json::Value> =
            slide.elements.iter().map(decker_slides::format::element_fields).map(without_id).collect();
        fields["elements"] = elements.into();
        without_id(fields)
    };
    let old: Vec<_> = before.slides().iter().map(|slide| (slide.title(), seen(slide))).collect();
    let new: Vec<_> = after.slides().iter().map(|slide| (slide.title(), seen(slide))).collect();
    let mut lines = Vec::new();
    for (rank, (title, content)) in new.iter().enumerate() {
        if old.iter().any(|(_, was)| was == content) {
            continue;
        }
        let was = old.iter().any(|(known, was)| known == title && !new.iter().any(|(_, now)| now == was));
        lines.push(format!("{} slide {}: {title}", if was { "Changed" } else { "Added" }, rank + 1));
    }
    for (rank, (title, content)) in old.iter().enumerate() {
        if !new.iter().any(|(now, is)| is == content || now == title) {
            lines.push(format!("Removed: {title} (it was slide {})", rank + 1));
        }
    }
    if lines.is_empty() {
        return "Nothing changed since, but perhaps the order or the design.".to_string();
    }
    lines.join("\n")
}

/// Fields without the ids, which differ each time a file is read.
fn without_id(mut fields: serde_json::Value) -> serde_json::Value {
    if let Some(fields) = fields.as_object_mut() {
        fields.remove("id");
        if let Some(serde_json::Value::Array(held)) = fields.get_mut("elements") {
            for one in held {
                *one = without_id(one.take());
            }
        }
    }
    fields
}
