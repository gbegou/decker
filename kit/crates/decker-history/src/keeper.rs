//! The keys git keeps on this computer: its "credential helper", a program named in the settings of git.
//!
//! git2 can ask it too, but starts it in the folder decker was started from. A helper is often `git` itself
//! (`git credential-manager`), and a `git` started in a folder obeys the settings it finds there: decker started from a
//! terminal in the folder of a document would hand these settings, which came with the document, a program to start. So it is
//! started here, in a new empty folder, and told to look for no history above it.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use git2::Config;

/// What git calls a program that is typed as it is: it goes through the shell.
const TYPED: char = '!';

/// The name and the secret the helpers of this computer keep for an address; `None` when none has them.
pub(crate) fn kept(settings: &Config, address: &str, user: Option<&str>) -> Option<(String, String)> {
    let place = Place::of(address)?;
    let user = user.map(str::to_string).or_else(|| place.last(settings, "username"));
    // The questions are lines: a name with a line in it would ask for the key of another place.
    if user.as_ref().is_some_and(|user| user.contains(char::is_control)) {
        return None;
    }
    let with_path = place.last(settings, "usehttppath").is_some_and(|said| Config::parse_bool(said).unwrap_or(false));
    let mut answer = Answer { user, secret: None };
    let neutral = tempfile::tempdir().ok()?;
    for helper in place.helpers(settings) {
        let asked = place.question(answer.user.as_deref(), with_path);
        let said = match ask(&helper, &asked, neutral.path()) {
            Ok(said) => said,
            Err(error) => {
                // Not its name: a helper typed in the settings may hold anything.
                log::warn!("a credential helper of git did not start: {error}");
                continue;
            }
        };
        answer.take(&said);
        if let (Some(user), Some(secret)) = (&answer.user, &answer.secret) {
            return Some((user.clone(), secret.clone()));
        }
    }
    None
}

/// What the helpers said so far.
struct Answer {
    /// The name to give.
    user: Option<String>,
    /// The access token, or the password.
    secret: Option<String>,
}

impl Answer {
    /// Keeps what is new in what a helper said: lines such as `password=…`.
    fn take(&mut self, said: &str) {
        for (name, value) in said.lines().filter_map(|line| line.split_once('=')) {
            match name {
                "username" => self.user.get_or_insert_with(|| value.to_string()),
                "password" => self.secret.get_or_insert_with(|| value.to_string()),
                _ => continue,
            };
        }
    }
}

/// An address on the web, in the parts git asks about.
struct Place<'a> {
    /// `https`.
    protocol: &'a str,
    /// The computer, with its port when it is not the usual one.
    host: &'a str,
    /// What follows, without the first `/`.
    path: &'a str,
}

impl<'a> Place<'a> {
    /// The parts of an address; `None` when it is not one of the web, or holds what no address does.
    fn of(address: &'a str) -> Option<Self> {
        let (protocol, rest) = address.split_once("://")?;
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        let sound = !host.is_empty() && !address.contains(char::is_control);
        sound.then_some(Self { protocol, host, path })
    }

    /// Whether settings written for an address (`[credential "https://host"]`) are for this one.
    fn is_under(&self, address: &str) -> bool {
        let Some(asked) = Place::of(address) else { return false };
        let path = asked.path.trim_end_matches('/');
        let inside = self
            .path
            .strip_prefix(path)
            .is_some_and(|rest| path.is_empty() || rest.is_empty() || rest.starts_with('/'));
        asked.protocol.eq_ignore_ascii_case(self.protocol) && asked.host.eq_ignore_ascii_case(self.host) && inside
    }

    /// What the settings say of one thing for this place, in the order they say it.
    fn said(&self, settings: &Config, thing: &str) -> Vec<String> {
        let mut said = Vec::new();
        let Ok(entries) = settings.entries(Some("^credential\\.")) else { return said };
        // An entry that cannot be read is passed over.
        let _ = entries.for_each(|entry| {
            let (Some(name), value) = (entry.name(), entry.value().unwrap_or_default()) else { return };
            let Some(name) = name.strip_prefix("credential.") else { return };
            let ours = match name.rsplit_once('.') {
                Some((address, name)) => name == thing && self.is_under(address),
                None => name == thing,
            };
            if ours {
                said.push(value.to_string());
            }
        });
        said
    }

    /// The last word of the settings on one thing, for what has one value.
    fn last(&self, settings: &Config, thing: &str) -> Option<String> {
        self.said(settings, thing).pop().filter(|value| !value.is_empty())
    }

    /// The commands of the helpers, in the order git asks them. An empty one forgets those before it.
    fn helpers(&self, settings: &Config) -> Vec<String> {
        let mut helpers = Vec::new();
        for named in self.said(settings, "helper") {
            if named.is_empty() {
                helpers.clear();
            } else if let Some(typed) = named.strip_prefix(TYPED) {
                helpers.push(typed.to_string());
            } else if Path::new(&named).is_absolute() || named.starts_with('/') {
                helpers.push(named);
            } else {
                helpers.push(format!("git credential-{named}"));
            }
        }
        helpers
    }

    /// The question, as helpers read it.
    fn question(&self, user: Option<&str>, with_path: bool) -> String {
        let mut question = format!("protocol={}\nhost={}\n", self.protocol, self.host);
        if with_path {
            question += &format!("path={}\n", self.path);
        }
        if let Some(user) = user {
            question += &format!("username={user}\n");
        }
        question
    }
}

