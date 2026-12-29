//! The tools for a document shared with co-authors: receiving, sending, settling, starting from a shared copy.
//!
//! Where a document is shared is said by the person, in the app or at the command line: an assistant that a document
//! misled could otherwise send it to anybody. It asks before it sends, too.

use decker_history::Access;
use decker_host::{Call, OpenedKind, OpenedPlace, Received, Reply};
use decker_session::Keep;
use schemars::JsonSchema;
use serde::Deserialize;

use super::edited::step_name;
use super::keep::{save, signer};
use super::{Effect, Tool};
use crate::access;
use crate::consent::{Caller, Permission};
use crate::desk::{shown, Desk};
use crate::outcome::{refuse, Answer, Outcome, Stop};

/// What is said when the shared place asks who is there: a token is never an assistant's to handle.
const NEEDS_KEY: &str =
    "The shared place asks the person to sign in. Ask them to do it in the Versions panel of decker \
                         Write, or with `decker send` or `decker receive`.";

/// The arguments of `send_changes`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Sending {
    /// The path of the document.
    document: String,
}

/// The arguments of `receive_changes`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Receiving {
    /// The path of the document.
    document: String,
    /// The path of a Word file a co-author sent back, to merge it instead of asking the shared place.
    #[serde(default)]
    word_file: Option<String>,
}

/// The arguments of `settle_difference`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Settling {
    /// The path of the document.
    document: String,
    /// The number of the choice, which `read_review` gives.
    choice: u64,
    /// What to keep.
    keep: Kept,
}

/// What is kept of two versions of a thing.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Kept {
    /// The person's.
    Mine,
    /// The co-author's, in its place.
    Theirs,
    /// Both, the co-author's under another name.
    Both,
}

/// The arguments of `join_document`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Joining {
    /// The shared folder or the address of the repository, as the person gave it.
    place: String,
    /// The path of the copy to make, ending in .dkw.
    document: String,
}

/// The tools of this file.
pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "receive_changes",
            "Receive changes",
            Effect::Shares,
            "Brings in what the co-authors sent, or a Word file they sent back, as tracked changes under their names. \
             What was there is kept as a version.",
            receive,
        ),
        Tool::new(
            "send_changes",
            "Send changes",
            Effect::Shares,
            "Sends the document to its co-authors, through the place the person chose. Only when the person asks.",
            send,
        ),
        Tool::new(
            "settle_difference",
            "Settle difference",
            Effect::Changes,
            "Chooses between the person's and a co-author's version of an entry, a notation, a file or a line of the \
             title block that both changed. Only as the person says.",
            settle,
        ),
        Tool::new(
            "join_document",
            "Join shared document",
            Effect::Shares,
            "Makes a copy of a document that somebody shares, and opens it.",
            join,
        ),
    ]
}

/// The document of a tool; a presentation is not shared.
fn found(desk: &Desk, caller: &Caller, document: &str) -> Result<OpenedPlace, Stop> {
    let opened = desk.find(caller, document)?;
    if opened.kind == OpenedKind::Presentation {
        return Err(refuse("Only documents are shared, not presentations."));
    }
    Ok(opened)
}

/// Sends the document.
fn send(desk: &Desk, caller: &Caller, asked: Sending) -> Answer {
    let opened = found(desk, caller, &asked.document)?;
    let Reply::Versions(list) = desk.call(Call::Versions { session: opened.session })? else {
        return Err(refuse("The versions could not be read."));
    };
    let place = list.shared.ok_or_else(|| {
        refuse("This document is not shared. The person chooses where, in the Versions panel or with `decker share`.")
    })?;
    let name = shown(caller, &opened.place);
    caller.permit(
        Permission::Share,
        format!("send {} to {place}", opened.place.display()),
        format!("Allow {} to send {name} to {place}?", caller.name),
    )?;
    let call = Call::Send { session: opened.session, key: Access::default(), signer: signer(caller) };
    match desk.call(call)? {
        Reply::NeedsKey => Err(refuse(NEEDS_KEY)),
        _ => Ok(Outcome::text(format!("Sent to {place}."))),
    }
}

