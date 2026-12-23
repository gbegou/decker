//! Why the system refused a file, among the causes a person can do something about.

use std::io::{Error, ErrorKind};
use std::path::Path;

/// The error of a file marked read-only, for the code that looks before it writes: putting
/// another file in its place would go round what the person decided.
///
/// ```
/// let said = decker_disk::not_saved("paper.dkw", &decker_disk::read_only());
/// assert!(said.starts_with("Could not save “paper.dkw”: the file is read-only."));
/// ```
pub fn read_only() -> Error {
    Error::new(ErrorKind::PermissionDenied, ReadOnly)
}

/// The mark [`read_only`] puts in an error, to tell it from a folder one may not use.
#[derive(Debug)]
struct ReadOnly;

impl std::fmt::Display for ReadOnly {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("the file is read-only")
    }
}

impl std::error::Error for ReadOnly {}

/// Why a file was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cause {
    /// There is no such file or folder.
    Missing,
    /// The person has no right to it.
    Forbidden,
    /// The file is marked read-only.
    ReadOnlyFile,
    /// The disk, or the person's share of it, is full.
    Full,
    /// Another program holds the file.
    InUse,
    /// The whole disk is read-only (a CD, a locked card).
    ReadOnlyDisk,
    /// The name or the path is longer than the system takes, or holds what it does not take.
    BadName,
    /// The network folder does not answer.
    Unreachable,
    /// A folder stands where a file is expected.
    Folder,
    /// There is something with this name already.
    Taken,
    /// The bytes are not what they should be: damaged, cut short, or not text.
    Damaged,
    /// decker's own reason, in its words.
    Own(String),
    /// Anything else.
    Unknown,
}

impl Cause {
    /// The cause of an error of the system.
    pub(crate) fn of(error: &Error) -> Cause {
        if error.get_ref().is_some_and(|inner| inner.is::<ReadOnly>()) {
            return Cause::ReadOnlyFile;
        }
        if let Some(cause) = error.raw_os_error().filter(|_| cfg!(windows)).and_then(Cause::of_windows) {
            return cause;
        }
        match error.kind() {
            ErrorKind::NotFound | ErrorKind::NotADirectory => Cause::Missing,
            ErrorKind::PermissionDenied => Cause::Forbidden,
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge => Cause::Full,
            ErrorKind::ResourceBusy | ErrorKind::ExecutableFileBusy => Cause::InUse,
            ErrorKind::ReadOnlyFilesystem => Cause::ReadOnlyDisk,
            ErrorKind::InvalidFilename => Cause::BadName,
            ErrorKind::HostUnreachable
            | ErrorKind::NetworkUnreachable
            | ErrorKind::NetworkDown
            | ErrorKind::NotConnected
            | ErrorKind::StaleNetworkFileHandle
            | ErrorKind::TimedOut => Cause::Unreachable,
            ErrorKind::IsADirectory => Cause::Folder,
            ErrorKind::AlreadyExists => Cause::Taken,
            _ if error.get_ref().is_some() => Cause::Own(error.to_string()),
            ErrorKind::InvalidData | ErrorKind::UnexpectedEof => Cause::Damaged,
            _ => Cause::Unknown,
        }
    }

    /// The cause a number of Windows stands for, when Rust gives it no kind, or one that says
    /// less (the names are those of Microsoft's list of system error codes).
    fn of_windows(code: i32) -> Option<Cause> {
        match code {
            // SHARING_VIOLATION, LOCK_VIOLATION, USER_MAPPED_FILE.
            32 | 33 | 1224 => Some(Cause::InUse),
            // WRITE_PROTECT.
            19 => Some(Cause::ReadOnlyDisk),
            // HANDLE_DISK_FULL, DISK_FULL, DISK_QUOTA_EXCEEDED.
            39 | 112 | 1295 => Some(Cause::Full),
            // INVALID_NAME, FILENAME_EXCED_RANGE.
            123 | 206 => Some(Cause::BadName),
            // REM_NOT_LIST, BAD_NETPATH, UNEXP_NET_ERR, NETNAME_DELETED, BAD_NET_NAME,
            // SEM_TIMEOUT, NETWORK_UNREACHABLE, HOST_UNREACHABLE.
            51 | 53 | 59 | 64 | 67 | 121 | 1231 | 1232 => Some(Cause::Unreachable),
            _ => None,
        }
    }

