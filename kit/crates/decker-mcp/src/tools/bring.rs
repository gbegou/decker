//! The tool that takes slides, or the formatting, of another presentation.
//!
//! The other presentation is only read, and the pictures, the notations and the entries its
//! slides use come along (see `decker-session`, `slides/reuse.rs`). It takes files from another
//! place, so the path is asked about like any other outside the folders given.

use std::path::PathBuf;

use decker_host::OpenedKind;
use decker_session::{Carried, OpenPresentation};
use decker_slides::{BroughtFormatting, SlideId};
use schemars::JsonSchema;
use serde::Deserialize;

use super::edit_slides::compared;
use super::edited::{step_name, Edited};
use super::slides_read::no_slide;
use super::{Effect, Tool};
use crate::access;
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{refuse, Answer, Outcome, Stop};

/// The arguments of `bring_slides`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Bringing {
    /// The path of the presentation to add to.
    document: String,
    /// A few words that say what this does, for the person's Edit menu.
    label: String,
    /// The path of the other presentation: `.dks`, a folder, `.pptx`, or `.dkl` (layouts only).
    from: String,
    /// The numbers of the slides to take, from 1, as `outline` counts them. Left out: no slide,
    /// but its layouts and themes, which replace those of the same names here.
    #[serde(default)]
    slides: Option<Vec<usize>>,
    /// The id of the slide they go after; left out for the end.
    #[serde(default)]
    after: Option<u64>,
    /// Whether the slides keep their source formatting, instead of taking the layouts here. A
    /// slide whose layout has no namesake here keeps it anyway.
    #[serde(default)]
    keep_formatting: bool,
}

/// The tool.
pub(super) fn tool() -> Tool {
    Tool::new(
        "bring_slides",
        "Reuse slides",
        Effect::Changes,
        "Copies slides of another presentation into this one with their pictures, notations and bibliography \
         entries, or only its layouts and themes. One step the person can undo.",
        bring,
    )
    .answering::<Edited>()
}

/// The full path of another presentation to take from, once it may be read.
pub(super) fn other(caller: &Caller, written: &str) -> Result<PathBuf, Stop> {
    let path = access::resolve(caller, written)?;
    access::permit(caller, &path, "take slides from")?;
    Ok(path)
}

/// Brings what was asked.
fn bring(desk: &Desk, caller: &Caller, asked: Bringing) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    if opened.kind != OpenedKind::Presentation {
        return Err(refuse("This is a document: it has no slides."));
    }
    let from = other(caller, &asked.from)?;
    let (step, own) = (step_name(caller, &asked.label), caller.propose);
    let (edited, carried) = desk.change_presentation_from(opened.session, &from, move |open, other| {
        if own || open.presentation().meta.track_changes {
            return Err("This server only proposes changes, and slides of another presentation cannot be proposed: \
             ask the person to use Reuse slides in decker Stage."
                .to_string());
        }
        let before = open.presentation().clone();
        let carried = brought(open, other, &step, &asked)?;
        Ok((Edited { step, ..compared(&before, open.presentation()) }, carried))
    })?;
    let mut edited = edited.finished(desk, &opened)?;
    edited.next = [problems(&carried), edited.next].concat();
    Ok(Outcome::data(&edited))
}

/// Does the work of [`bring`] on the two presentations.
fn brought(
    open: &mut OpenPresentation,
    other: &OpenPresentation,
    step: &str,
    asked: &Bringing,
) -> Result<Carried, String> {
    let Some(numbers) = &asked.slides else {
        return open.apply_layouts_named(step, other).map_err(|error| error.to_string());
    };
    let there = other.presentation().slides();
    if numbers.is_empty() || numbers.iter().any(|number| *number == 0 || *number > there.len()) {
        let titles = there.iter().enumerate().map(|(rank, slide)| format!("{}. {}", rank + 1, slide.title()));
        return Err(format!("The slides of the other presentation are: {}", titles.collect::<Vec<_>>().join("; ")));
    }
    if let Some(after) = asked.after.filter(|after| open.presentation().slide(SlideId(*after)).is_none()) {
        return Err(no_slide(after));
    }
    let ranks: Vec<usize> = numbers.iter().map(|number| number - 1).collect();
    let formatting = if asked.keep_formatting { BroughtFormatting::Theirs } else { BroughtFormatting::Ours };
    open.bring_named(step, other, &ranks, formatting, asked.after.map(SlideId)).map_err(|error| error.to_string())
}

/// What did not come along as it was, in sentences; empty when everything did.
fn problems(carried: &Carried) -> String {
    let say = |names: &[String], what: &str| {
        if names.is_empty() {
            String::new()
        } else {
            format!("{what}: {}. ", names.join(", "))
        }
    };
    let kept = if carried.kept == 0 {
        String::new()
    } else {
        let names = carried.layouts.join(", ");
        format!(
            "{} of the slides kept their formatting, for want of layouts here of these names: {names}. ",
            carried.kept
        )
    };
    [
        kept,
        say(&carried.missing, "These files were not found beside the other presentation"),
        say(&carried.notations, "These notations mean something else here, and what they mean here is used"),
        say(
            &carried.definitions,
            "These Typst definitions did not come, and may be added to the `preamble` with `change_presentation`",
        ),
    ]
    .concat()
}
