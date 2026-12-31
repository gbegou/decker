//! The pictures of a document or a presentation: how one from elsewhere becomes part of the folder.

use std::path::{Component, Path};

use super::{Folder, FolderError};
use crate::put_whole::put_whole;

/// The folder, in the folder of a document, where the pictures the person adds are
/// copied.
pub const PICTURES_FOLDER: &str = "figures";

/// The endings of the names of pictures the typesetter reads, small letters.
const PICTURE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "pdf"];

impl Folder {
    /// Makes a picture part of the document, and gives its path as the document writes
    /// it: relative to the folder, with `/` between the names.
    ///
    /// A picture that is already in the folder is left where it is. One from elsewhere
    /// is copied into `figures/`: the folder of a document then holds all it needs, and
    /// can be moved or sent as it is. A copy never replaces another picture: if the
    /// name is taken by a different file, a number is added (`tank-2.png`).
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the picture cannot be read or the copy written.
    pub fn take_in(&self, picture: &Path) -> Result<String, FolderError> {
        // `canonicalize` gives the full path of both, so that one can be compared with
        // the other however they were written (`./x`, `../paper/x`).
        let full = picture.canonicalize().map_err(|source| self.io(picture, source))?;
        let folder = self.folder.canonicalize().map_err(|source| self.io(&self.folder, source))?;
        if let Ok(inside) = full.strip_prefix(&folder) {
            return Ok(written(inside));
        }
        let bytes = std::fs::read(&full).map_err(|source| self.io(picture, source))?;
        let stem = full.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let extension = full.extension().map(|end| format!(".{}", end.to_string_lossy())).unwrap_or_default();
        self.store(&folder, PICTURES_FOLDER, &stem, &extension, &bytes)
    }

    /// Copies a font file of the computer into the `fonts/` folder, made if needed, so that the document is
    /// printed with it everywhere. Named as [`Folder::take_in`] names a picture; gives its path as a document writes one.
    ///
    /// # Errors
    ///
    /// [`FolderError::Io`] when the font cannot be read or the copy written.
    pub fn take_in_font(&self, font: &Path) -> Result<String, FolderError> {
        let folder = self.folder.canonicalize().map_err(|source| self.io(&self.folder, source))?;
        let bytes = std::fs::read(font).map_err(|source| self.io(font, source))?;
        let part =
            |part: Option<&std::ffi::OsStr>| part.map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let (stem, extension) = (part(font.file_stem()), format!(".{}", part(font.extension())));
        self.store(&folder, decker_typeset::FONTS_FOLDER, &stem, &extension, &bytes)
    }

    /// [`Folder::take_in`], for a file that is to be a figure: one that is no picture is refused
    /// before it is copied, and not left in the document for the page to say so.
    ///
    /// # Errors
    ///
    /// [`FolderError::NotPicture`] when its name does not end as a picture does; those of
    /// [`Folder::take_in`].
    pub fn take_in_picture(&self, picture: &Path) -> Result<String, FolderError> {
        picture_name(&picture.to_string_lossy())?;
        self.take_in(picture)
    }

    /// Makes a picture part of the document from its bytes: a picture dropped from a
    /// browser or pasted from the clipboard has no file of its own. It is written into
    /// `figures/` under its name (only the last part of it: a name cannot lead out of
    /// the folder), as [`Folder::take_in`] writes a copy. Gives its path as the
    /// document writes it.
    ///
    /// # Errors
    ///
    /// [`FolderError::NotPicture`] when the name does not end as a picture does;
    /// [`FolderError::Io`] when the copy cannot be written.
    pub fn take_in_bytes(&self, name: &str, bytes: &[u8]) -> Result<String, FolderError> {
        let (stem, extension) = picture_name(name)?;
        let folder = self.folder.canonicalize().map_err(|source| self.io(&self.folder, source))?;
        self.store(&folder, PICTURES_FOLDER, &stem, &extension, bytes)
    }

    /// Writes a picture into the folder itself, not into its `figures/`: that of a library of pictures. Otherwise as
    /// [`Folder::take_in_bytes`].
    ///
    /// # Errors
    ///
    /// Those of [`Folder::take_in_bytes`].
    pub(crate) fn keep_picture_bytes(&self, name: &str, bytes: &[u8]) -> Result<String, FolderError> {
        let (stem, extension) = picture_name(name)?;
        let folder = self.folder.canonicalize().map_err(|source| self.io(&self.folder, source))?;
        self.store(&folder, "", &stem, &extension, bytes)
    }

