//! Opening the address of a link of a document in the person's browser or mail program.
//!
//! A document comes from anyone: its links are only opened when they are web or mail
//! addresses, never a file or a program, and the address is given to the system's
//! opener as one argument, without a shell that could read it as commands.

/// The address to open for the address of a link, or why it is not opened.
///
/// `www.example.org` and `example.org` are taken for `https://…`, `doi:10.1/x` for its
/// page at doi.org, and a bare e-mail address for `mailto:`.
///
/// ```
/// use decker_host::address_to_open;
///
/// assert_eq!(address_to_open("example.org").as_deref(), Ok("https://example.org"));
/// assert_eq!(address_to_open("doi:10.1017/jfm").as_deref(), Ok("https://doi.org/10.1017/jfm"));
/// assert!(address_to_open("file:///etc/passwd").is_err());
/// ```
///
/// # Errors
///
/// A sentence for the person when the address is not a web or mail address.
pub fn address_to_open(address: &str) -> Result<String, String> {
    let address = address.trim();
    let lower = address.to_ascii_lowercase();
    let target = if let Some(doi) = address.strip_prefix("doi:") {
        format!("https://doi.org/{doi}")
    } else if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:") {
        address.to_string()
    } else if address.contains('@') && !address.contains(':') {
        format!("mailto:{address}")
    } else if !address.contains(':') && address.contains('.') {
        format!("https://{address}")
    } else {
        return Err(format!("Could not open {address}: decker opens only web and email addresses."));
    };
    // A space, a quote or a control character has no place in an address: it could be
    // read as a second argument by some openers.
    if target.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"') {
        return Err(format!("Could not open {address}: the address is not valid."));
    }
    Ok(target)
}

/// Opens a web or mail address with the system's own opener.
///
/// # Errors
///
/// A sentence for the person when the address is refused (see [`address_to_open`]) or
/// the opener cannot be started.
pub(crate) fn open(address: &str) -> Result<(), String> {
    let target = address_to_open(address)?;
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("rundll32");
        command.arg("url.dll,FileProtocolHandler");
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(&target)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open {target}: {}.", decker_disk::why("the opener", &error)))
}

/// Opens a page of the web, and nothing else: an address an entry of a library has.
///
/// # Errors
///
/// A sentence for the person when the address is not one of the web, or the browser cannot be started.
pub(crate) fn open_page(address: &str) -> Result<(), String> {
    open(page_to_open(address)?)
}

/// The address of a page of the web, or why it is not opened.
fn page_to_open(address: &str) -> Result<&str, String> {
    let lower = address.trim().to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        Ok(address)
    } else {
        Err(format!("Could not open {address}: decker opens only web addresses, which start with https:// or http://."))
    }
}

/// Opens a file with the program the person reads such files with.
///
/// # Errors
///
/// A sentence for the person when the file is no document ([`decker_session::is_opened`]) or the opener
/// cannot be started.
pub(crate) fn open_file(file: &std::path::Path) -> Result<(), String> {
    // A library comes from anyone: what it names is opened when it is a document, never run.
    if !decker_session::is_opened(file) {
        return Err(format!("decker does not open files such as {}. Choose Show in folder.", file.display()));
    }
    open_folder(file)
}

/// Answers `OpenExported`: opens what an export wrote, or shows it in its folder.
pub(crate) fn exported_call(path: &str, show: bool) -> crate::messages::Reply {
    let open = if show { show_file } else { open_exported };
    open(std::path::Path::new(path)).map_or_else(crate::messages::Reply::Failed, |()| crate::messages::Reply::Done)
}

/// Opens what an export wrote: a document, as [`open_file`] does, or the folder of a project.
///
/// # Errors
///
/// A sentence for the person when it is not there anymore, is no document, or the opener cannot be started.
fn open_exported(path: &std::path::Path) -> Result<(), String> {
    match exported(path) {
        Exported::Missing => Err(format!("Could not find {}. It was moved or deleted.", path.display())),
        Exported::File => open_file(path),
        Exported::Folder => open_folder(path),
        Exported::Bundle => show_file(path),
    }
}

/// What an export wrote, for whoever opens it.
#[derive(Debug, PartialEq, Eq)]
enum Exported {
    /// It is not there anymore.
    Missing,
    /// A file.
    File,
    /// A folder.
    Folder,
    /// A folder whose name has an ending: macOS may take it for a program, and run it.
    Bundle,
}

/// What is at a path.
fn exported(path: &std::path::Path) -> Exported {
    match (path.is_dir(), path.exists()) {
        (true, _) if path.extension().is_some() => Exported::Bundle,
        (true, _) => Exported::Folder,
        (_, true) => Exported::File,
        _ => Exported::Missing,
    }
}

/// Shows a file in its folder, in the file manager of the computer. The file is chosen there, except on
/// Linux, where only the folder opens: its file managers agree on no way to say it.
///
/// # Errors
///
/// A sentence for the person when the file manager cannot be started.
pub(crate) fn show_file(file: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut command = {
        // Not `arg`: Explorer reads its own line, and wants the quotes around the path alone.
        use std::os::windows::process::CommandExt as _;
        let mut command = std::process::Command::new("explorer");
        command.raw_arg(format!("/select,\"{}\"", file.display()));
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg("-R").arg(file);
        command
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(file.parent().unwrap_or(file));
        command
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not show {}: {}.", file.display(), decker_disk::why("the opener", &error)))
}

/// Shows a folder of the person's in the file manager of the computer.
///
/// # Errors
///
/// A sentence for the person when the opener cannot be started.
pub(crate) fn open_folder(folder: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(folder)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open {}: {}.", folder.display(), decker_disk::why("the opener", &error)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_of_an_entry_is_a_page_of_the_web() {
        assert!(page_to_open("https://doi.org/10.1/x").is_ok() && page_to_open("HTTP://a.org").is_ok());
        for refused in ["file:///etc/passwd", "mailto:ana@a.org", "a.org", "javascript:alert(1)", "\\\\server\\x"] {
            assert!(page_to_open(refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn what_was_exported_is_opened_when_it_is_a_document_or_a_folder() {
        let folder = tempfile::tempdir().unwrap();
        let project = folder.path().join("paper-latex");
        let bundle = folder.path().join("paper.app");
        let script = folder.path().join("run.sh");
        std::fs::create_dir(&project).unwrap();
        std::fs::create_dir(&bundle).unwrap();
        std::fs::write(&script, "").unwrap();
        assert_eq!(exported(&project), Exported::Folder);
        assert_eq!(exported(&bundle), Exported::Bundle, "shown, never run");
        assert_eq!(exported(&script), Exported::File);
        assert!(open_exported(&script).unwrap_err().contains("Show in folder"));
        assert!(open_exported(&folder.path().join("gone.pdf")).unwrap_err().contains("moved or deleted"));
    }

    #[test]
    fn web_and_mail_addresses_are_completed_and_others_refused() {
        assert_eq!(address_to_open("https://typst.app/docs").as_deref(), Ok("https://typst.app/docs"));
        assert_eq!(address_to_open(" www.a.org ").as_deref(), Ok("https://www.a.org"));
        assert_eq!(address_to_open("ana@a.org").as_deref(), Ok("mailto:ana@a.org"));
        assert_eq!(address_to_open("mailto:ana@a.org").as_deref(), Ok("mailto:ana@a.org"));
        for refused in ["file:///etc/passwd", "javascript:alert(1)", "figures", "https://a.org/x y", "/bin/sh"] {
            assert!(address_to_open(refused).is_err(), "{refused}");
        }
    }
}
