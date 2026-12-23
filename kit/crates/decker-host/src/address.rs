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

/// Opens a file with the program the person reads such files with.
///
/// # Errors
///
/// A sentence for the person when the file is no PDF or the opener cannot be started.
pub(crate) fn open_file(file: &std::path::Path) -> Result<(), String> {
    // A library comes from anyone: what it names is opened when it is a PDF, never run.
    if !file.extension().is_some_and(|end| end.eq_ignore_ascii_case("pdf")) {
        return Err(format!("{} is not a PDF file.", file.display()));
    }
    open_folder(file)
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
