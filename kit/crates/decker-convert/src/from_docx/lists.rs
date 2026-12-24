//! `word/numbering.xml`, and the items of lists.
//!
//! Word numbers in two layers. An *abstract numbering* (`w:abstractNum`) says how each
//! level is written: its numeral (`w:numFmt`: `decimal`, `bullet`, `upperLetter`…) and
//! the number it starts at. A *numbering instance* (`w:num`), which paragraphs name by
//! its id, uses an abstract numbering and may start its levels elsewhere
//! (`w:startOverride`). Paragraphs count together when their instances share an abstract numbering: an
//! instance goes on from the one before, unless it says where it starts. Its start counts once, at its first item.
//!
//! A decker list item has a number only when it does not follow the one before
//! ([`decker_doc::ListItem::start`]): [`Counter`] counts the items as Word does and as
//! decker would, and gives the number where the two differ.

use std::collections::{HashMap, HashSet};

use roxmltree::Node;

use super::package::{attr, child, is, value};

/// How many levels a list has in Word.
const LEVELS: usize = 9;

/// How one numbering instance numbers its levels.
#[derive(Debug, Clone, Default)]
struct Instance {
    /// The abstract numbering it uses, whose count it shares.
    of: String,
    /// The numeral of each level (`decimal`, `bullet`…).
    formats: HashMap<u8, String>,
    /// The number each level starts at, where it is not 1.
    starts: HashMap<u8, u32>,
    /// The levels whose start the instance says itself: its first item there does not go on from another
    /// instance.
    own_starts: HashSet<u8>,
}

/// The numbering instances of a document, by their ids.
#[derive(Debug, Clone, Default)]
pub(super) struct Numbering {
    /// The instances.
    instances: HashMap<String, Instance>,
}

impl Numbering {
    /// The instances of `word/numbering.xml`.
    pub(super) fn read(text: &str) -> Numbering {
        let mut numbering = Numbering::default();
        let Ok(tree) = roxmltree::Document::parse(text) else { return numbering };
        let root = tree.root_element();
        let mut abstracts: HashMap<&str, Instance> = HashMap::new();
        for node in root.children().filter(|node| is(*node, "abstractNum")) {
            let Some(id) = attr(node, "abstractNumId") else { continue };
            let mut instance = Instance::default();
            for level in node.children().filter(|node| is(*node, "lvl")) {
                let Some(rank) = attr(level, "ilvl").and_then(|rank| rank.parse::<u8>().ok()) else { continue };
                let format = value(Some(level), "numFmt").unwrap_or("decimal");
                instance.formats.insert(rank, format.to_string());
                if let Some(start) = value(Some(level), "start").and_then(|start| start.parse().ok()) {
                    instance.starts.insert(rank, start);
                }
            }
            abstracts.insert(id, instance);
        }
        for node in root.children().filter(|node| is(*node, "num")) {
            let (Some(id), Some(of)) = (attr(node, "numId"), value(Some(node), "abstractNumId")) else { continue };
            let mut instance = abstracts.get(of).cloned().unwrap_or_default();
            instance.of = of.to_string();
            // The instance's own starts win over those of its abstract numbering.
            for level in node.children().filter(|node| is(*node, "lvlOverride")) {
                let rank = attr(level, "ilvl").and_then(|rank| rank.parse::<u8>().ok());
                let start = child(level, "startOverride").and_then(|start| attr(start, "val"));
                if let (Some(rank), Some(start)) = (rank, start.and_then(|start| start.parse().ok())) {
                    instance.starts.insert(rank, start);
                    instance.own_starts.insert(rank);
                }
            }
            numbering.instances.insert(id.to_string(), instance);
        }
        numbering
    }

    /// The numeral of a level of an instance; `None` for the instance 0, which means
    /// "no number", or one not defined.
    pub(super) fn format(&self, id: &str, level: u8) -> Option<&str> {
        if id == "0" {
            return None;
        }
        self.instances.get(id)?.formats.get(&level).map(String::as_str)
    }