    /// The cause as a sentence that names the file.
    pub(crate) fn sentence(&self, path: &Path) -> String {
        let name = name(path);
        match self {
            Cause::Missing => match path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
                Some(folder) => format!("“{name}” was not found in {}.", folder.display()),
                None => format!("“{name}” was not found."),
            },
            Cause::Forbidden => format!("You do not have permission to use “{name}”."),
            Cause::ReadOnlyFile => format!("“{name}” is read-only."),
            Cause::Full => format!("The disk has no room left for “{name}”."),
            Cause::InUse => format!("“{name}” is open in another program."),
            Cause::ReadOnlyDisk => format!("“{name}” is on a read-only disk."),
            Cause::BadName => format!("The name or the path of “{name}” is too long or not allowed."),
            Cause::Unreachable => format!("The network folder of “{name}” does not answer."),
            Cause::Folder => format!("“{name}” is a folder, not a file."),
            Cause::Taken => format!("“{name}” already exists."),
            Cause::Damaged => format!("“{name}” is damaged, or is not the kind of file expected."),
            Cause::Own(why) => format!("“{name}” cannot be used: {}.", why.trim_end_matches('.')),
            Cause::Unknown => format!("The system refused “{name}”."),
        }
    }

    /// The cause as the end of a sentence that named the file.
    pub(crate) fn clause(&self) -> &str {
        match self {
            Cause::Missing => "the file was not found",
            Cause::Forbidden => "you do not have permission",
            Cause::ReadOnlyFile => "the file is read-only",
            Cause::Full => "the disk is full",
            Cause::InUse => "the file is open in another program",
            Cause::ReadOnlyDisk => "the disk is read-only",
            Cause::BadName => "the name or the path is too long or not allowed",
            Cause::Unreachable => "the network folder does not answer",
            Cause::Folder => "this is a folder, not a file",
            Cause::Taken => "there is already something with this name",
            Cause::Damaged => "the file is damaged, or is not the kind of file expected",
            Cause::Own(why) => why.trim_end_matches('.'),
            Cause::Unknown => "the system refused",
        }
    }

    /// What to do about it.
    pub(crate) fn advice(&self) -> &'static str {
        match self {
            Cause::Missing => "Check that it was not moved, renamed or deleted.",
            Cause::Forbidden => "Choose another folder, or ask for access to this one.",
            Cause::ReadOnlyFile => "Allow changes in the properties of the file, or save under another name.",
            Cause::Full => "Free some space, then try again.",
            Cause::InUse => "Close it there, then try again.",
            Cause::ReadOnlyDisk => "Choose another folder.",
            Cause::BadName => "Choose a shorter or simpler name, or another folder.",
            Cause::Unreachable => "Check the connection, then try again.",
            Cause::Folder | Cause::Own(_) => "Choose another file.",
            Cause::Taken => "Choose another name.",
            Cause::Damaged => "Check the file in another program, or use another copy.",
            Cause::Unknown => "Try again. If it happens again, choose Help ▸ Copy diagnostics and report the problem.",
        }
    }
}

/// The name of a file as it is shown: without its folders, or the path itself when it ends in
/// no name (`/`, `..`).
pub(crate) fn name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every cause but the one that holds words of its own.
    const ALL: [Cause; 12] = [
        Cause::Missing,
        Cause::Forbidden,
        Cause::ReadOnlyFile,
        Cause::Full,
        Cause::InUse,
        Cause::ReadOnlyDisk,
        Cause::BadName,
        Cause::Unreachable,
        Cause::Folder,
        Cause::Taken,
        Cause::Damaged,
        Cause::Unknown,
    ];

    #[test]
    fn every_cause_names_the_file_and_says_what_to_do() {
        for cause in ALL {
            let said = cause.sentence(Path::new("/home/ana/paper.dkw"));
            assert!(said.contains("“paper.dkw”") && said.ends_with('.'), "{said}");
            assert!(cause.advice().ends_with('.'), "{cause:?}");
            assert!(!cause.clause().ends_with('.') && !cause.clause().contains("error"), "{cause:?}");
        }
    }

    #[test]
    fn what_the_system_really_says_is_understood() {
        let place = tempfile::tempdir().unwrap();
        let read = |path: &Path| Cause::of(&std::fs::read_to_string(path).unwrap_err());
        assert_eq!(read(&place.path().join("nothing.dkw")), Cause::Missing);
        let file = place.path().join("bytes.md");
        std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(read(&file), Cause::Damaged);
        // Windows says "not found" of a name that is too long.
        if cfg!(unix) {
            assert_eq!(read(&place.path().join("a".repeat(400))), Cause::BadName);
            assert_eq!(read(place.path()), Cause::Folder);
            assert_eq!(read(&file.join("inside.md")), Cause::Missing);
        }
    }

    #[test]
    fn the_numbers_of_windows_are_told_apart() {
        let of = |code| Cause::of_windows(code);
        assert_eq!((of(32), of(112), of(53)), (Some(Cause::InUse), Some(Cause::Full), Some(Cause::Unreachable)));
        assert_eq!((of(19), of(206), of(2)), (Some(Cause::ReadOnlyDisk), Some(Cause::BadName), None));
    }

    #[test]
    fn a_reason_of_decker_is_said_as_it_is() {
        let own = Cause::of(&Error::other("line 3 has no end."));
        assert_eq!(own.sentence(Path::new("a.md")), "“a.md” cannot be used: line 3 has no end.");
        assert_eq!(Cause::of(&read_only()), Cause::ReadOnlyFile);
        assert_eq!(Cause::of(&Error::from(ErrorKind::PermissionDenied)), Cause::Forbidden);
    }

    #[test]
    fn a_file_that_is_not_there_says_where_it_was_looked_for() {
        assert_eq!(Cause::Missing.sentence(&Path::new("home").join("a.md")), "“a.md” was not found in home.");
        assert_eq!(Cause::Missing.sentence(Path::new("a.md")), "“a.md” was not found.");
    }
}
