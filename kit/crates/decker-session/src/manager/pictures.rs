//! The pictures of a library: the list, a picture that comes in, one that goes to a document.
//!
//! What is said of them is text, changed and undone as that of the other libraries (`mod.rs`). The files are
//! beside it: one that comes in is copied into the folder under a name that is free, and no file is ever deleted here,
//! since "Undo" brings back the words that go with it.

use std::path::{Component, Path, PathBuf};

use decker_doc::PictureInfo;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{OpenLibrary, Taking};
use crate::folder::Folder;
use crate::library_file::LibraryText;
use crate::open::OnClash;
use crate::picture_library::{LibraryPicture, LibraryPictures, PictureField, PictureLibraryChange, PictureSource};

/// What became of a picture that was given to a library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct KeptPicture {
    /// Its file in the library.
    pub file: String,
    /// Whether it is new there, was there and learned something, or was there with all of it.
    pub how: Taking,
    /// What the library says otherwise, and still does: the person is asked.
    pub differ: Vec<PictureField>,
}

/// What a library says of a picture that a document has too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct PictureThere {
    /// Its file in the library.
    pub file: String,
    /// What the library says otherwise than the document, and only that. It is offered to the person, never taken alone.
    pub differs: PictureInfo,
}

/// A picture on its way from a library to a document: the file, and what is known of it.
#[derive(Debug, Clone, PartialEq)]
pub struct GivenPicture {
    /// The name of the file.
    pub name: String,
    /// Its bytes.
    pub bytes: Vec<u8>,
    /// What the library says of it.
    pub known: LibraryPicture,
}

/// The full path of a picture named from a folder; `None` for a name that leads out of it.
pub(super) fn inside(folder: &Path, file: &str) -> Option<PathBuf> {
    let is_inside = Path::new(file).components().all(|part| matches!(part, Component::Normal(_)));
    (is_inside && !file.is_empty()).then(|| folder.join(file))
}

/// The folder of the library at a path.
pub(super) fn folder_of(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new("."))
}

impl OpenLibrary {
    /// The pictures, when it is a library of them.
    #[must_use]
    pub fn picture_source(&self) -> Option<&PictureSource> {
        self.content::<PictureSource>().ok()
    }

    /// The folder the pictures are in.
    fn picture_folder(&self) -> &Path {
        folder_of(&self.path)
    }

    /// The full path of a picture; `None` when the library names no such picture, or one out of its folder.
    #[must_use]
    pub fn picture_path(&self, file: &str) -> Option<PathBuf> {
        self.picture_source()?.picture(file)?;
        inside(self.picture_folder(), file)
    }

    /// The pictures of the library, for its window.
    #[must_use]
    pub fn pictures_view(&self) -> LibraryPictures {
        self.view::<PictureSource>()
    }

    /// Changes what the library says of its pictures. The file is written.
    ///
    /// # Errors
    ///
    /// As [`OpenLibrary::change_bib_entries`].
    pub fn change_pictures(&mut self, change: PictureLibraryChange) -> Result<(), String> {
        self.change::<PictureSource>(change, Vec::new())
    }

