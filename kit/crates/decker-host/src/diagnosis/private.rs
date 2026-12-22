//! What is taken out of every line before it is written or shown: who the person is and
//! what they write.
//!
//! The log and the diagnostics are made to be sent to someone else. Two rules hold for all
//! of it, in one place so that no log point can forget them:
//!
//! - [`clean`] is applied to every line the journal writes and to the whole of the
//!   diagnostics: the person's home folder becomes `~` and their name on the computer
//!   `<user>`.
//! - [`sentence`] is applied to the sentences that may quote the document (why a call
//!   failed, a panic, an error of the page): what is between quotes or backticks is replaced
//!   by its length. It takes away more than it must rather than less.
//!
//! `DECKER_DEBUG=text` (see `mode.rs`) turns the second off, never the first.

use std::sync::OnceLock;

/// Names on the computer that say nothing of who the person is.
const COMMON_NAMES: [&str; 6] = ["root", "user", "admin", "administrator", "public", "runner"];

/// What names the person on this computer.
struct Person {
    /// The home folder, as the system writes it; empty when there is none.
    home: String,
    /// The name of the account, when it is a name that says something.
    user: Option<String>,
}

/// The person who runs the program, read once from the environment.
fn person() -> &'static Person {
    /// Read at the first line written.
    static PERSON: OnceLock<Person> = OnceLock::new();
    PERSON.get_or_init(|| {
        let variable =
            |names: [&str; 2]| names.iter().find_map(|name| std::env::var(name).ok()).filter(|value| !value.is_empty());
        Person::new(&variable(["USERPROFILE", "HOME"]).unwrap_or_default(), variable(["USERNAME", "USER"]))
    })
}

impl Person {
    /// The person with this home folder and this account.
    fn new(home: &str, user: Option<String>) -> Person {
        let home = home.trim_end_matches(['/', '\\']).to_string();
        let telling =
            |name: &String| name.chars().count() >= 3 && !COMMON_NAMES.contains(&name.to_lowercase().as_str());
        Person { home, user: user.filter(telling) }
    }

    /// A text without the home folder and the name of the person.
    fn clean(&self, text: &str) -> String {
        let mut cleaned = text.to_string();
        if self.home.chars().count() > 2 {
            // A path is also written with the other slash, or with its slashes doubled (JSON,
            // the `Debug` of Rust).
            let forward = self.home.replace('\\', "/");
            let doubled = self.home.replace('\\', "\\\\");
            for home in [doubled.as_str(), self.home.as_str(), forward.as_str()] {
                cleaned = replace_word(&cleaned, home, "~");
            }
        }
        cleaned = without_homes(&cleaned);
        match &self.user {
            Some(user) => replace_word(&cleaned, user, "<user>"),
            None => cleaned,
        }
    }
}

/// A text with every whole word `word` replaced, capitals or not (Windows does not tell
/// them apart in a path). A word ends where a letter or a digit does not follow.
fn replace_word(text: &str, word: &str, by: &str) -> String {
    // The small letters of a few characters take more bytes than the capital: a text where that
    // happens is compared as it is, so that the places found in one are places of the other.
    let (lower, word) = match (text.to_lowercase(), word.to_lowercase()) {
        (lower, small) if lower.len() == text.len() => (lower, small),
        _ => (text.to_string(), word.to_string()),
    };
    let mut replaced = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(at) = lower.get(from..).and_then(|rest| rest.find(&word)).map(|at| at + from) {
        let end = at + word.len();
        let (Some(before), Some(kept), Some(after)) = (text.get(..at), text.get(from..at), text.get(end..)) else {
            break;
        };
        let starts = !before.chars().next_back().is_some_and(char::is_alphanumeric);
        let ends = !after.chars().next().is_some_and(char::is_alphanumeric);
        replaced.push_str(kept);
        replaced.push_str(if starts && ends { by } else { text.get(at..end).unwrap_or_default() });
        from = end;
    }
    replaced.push_str(text.get(from..).unwrap_or_default());
    replaced
}

