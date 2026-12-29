//! The language of a section: a chapter in English in a thesis in French.
//!
//! A heading may say the language of all that is under it. The blocks do not hold it, so that a paragraph
//! moved to another chapter has the language of that one. What prints, exports or checks the spelling
//! asks here.

use std::borrow::Cow;

use crate::block::{Block, BlockId, BlockKind};
use crate::document::Document;

/// The languages of the sections while the blocks are read one after the other.
///
/// `'a` says how long the languages given back last: as long as the blocks they are read from.
#[derive(Debug, Default)]
pub struct SectionLanguages<'a> {
    /// The sections open here that have a language, the outer first: the level of each and its language.
    open: Vec<(u8, &'a str)>,
}

impl<'a> SectionLanguages<'a> {
    /// The language of the next block, its own or that of its section; `None` for that of the document.
    pub fn next(&mut self, block: &'a Block) -> Option<&'a str> {
        if let BlockKind::Heading(heading) = &block.kind {
            // A heading ends the sections of its level and below.
            self.open.retain(|(level, _)| *level < heading.level);
            self.open.extend(heading.section_language.as_deref().map(|language| (heading.level, language)));
        }
        block.attrs.language.as_deref().or_else(|| self.open.last().map(|(_, language)| *language))
    }
}

impl Document {
    /// The document with the language of each section on every block of it: what is printed and exported,
    /// so that nothing there has to know of sections. The document itself when no section has one.
    ///
    /// ```
    /// use decker_doc::format::read;
    ///
    /// let thesis = read("# Un\n\n# Two {section-lang=\"en\"}\n\nWords.\n\n# Trois\n", &Default::default())?;
    /// let shown = thesis.with_section_languages();
    /// let languages: Vec<_> = shown.blocks().iter().map(|block| block.attrs.language.as_deref()).collect();
    /// assert_eq!(languages, [None, Some("en"), Some("en"), None]);
    /// # Ok::<(), decker_doc::format::FormatError>(())
    /// ```
    #[must_use]
    pub fn with_section_languages(&self) -> Cow<'_, Document> {
        if !self.has_section_languages() {
            return Cow::Borrowed(self);
        }
        let mut document = self.clone();
        let mut sections = SectionLanguages::default();
        for (shown, block) in document.blocks_mut().iter_mut().zip(self.blocks()) {
            shown.attrs.language = sections.next(block).map(str::to_string);
        }
        Cow::Owned(document)
    }

    /// The language of a block, its own or that of its section; `None` for that of the document.
    pub fn language_of(&self, id: BlockId) -> Option<&str> {
        let mut sections = SectionLanguages::default();
        self.blocks().iter().find_map(|block| {
            let language = sections.next(block);
            (block.id == id).then_some(language)
        })?
    }

    /// Whether a heading gives a language to its section.
    fn has_section_languages(&self) -> bool {
        let gives = |block: &Block| matches!(&block.kind, BlockKind::Heading(one) if one.section_language.is_some());
        self.blocks().iter().any(gives)
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_section_ends_at_the_next_heading_of_its_level_and_a_block_keeps_its_own_language() {
        let text =
            "# A {section-lang=\"en\"}\n\n## B {section-lang=\"de\"}\n\nOne.\n\n::: {lang=\"it\"}\nTwo.\n:::\n\n\
                    ## C\n\nThree.\n\n# D\n";
        let document = crate::format::read(text, &std::collections::BTreeSet::new()).expect("a document");
        let languages: Vec<String> = document
            .blocks()
            .iter()
            .map(|block| document.language_of(block.id).unwrap_or_default().to_string())
            .collect();
        assert_eq!(languages, ["en", "de", "de", "it", "en", "en", ""]);
        assert_eq!(crate::format::write(&document).expect("written"), text);
    }
}
