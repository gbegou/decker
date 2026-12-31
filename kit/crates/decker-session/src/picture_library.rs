//! A library of pictures: the pictures a person uses often, each with its caption, its credit and its keywords.
//!
//! It is a folder: the pictures, and beside them a file `pictures.toml` that says what is known of each. The file has the
//! fields that documents have for their own pictures (`[[pictures]]`, see [`decker_doc::PictureEntry`]), with two more: the
//! description for those who cannot see the picture, and the keywords.
//!
//! ```toml
//! [[pictures]]
//! file = "tank.png"
//! caption = "The wave tank."
//! credit = "Ana Le Gall"
//! license = "CC BY 4.0"
//! alt = "A long glass tank half full of water."
//! keywords = ["tank", "waves"]
//! ```
//!
//! Nothing depends on a library of pictures. A document that takes a picture from it gets a copy of the file and of the
//! words, and works the same once the library is gone.
//!
//! This file reads and changes the text. [`crate::OpenLibrary`] writes it, undoes, and keeps the pictures
//! themselves (`manager/pictures.rs`).

use std::collections::BTreeMap;

use decker_doc::{Credit, PictureInfo};
use decker_text::markdown::{self, Names};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::library::KeywordCount;
use crate::library_file::LibraryText;

/// A picture of a library, as `pictures.toml` says it. Nothing is written for what is empty.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryPicture {
    /// The file, from the folder of the library: `tank.png`.
    pub file: String,
    /// The caption, as Markdown on one line.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub caption: String,
    /// Who made it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub credit: String,
    /// The license.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub license: String,
    /// The address of the picture or of its license.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link: String,
    /// What it shows, for those who cannot see it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub alt: String,
    /// Its keywords.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    /// The fields decker does not know: a later one, or the person, wrote them. They are written back.
    #[serde(flatten)]
    pub unread: toml::Table,
}

impl LibraryPicture {
    /// What a document knows of a picture, with the description it has there, as the library keeps it.
    #[must_use]
    pub fn of(info: &PictureInfo, alt: &str) -> LibraryPicture {
        LibraryPicture {
            file: info.file.clone(),
            caption: markdown::write_on_one_line(&info.caption),
            credit: info.credit.author.clone(),
            license: info.credit.license.clone(),
            link: info.credit.link.clone(),
            alt: alt.to_string(),
            ..LibraryPicture::default()
        }
    }

    /// What a document that takes the picture knows of it, under the name the file has there.
    #[must_use]
    pub fn info(&self, file: &str) -> PictureInfo {
        PictureInfo {
            file: file.to_string(),
            caption: markdown::read(self.caption.trim(), &Names::default()),
            credit: Credit { author: self.credit.clone(), license: self.license.clone(), link: self.link.clone() },
            ..PictureInfo::default()
        }
    }

    /// What the library says otherwise than a document does of the same picture: only those texts are filled in, so
    /// nothing is there when both agree. What the library does not say is no difference. The alt text is left out: a
    /// document has one for each place it shows the picture.
    #[must_use]
    pub fn differing(&self, info: &PictureInfo) -> PictureInfo {
        let mut other = self.info(&info.file);
        // Both captions are compared as decker writes them: how the person typed the Markdown is no difference.
        if markdown::write_on_one_line(&other.caption) == markdown::write_on_one_line(&info.caption) {
            other.caption = Default::default();
        }
        let pairs = [
            (&mut other.credit.author, &info.credit.author),
            (&mut other.credit.license, &info.credit.license),
            (&mut other.credit.link, &info.credit.link),
        ];
        for (theirs, mine) in pairs {
            if theirs.trim() == mine.trim() {
                theirs.clear();
            }
        }
        other
    }

    /// Its texts that a document has too, each with its name.
    fn shared(&mut self) -> [(PictureField, &mut String); 5] {
        [
            (PictureField::Caption, &mut self.caption),
            (PictureField::Credit, &mut self.credit),
            (PictureField::License, &mut self.license),
            (PictureField::Link, &mut self.link),
            (PictureField::Alt, &mut self.alt),
        ]
    }

    /// Takes what a document says of the same picture: the texts that are empty here are filled. Those that say something
    /// else here stay and are named, unless `replace` is asked. An empty text of the document takes nothing away.
    pub(crate) fn join(&mut self, mut other: LibraryPicture, replace: bool) -> Vec<PictureField> {
        let mut differ = Vec::new();
        for ((field, mine), (_, theirs)) in self.shared().into_iter().zip(other.shared()) {
            if theirs.trim().is_empty() || mine.trim() == theirs.trim() {
                continue;
            }
            if mine.trim().is_empty() || replace {
                mine.clone_from(theirs);
            } else {
                differ.push(field);
            }
        }
        differ
    }
}

/// A text of a picture that a document and a library both keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum PictureField {
    /// The caption.
    Caption,
    /// Who made it.
    Credit,
    /// The license.
    License,
    /// The address.
    Link,
    /// What it shows, for those who cannot see it.
    Alt,
}

