//! The commands for versions and for working with others: what the Versions and Review panels do.
//!
//! ```text
//! $ decker share report /shared/report
//! $ decker send report
//! $ decker receive report
//! Received from Ben: 3 changes to review, 1 of them a conflict.
//! $ decker review report --accept
//! ```
//!
//! They work through a host, as the windows do (`open.rs`): what they refuse and what they keep safe is the same.

mod open;
mod review;

use std::path::PathBuf;

use decker_history::{Version, VersionId};
use decker_host::{Call, Received, Reply, VersionList};

use crate::report::counted;
use open::{answered, full, host, Key, Opened, Who};
pub use review::{run as review, ReviewArguments};

/// The arguments of `decker versions`.
#[derive(clap::Args)]
pub struct VersionsArguments {
    /// Document or presentation: a `.dkw` or `.dks` file, or a folder
    document: PathBuf,
    /// Save a version, with a few words about it (`""` for none)
    #[arg(long, value_name = "NOTE", conflicts_with = "restore")]
    save: Option<String>,
    /// Put the document back as it was in this version. decker saves what you have now as a version first
    #[arg(long, value_name = "VERSION")]
    restore: Option<String>,
    /// Who runs it.
    #[command(flatten)]
    who: Who,
}

/// The arguments of `decker compare`.
#[derive(clap::Args)]
pub struct CompareArguments {
    /// Document: a `.dkw` file or a folder
    document: PathBuf,
    /// The version to compare with, as `decker versions` lists it [default: the latest]
    #[arg(long, value_name = "VERSION")]
    since: Option<String>,
    /// Also save the pages with the changes marked, as a PDF
    #[arg(short, long, value_name = "PDF")]
    output: Option<PathBuf>,
    /// Who runs it.
    #[command(flatten)]
    who: Who,
}

/// The arguments of `decker share`.
#[derive(clap::Args)]
pub struct ShareArguments {
    /// Document: a `.dkw` file or a folder
    document: PathBuf,
    /// A folder you can all reach, or a repository's address, starting with `https://`
    place: String,
    /// Who runs it.
    #[command(flatten)]
    who: Who,
}

/// The arguments of `decker send` and `decker receive`.
#[derive(clap::Args)]
pub struct ExchangeArguments {
    /// Document: a `.dkw` file or a folder
    document: PathBuf,
    /// Who runs it.
    #[command(flatten)]
    who: Who,
    /// What opens the shared place.
    #[command(flatten)]
    key: Key,
}

/// The arguments of `decker join`.
#[derive(clap::Args)]
pub struct JoinArguments {
    /// The shared folder or the repository's address
    place: String,
    /// Where to save your copy: a `.dkw` file or a new folder
    document: PathBuf,
    /// What opens the shared place.
    #[command(flatten)]
    key: Key,
}

/// The arguments of `decker merge`.
#[derive(clap::Args)]
pub struct MergeArguments {
    /// Document: a `.dkw` file or a folder
    document: PathBuf,
    /// The Word file your co-author sent back
    word: PathBuf,
    /// Who runs it.
    #[command(flatten)]
    who: Who,
}

/// The versions in an answer of the host.
fn list_of(reply: Reply) -> Result<VersionList, String> {
    match reply {
        Reply::Versions(list) => Ok(*list),
        _ => Err(String::from("Could not read the versions.")),
    }
}

/// How many letters of a version's name are shown: enough to tell it, as git does.
const SHORT: usize = 8;

/// The version a person means by the start of its name.
fn version(list: &VersionList, named: &str) -> Result<VersionId, String> {
    let mut found = list.versions.iter().filter(|version| !named.is_empty() && version.id.0.starts_with(named));
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one.id.clone()),
        (Some(_), Some(_)) => Err(format!("Several versions start with {named}. Give more of the name.")),
        _ => Err(format!("There is no version {named}. `decker versions` lists them.")),
    }
}

/// Prints a version on one line.
fn print(version: &Version) {
    let id = version.id.0.get(..SHORT).unwrap_or(&version.id.0);
    let date = version.date.get(..16).unwrap_or(&version.date).replace('T', " ");
    println!("{id}  {date}  {}  {}", version.author, version.note);
}

/// Runs `decker versions`.
pub fn versions(arguments: &VersionsArguments) -> Result<(), String> {
    let opened = Opened::at(&arguments.document, &arguments.who)?;
    let (session, signer) = (opened.session, arguments.who.signer());
    if let Some(note) = &arguments.save {
        let list = list_of(opened.call(Call::SaveVersion { session, note: note.clone(), signer })?)?;
        list.versions.first().iter().for_each(|version| print(version));
        return Ok(());
    }
    let list = list_of(opened.call(Call::Versions { session })?)?;
    if let Some(named) = &arguments.restore {
        let list = list_of(opened.call(Call::RestoreVersion { session, version: version(&list, named)?, signer })?)?;
        list.versions.first().iter().for_each(|version| print(version));
        return Ok(());
    }
    if let Some(elsewhere) = &list.elsewhere {
        println!("{elsewhere}");
    }
    if list.versions.is_empty() {
        println!("No version yet. `decker versions --save` saves one.");
    }
    list.versions.iter().for_each(print);
    if let Some(place) = &list.shared {
        println!("Shared through {place}");
    }
    Ok(())
}

