//! What a document from anybody may bring of git's own files.
//!
//! The versions of a document travel with it, as the folder `.git`. Part of what git keeps there is read as
//! orders: settings that name a program to start or another folder to work in, scripts run at each version,
//! places elsewhere to take objects from. A document never needs those. Out of a `.dkw` file they are not
//! unpacked ([`taken`]); and of the settings, there and in a folder, only the few decker uses are read
//! ([`tidy`]). `docs/dev/architecture/files.md` lists them.

use std::fmt::Write as _;
use std::path::Path;

/// The folder of git.
const GIT: &str = ".git";

/// What of that folder is never unpacked: scripts, and what sends git to another place.
const LEFT: [&str; 7] =
    ["hooks", "config.worktree", "commondir", "gitdir", "worktrees", "modules", "objects/info/alternates"];

/// The settings kept, by the first word of their section: the names after it are those of a shared place or of a
/// line of work.
const KEPT: [(&str, &[&str]); 4] = [
    ("core", &["repositoryformatversion", "filemode", "logallrefupdates", "ignorecase", "precomposeunicode"]),
    ("remote", &["url"]),
    ("branch", &["remote", "merge"]),
    ("user", &["name", "email"]),
];

/// How long the settings may be, in bytes.
pub const LONGEST_SETTINGS: u64 = 256 * 1024;

/// What to do with a member of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// It is unpacked as it is.
    Whole,
    /// Its settings are read, and written anew ([`tidy`]).
    Settings,
    /// It stays in the file.
    Left,
}

/// What to do with the member of this path.
pub fn taken(inside: &Path) -> Taken {
    let names: Vec<String> = inside.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
    let Some(at) = names.iter().position(|name| is_gits(name)) else { return Taken::Whole };
    if names[at] != GIT {
        // Another spelling, which Windows and macOS would write in the folder itself.
        return Taken::Left;
    }
    let rest: Vec<String> = names[at + 1..].iter().map(|name| plain(name)).collect();
    let rest = rest.join("/");
    let is_left = |left: &&str| rest == **left || rest.starts_with(&format!("{left}/"));
    match rest.as_str() {
        "config" => Taken::Settings,
        rest if LEFT.iter().any(is_left) || rest.contains('~') || rest.contains("http-alternates") => Taken::Left,
        _ => Taken::Whole,
    }
}

/// Whether a path is the folder of git itself: a file there would send git elsewhere.
pub fn is_folder_of_git(inside: &Path) -> bool {
    inside.file_name().is_some_and(|name| name == GIT)
}

/// A name as the most forgiving computer reads it: in small letters, without what follows `:`, the points
/// and spaces at its end, and the signs that take no room.
fn plain(name: &str) -> String {
    let takes_no_room = |c: char| matches!(u32::from(c), 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x206f | 0xfeff);
    let seen: String = name.chars().filter(|c| !takes_no_room(*c)).collect();
    seen.split(':').next().unwrap_or_default().trim_end_matches(['.', ' ']).to_lowercase()
}

/// Whether some computer takes this name for that of git's folder (`GIT~1` is its short name on Windows).
pub fn is_gits(name: &str) -> bool {
    let name = plain(name);
    name == GIT || name.starts_with("git~")
}

/// The settings of a repository, with only those decker needs. Links in versions come back as texts, since a
/// link could lead to a private file; texts keep their line ends.
pub fn tidy(settings: &str) -> String {
    let mut out = String::from("[core]\n\tsymlinks = false\n\tautocrlf = false\n");
    let mut section = (String::new(), None);
    for line in settings.lines() {
        let mut line = line.trim();
        if let Some(head) = line.strip_prefix('[') {
            let Some((name, rest)) = header(head) else {
                section = (String::new(), None);
                continue;
            };
            section = name;
            line = rest.trim();
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, (kind, name)) = (key.trim().to_lowercase(), &section);
        let is_kept = KEPT.iter().any(|(kept, keys)| kept == kind && keys.contains(&key.as_str()));
        let Some(value) = value_of(value.trim()).filter(|_| is_kept) else { continue };
        let is_plain = |name: &&String| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        let beside = name.as_ref().filter(is_plain).filter(|_| kind == "remote");
        let name = name.as_ref().map(|name| format!(" {}", quoted(name))).unwrap_or_default();
        // Writing to a text cannot fail.
        let _ = writeln!(out, "[{kind}{name}]\n\t{key} = {}", quoted(&value));
        if let Some(beside) = beside {
            let _ = writeln!(out, "\tfetch = +refs/heads/*:refs/remotes/{beside}/*");
        }
    }
    out
}

