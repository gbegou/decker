//! What is known of the program and of the computer it runs on.
//!
//! What only the windows' library can tell (the screens, the version of the web view) is
//! given by the app ([`set_platform`]); the rest is asked of the system here, by its own small
//! programs (`reg` on Windows, `sw_vers` on macOS): each is given a short time, since a report of
//! a problem must come even from a computer in trouble.

use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::OnceLock;
use std::time::Duration;

/// A line of a report: what it is about, and what is known of it.
pub(crate) type Fact = (String, String);

/// How long a small program of the system may take to answer.
const PATIENCE: Duration = Duration::from_secs(3);

/// Where a window is on the desktop, in pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The window's name in the app: `main`.
    pub window: String,
    /// Its left edge; below 0 on a screen to the left of the main one.
    pub x: i32,
    /// Its top edge; below 0 on a screen above the main one.
    pub y: i32,
    /// How wide it is, with its borders.
    pub width: u32,
    /// How high it is, with its title bar.
    pub height: u32,
}

/// Opens the web inspector of the window named, or says why it cannot.
pub type Inspect = Box<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

/// What an app with windows can do for the diagnostics. The command line has none.
pub struct Platform {
    /// The web view, the screens, the windows: name and value.
    pub facts: Box<dyn Fn() -> Vec<(String, String)> + Send + Sync>,
    /// The windows that can be seen now.
    pub windows: Box<dyn Fn() -> Vec<Frame> + Send + Sync>,
    /// Opens the web inspector of a window.
    pub inspect: Inspect,
}

/// What the app gave.
static PLATFORM: OnceLock<Platform> = OnceLock::new();

/// Gives what the app can do for the diagnostics. Called once, when it starts.
pub fn set_platform(platform: Platform) {
    let _ = PLATFORM.set(platform);
}

/// What the app gave, if it is an app with windows.
pub(crate) fn platform() -> Option<&'static Platform> {
    PLATFORM.get()
}

/// Runs something on a thread of its own and waits for its answer, no longer than `limit`:
/// a part of the program that is stuck must not keep the report from being made.
pub(crate) fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (answer, answered) = channel();
    let started = std::thread::Builder::new().name("diagnosis".into()).spawn(move || {
        // Nobody may be waiting any more.
        let _ = answer.send(work());
    });
    started.ok()?;
    answered.recv_timeout(limit).ok()
}

/// A program of the system that opens no console window (on Windows, one would flash).
pub fn quiet(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// `CREATE_NO_WINDOW` of the Windows API.
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
    }
    command
}

/// What a program of the system answers, without the spaces around; `None` when it is not
/// there, fails, or takes too long.
pub(crate) fn asked(program: &str, arguments: &[&str]) -> Option<String> {
    let mut command = quiet(program);
    command.args(arguments);
    let output = within(PATIENCE, move || command.output().ok())??;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !text.is_empty()).then_some(text)
}

/// A value of the registry of Windows; `None` when it is not there, or on another system.
pub(crate) fn registry(key: &str, value: Option<&str>) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let answer = match value {
        Some(value) => asked("reg", &["query", key, "/v", value]),
        None => asked("reg", &["query", key, "/ve"]),
    }?;
    registry_value(&answer)
}

/// The value in an answer of `reg query`: what follows its type (`REG_SZ`).
fn registry_value(answer: &str) -> Option<String> {
    let line = answer.lines().find(|line| line.contains("REG_"))?;
    let after = &line[line.find("REG_")?..];
    Some(after.split_once(char::is_whitespace)?.1.trim().to_string())
}

/// The version of decker and its commit: `0.1.0 (1a2b3c4d5)`.
pub(crate) fn version() -> String {
    let commit = env!("DECKER_COMMIT");
    format!("{} ({})", env!("CARGO_PKG_VERSION"), if commit.is_empty() { "unknown commit" } else { commit })
}

/// A fact, from its name and its value.
pub(crate) fn fact(name: &str, value: impl Into<String>) -> Fact {
    (name.to_string(), value.into())
}

/// The program: its version, how it was built, where its files are.
pub(crate) fn program() -> Vec<Fact> {
    let abi = if cfg!(target_env = "msvc") {
        " (msvc)"
    } else if cfg!(target_env = "gnu") {
        " (gnu)"
    } else {
        ""
    };
    let build = if cfg!(debug_assertions) { "development" } else { "release" };
    let path = |path: Option<std::path::PathBuf>| path.map_or("none".to_string(), |path| path.display().to_string());
    // The arguments hold the document opened: its path, shortened like every other.
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    vec![
        fact("version", version()),
        fact("Typst", decker_typeset::typst_version()),
        fact("built for", format!("{} {}{abi}, {build}", std::env::consts::OS, std::env::consts::ARCH)),
        fact("program", path(std::env::current_exe().ok())),
        fact("started with", if arguments.is_empty() { "nothing".to_string() } else { arguments.join(" ") }),
        fact("run", super::journal::run_name()),
        fact("debug mode", if super::mode::is_on() { "on" } else { "off" }),
        fact("settings folder", path(decker_spell::settings_folder())),
        fact("log", path(super::journal::file())),
    ]
}