/// Asks a helper, started in an empty folder. A helper that fails has said nothing.
fn ask(helper: &str, question: &str, neutral: &Path) -> std::io::Result<String> {
    let mut shell = Command::new("sh");
    shell.arg("-c").arg(format!("{helper} get"));
    // Windows has a shell only where git put its own on the path: most helpers are a program and some words.
    let mut words = helper.split_whitespace();
    let mut plain = Command::new(words.next().unwrap_or_default());
    plain.args(words).arg("get");
    let mut child = started(shell, neutral).or_else(|_| started(plain, neutral))?;
    if let Some(mut input) = child.stdin.take() {
        // A helper may answer without reading the question.
        let _ = input.write_all(question.as_bytes());
    }
    let output = child.wait_with_output()?;
    let said = if output.status.success() { output.stdout } else { Vec::new() };
    Ok(String::from_utf8(said).unwrap_or_default())
}

/// Starts a command in an empty folder, away from every history.
fn started(mut command: Command, neutral: &Path) -> std::io::Result<std::process::Child> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        /// `CREATE_NO_WINDOW` of the Windows API: no black window beside the app.
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
    }
    if let Some(above) = neutral.parent() {
        command.env("GIT_CEILING_DIRECTORIES", above);
    }
    for of_a_folder in ["GIT_DIR", "GIT_WORK_TREE", "GIT_COMMON_DIR"] {
        command.env_remove(of_a_folder);
    }
    command.current_dir(neutral).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings of a computer, with these lines.
    fn settings(folder: &Path, lines: &str) -> Config {
        let file = folder.join("gitconfig");
        std::fs::write(&file, lines).expect("written");
        Config::open(&file).expect("read")
    }

    /// The helpers for an address.
    fn helpers(lines: &str, address: &str) -> Vec<String> {
        let folder = tempfile::tempdir().expect("a folder");
        Place::of(address).expect("an address").helpers(&settings(folder.path(), lines))
    }

    #[test]
    fn helpers_are_those_of_the_place_in_the_order_of_the_settings() {
        let lines = "[credential]\n\thelper = store\n\thelper = /opt/keys --all\n\
                     [credential \"https://git.example.org\"]\n\thelper =\n\thelper = !gh auth git-credential\n\
                     [credential \"https://example.org/teams/fluid/\"]\n\thelper = fluid\n";
        let usual = ["git credential-store", "/opt/keys --all"];
        assert_eq!(helpers(lines, "https://other.org/a.git"), usual);
        assert_eq!(helpers(lines, "https://git.example.org/a.git"), ["gh auth git-credential"]);
        assert_eq!(helpers(lines, "https://ana@GIT.example.org/a.git"), ["gh auth git-credential"]);
        assert_eq!(helpers(lines, "https://git.example.org.evil.org/a.git"), usual);
        assert_eq!(helpers(lines, "http://git.example.org/a.git"), usual);
        assert_eq!(helpers(lines, "https://example.org/teams/fluid/a.git").len(), 3);
        assert_eq!(helpers(lines, "https://example.org/teams/fluids/a.git").len(), 2);
    }

    /// The settings of the whole computer are asked before those of the person, who may forget them.
    #[test]
    fn helpers_of_the_computer_come_before_those_of_the_person() {
        let folder = tempfile::tempdir().expect("a folder");
        let of_both = |person: &str| {
            let (system, global) = (folder.path().join("system"), folder.path().join("global"));
            std::fs::write(&system, "[credential]\n\thelper = store\n").expect("written");
            std::fs::write(&global, person).expect("written");
            let mut both = Config::new().expect("settings");
            both.add_file(&global, git2::ConfigLevel::Global, false).expect("read");
            both.add_file(&system, git2::ConfigLevel::System, false).expect("read");
            Place::of("https://a.org/x").expect("an address").helpers(&both)
        };
        assert_eq!(of_both("[credential]\n\thelper = cache\n"), ["git credential-store", "git credential-cache"]);
        assert_eq!(of_both("[credential]\n\thelper =\n\thelper = cache\n"), ["git credential-cache"]);
    }

    #[test]
    fn an_address_or_a_name_with_a_line_in_it_asks_nothing() {
        let folder = tempfile::tempdir().expect("a folder");
        let settings = settings(folder.path(), "[credential]\n\thelper = \"!echo username=a; echo password=b; :\"\n");
        assert_eq!(kept(&settings, "https://a.org/x", None), Some(("a".into(), "b".into())));
        assert_eq!(kept(&settings, "https://a.org/x\nhost=b.org", None), None);
        assert_eq!(kept(&settings, "https://a.org/x", Some("a\nhost=b.org")), None);
        assert_eq!(kept(&settings, "/shared/paper", None), None);
    }

    /// The helper writes where it was started and what git finds from there.
    #[test]
    fn a_helper_starts_in_an_empty_folder_outside_every_history() {
        let folder = tempfile::tempdir().expect("a folder");
        let noted = folder.path().join("noted.txt").display().to_string().replace('\\', "/");
        let lines = format!(
            "[credential]\n\tusername = ana\n\tuseHttpPath = true\n\
             \thelper = \"!f() {{ (pwd; ls -A; echo in $GIT_DIR; cat) > '{noted}'; echo password=secret=1; }}; f\"\n"
        );
        let found = kept(&settings(folder.path(), &lines), "https://a.org:8443/x.git", None);
        assert_eq!(found, Some(("ana".into(), "secret=1".into())));
        let said = std::fs::read_to_string(folder.path().join("noted.txt")).expect("noted");
        let lines: Vec<&str> = said.lines().collect();
        let here = std::env::current_dir().expect("a folder").display().to_string();
        assert_ne!(lines[0], here);
        assert!(!Path::new(lines[0]).exists(), "a folder of its own, gone since");
        assert_eq!(lines[1..], ["in", "protocol=https", "host=a.org:8443", "path=x.git", "username=ana"]);
    }
}
