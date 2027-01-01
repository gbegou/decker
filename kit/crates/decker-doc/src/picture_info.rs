//! What is known of a picture wherever it is used: its caption and its credit.
//!
//! A picture has a caption of its own and a credit (who made it, under which license, where it
//! comes from), whether or not a page prints them. They belong to the **file**, not to one place where
//! it is shown: they are kept once, beside the title block ([`crate::Metadata::pictures`]), and found
//! by the name of the file. What a figure or a slide prints is a choice of the figure or the slide:
//!
//! - its caption is text of its own, which *starts* as the caption of the picture, and follows it for as
//!   long as nobody wrote another (see [`crate::edit::Editor::set_picture_info`]);
//! - the credit is printed when the picture asks for it, at the place [`CreditPlace`] says.
//!
//! The design is told in `docs/dev/architecture/pictures.md`.

use std::collections::BTreeSet;

use decker_layout::unread::{self, Unread};
use decker_text::markdown::{self, Names};
use decker_text::{CharStyle, Text};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::block::BlockKind;
use crate::document::Document;
use crate::meta::Metadata;

/// What is known of one picture, wherever it is used.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct PictureInfo {
    /// The file, as figures and slides name it: `figures/tank.png`.
    pub file: String,
    /// What the picture is, in a sentence for the reader. Not its description for those who
    /// cannot see it, which is [`crate::Picture::alt`].
    pub caption: Text,
    /// Whose it is.
    pub credit: Credit,
    /// The fields decker does not know: see [`decker_layout::unread`].
    #[serde(default, skip_serializing_if = "Unread::is_empty")]
    #[ts(as = "Option<Unread>", optional)]
    pub unread: Unread,
}

/// Whose a picture is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Credit {
    /// Who made it, or where it was found: `Ana Le Gall, Ifremer`.
    pub author: String,
    /// The license it is used under: `CC BY 4.0`.
    pub license: String,
    /// The address of the picture or of its license.
    pub link: String,
}

impl PictureInfo {
    /// Whether it says nothing: such an entry is not kept.
    pub fn is_empty(&self) -> bool {
        self.caption.is_empty() && self.credit.is_empty() && self.unread.is_empty()
    }

    /// The same with the words printed under the picture as its caption, when it has none of its own: a reader sees one
    /// caption, wherever the file keeps it.
    #[must_use]
    pub fn captioned(mut self, printed: &Text) -> PictureInfo {
        if self.caption.is_empty() {
            self.caption = crate::edit::plain_caption(printed);
        }
        self
    }
}

impl Credit {
    /// Whether nothing is known.
    pub fn is_empty(&self) -> bool {
        [&self.author, &self.license, &self.link].iter().all(|field| field.trim().is_empty())
    }

    /// The credit as one line: the author and the license, else the address. No word such as "Photo"
    /// is put before it: whoever wants one writes it with the author.
    ///
    /// ```
    /// use decker_doc::Credit;
    ///
    /// let credit = Credit { author: "Ana Le Gall".into(), license: "CC BY 4.0".into(), link: String::new() };
    /// assert_eq!(credit.line(), "Ana Le Gall, CC BY 4.0");
    /// let found = Credit { link: "https://example.org/tank".into(), ..Credit::default() };
    /// assert_eq!(found.line(), "example.org/tank");
    /// ```
    pub fn line(&self) -> String {
        let said: Vec<&str> =
            [self.author.trim(), self.license.trim()].into_iter().filter(|field| !field.is_empty()).collect();
        if said.is_empty() {
            let link = self.link.trim();
            return link.strip_prefix("https://").or(link.strip_prefix("http://")).unwrap_or(link).to_string();
        }
        said.join(", ")
    }

    /// The credit as a text, for the formats that take one: its line, a link when it has an address.
    pub fn text(&self) -> Text {
        let link = self.address().map(String::from);
        Text::styled(&self.line(), CharStyle { link, ..CharStyle::default() })
    }

