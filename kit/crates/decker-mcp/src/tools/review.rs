//! The tools of review: reading what the person and others said, and answering.
//!
//! There is no tool to accept or refuse a change: that is the person's part. An assistant that
//! wants a proposal of its own away takes the step back with `undo`, or proposes again.

use decker_doc::edit::{Command, Scope, Span};
use decker_doc::{BlockId, Comment, CommentId, Document, Message, ProposedField};
use decker_host::{OpenedKind, OpenedPlace};
use decker_slides::edit::ReviewCommand;
use decker_slides::{CommentOn, ElementId, Presentation, Proposed, SlideId};
use decker_text::Change;
use schemars::JsonSchema;
use serde::Deserialize;

use super::edited::step_name;
use super::{Effect, Tool};
use crate::consent::Caller;
use crate::desk::Desk;
use crate::outcome::{refuse, Answer, Outcome};

/// The arguments of `read_review`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Reviewing {
    /// The path of the document or presentation.
    document: String,
    /// Whether to list the comments that are dealt with too.
    #[serde(default)]
    resolved: bool,
}

/// The arguments of `comment`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Commenting {
    /// The path of the document or presentation.
    document: String,
    /// What to say, in plain words.
    #[serde(default)]
    text: String,
    /// The number of a comment to answer; left out for a new comment.
    #[serde(default)]
    reply_to: Option<u64>,
    /// With `reply_to`: whether the comment is now dealt with.
    #[serde(default)]
    resolved: Option<bool>,
    /// For a new comment, the id of what it is about: a block, a slide or an element. Left out,
    /// it is about the whole presentation.
    #[serde(default)]
    on: Option<u64>,
    /// For a new comment on a block: the words of it that it is about. Left out: all of it.
    #[serde(default)]
    words: Option<String>,
}

/// The tools of this file.
pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "read_review",
            "Read comments",
            Effect::Reads,
            "Lists the comments with their numbers, what each is about and its answers, and the changes that wait \
             for the person to accept or reject them.",
            |desk, caller, asked: Reviewing| {
                let opened = desk.find(caller, &asked.document)?;
                let all = asked.resolved;
                let lines = if opened.kind == OpenedKind::Presentation {
                    desk.read_presentation(opened.session, move |open| on_slides(open.presentation(), all))?
                } else {
                    desk.read_document(opened.session, move |open| in_document(open.document(), all))?
                };
                if lines.is_empty() {
                    return Ok(Outcome::text("There is nothing to review: no open comment, no change that waits."));
                }
                Ok(Outcome::text(lines.join("\n")))
            },
        ),
        Tool::new(
            "comment",
            "Comment",
            Effect::Changes,
            "Adds a comment on a block, a slide or an element, or answers one (`reply_to`) and marks it as resolved. \
             Comments are for the person: they are never printed.",
            comment,
        ),
    ]
}

/// What is said of a proposal that can only be rejected.
const LATE: &str = " (it no longer applies: what it changes was changed since)";

/// A comment in a few lines, after what it is about.
fn told(comment: &Comment, about: &str) -> String {
    let said = |message: &Message| format!("{}: {}", signed(&message.author), message.text);
    let done = if comment.resolved { ", resolved" } else { "" };
    let mut lines = vec![format!("Comment {} on {about}{done} — {}", comment.id.0, said(&comment.note))];
    lines.extend(comment.replies.iter().map(|reply| format!("  answered by {}", said(reply))));
    lines.join("\n")
}

/// A name, or what stands for one that is not known.
fn signed(author: &str) -> &str {
    if author.is_empty() {
        "someone"
    } else {
        author
    }
}