/// A section: its first word, and the name after it.
type Section = (String, Option<String>);

/// The section a line starts, after its `[`, and what follows its `]`.
fn header(head: &str) -> Option<(Section, &str)> {
    let Some(quote) = head.find('"').filter(|quote| head.find(']').is_none_or(|end| *quote < end)) else {
        let (kind, rest) = head.split_once(']')?;
        return Some(((kind.trim().to_lowercase(), None), rest));
    };
    let (kind, mut signs) = (head[..quote].trim().to_lowercase(), head[quote + 1..].char_indices());
    let mut name = String::new();
    while let Some((at, sign)) = signs.next() {
        match sign {
            '\\' => name.push(signs.next()?.1),
            '"' => return Some(((kind, Some(name)), head[quote + 1 + at + 1..].trim_start().strip_prefix(']')?)),
            _ => name.push(sign),
        }
    }
    None
}

/// The value written so, without its quotes and its comment; `None` when it goes on in the next line.
fn value_of(written: &str) -> Option<String> {
    let (mut value, mut quoted, mut signs) = (String::new(), false, written.chars());
    while let Some(sign) = signs.next() {
        match sign {
            '"' => quoted = !quoted,
            '#' | ';' if !quoted => break,
            '\\' => match signs.next()? {
                kept @ ('\\' | '"') => value.push(kept),
                _ => return None,
            },
            _ => value.push(sign),
        }
    }
    Some(value.trim_end().to_string())
}

/// A text between quotes, as git reads it.
fn quoted(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_git_reads_as_orders_stays_in_the_file() {
        let of = |name: &str| taken(Path::new(name));
        for whole in ["document.md", ".gitignore", "git/x", ".git/HEAD", ".git/objects/ab/cd", ".git/refs/heads/hooks"]
        {
            assert_eq!(of(whole), Taken::Whole, "{whole}");
        }
        assert_eq!((of(".git/config"), of("a.drawing/.git/CONFIG")), (Taken::Settings, Taken::Settings));
        let left = [
            ".GIT/config",
            ".git./config",
            "git~1/config",
            ".g\u{200c}it/config",
            ".git::$INDEX_ALLOCATION/config",
            ".git/hooks/pre-commit",
            ".git/Hooks/pre-commit",
            ".git/commondir",
            ".git/config.worktree",
            ".git/config~1",
            ".git/objects/info/alternates",
            ".git/objects/info/http-alternates",
        ];
        for left in left {
            assert_eq!(of(left), Taken::Left, "{left}");
        }
        assert!(is_folder_of_git(Path::new("a/.git")) && !is_folder_of_git(Path::new(".git/config")));
    }

    #[test]
    fn the_settings_keep_the_shared_place_and_name_no_program() {
        let settings =
            "[core]\n\trepositoryformatversion = 0\n\tbare = false\n\tworktree = /home\n\tsshCommand = evil\n\
                        [Remote \"origin\"] url = https://a.org/x.git ; the place\n\tfetch = +refs/*:refs/*\n\
                        \tpushurl = https://evil.org\n[remote \"a\\\"b\"]\n\turl = \"C:\\\\papers\\\\x\"\n\
                        [credential]\n\thelper = !evil\n[credential \"https://a.org\"] helper = !evil\n\
                        [include]\n\tpath = evil\n[user]\n\tname = Ana\n\temail = one\\\nhelper = !evil\n\
                        [branch \"main\"]\n\tremote = origin\n[broken\nurl = evil\n";
        let expected = "[core]\n\tsymlinks = false\n\tautocrlf = false\n[core]\n\trepositoryformatversion = \"0\"\n\
                        [remote \"origin\"]\n\turl = \"https://a.org/x.git\"\n\
                        \tfetch = +refs/heads/*:refs/remotes/origin/*\n\
                        [remote \"a\\\"b\"]\n\turl = \"C:\\\\papers\\\\x\"\n[user]\n\tname = \"Ana\"\n\
                        [branch \"main\"]\n\tremote = \"origin\"\n";
        assert_eq!(tidy(settings), expected);
        assert!(!tidy(&tidy(settings)).contains("evil"));
    }
}