/// The computer: the system, its language, its keyboard, its screens and web view when the
/// app tells.
pub(crate) fn computer() -> Vec<Fact> {
    let mut facts = vec![
        fact("system", system()),
        fact("language", language()),
        fact("keyboard", keyboard()),
        fact("processors", std::thread::available_parallelism().map_or("?".to_string(), |count| count.to_string())),
    ];
    facts.extend(variables());
    if let Some(platform) = platform() {
        // The windows' library answers on the thread that draws, which may be what is stuck.
        match within(PATIENCE, || (platform.facts)()) {
            Some(told) => facts.extend(told),
            None => facts.push(fact("windows", "the thread that draws the windows did not answer in 3 s")),
        }
    }
    facts
}

/// The system and its version.
fn system() -> String {
    let told = if cfg!(windows) {
        let key = "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
        let part = |name| registry(key, Some(name)).unwrap_or_default();
        let (name, display, build) = (part("ProductName"), part("DisplayVersion"), part("CurrentBuildNumber"));
        // Windows 11 still says "Windows 10" there; the build number tells.
        Some(format!("{name} {display} (build {build})"))
    } else if cfg!(target_os = "macos") {
        asked("sw_vers", &["-productVersion"]).map(|version| format!("macOS {version}"))
    } else {
        let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
        let name = release.lines().find_map(|line| line.strip_prefix("PRETTY_NAME=")).map(|name| name.replace('"', ""));
        let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
        name.map(|name| format!("{name}, Linux {}", kernel.trim()))
    };
    told.unwrap_or_else(|| std::env::consts::OS.to_string())
}

/// The language of the system.
fn language() -> String {
    let variable = |name| std::env::var(name).ok().filter(|value: &String| !value.is_empty());
    let told = if cfg!(windows) {
        registry("HKCU\\Control Panel\\International", Some("LocaleName"))
    } else {
        variable("LC_ALL").or_else(|| variable("LC_CTYPE")).or_else(|| variable("LANG"))
    };
    told.unwrap_or_else(|| "not said".to_string())
}

/// The keyboard layouts the person can switch between, when the system tells. On Windows,
/// numbers: `0000040c` is French, `00000409` American.
fn keyboard() -> String {
    let told = if cfg!(windows) {
        asked("reg", &["query", "HKCU\\Keyboard Layout\\Preload"]).map(|answer| {
            let layouts: Vec<String> = answer.lines().filter_map(registry_value).collect();
            layouts.join(", ")
        })
    } else if cfg!(target_os = "macos") {
        asked("defaults", &["read", "com.apple.HIToolbox", "AppleCurrentKeyboardLayoutInputSourceID"])
    } else {
        asked("setxkbmap", &["-query"]).map(|answer| {
            let lines: Vec<String> =
                answer.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
            lines.join(", ")
        })
    };
    told.unwrap_or_else(|| "not said".to_string())
}

/// The environment variables that change how decker or its web view behaves, those set only.
fn variables() -> Vec<Fact> {
    let wanted = |name: &str| {
        let starts = ["DECKER_", "WEBKIT_", "WEBVIEW2_", "GDK_", "GTK_IM", "LIBGL_"];
        starts.iter().any(|start| name.starts_with(start))
            || ["XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP", "XMODIFIERS", "CONDA_PREFIX"].contains(&name)
    };
    // `vars_os`: `vars` stops the program at a value that is not text.
    let mut found: Vec<Fact> = std::env::vars_os()
        .map(|(name, value)| (name.to_string_lossy().into_owned(), value.to_string_lossy().into_owned()))
        .filter(|(name, value)| wanted(name) && !value.is_empty())
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_of_the_registry_is_read() {
        let answer =
            "\r\nHKEY_CURRENT_USER\\Software\\Classes\\.dkw\r\n    (Default)    REG_SZ    decker.write.document\r\n";
        assert_eq!(registry_value(answer).as_deref(), Some("decker.write.document"));
        assert_eq!(registry_value("nothing here"), None);
    }

    #[test]
    fn what_does_not_answer_in_time_is_given_up() {
        assert_eq!(within(Duration::from_secs(5), || 3), Some(3));
        assert_eq!(within(Duration::from_millis(5), || std::thread::sleep(Duration::from_millis(300))), None);
        assert_eq!(asked("a-program-that-is-not-there", &[]), None);
    }

    #[test]
    fn the_program_and_the_computer_are_described() {
        let all: Vec<Fact> = program().into_iter().chain(computer()).collect();
        for name in ["version", "Typst", "built for", "system", "language", "keyboard"] {
            assert!(all.iter().any(|(found, value)| found == name && !value.is_empty()), "{name}");
        }
    }
}