/// A text where the start of any home folder (`C:\Users\ana`, `/home/ana`, `/Users/ana`) is
/// `~`: the folder may be written in a way the environment does not give, as Windows does
/// with the short names of the temporary folder (`C:\Users\GATAN~1`), or be another person's.
fn without_homes(text: &str) -> String {
    let mut cleaned = text.to_string();
    for parent in ["\\\\Users\\\\", "\\Users\\", "/Users/", "/home/"] {
        let mut from = 0;
        while let Some(at) = cleaned.get(from..).and_then(|rest| rest.find(parent)).map(|at| at + from) {
            let name = at + parent.len();
            let rest = &cleaned[name..];
            let end = name + rest.find(['/', '\\', '"', '\'', ' ', ':', ')', ',']).unwrap_or(rest.len());
            if end == name || &cleaned[name..end] == "Public" {
                from = name;
                continue;
            }
            // The letter of the disk goes too: `C:`.
            let bytes = cleaned.as_bytes();
            let disk = at >= 2 && bytes[at - 1] == b':' && bytes[at - 2].is_ascii_alphabetic();
            let start = if disk { at - 2 } else { at };
            cleaned.replace_range(start..end, "~");
            from = start + 1;
        }
    }
    cleaned
}

/// A text without the home folder and the name of the person who runs the program.
pub(crate) fn clean(text: &str) -> String {
    person().clean(text)
}

/// A sentence that may quote the document, without what it quotes: `label "fig:tide" is used
/// twice` becomes `label "…(8)" is used twice`. Unchanged when the person asked for the text
/// in the log (`DECKER_DEBUG=text`).
pub fn sentence(text: &str) -> String {
    if super::mode::with_text() {
        text.to_string()
    } else {
        masked(text)
    }
}

/// The work of [`sentence`].
fn masked(text: &str) -> String {
    let mut masked = text.to_string();
    // Typst says the name it did not find after a colon, without quotes.
    if let Some(start) = masked.find("Typst could not") {
        if let Some(said) = masked[start..].match_indices(": ").nth(1).map(|(at, _)| start + at + 2) {
            let hidden = masked[said..].chars().count();
            masked.replace_range(said.., &format!("…({hidden})"));
        }
    }
    for (open, close) in [('`', '`'), ('"', '"'), ('“', '”'), ('«', '»')] {
        masked = without_quoted(&masked, open, close);
    }
    masked
}

/// A text where what is between the first `open` and the last `close` is replaced by its
/// length. From the first to the last: a quoted text may itself hold quotes.
fn without_quoted(text: &str, open: char, close: char) -> String {
    let Some(start) = text.find(open).map(|at| at + open.len_utf8()) else { return text.to_string() };
    let end = text[start..].rfind(close).map_or(text.len(), |at| start + at);
    let hidden = text[start..end].chars().count();
    if hidden == 0 {
        return text.to_string();
    }
    format!("{}…({hidden}){}", &text[..start], &text[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_folder_and_the_name_of_the_person_are_taken_out() {
        let person = Person::new("C:\\Users\\Gaétan", Some("Gaétan".to_string()));
        assert_eq!(person.clean("open C:\\Users\\Gaétan\\Documents\\a.dkw"), "open ~\\Documents\\a.dkw");
        assert_eq!(person.clean("open c:/users/gaétan/a.dkw"), "open ~/a.dkw");
        assert_eq!(person.clean("{\"path\":\"C:\\\\Users\\\\Gaétan\\\\a\"}"), "{\"path\":\"~\\\\a\"}");
        assert_eq!(person.clean("C:\\Users\\GATAN~1\\AppData\\Local\\Temp"), "~\\AppData\\Local\\Temp");
        assert_eq!(person.clean("signed by Gaétan"), "signed by <user>");
        let ana = Person::new("/home/ana", Some("ana".to_string()));
        assert_eq!(ana.clean("/home/ana/analysis/banana.dks of ana"), "~/analysis/banana.dks of <user>");
        assert_eq!(ana.clean("/home/ben/x"), "~/x");
    }

    #[test]
    fn a_common_name_and_an_empty_home_change_nothing() {
        let person = Person::new("/", Some("root".to_string()));
        assert_eq!(person.clean("the root of the / tree"), "the root of the / tree");
    }

    #[test]
    fn what_a_sentence_quotes_is_replaced_by_its_length() {
        assert_eq!(masked("label \"fig:tide\" is used twice"), "label \"…(8)\" is used twice");
        assert_eq!(masked("he said \"a \"b\" c\" now"), "he said \"…(7)\" now");
        assert_eq!(masked("unknown `secret"), "unknown `…(6)");
        assert_eq!(
            masked("Typst could not typeset the document: unknown variable: secret"),
            "Typst could not typeset the document: unknown variable: …(6)"
        );
        assert_eq!(masked("No document is open under the number 3."), "No document is open under the number 3.");
    }
}
