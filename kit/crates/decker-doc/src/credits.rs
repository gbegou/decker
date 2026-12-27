//! The list of the credits of the pictures: whose each one is, and where it is printed.
//!
//! Every picture that has a credit is in it, shown beside the picture or not: it is where a thesis
//! or a talk says them all at once. A credit is there once, with every place its pictures are at
//! ("Figure 1, 3b"), in the order the first of them comes. A document lists its figures here; a presentation
//! lists its slides (`decker_slides::picture_credits`), with the same [`CreditList`].

use decker_text::{CharStyle, Text};

use crate::block::BlockKind;
use crate::document::Document;
use crate::numbers::{panel_letter, Numbers};
use crate::picture_info::Credit;

/// One credit of the list, and where its pictures are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credited {
    /// Where, in the words of the document: `Figure 1, 3b`, `Slide 4`; empty for a picture that is not at
    /// one place (the logo of a layout).
    pub place: String,
    /// Whose.
    pub credit: Credit,
}

impl Credited {
    /// The line of the list: the place, the author and the license, and the address in full, since the list may
    /// be read on paper.
    pub fn text(&self) -> Text {
        let line = self.credit.line();
        let mut text = Text::new();
        if !self.place.is_empty() {
            text.append(Text::plain(&format!("{}. ", self.place)));
        }
        let Some(address) = self.credit.address() else {
            text.append(Text::plain(&line));
            return text;
        };
        let shown = address.split_once("://").map_or(address, |(_, shown)| shown);
        // With nothing else known, the line is the address already.
        if line != shown {
            text.append(Text::plain(&format!("{line}, ")));
        }
        text.append(Text::styled(shown, CharStyle { link: Some(address.to_string()), ..CharStyle::default() }));
        text
    }
}

/// A word for places (`Figure`), and their numbers.
type Places = (String, Vec<String>);

/// The list while it is made, from the pictures in their order.
#[derive(Debug, Default)]
pub struct CreditList {
    /// What is in it so far, with the word and the numbers of the places apart.
    found: Vec<(Credit, Vec<Places>)>,
}

impl CreditList {
    /// Adds a picture with a credit, at a place: the word for it (`Figure`) and its number (`3b`); no
    /// place when the number is empty.
    pub fn add(&mut self, credit: &Credit, word: &str, number: &str) {
        let rank = self.found.iter().position(|(known, _)| known == credit).unwrap_or_else(|| {
            self.found.push((credit.clone(), Vec::new()));
            self.found.len() - 1
        });
        if number.is_empty() {
            return;
        }
        let places = &mut self.found[rank].1;
        match places.iter_mut().find(|(known, _)| known == word) {
            Some((_, numbers)) if numbers.iter().any(|known| known == number) => {}
            Some((_, numbers)) => numbers.push(number.to_string()),
            None => places.push((word.to_string(), vec![number.to_string()])),
        }
    }

    /// The list.
    pub fn entries(self) -> Vec<Credited> {
        let place = |(word, numbers): Places| format!("{word} {}", numbers.join(", "));
        let entry = |(credit, places): (Credit, Vec<_>)| Credited {
            place: places.into_iter().map(place).collect::<Vec<_>>().join(", "),
            credit,
        };
        self.found.into_iter().map(entry).collect()
    }
}

/// The credits of the pictures of a document, with its numbers.
///
/// ```
/// use decker_doc::{picture_credits, BlockKind, Credit, Document, Figure, Picture, PictureInfo};
///
/// let mut document = Document::new();
/// let credit = Credit { author: "Ana".into(), license: "CC BY 4.0".into(), ..Credit::default() };
/// document.meta.set_picture(PictureInfo { file: "tank.png".into(), credit, ..PictureInfo::default() });
/// let picture = Picture { source: "tank.png".into(), ..Picture::default() };
/// document.push(BlockKind::Figure(Figure { pictures: vec![picture], ..Figure::default() }));
/// let layout = decker_layout::resolve(&document.layout, "en");
/// let credits = picture_credits(&document, &decker_doc::numbers(&document, &layout));
/// assert_eq!(credits[0].text().to_plain(), "Figure 1. Ana, CC BY 4.0");
/// ```
pub fn picture_credits(document: &Document, numbers: &Numbers) -> Vec<Credited> {
    let mut list = CreditList::default();
    for block in document.blocks() {
        let BlockKind::Figure(figure) = &block.kind else { continue };
        let number = numbers.blocks.get(&block.id);
        let (word, whole) = number.map_or(("", ""), |number| (&number.word, &number.text));
        for (rank, picture) in figure.pictures.iter().enumerate() {
            let Some(credit) = document.meta.credit(&picture.source) else { continue };
            let panel = if figure.pictures.len() > 1 { panel_letter(rank) } else { String::new() };
            list.add(credit, word, &format!("{whole}{panel}"));
        }
    }
    list.entries()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A credit of these fields.
    fn credit(author: &str, link: &str) -> Credit {
        Credit { author: author.into(), link: link.into(), ..Credit::default() }
    }

    #[test]
    fn a_credit_is_listed_once_with_all_its_places() {
        let mut list = CreditList::default();
        let (ana, ben) = (credit("Ana", "https://example.org/a"), credit("", "https://example.org/b"));
        for (credit, number) in [(&ana, "1"), (&ben, "2"), (&ana, "3b"), (&ana, "1"), (&credit("Zoé", "tank"), "")] {
            list.add(credit, "Figure", number);
        }
        let texts: Vec<String> = list.entries().iter().map(|entry| entry.text().to_plain()).collect();
        assert_eq!(texts, ["Figure 1, 3b. Ana, example.org/a", "Figure 2. example.org/b", "Zoé"]);
    }
}
