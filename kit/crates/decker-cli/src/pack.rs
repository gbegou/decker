//! `decker pack` and `decker unpack`: a folder as one file, a file as a folder.
//!
//! ```text
//! $ decker unpack paper.dkw
//! paper
//! $ decker pack paper --replace
//! paper.dkw
//! ```
//!
//! What "Save as" and "Save as folder" of the apps do, for a script: a build that makes a figure in
//! the folder of a paper and sends the paper as a file, a document kept as a folder in git.

use std::path::{Path, PathBuf};

use decker_container::{copy_folder, make_folder_of, peek, ContainerError, Kind};
use decker_session::{is_presentation, DOCUMENT_FILE};

use crate::place::{working, Named};
use crate::presentation;

/// The arguments of `decker pack`.
#[derive(clap::Args)]
pub struct PackArguments {
    /// Document or presentation folder
    folder: PathBuf,
    /// Output file: `.dkw` for a document, `.dks` for a presentation, `.dkl` for layouts [default:
    /// next to the folder, with the same name]
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Replace the output file if it exists
    #[arg(long)]
    replace: bool,
}

/// The arguments of `decker unpack`.
#[derive(clap::Args)]
pub struct UnpackArguments {
    /// File to unpack: `.dkw`, `.dks` or `.dkl`. It isn't changed
    file: PathBuf,
    /// Output folder, new or empty [default: next to the file, with the same name]
    #[arg(short, long)]
    output: Option<PathBuf>,
}

/// Runs `decker pack`.
pub fn pack(arguments: &PackArguments) -> Result<(), String> {
    let named = Named::of(&arguments.folder)?;
    if named.file().is_some() {
        return Err(format!("{} is a file already.", arguments.folder.display()));
    }
    // `paper/document.md` names the document as `paper` does.
    let main = arguments.folder.is_file().then(|| arguments.folder.parent()).flatten();
    let folder = main.unwrap_or(&arguments.folder);
    let folder = decker_session::existing_path(folder).map_err(|error| decker_disk::not_opened(folder, &error))?;
    let output = match &arguments.output {
        Some(output) => output.clone(),
        None => Named::of(&folder)?.beside(&format!(".{}", kind_of(&folder)?.extension()))?,
    };
    let kind = checked(&folder, &output)?;
    if decker_session::future_path(&output).is_some_and(|output| output.starts_with(&folder)) {
        return Err(ContainerError::Inside { path: output.display().to_string() }.to_string());
    }
    write(&folder, &output, kind, arguments.replace)?;
    println!("{}", output.display());
    Ok(())
}

/// Writes the file, over the one that is there when that was asked.
fn write(folder: &Path, output: &Path, kind: Kind, replace: bool) -> Result<(), String> {
    let write = || {
        make_folder_of(output).and_then(|()| decker_container::pack(folder, output, kind)).map_err(|e| e.on_saving())
    };
    if !output.exists() {
        return write();
    }
    if !replace {
        return Err(format!("{} already exists. Choose another name, or add `--replace`.", output.display()));
    }
    // Opened as an app opens it: only a decker file is replaced, and not one an app has open or keeps
    // unsaved work of.
    let mut there = working(output)?;
    let done = write();
    there.finish();
    done
}

/// What a folder holds, told by its files.
fn kind_of(folder: &Path) -> Result<Kind, String> {
    if is_presentation(folder) {
        Ok(Kind::Presentation)
    } else if folder.join(DOCUMENT_FILE).is_file() {
        Ok(Kind::Document)
    } else {
        Err(format!("There is no document or presentation in {}.", folder.display()))
    }
}

/// The kind of file to write under the name `output`, once the folder can be read: a file nobody can
/// open is not written.
fn checked(folder: &Path, output: &Path) -> Result<Kind, String> {
    let kind = kind_of(folder)?;
    let slides = if kind == Kind::Presentation {
        presentation::open(folder)?.presentation().slides().len()
    } else {
        Named::of(folder)?.open()?;
        0
    };
    match (kind, Kind::of_path(output)) {
        (kind, Some(named)) if kind == named => Ok(kind),
        (Kind::Presentation, Some(Kind::Layouts)) if slides == 0 => Ok(Kind::Layouts),
        (Kind::Presentation, Some(Kind::Layouts)) => {
            Err(format!("Could not write {}: a file of layouts has no slides.", output.display()))
        }
        (kind, _) => {
            let what = if kind == Kind::Document { "document" } else { "presentation" };
            let ending = kind.extension();
            Err(format!("Could not write {}: a {what} needs a name that ends in .{ending}.", output.display()))
        }
    }
}