/// What there is to review in a document.
fn in_document(document: &Document, all: bool) -> Vec<String> {
    let review = decker_doc::review(document);
    let comments = review.comments.iter().filter(|placed| all || !placed.comment.resolved).map(|placed| {
        let about = match &placed.span {
            Some(span) => format!("[{}] \"{}\"", span.block.0, placed.quoted),
            None => "words that are gone".to_string(),
        };
        told(&placed.comment, &about)
    });
    let mut lines: Vec<String> = comments.collect();
    lines.extend(review.layouts.iter().map(|one| {
        let (proposal, late) = (&one.proposal, if one.stale { LATE } else { "" });
        let (fields, by) = (all_in_words(&proposal.changes), signed(&proposal.author));
        format!("Waits: the layout to be changed ({fields}), by {by}: \"{}\"{late}", proposal.label)
    }));
    lines.extend(review.differences.iter().map(|shown| {
        let one = &shown.difference;
        let theirs = one.theirs.as_deref().map_or("deleted", str::trim);
        let by = signed(&one.author);
        if one.proposed {
            return format!("Waits: the title block to be changed by {by}: {theirs}");
        }
        format!("Waits for a choice of the person, number {}: {} changed otherwise by {by}: {theirs}", one.id, one.name)
    }));
    lines.extend(review.changes.iter().map(|change| {
        let block = match &change.scope {
            Scope::Span(span) => span.block.0,
            Scope::Block(id) => id.0,
            Scope::All | Scope::Layout(_) | Scope::Difference(_) => 0,
        };
        let what = if change.revision.change == Change::Inserted { "added" } else { "removed" };
        format!("Waits: [{block}] {what} by {}: \"{}\"", signed(&change.revision.author), change.words)
    }));
    lines
}

/// What there is to review in a presentation.
fn on_slides(presentation: &Presentation, all: bool) -> Vec<String> {
    let review = &presentation.review;
    let comments = review.comments.iter().filter(|one| all || !one.comment.resolved);
    let mut lines: Vec<String> =
        comments.map(|one| told(&one.comment, &about_in_words(presentation, one.on))).collect();
    let (_, stale) = presentation.as_proposed();
    lines.extend(review.proposals.iter().map(|proposal| {
        let about = proposal.what.slide().map_or(String::new(), |id| {
            let rank = presentation.slide_index(id).map_or(String::new(), |rank| format!("slide {} ", rank + 1));
            format!("{rank}[{}] ", id.0)
        });
        let what = match &proposal.what {
            Proposed::Add { .. } => "a new slide",
            Proposed::Remove { .. } => "to be removed",
            Proposed::Change { .. } => "to be changed",
            Proposed::Move { .. } => "to be moved",
            Proposed::Design { name, changes } => {
                &format!("the design \"{name}\" to be changed ({})", all_in_words(changes))
            }
            Proposed::Head { changes } => &format!("the title block to be changed ({})", all_in_words(changes)),
        };
        let late = if stale.contains(&proposal.id) { LATE } else { "" };
        format!("Waits: {about}{what}, by {}: \"{}\"{late}", signed(&proposal.author), proposal.label)
    }));
    lines
}