    /// Puts a picture in the library, with what is known of it: its file is copied. A picture the library has already,
    /// byte for byte, is not put there twice; it learns what the library did not say of it. What the library says
    /// otherwise stays and is named in the answer, unless `clash` says to replace it.
    ///
    /// # Errors
    ///
    /// A sentence when the file is no picture, or the library cannot be read or written.
    pub fn keep_picture(
        &mut self,
        name: &str,
        bytes: &[u8],
        known: LibraryPicture,
        clash: OnClash,
    ) -> Result<KeptPicture, String> {
        self.fresh()?;
        let mut source = self.content::<PictureSource>()?.clone();
        if let Some(file) = self.same_picture(&source, bytes) {
            let before = source.kept();
            let differ = source.edit(|pictures| {
                let there = pictures.iter_mut().find(|picture| picture.file == file);
                Ok(there.map(|there| there.join(known, clash == OnClash::Replace)).unwrap_or_default())
            })?;
            let how = if source.kept() == before { Taking::Same } else { Taking::Joined };
            self.save("Change picture", source.kept(), Vec::new())?;
            return Ok(KeptPicture { file, how, differ });
        }
        let file =
            Folder::at(self.picture_folder()).keep_picture_bytes(name, bytes).map_err(|error| error.to_string())?;
        source.edit(|pictures| {
            // The entry of a file that was lost, and is back under its name with other bytes, is still about it.
            pictures.retain(|picture| picture.file != file);
            pictures.push(LibraryPicture { file: file.clone(), ..known });
            Ok(())
        })?;
        self.save("Add picture", source.kept(), Vec::new())?;
        Ok(KeptPicture { file, how: Taking::New, differ: Vec::new() })
    }

    /// What the library says of a picture of a document, of which `info` is known there; `None` when it has no picture
    /// with these bytes.
    #[must_use]
    pub fn picture_there(&self, info: &PictureInfo, bytes: &[u8]) -> Option<PictureThere> {
        let source = self.picture_source()?;
        let file = self.same_picture(source, bytes)?;
        let differs = source.picture(&file)?.differing(info);
        Some(PictureThere { file, differs })
    }

    /// The pictures of the library that are among some files, byte for byte: those of a document, which has copies under
    /// names of its own. A file that cannot be read is none of them.
    #[must_use]
    pub fn pictures_among(&self, files: &[PathBuf]) -> Vec<String> {
        // By length first, so that only files as long as one of the library are read.
        let length =
            |path: &Path| std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file).map(|file| file.len());
        let theirs: Vec<(u64, &PathBuf)> = files.iter().filter_map(|path| Some((length(path)?, path))).collect();
        let is_among = |file: &str| {
            let path = inside(self.picture_folder(), file)?;
            let long = length(&path)?;
            let mut alike = theirs.iter().filter(|(theirs, _)| *theirs == long).peekable();
            alike.peek()?;
            let bytes = std::fs::read(&path).ok()?;
            alike.any(|(_, theirs)| std::fs::read(theirs).is_ok_and(|theirs| theirs == bytes)).then_some(())
        };
        let pictures = self.picture_source().map(PictureSource::pictures).unwrap_or_default();
        pictures.iter().filter(|one| is_among(&one.file).is_some()).map(|one| one.file.clone()).collect()
    }

    /// The picture of the library with these very bytes, whatever its name.
    fn same_picture(&self, source: &PictureSource, bytes: &[u8]) -> Option<String> {
        let same = |file: &str| {
            let path = inside(self.picture_folder(), file)?;
            // The length first: most files need not be read.
            let is_as_long = std::fs::metadata(&path).ok()?.len() == bytes.len() as u64;
            (is_as_long && std::fs::read(&path).ok()? == bytes).then_some(())
        };
        source.pictures().iter().find(|picture| same(&picture.file).is_some()).map(|picture| picture.file.clone())
    }

    /// Pictures to put in a document, in the order they are asked for.
    ///
    /// # Errors
    ///
    /// A sentence when one is not in the library, or its file cannot be read.
    pub fn given_pictures(&self, files: &[String]) -> Result<Vec<GivenPicture>, String> {
        let source = self.content::<PictureSource>()?;
        let give = |file: &String| {
            let known = source.picture(file).ok_or_else(|| format!("{file} is no longer in the library."))?.clone();
            let path =
                inside(self.picture_folder(), file).ok_or_else(|| format!("{file} is not in the library folder."))?;
            let bytes = std::fs::read(&path).map_err(|error| decker_disk::not_opened(&path, &error))?;
            Ok(GivenPicture { name: file.clone(), bytes, known })
        };
        files.iter().map(give).collect()
    }
}