/// Runs `decker compare`.
pub fn compare(arguments: &CompareArguments) -> Result<(), String> {
    let opened = Opened::document(&arguments.document, &arguments.who)?;
    let list = list_of(opened.call(Call::Versions { session: opened.session })?)?;
    let since = match &arguments.since {
        Some(named) => version(&list, named)?,
        None => list.versions.first().ok_or("No version to compare with yet.")?.id.clone(),
    };
    let reply = opened.call(Call::CompareVersion { session: opened.session, version: since })?;
    let Reply::Compared(found) = reply else { return Err(String::from("Could not compare the versions.")) };
    let Some(marked) = found.session else {
        println!("Nothing changed.");
        return Ok(());
    };
    for line in &found.title {
        println!("{}: {}", line.name, line.after.as_deref().map_or("removed", str::trim));
    }
    if !found.layout.is_empty() {
        let fields: Vec<String> = found.layout.iter().map(|field| field.path.join(".")).collect();
        println!("Layout: {}", fields.join(", "));
    }
    found.moved.iter().for_each(|moved| println!("{moved}"));
    found.files.iter().for_each(|file| println!("File: {file}"));
    let changes = opened.with(marked, |open| (decker_doc::review(open.document()).changes, None))?;
    changes.iter().for_each(|change| println!("{}", review::change_in_words(change)));
    if let Some(output) = &arguments.output {
        let path = full(output).display().to_string();
        opened.call(Call::ExportPdf { session: marked, path, choices: Box::default() })?;
        println!("{}", output.display());
    }
    Ok(())
}

/// Runs `decker share`.
pub fn share(arguments: &ShareArguments) -> Result<(), String> {
    let opened = Opened::document(&arguments.document, &arguments.who)?;
    // A folder is named from where the command runs; an address is what it is.
    let is_address = arguments.place.contains("://");
    let place = if is_address { arguments.place.clone() } else { full(arguments.place.as_ref()).display().to_string() };
    let list = list_of(opened.call(Call::ShareWith { session: opened.session, place })?)?;
    println!("Shared through {}. `decker send` sends the document.", list.shared.unwrap_or_default());
    Ok(())
}

/// Runs `decker send`.
pub fn send(arguments: &ExchangeArguments) -> Result<(), String> {
    let opened = Opened::document(&arguments.document, &arguments.who)?;
    known(&opened, arguments)?;
    let (key, signer) = (arguments.key.access(), arguments.who.signer());
    let list = list_of(opened.call(Call::Send { session: opened.session, key, signer })?)?;
    println!("Sent to {}.", list.shared.unwrap_or_default());
    Ok(())
}

/// Goes on when the person knows the shared place: an address may have come with the document.
fn known(opened: &Opened, arguments: &ExchangeArguments) -> Result<(), String> {
    let list = list_of(opened.call(Call::Versions { session: opened.session })?)?;
    match list.shared {
        Some(place) if !list.agreed => Err(format!(
            "This document came with the address {place}. If you know whose it is, run `decker share {} {place}`, then \
             try again.",
            arguments.document.display()
        )),
        Some(_) => Ok(()),
        None => Err(String::from("This document is not shared yet. `decker share` says where to share it.")),
    }
}

/// Runs `decker receive`.
pub fn receive(arguments: &ExchangeArguments) -> Result<(), String> {
    let opened = Opened::document(&arguments.document, &arguments.who)?;
    known(&opened, arguments)?;
    let (key, signer) = (arguments.key.access(), arguments.who.signer());
    let reply = opened.call(Call::Receive { session: opened.session, key, signer })?;
    let Reply::Received(received) = reply else { return Err(String::from("Could not receive the changes.")) };
    let Received { from: Some(from), to_review, conflicts, same_sentence, moved, differences, told_apart, .. } =
        *received
    else {
        println!("Nothing new.");
        return Ok(());
    };
    println!("Received from {from}.");
    told(to_review, conflicts, same_sentence, differences, &moved, &told_apart);
    Ok(())
}

/// Says what a merge brought, a line for each kind of thing.
fn told(
    to_review: usize,
    conflicts: usize,
    same_sentence: usize,
    differences: usize,
    moved: &[String],
    told_apart: &[(String, String)],
) {
    println!("{} to review", counted(to_review, "change"));
    if conflicts > 0 {
        println!("{} where you both changed the same words", counted(conflicts, "place"));
    }
    if same_sentence > 0 {
        println!("{} to read again: you both changed it", counted(same_sentence, "sentence"));
    }
    if differences > 0 {
        println!("{} to make outside the text", counted(differences, "choice"));
    }
    moved.iter().for_each(|line| println!("{line}"));
    told_apart.iter().for_each(|(theirs, here)| println!("Their {theirs} is {here} here"));
    if to_review + differences > 0 {
        println!("`decker review` lists them.");
    }
}

/// Runs `decker join`.
pub fn join(arguments: &JoinArguments) -> Result<(), String> {
    let host = host();
    let is_address = arguments.place.contains("://");
    let place = if is_address { arguments.place.clone() } else { full(arguments.place.as_ref()).display().to_string() };
    let path = full(&arguments.document).display().to_string();
    answered(&host, Call::Join { place, path, key: arguments.key.access() })?;
    println!("{}", arguments.document.display());
    Ok(())
}

/// Runs `decker merge`.
pub fn merge(arguments: &MergeArguments) -> Result<(), String> {
    let opened = Opened::document(&arguments.document, &arguments.who)?;
    let path = full(&arguments.word).display().to_string();
    let call = Call::MergeWord { session: opened.session, path, signer: arguments.who.signer() };
    let Reply::Merged(merged) = opened.call(call)? else {
        return Err(String::from("Could not merge the Word file."));
    };
    opened.save()?;
    merged.problems.iter().for_each(|problem| eprintln!("{problem}"));
    println!("Merged the changes of {}.", merged.from);
    let one = &merged;
    told(one.to_review, one.conflicts, one.same_sentence, one.differences, &one.moved, &one.told_apart);
    Ok(())
}

#[cfg(test)]
mod tests;
