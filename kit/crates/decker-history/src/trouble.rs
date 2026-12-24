//! Why git could not do something, in words a person can act on.
//!
//! git's own text names lines, references and numbers of a protocol: it goes to the log, and
//! the person reads what could not be done, why when it is a common cause, and what to do.

use git2::{Error, ErrorClass, ErrorCode};

/// How the error of versions the server did not take starts: ours, as git has none for it.
pub(crate) const DECLINED: &str = "declined by the server";

/// What was being done when git refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// Saving, listing, reading or restoring versions, in the folder of the document.
    Versions,
    /// Receiving what the others sent.
    Receiving,
    /// Sending our versions.
    Sending,
    /// Opening a document that others share.
    Joining,
}

impl Doing {
    /// What could not be done, as the start of a sentence.
    fn failed(self) -> &'static str {
        match self {
            Doing::Versions => "Could not use the versions of this document",
            Doing::Receiving => "Could not receive the changes",
            Doing::Sending => "Could not send your changes",
            Doing::Joining => "Could not open the shared document",
        }
    }
}

/// Why git refused, among the causes a person can do something about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cause {
    /// The server cannot be reached: no network, or a name nobody knows.
    Offline,
    /// The server, or the folder, holds nothing at this address.
    Missing,
    /// The person may read there, not write.
    Forbidden,
    /// The server let the person in and did not take the versions: a rule of the place (a
    /// protected line of work, a file too large), which only its owner knows.
    Declined,
    /// The server cannot prove who it is.
    Untrusted,
    /// The server has a trouble of its own.
    Server,
    /// The folder to write in holds something already.
    FolderTaken,
    /// Another program is using the versions.
    InUse,
    /// The files that keep the versions are damaged.
    Damaged,
    /// Anything else.
    Unknown,
}

impl Cause {
    /// The cause of an error of git. git has few codes for what happens on a network, so its
    /// text is looked at too: the pieces looked for are those of libgit2's sources.
    fn of(error: &Error) -> Cause {
        let text = error.message().to_lowercase();
        let says = |pieces: &[&str]| pieces.iter().any(|piece| text.contains(piece));
        match (error.code(), error.class()) {
            (ErrorCode::Certificate, _) | (_, ErrorClass::Ssl) => Cause::Untrusted,
            (ErrorCode::Locked, _) => Cause::InUse,
            (ErrorCode::Exists, _) => Cause::FolderTaken,
            _ if says(&[DECLINED]) => Cause::Declined,
            _ if says(&["status code: 404", "status code: 410"]) => Cause::Missing,
            _ if says(&["status code: 403", "permission denied", "access denied"]) => Cause::Forbidden,
            _ if says(&["status code: 5"]) => Cause::Server,
            // What git says of the path of a folder that is not there, too.
            _ if says(&["unsupported url", "malformed url", "invalid url"]) => Cause::Missing,
            _ if says(&["resolve address", "failed to connect", "timed out", "connection", "network"]) => {
                Cause::Offline
            }
            (_, ErrorClass::Net) => Cause::Offline,
            (_, ErrorClass::Odb | ErrorClass::Zlib | ErrorClass::Object | ErrorClass::Index) => Cause::Damaged,
            (ErrorCode::NotFound, ErrorClass::Os | ErrorClass::Repository) => Cause::Missing,
            _ => Cause::Unknown,
        }
    }

    /// The end of the sentence that says what could not be done, and what to do about it.
    fn why(self) -> (&'static str, &'static str) {
        match self {
            Cause::Offline => ("the server cannot be reached", "Check the network and the address, then try again."),
            Cause::Missing => ("nothing was found at this address", "Check the address, or ask for access to it."),
            Cause::Forbidden => {
                ("you do not have permission", "Ask the owner of the shared document for the right to change it.")
            }
            Cause::Declined => (
                "the server did not accept them",
                "Ask the owner of the shared document what it refuses, then try again.",
            ),
            Cause::Untrusted => (
                "the server could not prove its identity",
                "Check the address, and the date and time of this computer.",
            ),
            Cause::Server => ("the server has a problem", "Try again later."),
            Cause::FolderTaken => ("the folder already holds files", "Choose an empty folder."),
            Cause::InUse => ("another program is using them", "Close it, then try again."),
            Cause::Damaged => ("their files are damaged", "Copy the folder from a backup, or from another person."),
            Cause::Unknown => (
                "something unexpected happened",
                "Try again. If it happens again, choose Help ▸ Copy diagnostics and report the problem.",
            ),
        }
    }
}

/// What a person reads when git refused.
pub(crate) fn sentence(doing: Doing, error: &Error) -> String {
    let cause = match Cause::of(error) {
        // The versions of a folder have no address: something is missing among their files.
        Cause::Missing if doing == Doing::Versions => Cause::Damaged,
        cause => cause,
    };
    let (why, advice) = cause.why();
    format!("{}: {why}. {advice}", doing.failed())
}

/// Writes git's own words in the log.
pub(crate) fn note(doing: Doing, error: &Error) {
    log::warn!("git refused ({doing:?}): {} ({:?}, {:?})", error.message(), error.class(), error.code());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cause of an error of the network, by its text.
    fn on_the_net(text: &str) -> Cause {
        Cause::of(&Error::new(ErrorCode::GenericError, ErrorClass::Net, text))
    }

    #[test]
    fn the_common_causes_are_told_apart() {
        assert_eq!(
            on_the_net("failed to resolve address for git.example.org: Name or service not known"),
            Cause::Offline
        );
        assert_eq!(on_the_net("unsupported URL protocol"), Cause::Missing);
        let http = |text: &str| Cause::of(&Error::new(ErrorCode::GenericError, ErrorClass::Http, text));
        assert_eq!(http("unexpected http status code: 404"), Cause::Missing);
        assert_eq!(http("unexpected http status code: 403"), Cause::Forbidden);
        assert_eq!(http("unexpected http status code: 503"), Cause::Server);
        assert_eq!(http("something else"), Cause::Unknown);
    }

    #[test]
    fn what_is_said_has_a_reason_and_an_advice_and_none_of_gits_words() {
        let error = Error::new(ErrorCode::GenericError, ErrorClass::Net, "failed to resolve address for x: no");
        assert_eq!(
            sentence(Doing::Sending, &error),
            "Could not send your changes: the server cannot be reached. Check the network and the address, then try again."
        );
        for doing in [Doing::Versions, Doing::Receiving, Doing::Sending, Doing::Joining] {
            let said = sentence(doing, &Error::from_str("invalid pkt-line, class=Zlib (5)"));
            assert!(!said.contains("pkt") && said.ends_with('.'), "{said}");
        }
    }
}
