//! A person's own copy of a macro of an extension, to change it.
//!
//! The macro goes to their macros folder, with the folder of its own name that it reads (`first_page.py` and
//! `first_page/`). Nothing touches the copy afterwards. It says which text it was made from, so that the list can tell when
//! the extension has another one by now.

use std::path::{Path, PathBuf};

use super::types::Extension;
use crate::macros::read_text;
use crate::scripting::fingerprint;

/// What the line of a copy starts with that says where it comes from.
const COPIED: &str = "# Copied from ";

/// What stands before the version in that line.
const VERSION: &str = ", version ";

/// Copies a macro of one of the `extensions` to the folder `mine`, with the folder it reads beside it. Gives its path.
///
/// # Errors
///
/// A sentence for the person when it is no macro of an extension, or they have a file of that name, or it cannot be
/// written.
pub(crate) fn copy(extensions: &[Extension], file: &Path, mine: &Path) -> Result<PathBuf, String> {
    let has_it = |one: &&Extension| one.macros.iter().any(|entry| Path::new(&entry.path) == file);
    let (Some(extension), Some(name)) = (extensions.iter().find(has_it), file.file_name()) else {
        return Err(format!("{} is not a macro of an extension.", file.display()));
    };
    let target = mine.join(name);
    if target.exists() {
        return Err(format!("You already have a copy: {}. Rename it to make another.", target.display()));
    }
    let text = std::fs::read_to_string(file).map_err(|error| decker_disk::not_opened(file, &error))?;
    let inside = file.strip_prefix(&extension.folder).unwrap_or(file).to_string_lossy().replace('\\', "/");
    let note = format!(
        "{COPIED}{}/{inside}{VERSION}{} ({}). It is yours: decker never changes it.",
        extension.id,
        extension.version,
        fingerprint(&text)
    );
    std::fs::create_dir_all(mine).map_err(|error| decker_disk::not_saved(mine, &error))?;
    copy_folder(&file.with_extension(""), &target.with_extension(""))?;
    std::fs::write(&target, noted(&text, &note)).map_err(|error| decker_disk::not_saved(&target, &error))?;
    Ok(target)
}

/// Copies what is in a folder, when it is there; a file already in the other one stays.
fn copy_folder(from: &Path, to: &Path) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(from) else { return Ok(()) };
    std::fs::create_dir_all(to).map_err(|error| decker_disk::not_saved(to, &error))?;
    for entry in entries.flatten() {
        let (path, target) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy_folder(&path, &target)?;
        } else if !target.exists() {
            // Read and written, not copied: an installed file may be read-only, and the copy is there to be changed.
            let bytes = std::fs::read(&path).map_err(|error| decker_disk::not_opened(&path, &error))?;
            std::fs::write(&target, bytes).map_err(|error| decker_disk::not_saved(&target, &error))?;
        }
    }
    Ok(())
}

/// The text of a copy: that of the macro, with the note after its description.
fn noted(text: &str, note: &str) -> String {
    // After the text in quotes the macro starts with, whose first line is its name.
    let end = text.find("\"\"\"").and_then(|start| Some(start + 3 + text[start + 3..].find("\"\"\"")? + 3));
    match end {
        Some(end) => format!("{}\n\n{note}{}", &text[..end], &text[end..]),
        None => format!("{text}\n{note}\n"),
    }
}

/// Whether a macro is a copy of one of these extensions whose text is another by now.
pub(crate) fn is_outdated(source: &str, extensions: &[Extension]) -> bool {
    let changed = |(extension, file, mark): (&Extension, &str, &str)| {
        Some(fingerprint(&read_text(&Path::new(&extension.folder).join(file))?) != mark)
    };
    origin(source, extensions).and_then(changed).unwrap_or(false)
}

/// Where a copy comes from: the extension, the file in it, and the fingerprint that this had. `None` when the macro is
/// no copy, or the extension is not there.
pub(super) fn origin<'a>(source: &'a str, extensions: &'a [Extension]) -> Option<(&'a Extension, &'a str, &'a str)> {
    let (place, rest) = source.lines().find_map(|line| line.strip_prefix(COPIED))?.split_once(VERSION)?;
    let (id, file) = place.split_once('/')?;
    let mark = rest.split_once('(')?.1.split_once(')')?.0;
    let extension = extensions.iter().find(|one| one.id == id && one.problem.is_none())?;
    Some((extension, file, mark))
}

#[cfg(test)]
mod tests {
    use decker_session::Settings;

    use super::super::{all, Beside};
    use super::*;

    #[test]
    fn a_copy_has_what_the_macro_reads_and_tells_when_the_extension_has_another() {
        let home = tempfile::tempdir().expect("a folder");
        let labs = home.path().join("extensions/labs");
        std::fs::create_dir_all(labs.join("cover")).expect("a folder");
        let write = |name: &str, text: &str| std::fs::write(labs.join(name), text).expect("written");
        write("extension.toml", "id = 'labs'\nname = 'Labs'\nversion = '1.2.0'\nmacros = [{file = 'cover.py'}]\n");
        write("cover.py", "\"\"\"Cover\n\nPuts a cover.\n\"\"\"\nprint('a cover')\n");
        write("cover/document.md", "Cover\n");
        let settings = Settings::at(Some(home.path().to_path_buf()));
        let beside = Beside { folder: home.path(), key: home.path(), presentation: false };
        let found = all(&settings, Some(&beside));
        let mine = home.path().join("macros");
        let copied = copy(&found, &labs.join("cover.py"), &mine).expect("copied");
        assert!(mine.join("cover/document.md").is_file());
        let text = std::fs::read_to_string(&copied).expect("text");
        assert!(text.contains("# Copied from labs/cover.py, version 1.2.0 ("), "{text}");
        assert!(!is_outdated(&text, &found));
        assert!(copy(&found, &labs.join("cover.py"), &mine).expect_err("there is one").contains("already"));
        assert!(copy(&found, &copied, &mine).is_err(), "not a macro of an extension");
        write("cover.py", "\"\"\"Cover\"\"\"\nprint('better')\n");
        assert!(is_outdated(&text, &found));
    }
}
