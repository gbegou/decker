//! `word/numbering.xml`: how Word numbers the headings and the items of lists.
//!
//! Word's numbering has two layers. An *abstract numbering* (`w:abstractNum`) says, for
//! each level, how the number is written: its numeral (`w:numFmt`), and the text around
//! it, where `%1`, `%2`… stand for the numbers of the levels (`w:lvlText="%1.%2."`). A
//! *numbering instance* (`w:num`) uses an abstract numbering, and is what a paragraph
//! refers to (`<w:numPr><w:numId w:val="3"/></w:numPr>`); paragraphs that share an
//! instance are counted together, so each numbered list has an instance of its own,
//! which can also say where it starts (`w:startOverride`).
//!
//! The instances of this export:
//!
//! | id | numbers |
//! |----|---------|
//! | 1 | the headings, by the pattern of the layout (in their styles) |
//! | 2 | the bulleted items |
//! | 3 and on | one numbered list each |
//! | 1000 | the headings of the appendices: A, A.1 |

use decker_layout::{Numeral, Pattern, ResolvedLayout};

use super::markup::{twips, xml, HEAD, NAMESPACES};
use super::Writer;

/// How many levels lists and headings have in Word.
pub(super) const LEVELS: usize = 6;

/// The instance that numbers the headings.
pub(super) const HEADINGS: usize = 1;

/// The instance of the bulleted items.
pub(super) const BULLETS: usize = 2;

/// The first instance of a numbered list.
const FIRST_LIST: usize = 3;

/// The instance that numbers the headings of the appendices.
pub(super) const APPENDICES: usize = 1000;

/// The bullets of each level, in turn.
const MARKS: [&str; 3] = ["•", "◦", "–"];

/// How far each level of a list is pushed in, in points.
pub(super) fn list_step(layout: &ResolvedLayout) -> f64 {
    1.6 * layout.text.size
}

/// Word's name for a numeral.
fn format(numeral: Numeral) -> &'static str {
    match numeral {
        Numeral::Arabic => "decimal",
        Numeral::LowerLetter => "lowerLetter",
        Numeral::UpperLetter => "upperLetter",
        Numeral::LowerRoman => "lowerRoman",
        Numeral::UpperRoman => "upperRoman",
        Numeral::Symbol => "chicago",
    }
}

/// The numeral and the text of a level of headings numbered by `pattern`: `%1.%2.` for
/// the second level of `1.1.`, or `%2.` when a heading prints its own number only.
fn heading_level(pattern: &Pattern, level: usize, own: bool) -> (Numeral, String) {
    if own {
        let own = pattern.own(level);
        let (before, numeral) = own.levels.first().cloned().unwrap_or((String::new(), Numeral::Arabic));
        return (numeral, format!("{before}%{}{}", level + 1, own.suffix));
    }
    let at = |depth: usize| pattern.levels.get(depth).or(pattern.levels.last()).cloned();
    let mut text = String::new();
    for depth in 0..=level {
        if let Some((before, _)) = at(depth) {
            text.push_str(if depth < pattern.levels.len() { &before } else { pattern.joint() });
            text.push_str(&format!("%{}", depth + 1));
        }
    }
    text.push_str(&pattern.suffix);
    let numeral = at(level).map_or(Numeral::Arabic, |(_, numeral)| numeral);
    (numeral, text)
}