    /// The credit a line says: what [`Credit::text`] gives, read back from a file of another
    /// program. The end of the line is the license when it is written as one; the rest is the author.
    ///
    /// ```
    /// use decker_doc::Credit;
    ///
    /// let credit = Credit::of_line("Ana Le Gall, Ifremer, CC BY 4.0", None);
    /// assert_eq!((credit.author.as_str(), credit.license.as_str()), ("Ana Le Gall, Ifremer", "CC BY 4.0"));
    /// let found = Credit::of_line("example.org/tank", Some("https://example.org/tank"));
    /// assert_eq!((found.author.as_str(), found.link.as_str()), ("", "https://example.org/tank"));
    /// ```
    pub fn of_line(line: &str, link: Option<&str>) -> Credit {
        const LICENSES: [&str; 4] = ["CC ", "CC0", "©", "Public domain"];
        let (line, link) = (line.trim(), link.unwrap_or_default().trim().to_string());
        if link.split_once("://").is_some_and(|(_, shown)| shown == line) {
            return Credit { link, ..Credit::default() };
        }
        let is_license = |text: &str| LICENSES.iter().any(|start| text.starts_with(start));
        let (author, license) = match line.rsplit_once(", ") {
            Some((author, license)) if is_license(license) => (author, license),
            _ if is_license(line) => ("", line),
            _ => (line, ""),
        };
        Credit { author: author.to_string(), license: license.to_string(), link }
    }

    /// Whether the license asks that the author be named wherever the picture is shown: the licenses of Creative Commons
    /// with "BY", by their short name, their full name or their address.
    ///
    /// ```
    /// use decker_doc::Credit;
    ///
    /// let under = |license: &str| Credit { license: license.into(), ..Credit::default() }.must_be_shown();
    /// assert!(under("CC BY 4.0") && under("cc-by-sa") && under("Creative Commons Attribution 4.0"));
    /// assert!(!under("CC0") && !under("Used by permission") && !under("No attribution required"));
    /// ```
    pub fn must_be_shown(&self) -> bool {
        let license = self.license.to_lowercase();
        let words: Vec<&str> = license.split(|c: char| !c.is_alphanumeric()).collect();
        let has = |word: &str| words.contains(&word);
        (has("cc") && has("by"))
            || (has("attribution") && !has("no"))
            || self.link.to_lowercase().contains("creativecommons.org/licenses/by")
    }

    /// The address the line leads to; `None` for something that is not one of the web, which a reader
    /// of the PDF could not follow, or should not.
    pub fn address(&self) -> Option<&str> {
        let link = self.link.trim();
        (link.starts_with("https://") || link.starts_with("http://")).then_some(link)
    }
}

/// A change of what is known of a picture: the fields that are there take the place of those of the
/// picture, the others stay. A panel sends one field at a time, so that two typed quickly one after the other
/// cannot undo each other.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default)]
pub struct PictureChange {
    /// The file, as figures and slides name it.
    pub file: String,
    /// The caption.
    pub caption: Option<Text>,
    /// Who made it.
    pub author: Option<String>,
    /// The license.
    pub license: Option<String>,
    /// The address of the picture or of its license.
    pub link: Option<String>,
    /// The caption printed under it where the change is made, for a caption that takes its place. A caption typed under a
    /// picture is often known there alone: with none of its own, the picture would change and the page would not.
    pub printed: Option<Text>,
}

impl PictureChange {
    /// The caption that the new one takes the place of, wherever it is printed; empty for none.
    pub fn replaced(&self, meta: &Metadata) -> Text {
        let known = meta.picture(&self.file).map(|old| old.caption.clone()).filter(|caption| !caption.is_empty());
        known.or_else(|| self.printed.clone()).unwrap_or_default()
    }

    /// What is known of the picture once changed, from what the title block has now.
    pub fn of(self, meta: &Metadata) -> PictureInfo {
        let mut info = meta.picture(&self.file).cloned().unwrap_or_default();
        info.file = self.file;
        info.caption = self.caption.unwrap_or(info.caption);
        info.credit = Credit {
            author: self.author.unwrap_or(info.credit.author),
            license: self.license.unwrap_or(info.credit.license),
            link: self.link.unwrap_or(info.credit.link),
        };
        info
    }
}