/// The whole file, as TOML has it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Written {
    /// What else is at the top of the file: kept as it is. First, since TOML wants the plain values before the tables.
    #[serde(flatten)]
    unread: toml::Table,
    /// The pictures, in the order they came.
    pictures: Vec<LibraryPicture>,
}

/// A library of pictures that was read. After a change it is written anew as a whole: what decker does not know stays,
/// comments do not.
#[derive(Debug, Clone)]
pub struct PictureSource {
    /// What it says; the reason when it cannot be read.
    written: Result<Written, String>,
    /// The text it was read from.
    text: String,
}

/// A picture of a library, as a window lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct PictureRow {
    /// The file, from the folder of the library. It names the picture in every call.
    pub file: String,
    /// The caption, as Markdown on one line.
    pub caption: String,
    /// Who made it.
    pub credit: String,
    /// The license.
    pub license: String,
    /// The address of the picture or of its license.
    pub link: String,
    /// What it shows, for those who cannot see it.
    pub alt: String,
    /// Its keywords.
    pub keywords: Vec<String>,
    /// Whether the file is not in the folder any more.
    pub missing: bool,
}

/// What a window of a library of pictures shows.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct LibraryPictures {
    /// The pictures, the last added first.
    pub pictures: Vec<PictureRow>,
    /// Every keyword in use, the most used first.
    pub keywords: Vec<KeywordCount>,
}

/// New texts for a picture: those that are there take the place of what it has, the others stay.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default)]
pub struct PictureTexts {
    /// The caption.
    pub caption: Option<String>,
    /// Who made it.
    pub credit: Option<String>,
    /// The license.
    pub license: Option<String>,
    /// The address.
    pub link: Option<String>,
    /// What it shows, for those who cannot see it.
    pub alt: Option<String>,
    /// All its keywords.
    pub keywords: Option<Vec<String>>,
}

/// What a window asks to be changed in a library of pictures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum PictureLibraryChange {
    /// Says something else of a picture.
    Set {
        /// Its file.
        file: String,
        /// What to say of it.
        texts: PictureTexts,
    },
    /// Takes pictures out of the library. Their files stay in the folder.
    Remove {
        /// Their files.
        files: Vec<String>,
    },
}

/// A text on one line, without spaces at its ends: a caption with a line end would start a new paragraph.
fn on_one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Keywords without empty ones or repeats, whatever their capitals: the first spelling stays.
fn each_once(words: Vec<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for word in words.iter().map(|word| on_one_line(word)).filter(|word| !word.is_empty()) {
        if !kept.iter().any(|one| one.to_lowercase() == word.to_lowercase()) {
            kept.push(word);
        }
    }
    kept
}

impl PictureSource {
    /// Why the text is no library of pictures, when it is none.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.written.as_ref().err().map(String::as_str)
    }

    /// The pictures, in the order of the file; none when it cannot be read.
    #[must_use]
    pub fn pictures(&self) -> &[LibraryPicture] {
        self.written.as_ref().map_or(&[], |written| written.pictures.as_slice())
    }

    /// The picture with this file.
    #[must_use]
    pub fn picture(&self, file: &str) -> Option<&LibraryPicture> {
        self.pictures().iter().find(|picture| picture.file == file)
    }

    /// Changes the pictures, then writes the text again.
    ///
    /// # Errors
    ///
    /// What `edit` says; a sentence when the file cannot be read: it is then left alone.
    pub(crate) fn edit<T>(
        &mut self,
        edit: impl FnOnce(&mut Vec<LibraryPicture>) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut written = self.written.clone()?;
        let made = edit(&mut written.pictures)?;
        if self.written.as_ref() != Ok(&written) {
            self.text = toml::to_string(&written).map_err(|error| error.to_string())?;
            self.written = Ok(written);
        }
        Ok(made)
    }

    /// Makes a change a window asked for. Gives its name for the undo menu.
    ///
    /// # Errors
    ///
    /// A sentence when the picture is not in the library any more.
    pub(crate) fn change(&mut self, change: PictureLibraryChange) -> Result<&'static str, String> {
        self.edit(|pictures| match change {
            PictureLibraryChange::Set { file, texts } => {
                let Some(picture) = pictures.iter_mut().find(|picture| picture.file == file) else {
                    return Err(format!("{file} is no longer in the library."));
                };
                let PictureTexts { caption, credit, license, link, alt, keywords } = texts;
                let given = [caption, credit, license, link, alt];
                for ((_, text), new) in picture.shared().into_iter().zip(given) {
                    if let Some(new) = new {
                        *text = on_one_line(&new);
                    }
                }
                if let Some(keywords) = keywords {
                    picture.keywords = each_once(keywords);
                }
                Ok("Change picture")
            }
            PictureLibraryChange::Remove { files } => {
                pictures.retain(|picture| !files.contains(&picture.file));
                Ok("Remove from library")
            }
        })
    }

    /// The list for a window; `is_there` says whether a file is in the folder.
    pub(crate) fn view(&self, is_there: impl Fn(&str) -> bool) -> LibraryPictures {
        let row = |picture: &LibraryPicture| {
            let LibraryPicture { file, caption, credit, license, link, alt, keywords, .. } = picture.clone();
            let missing = !is_there(&file);
            PictureRow { file, caption, credit, license, link, alt, keywords, missing }
        };
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for keyword in self.pictures().iter().flat_map(|picture| &picture.keywords) {
            *counts.entry(keyword).or_default() += 1;
        }
        let mut keywords: Vec<KeywordCount> =
            counts.into_iter().map(|(keyword, count)| KeywordCount { keyword: keyword.to_string(), count }).collect();
        // The order of the alphabet stays among those that are used as often.
        keywords.sort_by_key(|one| std::cmp::Reverse(one.count));
        LibraryPictures { pictures: self.pictures().iter().rev().map(row).collect(), keywords }
    }
}