impl Writer<'_> {
    /// A new instance of the numbering of lists, whose levels start at `starts`; gives
    /// its id.
    pub(super) fn new_list(&mut self, starts: [u32; LEVELS]) -> usize {
        self.lists.push(starts);
        FIRST_LIST + self.lists.len() - 1
    }

    /// `word/numbering.xml`.
    pub(super) fn numbering_part(&self) -> String {
        let mut out = format!("{HEAD}<w:numbering {NAMESPACES}>");
        let pattern = self.layout.headings.numbering.clone().unwrap_or_else(|| Pattern::parse("1.1"));
        let own = self.layout.headings.own_number_only;
        // Above the title of a chapter the pages print "Chapter 1": here it is before the title, as Word
        // has no numbering on a line of its own.
        let words = &self.layout.words;
        let (chapter, appendix) =
            if self.layout.headings.chapters { (words.chapter.as_str(), words.appendix.as_str()) } else { ("", "") };
        out.push_str(&headings((0, self.starts), &pattern, Some("Heading"), own, chapter));
        out.push_str(&headings((3, self.starts), &self.layout.headings.appendices, None, false, appendix));
        let step = list_step(&self.layout);
        let indent = |level: usize| {
            format!(
                "<w:pPr><w:ind w:left=\"{}\" w:hanging=\"{}\"/></w:pPr>",
                twips(step * (level as f64 + 1.0)),
                twips(step)
            )
        };
        out.push_str("<w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"hybridMultilevel\"/>");
        for level in 0..LEVELS {
            out.push_str(&format!(
                "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"{}\"/>\
                 <w:lvlJc w:val=\"left\"/>{}</w:lvl>",
                MARKS[level % MARKS.len()],
                indent(level)
            ));
        }
        out.push_str(
            "</w:abstractNum><w:abstractNum w:abstractNumId=\"2\"><w:multiLevelType w:val=\"hybridMultilevel\"/>",
        );
        let items = &self.layout.list_numbering;
        let before = items.levels.first().map(|(before, _)| xml(before)).unwrap_or_default();
        for level in 0..LEVELS {
            let numeral =
                items.levels.get(level).or(items.levels.last()).map_or(Numeral::Arabic, |(_, numeral)| *numeral);
            out.push_str(&format!(
                "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{}\"/>\
                 <w:lvlText w:val=\"{before}%{}{}\"/>\
                 <w:lvlJc w:val=\"left\"/>{}</w:lvl>",
                format(numeral),
                level + 1,
                xml(&items.suffix),
                indent(level)
            ));
        }
        out.push_str("</w:abstractNum>");
        out.push_str(&format!("<w:num w:numId=\"{HEADINGS}\"><w:abstractNumId w:val=\"0\"/></w:num>"));
        out.push_str(&format!("<w:num w:numId=\"{BULLETS}\"><w:abstractNumId w:val=\"1\"/></w:num>"));
        for (rank, starts) in self.lists.iter().enumerate() {
            out.push_str(&format!("<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"2\"/>", FIRST_LIST + rank));
            for (level, start) in starts.iter().enumerate() {
                out.push_str(&format!(
                    "<w:lvlOverride w:ilvl=\"{level}\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride>"
                ));
            }
            out.push_str("</w:num>");
        }
        out.push_str(&format!("<w:num w:numId=\"{APPENDICES}\"><w:abstractNumId w:val=\"3\"/></w:num>"));
        out.push_str("</w:numbering>");
        out
    }
}

/// An abstract numbering of headings, of id `id`, whose levels count from `starts` when only a chapter is written,
/// by a pattern, each printing its `own`
/// number only or those above it too. With a `style`, each level is tied to the style of the
/// headings of that level (`Heading2`), which then numbers them; a style can be tied to one
/// numbering only, so the appendices' is not. `word` comes before the number of the first level;
/// empty for none.
fn headings(
    (id, starts): (usize, Option<[usize; 6]>),
    pattern: &Pattern,
    style: Option<&str>,
    own: bool,
    word: &str,
) -> String {
    let mut out = format!("<w:abstractNum w:abstractNumId=\"{id}\"><w:multiLevelType w:val=\"multilevel\"/>");
    for level in 0..LEVELS {
        let (numeral, mut text) = heading_level(pattern, level, own);
        if level == 0 && !word.is_empty() {
            text = format!("{word} {text}");
        }
        let style = style.map(|name| format!("<w:pStyle w:val=\"{name}{}\"/>", level + 1)).unwrap_or_default();
        let start = starts.and_then(|starts| starts.get(level).copied()).unwrap_or(1);
        out.push_str(&format!(
            "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"{start}\"/><w:numFmt w:val=\"{}\"/>{style}\
             <w:suff w:val=\"space\"/><w:lvlText w:val=\"{}\"/><w:lvlJc w:val=\"left\"/>\
             <w:pPr><w:ind w:left=\"0\" w:firstLine=\"0\"/></w:pPr></w:lvl>",
            format(numeral),
            xml(&text)
        ));
    }
    out.push_str("</w:abstractNum>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_gives_the_text_of_each_level() {
        let pattern = Pattern::parse("1.a.");
        assert_eq!(heading_level(&pattern, 0, false), (Numeral::Arabic, String::from("%1.")));
        assert_eq!(heading_level(&pattern, 2, false), (Numeral::LowerLetter, String::from("%1.%2.%3.")));
        assert_eq!(heading_level(&pattern, 2, true), (Numeral::LowerLetter, String::from("%3.")), "its own only");
    }
}