/// Brings in what the co-authors changed.
fn receive(desk: &Desk, caller: &Caller, asked: Receiving) -> Answer {
    let opened = found(desk, caller, &asked.document)?;
    let session = opened.session;
    if let Some(file) = asked.word_file {
        let path = access::resolve(caller, &file)?;
        access::permit(caller, &path, "read")?;
        let call = Call::MergeWord { session, path: path.display().to_string(), signer: signer(caller) };
        let Reply::Merged(merged) = desk.call(call)? else {
            return Err(refuse("The Word file could not be merged."));
        };
        save(desk, &opened)?;
        let problems: Vec<String> = merged.problems.iter().map(|problem| format!("- {}", problem.message)).collect();
        let merged = *merged;
        let brought = Received {
            from: Some(merged.from),
            to_review: merged.to_review,
            conflicts: merged.conflicts,
            same_sentence: merged.same_sentence,
            moved: merged.moved,
            differences: merged.differences,
            told_apart: merged.told_apart,
            ..Received::default()
        };
        return Ok(Outcome::text([told(&brought), problems.join("\n")].join("\n").trim_end().to_string()));
    }
    let call = Call::Receive { session, key: Access::default(), signer: signer(caller) };
    match desk.call(call)? {
        Reply::NeedsKey => Err(refuse(NEEDS_KEY)),
        Reply::Received(received) => Ok(Outcome::text(told(&received))),
        _ => Err(refuse("The changes could not be received.")),
    }
}

/// What a merge brought, in lines.
fn told(received: &Received) -> String {
    let Some(from) = &received.from else { return String::from("The co-authors sent nothing new.") };
    let mut lines = vec![format!(
        "Received from {from}. {} tracked changes wait for the person to accept or reject them, {} of them where both \
         changed the same words.",
        received.to_review, received.conflicts
    )];
    if received.same_sentence > 0 {
        lines.push(format!("{} sentences were changed by both: read them again.", received.same_sentence));
    }
    if received.differences > 0 {
        lines.push(format!(
            "{} choices wait outside the text: `read_review` lists them, `settle_difference` makes them.",
            received.differences
        ));
    }
    lines.extend(received.moved.iter().map(|moved| format!("{moved}.")));
    lines.extend(received.told_apart.iter().map(|(theirs, here)| format!("Their {theirs} is {here} here.")));
    lines.join("\n")
}

/// Chooses between two versions of a thing.
fn settle(desk: &Desk, caller: &Caller, asked: Settling) -> Answer {
    let opened = found(desk, caller, &asked.document)?;
    if caller.propose {
        return Err(refuse("This server only proposes changes: the person makes this choice."));
    }
    let id = asked.choice;
    let waits = desk.read_document(opened.session, move |open| {
        open.document().differences.iter().find(|one| one.id == id).map(|one| one.proposed)
    })?;
    match waits {
        None => return Err(refuse(format!("There is no choice {id}: `read_review` lists them."))),
        Some(true) => return Err(refuse("This is a proposal: only the person accepts or rejects it.")),
        Some(false) => {}
    }
    let keep = match asked.keep {
        Kept::Mine => Keep::Mine,
        Kept::Theirs => Keep::Theirs,
        Kept::Both => Keep::Both,
    };
    let step = step_name(caller, "settle a difference");
    desk.change_document(opened.session, move |open| {
        let done = open.choose_named(&step, id, keep).map_err(|error| error.to_string())?;
        Ok(((), done))
    })?;
    Ok(Outcome::text("Done. Call `save` to keep it in the file."))
}

