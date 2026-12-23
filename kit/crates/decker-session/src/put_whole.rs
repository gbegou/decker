//! Writing a file whole or not at all.

use std::io::Write;
use std::path::Path;

/// Writes a whole file in the place of another, or leaves the other as it was: the content goes
/// to a hidden file beside it, which then takes its place. With `sure`, it waits until the disk
/// has the content: without that, a power cut just after could leave an empty file under the
/// name of the document.
///
/// The new file is where the old one was and may be read by the same people: a link leads to the
/// file that is replaced, whose rights are kept, and a file that is read-only is refused.
pub(crate) fn put_whole(path: &Path, content: &[u8], sure: bool) -> std::io::Result<()> {
    let linked = std::fs::symlink_metadata(path).is_ok_and(|there| there.is_symlink());
    let followed = if linked { path.canonicalize()? } else { path.to_path_buf() };
    let path = followed.as_path();
    let rights = std::fs::metadata(path).ok().map(|there| there.permissions());
    if rights.as_ref().is_some_and(std::fs::Permissions::readonly) {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "the file is read-only"));
    }
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let beside = path.with_file_name(format!(".{}.saving", name.trim_start_matches('.')));
    let written = std::fs::File::create(&beside).and_then(|mut file| {
        file.write_all(content)?;
        if sure {
            file.sync_all()?;
        }
        Ok(())
    });
    let done = written.and_then(|()| {
        if let Some(rights) = rights {
            // A disk that knows no such rights is no reason not to save.
            let _ = std::fs::set_permissions(&beside, rights);
        }
        std::fs::rename(&beside, path)
    });
    if done.is_err() {
        // On a full disk, what was written of it takes the room the person needs.
        let _ = std::fs::remove_file(&beside);
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_written_leaves_the_file_that_was_there_and_nothing_beside_it() {
        let place = tempfile::tempdir().expect("a folder to write in");
        // A folder in the place of the file refuses the last step, as a file held open by
        // another program does on Windows.
        let path = place.path().join("document.md");
        std::fs::create_dir_all(path.join("inside")).expect("made");
        assert!(put_whole(&path, b"new", true).is_err());
        assert!(path.join("inside").is_dir());
        assert_eq!(std::fs::read_dir(place.path()).expect("the folder").count(), 1, "nothing is left beside it");
        // And in the place of the file beside it, the first step.
        let path = place.path().join("refs.bib");
        std::fs::write(&path, "old").expect("written");
        std::fs::create_dir_all(place.path().join(".refs.bib.saving/inside")).expect("made");
        assert!(put_whole(&path, b"new", true).is_err());
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "old");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link_the_rights_stay_and_a_read_only_file_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let place = tempfile::tempdir().expect("a folder to write in");
        let (file, link) = (place.path().join("real.bib"), place.path().join("refs.bib"));
        std::fs::write(&file, "old").expect("written");
        std::os::unix::fs::symlink(&file, &link).expect("linked");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).expect("set");
        put_whole(&link, b"new", true).expect("written");
        assert!(std::fs::symlink_metadata(&link).expect("there").is_symlink());
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "new");
        assert_eq!(std::fs::metadata(&file).expect("there").permissions().mode() & 0o777, 0o640);
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o440)).expect("set");
        put_whole(&link, b"newer", true).expect_err("read-only");
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "new");
    }
}