impl From<PictureInfo> for PictureChange {
    /// The change that says all of it anew.
    fn from(info: PictureInfo) -> PictureChange {
        let Credit { author, license, link } = info.credit;
        PictureChange {
            file: info.file,
            caption: Some(info.caption),
            author: Some(author),
            license: Some(license),
            link: Some(link),
            printed: None,
        }
    }
}

/// Where the credit of a picture is printed, at one of the places the picture is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum CreditPlace {
    /// Not there: only in the list of the credits.
    #[default]
    Hidden,
    /// Small, under the picture.
    Under,
    /// On a slide, small in its corner. In a document, under the picture.
    Corner,
    /// On a slide, at its foot: where the layout has `{{credits}}`, else in the middle. In a
    /// document, under the picture.
    Footer,
}

impl CreditPlace {
    /// Each place and its word in the files.
    const WORDS: [(CreditPlace, &'static str); 4] = [
        (CreditPlace::Hidden, ""),
        (CreditPlace::Under, "under"),
        (CreditPlace::Corner, "corner"),
        (CreditPlace::Footer, "footer"),
    ];

    /// Its word in a file; empty for a credit that is not printed, which is not written.
    pub fn word(self) -> &'static str {
        CreditPlace::WORDS.iter().find(|(place, _)| *place == self).map_or("", |(_, word)| word)
    }

    /// The place of a word; hidden for one decker does not know, as a later one may write.
    pub fn of_word(word: &str) -> CreditPlace {
        CreditPlace::WORDS.iter().find(|(_, own)| *own == word).map_or(CreditPlace::Hidden, |(place, _)| *place)
    }
}

impl Metadata {
    /// What is known of a picture, by the name of its file; `None` when nothing is.
    pub fn picture(&self, file: &str) -> Option<&PictureInfo> {
        self.pictures.iter().find(|info| info.file == file)
    }

    /// The credit of a picture, when it has one.
    pub fn credit(&self, file: &str) -> Option<&Credit> {
        let credit = self.picture(file).map(|info| &info.credit).filter(|credit| !credit.is_empty())?;
        (!self.hide_authors || !self.names_author(credit)).then_some(credit)
    }

    /// Whether a credit has the family name of an author of the document: a reader would know from
    /// it who wrote the rest. The last word of each name is looked for, so that "A. Le Gall" is found for "Ana Le
    /// Gall"; an initial is not.
    pub fn names_author(&self, credit: &Credit) -> bool {
        let words = |text: &str| -> Vec<String> {
            text.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|word| word.len() > 1).collect()
        };
        let said = words(&credit.author);
        self.authors.iter().filter_map(|author| words(&author.name).pop()).any(|name| said.contains(&name))
    }

    /// Keeps what is known of a picture in the place of what was; an entry that says nothing is
    /// taken out.
    pub fn set_picture(&mut self, info: PictureInfo) {
        let rank = self.pictures.iter().position(|own| own.file == info.file);
        match (rank, info.is_empty()) {
            (Some(rank), true) => drop(self.pictures.remove(rank)),
            (Some(rank), false) => self.pictures[rank] = info,
            (None, true) => {}
            (None, false) => self.pictures.push(info),
        }
    }
}

impl Document {
    /// Gives pictures other names, where they are shown and where something is known of them: the name each had and
    /// the one it has.
    pub fn rename_pictures(&mut self, names: &[(String, String)]) {
        let new = |file: &mut String| {
            if let Some((_, to)) = names.iter().find(|(from, _)| from == file) {
                file.clone_from(to);
            }
        };
        self.meta.pictures.iter_mut().for_each(|info| new(&mut info.file));
        for kind in self.kinds_mut() {
            if let BlockKind::Figure(figure) = kind {
                figure.pictures.iter_mut().for_each(|picture| new(&mut picture.source));
            }
        }
    }

    /// The names of the pictures the document shows, or says something of.
    pub fn picture_names(&self) -> BTreeSet<&str> {
        let shown = self.blocks().iter().flat_map(|block| match &block.kind {
            BlockKind::Figure(figure) => figure.pictures.as_slice(),
            _ => &[],
        });
        shown
            .map(|picture| picture.source.as_str())
            .chain(self.meta.pictures.iter().map(|one| one.file.as_str()))
            .collect()
    }
}