/// Fields with the values they would have, as the tools that change them take them.
fn all_in_words(changes: &[ProposedField]) -> String {
    let one = |change: &ProposedField| {
        let to = change.to.as_ref().map_or_else(|| "nothing".to_string(), ToString::to_string);
        format!("{}: {to}", change.path.join("."))
    };
    changes.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// What a comment is about, in words, with its id.
fn about_in_words(presentation: &Presentation, on: CommentOn) -> String {
    let Some(slide) = on.slide else { return "the whole presentation".to_string() };
    let Some(rank) = presentation.slide_index(slide) else { return "a slide that is gone".to_string() };
    match on.element.map(|id| (id, presentation.element(id))) {
        Some((id, Some(element))) => format!("[{}] {} on slide {}", id.0, element.label(), rank + 1),
        Some((_, None)) => format!("something that is gone from slide {} [{}]", rank + 1, slide.0),
        None => format!("slide {} [{}]", rank + 1, slide.0),
    }
}

/// Adds a comment, or answers one.
fn comment(desk: &Desk, caller: &Caller, asked: Commenting) -> Answer {
    let opened = desk.find(caller, &asked.document)?;
    if asked.text.trim().is_empty() && (asked.reply_to.is_none() || asked.resolved.is_none()) {
        return Err(refuse("Say something in `text`."));
    }
    let step = step_name(caller, if asked.reply_to.is_some() { "answer a comment" } else { "comment" });
    if opened.kind == OpenedKind::Presentation {
        comment_slides(desk, caller, &opened, asked, step)
    } else {
        comment_document(desk, caller, &opened, asked, step)
    }
}

/// Does the work of [`comment`] on a presentation.
fn comment_slides(desk: &Desk, caller: &Caller, opened: &OpenedPlace, asked: Commenting, step: String) -> Answer {
    let author = caller.name.clone();
    desk.change_presentation(opened.session, move |open| {
        let mut commands = Vec::new();
        if let Some(id) = asked.reply_to.map(CommentId) {
            if !asked.text.trim().is_empty() {
                commands.push(ReviewCommand::Reply { id, words: asked.text });
            }
            commands.extend(asked.resolved.map(|resolved| ReviewCommand::SetResolved { id, resolved }));
        } else {
            let on = place_of(open.presentation(), asked.on)?;
            commands.push(ReviewCommand::Comment { on, words: asked.text });
        }
        open.review_signed(&step, commands, &author).map_err(|error| error.to_string())?;
        Ok(((), true))
    })?;
    Ok(Outcome::text("Done: the person sees it in the review panel. Call `save` to keep it in the file."))
}

/// What an id of a presentation stands for.
fn place_of(presentation: &Presentation, id: Option<u64>) -> Result<CommentOn, String> {
    let Some(id) = id else { return Ok(CommentOn::default()) };
    if presentation.slide(SlideId(id)).is_some() {
        return Ok(CommentOn { slide: Some(SlideId(id)), element: None });
    }
    let element = ElementId(id);
    let holds = |slide: &&decker_slides::Slide| slide.elements.iter().any(|own| own.ids().contains(&element));
    let slide = presentation.slides().iter().find(holds);
    let slide = slide.ok_or_else(|| format!("There is no slide and no element {id}. `outline` lists the slides."))?;
    Ok(CommentOn { slide: Some(slide.id), element: Some(element) })
}

/// Does the work of [`comment`] on a document.
fn comment_document(desk: &Desk, caller: &Caller, opened: &OpenedPlace, asked: Commenting, step: String) -> Answer {
    let author = caller.name.clone();
    desk.change_document(opened.session, move |open| {
        let mut commands = Vec::new();
        if let Some(id) = asked.reply_to.map(CommentId) {
            if !asked.text.trim().is_empty() {
                commands.push(Command::Reply { id, words: asked.text });
            }
            commands.extend(asked.resolved.map(|resolved| Command::SetResolved { id, resolved }));
        } else {
            let on = asked.on.ok_or("Give the id of a block in `on`.")?;
            let span = passage(open.document(), BlockId(on), asked.words.as_deref())?;
            commands.push(Command::AddComment { span, words: asked.text });
        }
        let done = open.review_signed(&step, commands, &author).map_err(|error| error.to_string())?;
        Ok(((), done))
    })?;
    Ok(Outcome::text("Done: the person sees it in the review panel. Call `save` to keep it in the file."))
}

/// The stretch of a block some words are, or its whole first text.
fn passage(document: &Document, id: BlockId, words: Option<&str>) -> Result<Span, String> {
    let block = document.block(id).ok_or_else(|| super::look::no_block(id.0))?;
    let parts = block.kind.parts();
    let Some(words) = words.map(str::trim).filter(|words| !words.is_empty()) else {
        let part = parts.first().ok_or("This block has no text to comment on: comment on the one before it.")?;
        let end = block.kind.text(part).map_or(0, decker_text::Text::len);
        return Ok(Span { block: id, part: part.clone(), start: 0, end });
    };
    for part in parts {
        let Some(plain) = block.kind.text(&part).map(decker_text::Text::to_plain) else { continue };
        if let Some(at) = plain.find(words) {
            // A plain text has one letter for each place of the text.
            let start = plain[..at].chars().count();
            return Ok(Span { block: id, part, start, end: start + words.chars().count() });
        }
    }
    Err(format!("Block {} does not say \"{words}\" in plain words: leave `words` out to comment on all of it.", id.0))
}