/// Makes a copy of a shared document, and opens it.
fn join(desk: &Desk, caller: &Caller, asked: Joining) -> Answer {
    if desk.is_shown() {
        return Err(refuse("The person joins a shared document in the app, on the start screen."));
    }
    let path = access::resolve(caller, &asked.document)?;
    if path.extension().is_none_or(|end| !end.eq_ignore_ascii_case("dkw")) {
        return Err(refuse("The path must end in .dkw."));
    }
    access::permit(caller, &path, "make")?;
    if path.exists() {
        return Err(refuse(format!("{} is there already.", shown(caller, &path))));
    }
    let place = asked.place.trim().to_string();
    caller.permit(
        Permission::Share,
        format!("join {place}"),
        format!("Allow {} to copy the document shared at {place}?", caller.name),
    )?;
    let call = Call::Join { place, path: path.display().to_string(), key: Access::default() };
    if matches!(desk.call(call)?, Reply::NeedsKey) {
        return Err(refuse(NEEDS_KEY));
    }
    desk.find(caller, &asked.document)?;
    Ok(Outcome::text(format!("{} is made and open.", shown(caller, &path))))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::consent::Question;

    /// Calls a tool by its name.
    fn call(desk: &Desk, caller: &Caller, name: &str, arguments: serde_json::Value) -> Answer {
        super::super::all().into_iter().find(|tool| tool.name == name).expect("a tool").run(desk, caller, arguments)
    }

    /// A document with a choice and a proposal that wait, and who works on it. It has a folder of its own: what the
    /// program writes beside it (its settings, its open files) would otherwise go in its versions while it changes.
    fn waiting(folder: &std::path::Path) -> (Desk, Caller) {
        let text = "+++\ntitle = \"Mine\"\n\n[[differences]]\nid = 2\nof = \"title\"\nname = \"title\"\n\
                    author = \"Ben\"\ntheirs = \"title = \\\"His\\\"\"\n\n[[differences]]\nid = 3\nof = \"title\"\n\
                    name = \"date\"\nauthor = \"Helper\"\ntheirs = \"date = \\\"May\\\"\"\nproposed = true\n+++\n\n\
                    Text.\n";
        let paper = folder.join("paper");
        std::fs::create_dir(&paper).expect("a folder");
        std::fs::write(paper.join("document.md"), text).expect("written");
        let host = decker_host::Host::new(|_| {});
        host.set_macro_settings(decker_session::Settings::at(Some(folder.join("settings"))));
        let host = host.with_area(decker_host::Area::at(&folder.join("open")));
        let root = decker_session::existing_path(&paper).expect("a folder");
        let caller = Caller { name: "Helper".into(), roots: vec![root], ..Caller::default() };
        (Desk::alone(host), caller)
    }

    #[test]
    fn a_choice_is_settled_but_a_proposal_is_the_persons() {
        let place = tempfile::tempdir().expect("a folder");
        let (desk, caller) = waiting(place.path());
        let settle = |choice: u64| json!({ "document": "document.md", "choice": choice, "keep": "theirs" });
        let refused = call(&desk, &caller, "settle_difference", settle(3)).expect_err("refused");
        assert!(matches!(refused, Stop::Refused(why) if why.contains("only the person")));
        assert!(call(&desk, &caller, "settle_difference", settle(9)).is_err());
        let proposing = Caller { propose: true, ..caller.clone() };
        assert!(call(&desk, &proposing, "settle_difference", settle(2)).is_err());
        call(&desk, &caller, "settle_difference", settle(2)).expect("settled");
        call(&desk, &caller, "undo", json!({ "document": "document.md" })).expect("its own step is undone");
    }

    #[test]
    fn nothing_is_sent_without_a_place_and_a_yes() {
        let place = tempfile::tempdir().expect("a folder");
        let (desk, caller) = waiting(place.path());
        let send = || json!({ "document": "document.md" });
        assert!(matches!(call(&desk, &caller, "send_changes", send()), Err(Stop::Refused(_))));
        let session = desk.find(&caller, "document.md").expect("open").session;
        let shared = place.path().join("shared").display().to_string();
        desk.call(Call::ShareWith { session, place: shared }).expect("shared");
        let asked = call(&desk, &caller, "send_changes", send());
        let Err(Stop::Ask(Question { permission, subject, .. })) = asked else { panic!("it asks: {asked:?}") };
        assert_eq!(permission, Permission::Share);
        let mut allowed = caller.clone();
        allowed.granted.insert(subject);
        // Ben's choice still waits: the program refuses as it does for the person.
        let refused = call(&desk, &allowed, "send_changes", send());
        assert!(matches!(&refused, Err(Stop::Refused(why)) if why.contains("wait")), "{refused:?}");
        let settle = json!({ "document": "document.md", "choice": 2, "keep": "mine" });
        call(&desk, &allowed, "settle_difference", settle).expect("settled");
        call(&desk, &allowed, "send_changes", send()).expect("sent");
        let received = call(&desk, &allowed, "receive_changes", send()).expect("received");
        assert!(format!("{received:?}").contains("nothing new"), "{received:?}");
    }
}
