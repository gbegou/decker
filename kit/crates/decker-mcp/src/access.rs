//! Which files an assistant may touch.
//!
//! The person gives folders (`decker mcp --root`), by default the one the program was started
//! in. A path is compared with them as the full path of the file it leads to, links and `..`
//! followed, so that no way of writing a path leads out unseen. Outside them the person is
//! asked, each time about one path.

use std::path::{Path, PathBuf};

use decker_session::existing_path;

use crate::consent::{Caller, Permission};
use crate::outcome::{refuse, Stop};

/// The full path of a file that may not exist yet: the part that exists is followed, the
/// rest is added as written. `None` when the rest climbs out (`..`) or nothing of it exists.
fn full(path: &Path) -> Option<PathBuf> {
    if let Ok(full) = existing_path(path) {
        return Some(full);
    }
    // A link that leads to nothing would be written through to wherever it points.
    if path.is_symlink() {
        return None;
    }
    let name = path.file_name()?;
    // `file_name` is `None` for a path that ends in `..`, so what is added is a plain name.
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
    Some(full(parent)?.join(name))
}

/// The path an assistant wrote, as a full path: relative to the first folder given, `~` for
/// the person's folder.
///
/// # Errors
///
/// A refusal when it leads nowhere.
pub fn resolve(caller: &Caller, written: &str) -> Result<PathBuf, Stop> {
    let written = written.trim();
    if written.is_empty() {
        return Err(refuse("The path is empty. `list_documents` shows what there is."));
    }
    let home = written.strip_prefix("~/").and_then(|rest| Some(home()?.join(rest)));
    let path = home.unwrap_or_else(|| PathBuf::from(written));
    let path = match caller.roots.first() {
        Some(root) if path.is_relative() => root.join(path),
        _ => path,
    };
    full(&path).ok_or_else(|| refuse(format!("There is no such place: {}.", path.display())))
}

/// Whether a full path is in one of the folders given.
pub fn is_inside(caller: &Caller, path: &Path) -> bool {
    caller.roots.iter().any(|root| existing_path(root).is_ok_and(|root| path.starts_with(root)))
}

/// Goes on when a path may be used, and stops with a question otherwise. `what` says what
/// for, after "The assistant wants to": "open", "take a picture from".
///
/// # Errors
///
/// [`Stop::Ask`] when the path is outside the folders given and was not allowed.
pub fn permit(caller: &Caller, path: &Path, what: &str) -> Result<(), Stop> {
    if is_inside(caller, path) {
        return Ok(());
    }
    let shown = path.display();
    caller.permit(
        Permission::Files,
        format!("{what} {shown}"),
        format!("Allow {} to {what} {shown}? It is outside the allowed folders.", caller.name),
    )
}

/// The person's folder, as the system says.
fn home() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(name).map(PathBuf::from).filter(|home| home.is_absolute())
}

/// The folder a server may touch when none was given: the one it was started in, unless that
/// is a place where everything is (the person's folder, the top of a disk, the program's own
/// folder on Windows), as when a program with windows starts it.
pub fn usual_root() -> Option<PathBuf> {
    let folder = existing_path(&std::env::current_dir().ok()?).ok()?;
    let is = |other: Option<PathBuf>| other.and_then(|other| existing_path(&other).ok()).is_some_and(|o| o == folder);
    let holds_home = home().and_then(|home| existing_path(&home).ok()).is_some_and(|home| home.starts_with(&folder));
    let system = is(std::env::var_os("SystemRoot").map(|root| PathBuf::from(root).join("System32")));
    (!holds_home && !system && folder.parent().is_some()).then_some(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A caller given one folder.
    fn caller(root: &Path) -> Caller {
        Caller { name: "Helper".into(), roots: vec![root.to_path_buf()], ..Caller::default() }
    }

    #[test]
    fn a_path_inside_goes_on_and_one_that_climbs_out_asks() {
        let place = tempfile::tempdir().expect("a folder");
        let root = place.path().join("talks");
        std::fs::create_dir(&root).expect("made");
        std::fs::write(place.path().join("secret.png"), "x").expect("written");
        let caller = caller(&root);
        let inside = resolve(&caller, "new.dks").expect("a place");
        assert_eq!(permit(&caller, &inside, "open"), Ok(()));
        let outside = resolve(&caller, "../secret.png").expect("a place");
        assert!(matches!(permit(&caller, &outside, "open"), Err(Stop::Ask(_))));
        // A folder beside whose name starts the same is outside too.
        std::fs::create_dir(place.path().join("talks-old")).expect("made");
        let beside = resolve(&caller, "../talks-old/x.dks").expect("a place");
        assert!(!is_inside(&caller, &beside));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_out_is_outside() {
        let place = tempfile::tempdir().expect("a folder");
        let root = place.path().join("talks");
        std::fs::create_dir(&root).expect("made");
        std::fs::write(place.path().join("secret.png"), "x").expect("written");
        std::os::unix::fs::symlink(place.path().join("secret.png"), root.join("figure.png")).expect("linked");
        let caller = caller(&root);
        assert!(!is_inside(&caller, &resolve(&caller, "figure.png").expect("a place")));
    }
}