/// Runs `decker unpack`.
pub fn unpack(arguments: &UnpackArguments) -> Result<(), String> {
    let file = &arguments.file;
    if file.is_dir() {
        return Err(format!("{} is a folder already.", file.display()));
    }
    // Says what is wrong with a file that is not one of decker's, or not there.
    peek(file).map_err(|error| error.to_string())?;
    let named = Named::of(file)?;
    let output = match &arguments.output {
        Some(output) => output.clone(),
        None => file.with_extension(""),
    };
    copy_folder(named.folder(), &output, &[]).map_err(|error| error.to_string())?;
    println!("{}", output.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arguments of `decker pack`.
    fn packing(folder: &Path, output: Option<PathBuf>, replace: bool) -> PackArguments {
        PackArguments { folder: folder.to_path_buf(), output, replace }
    }

    /// The arguments of `decker unpack`.
    fn unpacking(file: &Path, output: Option<PathBuf>) -> UnpackArguments {
        UnpackArguments { file: file.to_path_buf(), output }
    }

    /// A folder with a document and a picture of it.
    fn paper(place: &Path) -> PathBuf {
        let folder = place.join("Thèse 1.2");
        std::fs::create_dir_all(folder.join("figures")).unwrap();
        std::fs::write(folder.join("document.md"), "Words.\n").unwrap();
        std::fs::write(folder.join("figures/tank.png"), [0, 159, 146, 150]).unwrap();
        folder
    }

    #[test]
    fn a_folder_comes_back_as_it_was() {
        let place = tempfile::tempdir().unwrap();
        let folder = paper(place.path());
        pack(&packing(&folder.join("document.md"), None, false)).unwrap();
        let file = place.path().join("Thèse 1.2.dkw");
        assert_eq!(peek(&file).unwrap(), Kind::Document);
        assert!(unpack(&unpacking(&file, None)).unwrap_err().contains("already exists"), "the folder is there");
        let again = place.path().join("out/again");
        unpack(&unpacking(&file, Some(again.clone()))).unwrap();
        assert_eq!(std::fs::read_to_string(again.join("document.md")).unwrap(), "Words.\n");
        assert_eq!(std::fs::read(again.join("figures/tank.png")).unwrap(), [0, 159, 146, 150]);
    }

    #[test]
    fn a_file_is_replaced_only_when_asked_and_when_no_app_has_it() {
        let place = tempfile::tempdir().unwrap();
        let folder = paper(place.path());
        let file = place.path().join("paper.dkw");
        pack(&packing(&folder, Some(file.clone()), false)).unwrap();
        std::fs::write(folder.join("document.md"), "Others.\n").unwrap();
        assert!(pack(&packing(&folder, Some(file.clone()), false)).unwrap_err().contains("--replace"));
        let open = working(&file).unwrap();
        assert!(pack(&packing(&folder, Some(file.clone()), true)).unwrap_err().contains("already open"));
        drop(open);
        pack(&packing(&folder, Some(file.clone()), true)).unwrap();
        let named = Named::of(&file).unwrap();
        assert_eq!(std::fs::read_to_string(named.folder().join("document.md")).unwrap(), "Others.\n");
        let other = place.path().join("notes.dkw");
        std::fs::write(&other, "not a decker file").unwrap();
        assert!(pack(&packing(&folder, Some(other.clone()), true)).is_err());
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "not a decker file");
    }

    #[test]
    fn what_cannot_be_packed_or_unpacked_is_said() {
        let place = tempfile::tempdir().unwrap();
        let folder = paper(place.path());
        let refused = |output: PathBuf| pack(&packing(&folder, Some(output), false)).unwrap_err();
        assert!(refused(place.path().join("paper.dks")).contains("ends in .dkw"));
        assert!(refused(folder.join("paper.dkw")).contains("inside the document"));
        assert!(pack(&packing(place.path(), None, false)).unwrap_err().starts_with("There is no document"));
        assert!(unpack(&unpacking(&folder, None)).unwrap_err().ends_with("is a folder already."));
        assert!(unpack(&unpacking(&folder.join("document.md"), None)).unwrap_err().contains("not a decker"));
        assert!(unpack(&unpacking(&place.path().join("absent.dkw"), None)).is_err());
    }

    /// The place of the output is told by the folders that are there, whatever the way it is written: Windows
    /// has short names (`RUNNER~1`), which the machines of its tests use, and other systems have links.
    #[cfg(unix)]
    #[test]
    fn a_file_inside_the_folder_is_refused_through_a_link_too() {
        let place = tempfile::tempdir().unwrap();
        let folder = paper(place.path());
        let link = place.path().join("link");
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        let said = pack(&packing(&folder, Some(link.join("paper.dkw")), false)).unwrap_err();
        assert!(said.contains("inside the document"), "{said}");
        let said = copy_folder(&folder, &link.join("copy"), &[]).unwrap_err().to_string();
        assert!(said.contains("inside"), "{said}");
    }
}