impl LibraryText for PictureSource {
    fn parse(text: &str) -> PictureSource {
        let written = toml::from_str(text).map_err(|error: toml::de::Error| error.message().to_string());
        PictureSource { written, text: text.to_string() }
    }

    fn kept(&self) -> String {
        self.text.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A library written by hand, with fields decker does not know.
    const TEXT: &str = "owner = 'Ana'\n\n[[pictures]]\nfile = 'tank.png'\ncaption = 'The *tank*.'\nroom = 12\n\n\
                        [[pictures]]\nfile = 'wave.png'\nkeywords = ['waves', 'sea']\n";

    #[test]
    fn a_change_keeps_what_decker_does_not_know() {
        let mut source = PictureSource::parse(TEXT);
        let texts = PictureTexts {
            credit: Some(" Ana\nLe Gall ".into()),
            keywords: Some(vec!["Tank".into(), " ".into(), "tank".into(), "waves".into()]),
            ..PictureTexts::default()
        };
        source.change(PictureLibraryChange::Set { file: "tank.png".into(), texts }).expect("changed");
        let again = PictureSource::parse(&source.kept());
        let tank = again.picture("tank.png").expect("there");
        assert_eq!((tank.caption.as_str(), tank.credit.as_str()), ("The *tank*.", "Ana Le Gall"));
        assert_eq!(tank.keywords, ["Tank", "waves"]);
        assert_eq!(tank.unread["room"].as_integer(), Some(12));
        assert!(source.kept().starts_with("owner = \"Ana\""), "{}", source.kept());
    }

    #[test]
    fn a_change_that_changes_nothing_leaves_the_text_as_it_is_written() {
        let mut source = PictureSource::parse(TEXT);
        source.change(PictureLibraryChange::Remove { files: vec!["gone.png".into()] }).expect("done");
        assert_eq!(source.kept(), TEXT);
    }

    #[test]
    fn the_last_added_is_listed_first_and_the_keywords_by_use() {
        let mut source = PictureSource::parse(TEXT);
        let texts = PictureTexts { keywords: Some(vec!["waves".into()]), ..PictureTexts::default() };
        source.change(PictureLibraryChange::Set { file: "tank.png".into(), texts }).expect("changed");
        let seen = source.view(|file| file == "wave.png");
        let files: Vec<_> = seen.pictures.iter().map(|one| (one.file.as_str(), one.missing)).collect();
        assert_eq!(files, [("wave.png", false), ("tank.png", true)]);
        let keywords: Vec<_> = seen.keywords.iter().map(|one| (one.keyword.as_str(), one.count)).collect();
        assert_eq!(keywords, [("waves", 2), ("sea", 1)]);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_left_alone() {
        let mut source = PictureSource::parse("[[pictures]\n");
        assert!(source.error().is_some());
        assert!(source.change(PictureLibraryChange::Remove { files: vec![] }).is_err());
        assert_eq!(source.kept(), "[[pictures]\n");
    }

    #[test]
    fn what_a_document_says_fills_what_is_empty_and_the_rest_is_asked() {
        let mut mine = LibraryPicture { caption: "A tank.".into(), link: "x".into(), ..LibraryPicture::default() };
        let theirs = LibraryPicture { caption: "The tank.".into(), credit: "Ana".into(), ..LibraryPicture::default() };
        assert_eq!(mine.join(theirs.clone(), false), [PictureField::Caption]);
        assert_eq!((mine.caption.as_str(), mine.credit.as_str(), mine.link.as_str()), ("A tank.", "Ana", "x"));
        assert!(mine.join(theirs, true).is_empty());
        assert_eq!((mine.caption.as_str(), mine.link.as_str()), ("The tank.", "x"));
    }

    #[test]
    fn a_picture_goes_to_a_document_and_back_the_same() {
        let picture = PictureSource::parse(TEXT).pictures()[0].clone();
        let info = picture.info("figures/tank.png");
        assert_eq!((info.file.as_str(), info.caption.to_plain().as_str()), ("figures/tank.png", "The tank."));
        assert_eq!(LibraryPicture::of(&info, "").caption, picture.caption);
    }
}
