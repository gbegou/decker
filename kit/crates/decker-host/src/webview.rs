//! How a test drives an installed app on Windows.
//!
//! The apps are drawn by WebView2, and a test reaches one through msedgedriver, which starts
//! the app with two variables: `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` (with the debugging
//! port to open) and `WEBVIEW2_USER_DATA_FOLDER` (where it then reads the port's number).
//! WebView2 is meant to read them by itself, but on the CI runner it did not: the browser
//! started without the port and no test could begin. The apps therefore hand the two values
//! over themselves, and only when `DECKER_DRIVEN` is `1`, which the smoke tests set: a
//! debugging port lets any program of the computer read the document, so it never opens for
//! a person.

use std::path::PathBuf;

/// What the web view library (wry) gives the browser when an app says nothing. Arguments of
/// our own replace these, so they are repeated.
const USUAL: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";

/// What every window of a driven app is made with. All of them must have the same values:
/// WebView2 refuses a second window whose arguments differ from the first's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Driven {
    /// The arguments of the browser.
    pub arguments: String,
    /// The folder of the browser's data, when the driver names one.
    pub data_folder: Option<PathBuf>,
}

/// What a test asks of the windows; `None` when a person started the app.
pub fn driven() -> Option<Driven> {
    driven_by(|name| std::env::var(name).ok())
}

/// [`driven`], with the variables read through a function, so that a test needs not set those
/// of the whole process.
fn driven_by(variable: impl Fn(&str) -> Option<String>) -> Option<Driven> {
    if variable("DECKER_DRIVEN").as_deref() != Some("1") {
        return None;
    }
    let asked = variable("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS")?;
    let data_folder = variable("WEBVIEW2_USER_DATA_FOLDER").filter(|folder| !folder.is_empty()).map(PathBuf::from);
    Some(Driven { arguments: format!("{USUAL} {asked}"), data_folder })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The variables msedgedriver sets, with or without the one of the smoke tests.
    fn variables(name: &str, driven: bool) -> Option<String> {
        match name {
            "DECKER_DRIVEN" => driven.then(|| "1".to_string()),
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS" => Some("--remote-debugging-port=0".to_string()),
            "WEBVIEW2_USER_DATA_FOLDER" => Some("C:/driver".to_string()),
            _ => None,
        }
    }

    #[test]
    fn a_driven_app_gives_the_port_and_keeps_the_usual_arguments() {
        let driven = driven_by(|name| variables(name, true)).unwrap();
        assert_eq!(driven.arguments, format!("{USUAL} --remote-debugging-port=0"));
        assert_eq!(driven.data_folder, Some(PathBuf::from("C:/driver")));
    }

    #[test]
    fn no_port_opens_for_a_person() {
        assert_eq!(driven_by(|name| variables(name, false)), None);
    }
}
