//! `decker review`: what waits for a decision, and the decision.
//!
//! ```text
//! $ decker review report
//! Ben added "very"
//! choice 2: smith2020, changed by Ben too
//!   yours:  @article{smith2020, year = {2020}}
//!   theirs: @article{smith2020, year = {2021}}
//! $ decker review report --keep theirs --choice 2
//! ```

use std::path::PathBuf;

use decker_doc::edit::{Command, Decision, Scope};
use decker_doc::{Review, ShownDifference, TrackedChange};
use decker_host::Call;
use decker_session::Keep;
use decker_text::Change;
use decker_words::told;

use super::open::{Opened, Who};
use crate::report::counted;

/// The arguments of `decker review`.
#[derive(clap::Args)]
pub struct ReviewArguments {
    /// Document: a `.dkw` file or a folder
    document: PathBuf,
    /// Accept all the tracked changes and proposals
    #[arg(long, conflicts_with = "reject")]
    accept: bool,
    /// Reject all the tracked changes and proposals
    #[arg(long)]
    reject: bool,
    /// Where you both changed something outside the text, keep this one
    #[arg(long, value_enum, value_name = "WHICH")]
    keep: Option<Which>,
    /// With `--keep`, the number of one choice [default: all of them]
    #[arg(long, value_name = "NUMBER", requires = "keep")]
    choice: Option<u64>,
    /// Who runs it.
    #[command(flatten)]
    who: Who,
}

/// What `decker review --keep` keeps.
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Which {
    /// Yours.
    Mine,
    /// Your co-author's, in place of yours.
    Theirs,
    /// Both, theirs under another name.
    Both,
}

/// Runs the command.
pub fn run(arguments: &ReviewArguments) -> Result<(), String> {
    let opened = Opened::document(&arguments.document, &arguments.who)?;
    let read = || opened.with(opened.session, |open| (open.review(), None));
    let decision = match (arguments.accept, arguments.reject) {
        (true, _) => Some(Decision::Accept),
        (_, true) => Some(Decision::Reject),
        _ => None,
    };
    if let Some(decision) = decision {
        let command = Box::new(Command::Decide { scope: Scope::All, decision });
        opened.call(Call::Run { session: opened.session, command, before: None })?;
    }
    if let Some(which) = arguments.keep {
        let waiting = read()?.differences.into_iter().map(|one| one.difference).filter(|one| !one.proposed);
        let chosen: Vec<u64> =
            waiting.map(|one| one.id).filter(|id| arguments.choice.is_none_or(|choice| choice == *id)).collect();
        if let Some(choice) = arguments.choice.filter(|_| chosen.is_empty()) {
            return Err(format!("There is no choice {choice}. `decker review` lists them."));
        }
        let keep = match which {
            Which::Mine => Keep::Mine,
            Which::Theirs => Keep::Theirs,
            Which::Both => Keep::Both,
        };
        for difference in chosen {
            opened.call(Call::Choose { session: opened.session, difference, keep })?;
        }
    }
    if decision.is_some() || arguments.keep.is_some() {
        opened.save()?;
    }
    lines(&read()?).iter().for_each(|line| println!("{line}"));
    Ok(())
}

/// What waits in a document, a line or more for each.
pub(super) fn lines(review: &Review) -> Vec<String> {
    let mut lines: Vec<String> = review.changes.iter().map(change_in_words).collect();
    lines.extend(
        review.layouts.iter().map(|one| told(&format!("{} proposes: {}", one.proposal.author, one.proposal.label))),
    );
    for shown in &review.differences {
        lines.extend(difference_in_words(shown));
    }
    let open = review.comments.iter().filter(|one| !one.comment.resolved);
    lines.extend(open.map(|one| {
        let (note, about) =
            (&one.comment.note, if one.quoted.is_empty() { "words that are gone" } else { &one.quoted });
        told(&format!("{} comments on \"{about}\": {}", note.author, note.text))
    }));
    if lines.is_empty() {
        lines.push(told("Nothing to review."));
    } else {
        let waiting = review.changes.len() + review.layouts.len() + review.differences.len();
        lines.push(counted(waiting, "{count} change to decide", "{count} changes to decide"));
    }
    lines
}

/// A tracked change on one line.
pub(super) fn change_in_words(change: &TrackedChange) -> String {
    let author = if change.revision.author.is_empty() { &told("Someone") } else { &change.revision.author };
    let words = &change.words;
    told(&match change.revision.change {
        Change::Inserted => format!("{author} added \"{words}\""),
        Change::Deleted => format!("{author} removed \"{words}\""),
    })
}

/// Something changed outside the text, with both sides.
fn difference_in_words(shown: &ShownDifference) -> Vec<String> {
    let one = &shown.difference;
    let side = |text: Option<&str>| text.map_or_else(|| told("(none)"), |text| text.trim().replace('\n', " "));
    let (ours, theirs) = (side(shown.ours.as_deref()), side(one.theirs.as_deref()));
    if one.proposed {
        return vec![told(&format!("{} proposes: {theirs}", one.author)), format!("  {:<7} {ours}", told("now:"))];
    }
    let ours = if one.of == decker_doc::DifferenceOf::File { one.name.clone() } else { ours };
    vec![
        told(&format!("choice {}: {}, which {} changed too", one.id, one.name, one.author)),
        format!("  {:<7} {ours}", told("yours:")),
        format!("  {:<7} {theirs}", told("theirs:")),
    ]
}