    /// The number a level of an instance starts at.
    fn start(&self, id: &str, level: u8) -> u32 {
        self.instances.get(id).and_then(|instance| instance.starts.get(&level)).copied().unwrap_or(1)
    }
}

/// Counts the items of lists as they are read.
#[derive(Debug, Clone, Default)]
pub(super) struct Counter {
    /// The numbers Word has given so far at each level of each abstract numbering, by its id.
    word: HashMap<String, [u32; LEVELS]>,
    /// The levels of the instances that have had an item: their own start is used.
    started: HashSet<(String, u8)>,
    /// The numbers decker would give at each level of the list being read; all 0 when no
    /// list is being read.
    decker: [u32; LEVELS],
}

impl Counter {
    /// Notes that a block other than a list item came: the next list is a new one.
    pub(super) fn interrupt(&mut self) {
        self.decker = [0; LEVELS];
    }

    /// The number of an ordered item to write in the document: `None` when it is the one
    /// decker would give anyway.
    pub(super) fn item(&mut self, numbering: &Numbering, id: &str, level: u8) -> Option<u32> {
        let rank = usize::from(level).min(LEVELS - 1);
        let instance = numbering.instances.get(id);
        let shared = instance.map_or(id, |instance| instance.of.as_str());
        let counts = self.word.entry(shared.to_string()).or_insert([0; LEVELS]);
        let first = self.started.insert((id.to_string(), level));
        let starts = first && instance.is_some_and(|instance| instance.own_starts.contains(&level));
        counts[rank] = if starts || counts[rank] == 0 { numbering.start(id, level) } else { counts[rank] + 1 };
        counts[rank + 1..].fill(0);
        let number = counts[rank];
        let expected = self.decker[rank] + 1;
        self.decker[rank] = number;
        self.decker[rank + 1..].fill(0);
        (number != expected).then_some(number)
    }

    /// Notes a bulleted item at a level: the levels inside it start again.
    pub(super) fn bullet(&mut self, level: u8) {
        let rank = usize::from(level).min(LEVELS - 1);
        self.decker[rank + 1..].fill(0);
    }
}

/// Whether a node is a paragraph's numbering that says "no number" (`w:numId` 0), which
/// takes a heading out of the numbering its style gives.
pub(super) fn unnumbered(properties: Option<Node<'_, '_>>) -> bool {
    properties.and_then(|properties| child(properties, "numPr")).and_then(|numbering| value(Some(numbering), "numId"))
        == Some("0")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_get_a_number_only_where_decker_would_not_give_it() {
        let text = "<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
            <w:abstractNum w:abstractNumId=\"0\"><w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/>\
            <w:numFmt w:val=\"decimal\"/></w:lvl></w:abstractNum>\
            <w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>\
            <w:num w:numId=\"2\"><w:abstractNumId w:val=\"0\"/><w:lvlOverride w:ilvl=\"0\">\
            <w:startOverride w:val=\"4\"/></w:lvlOverride></w:num></w:numbering>";
        let numbering = Numbering::read(text);
        assert_eq!(numbering.format("1", 0), Some("decimal"));
        assert_eq!(numbering.format("0", 0), None);
        let mut counter = Counter::default();
        assert_eq!(counter.item(&numbering, "1", 0), None);
        assert_eq!(counter.item(&numbering, "1", 0), None);
        counter.interrupt();
        // Word goes on counting the same instance after a paragraph: 3, where decker
        // would start again.
        assert_eq!(counter.item(&numbering, "1", 0), Some(3));
        counter.interrupt();
        assert_eq!(counter.item(&numbering, "2", 0), Some(4));
        assert_eq!(counter.item(&numbering, "2", 0), None);
        // LibreOffice gives the item after a start of its own the instance of the other items of the list.
        assert_eq!(counter.item(&numbering, "1", 0), None);
        counter.interrupt();
        assert_eq!(counter.item(&numbering, "1", 0), Some(7));
    }
}