/// What is known of a picture as the file of a document or a presentation says it: one table
/// `[[pictures]]`, flat, with nothing written for what is empty.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct PictureEntry {
    /// The file, as figures and slides name it.
    pub file: String,
    /// The caption, as Markdown.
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
    /// The fields decker does not know.
    #[serde(flatten)]
    #[schemars(skip)]
    pub unread: toml::Table,
}

impl PictureEntry {
    /// What the entry says, its caption read as Markdown.
    pub fn read(self, names: &Names) -> PictureInfo {
        PictureInfo {
            file: self.file,
            caption: markdown::read(self.caption.trim(), names),
            credit: Credit { author: self.credit, license: self.license, link: self.link },
            unread: unread::kept(&self.unread),
        }
    }
}

impl From<&PictureInfo> for PictureEntry {
    fn from(info: &PictureInfo) -> PictureEntry {
        PictureEntry {
            file: info.file.clone(),
            caption: markdown::write_on_one_line(&info.caption),
            credit: info.credit.author.clone(),
            license: info.credit.license.clone(),
            link: info.credit.link.clone(),
            unread: unread::table(&info.unread),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture with a caption.
    fn info(file: &str, caption: &str) -> PictureInfo {
        PictureInfo { file: file.into(), caption: Text::plain(caption), ..PictureInfo::default() }
    }

    #[test]
    fn a_picture_has_one_entry_and_none_when_nothing_is_said() {
        let mut meta = Metadata::default();
        meta.set_picture(info("a.png", "A tank."));
        meta.set_picture(info("b.png", "A wave."));
        meta.set_picture(info("a.png", "The tank."));
        assert_eq!(meta.picture("a.png").unwrap().caption.to_plain(), "The tank.");
        assert_eq!(meta.pictures.len(), 2);
        assert_eq!(meta.credit("a.png"), None);
        meta.set_picture(info("a.png", ""));
        assert_eq!(meta.pictures, [info("b.png", "A wave.")]);
    }

    #[test]
    fn a_change_leaves_what_it_does_not_name() {
        let mut meta = Metadata::default();
        meta.set_picture(info("a.png", "A tank."));
        let change = PictureChange { file: "a.png".into(), author: Some("Ana".into()), ..PictureChange::default() };
        let changed = change.of(&meta);
        assert_eq!((changed.caption.to_plain().as_str(), changed.credit.author.as_str()), ("A tank.", "Ana"));
        assert_eq!(PictureChange::from(changed.clone()).of(&Metadata::default()), changed);
    }

    #[test]
    fn only_an_address_of_the_web_is_a_link() {
        let link = |link: &str| Credit { link: link.into(), ..Credit::default() }.address().map(String::from);
        assert_eq!(link(" https://example.org ").as_deref(), Some("https://example.org"));
        assert_eq!(link("javascript:alert(1)"), None);
        assert_eq!(link("Ifremer archive, box 3"), None);
    }

    #[test]
    fn every_place_has_its_word() {
        for (place, word) in CreditPlace::WORDS {
            assert_eq!((place.word(), CreditPlace::of_word(word)), (word, place));
        }
        assert_eq!(CreditPlace::of_word("margin"), CreditPlace::Hidden);
    }

    #[test]
    fn a_credit_that_names_a_hidden_author_is_not_printed() {
        let mut meta = Metadata::default();
        meta.authors.push(crate::Author { name: "Ana Le Gall".into(), ..crate::Author::default() });
        for (file, author) in [("a.png", "Photo: A. Le Gall"), ("b.png", "Ben Gallois")] {
            let credit = Credit { author: author.into(), ..Credit::default() };
            meta.set_picture(PictureInfo { file: file.into(), credit, ..PictureInfo::default() });
        }
        assert!(meta.credit("a.png").is_some());
        meta.hide_authors = true;
        assert_eq!((meta.credit("a.png"), meta.credit("b.png").is_some()), (None, true));
    }
}