    /// The bytes of a picture of the folder, by the name figures and slides have for it: to give it to a library.
    ///
    /// # Errors
    ///
    /// [`FolderError::NotPicture`] for a name that leads out of the folder or is no picture's; [`FolderError::Io`] when
    /// it cannot be read.
    pub fn picture_bytes(&self, file: &str) -> Result<Vec<u8>, FolderError> {
        picture_name(file)?;
        if !Path::new(file).components().all(|part| matches!(part, Component::Normal(_))) {
            return Err(FolderError::NotPicture(file.to_string()));
        }
        let path = self.folder.join(file);
        std::fs::read(&path).map_err(|source| self.io(&path, source))
    }

    /// Writes a picture into `figures/` under exactly this name, replacing the picture of
    /// that name if there is one: a script that draws a figure again each time it runs
    /// wants the same file, not a new one next to the old. Otherwise as
    /// [`Folder::take_in_bytes`]; gives the path as the document writes it.
    ///
    /// # Errors
    ///
    /// [`FolderError::NotPicture`] when the name does not end as a picture does;
    /// [`FolderError::Io`] when the file cannot be written.
    pub fn put_in_bytes(&self, name: &str, bytes: &[u8]) -> Result<String, FolderError> {
        let (stem, extension) = picture_name(name)?;
        let folder = self.folder.canonicalize().map_err(|source| self.io(&self.folder, source))?;
        let pictures = folder.join(PICTURES_FOLDER);
        std::fs::create_dir_all(&pictures).map_err(|source| self.io(&pictures, source))?;
        let target = pictures.join(decker_disk::portable(&format!("{stem}{extension}")));
        put_whole(&target, bytes, true).map_err(|source| self.io(&target, source))?;
        Ok(written(target.strip_prefix(&folder).unwrap_or(&target)))
    }

    /// What the file of a picture says of whose it is and of what it shows, in the fields of a picture (see
    /// `told.rs`); `None` when it says nothing, or when it is not in the folder.
    pub fn picture_says(&self, file: &str) -> Option<decker_doc::PictureInfo> {
        if !Path::new(file).components().all(|part| matches!(part, Component::Normal(_))) {
            return None;
        }
        super::told::picture_says(file, &std::fs::read(self.folder.join(file)).ok()?)
    }

    /// Writes a picture or a font into the folder `into` under the first name that is free (`tank.png`,
    /// `tank-2.png`…), or gives the one that holds these very bytes already.
    fn store(
        &self,
        folder: &Path,
        into: &str,
        stem: &str,
        extension: &str,
        bytes: &[u8],
    ) -> Result<String, FolderError> {
        let pictures = folder.join(into);
        std::fs::create_dir_all(&pictures).map_err(|source| self.io(&pictures, source))?;
        // A picture from this computer may have a name that another system refuses.
        let whole = decker_disk::portable(&format!("{stem}{extension}"));
        let stem = whole.strip_suffix(extension).unwrap_or(&whole);
        // The first name that is free, or that holds this very picture already.
        let mut number = 1;
        let target = loop {
            let name = if number == 1 { format!("{stem}{extension}") } else { format!("{stem}-{number}{extension}") };
            let target = pictures.join(name);
            match std::fs::read(&target) {
                Ok(there) if there != bytes => number += 1,
                Ok(_) => return Ok(written(target.strip_prefix(folder).unwrap_or(&target))),
                Err(_) => break target,
            }
        };
        put_whole(&target, bytes, true).map_err(|source| self.io(&target, source))?;
        Ok(written(target.strip_prefix(folder).unwrap_or(&target)))
    }
}

/// The stem and the extension (with its dot) a picture sent as bytes is written under: only
/// the last part of its name, whatever separator the system that sent it uses, and only
/// the endings of pictures.
fn picture_name(name: &str) -> Result<(String, String), FolderError> {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, extension) = last.rsplit_once('.').unwrap_or((last, ""));
    let extension = extension.to_lowercase();
    if !PICTURE_EXTENSIONS.contains(&extension.as_str()) {
        return Err(FolderError::NotPicture(last.to_string()));
    }
    let stem = if stem.is_empty() || stem.starts_with('.') { "picture" } else { stem };
    Ok((stem.to_string(), format!(".{extension}")))
}

/// A path inside the folder as a document writes it: with `/` on every system, so that
/// a document written on Windows is read on Linux.
fn written(inside: &Path) -> String {
    let names: Vec<_> = inside.iter().map(|name| name.to_string_lossy()).collect();
    names.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_copied_under_a_name_every_system_takes() {
        let place = tempfile::tempdir().expect("a folder to write in");
        let folder = Folder::at(place.path());
        assert_eq!(folder.take_in_bytes("a:b?.png", b"one").expect("written"), "figures/a-b-.png");
        assert_eq!(folder.take_in_bytes("CON.png", b"two").expect("written"), "figures/_CON.png");
        assert_eq!(folder.take_in_bytes("CON.png", b"three").expect("written"), "figures/_CON-2.png");
        assert_eq!(folder.put_in_bytes("a|b.png", b"four").expect("written"), "figures/a-b.png");
    }

    #[test]
    fn a_picture_from_elsewhere_is_copied_in_and_never_replaces_another() {
        let (home, elsewhere) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let folder = Folder::at(home.path());
        let picture = elsewhere.path().join("tank.png");
        std::fs::write(&picture, b"one").unwrap();

        assert_eq!(folder.take_in(&picture).unwrap(), "figures/tank.png");
        assert_eq!(std::fs::read(home.path().join("figures/tank.png")).unwrap(), b"one");
        // The same picture again is the same file; another of the same name gets a number.
        assert_eq!(folder.take_in(&picture).unwrap(), "figures/tank.png");
        std::fs::write(&picture, b"two").unwrap();
        assert_eq!(folder.take_in(&picture).unwrap(), "figures/tank-2.png");
        assert_eq!(std::fs::read(home.path().join("figures/tank.png")).unwrap(), b"one");

        // What is no picture is not taken as one, and nothing of it is left in the folder.
        let table = elsewhere.path().join("data.csv");
        std::fs::write(&table, "1,2").unwrap();
        assert!(matches!(folder.take_in_picture(&table), Err(FolderError::NotPicture(_))));
        assert!(!home.path().join("figures/data.csv").exists());

        // A picture of the folder stays where it is.
        std::fs::create_dir(home.path().join("plots")).unwrap();
        std::fs::write(home.path().join("plots/a.svg"), "<svg/>").unwrap();
        assert_eq!(folder.take_in(&home.path().join("plots/a.svg")).unwrap(), "plots/a.svg");
        assert!(folder.take_in(&elsewhere.path().join("missing.png")).is_err());
    }

    #[test]
    fn a_picture_given_as_bytes_is_written_in_the_folder_under_its_last_name() {
        let home = tempfile::tempdir().unwrap();
        let folder = Folder::at(home.path());
        assert_eq!(folder.take_in_bytes("../../etc/tank.PNG", b"one").unwrap(), "figures/tank.png");
        assert_eq!(folder.take_in_bytes("C:\\x\\tank.png", b"one").unwrap(), "figures/tank.png");
        assert_eq!(folder.take_in_bytes("tank.png", b"two").unwrap(), "figures/tank-2.png");
        assert_eq!(folder.take_in_bytes(".png", b"three").unwrap(), "figures/picture.png");
        assert!(matches!(folder.take_in_bytes("notes.txt", b"x"), Err(FolderError::NotPicture(_))));
        assert_eq!(std::fs::read(home.path().join("figures/tank-2.png")).unwrap(), b"two");
    }

    #[test]
    fn a_font_is_copied_once_into_a_folder_made_for_it_and_a_copy_that_fails_is_said() {
        let place = tempfile::tempdir().expect("a folder");
        let font = place.path().join("Tide.otf");
        std::fs::write(&font, "a font").expect("written");
        let folder = Folder::create(&place.path().join("paper"), "").expect("made");
        for _ in 0..2 {
            assert_eq!(folder.take_in_font(&font).expect("copied"), "fonts/Tide.otf");
        }
        let fonts = folder.path().join("fonts");
        assert_eq!(std::fs::read(fonts.join("Tide.otf")).expect("there"), b"a font");
        assert_eq!(std::fs::read_dir(&fonts).expect("there").count(), 1);

        assert!(folder.take_in_font(&place.path().join("gone.otf")).is_err());
        // A file where the folder would be: nothing can be written there.
        std::fs::remove_dir_all(&fonts).expect("removed");
        std::fs::write(&fonts, "").expect("written");
        assert!(folder.take_in_font(&font).is_err());
    }
}
