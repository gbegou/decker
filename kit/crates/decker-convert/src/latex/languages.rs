//! The languages of a document as `babel` knows them.
//!
//! The document's language is the main one: it is the last option of
//! `\usepackage[…,main]{babel}`. A passage in another language is `\foreignlanguage{…}{…}`
//! for words of a text, and an `otherlanguage` environment for a block. Every language used is
//! loaded, so the preamble is written after the body, which says which are.
//!
//! A language `babel` has no name for in `crate::languages` is not dropped silently: the text
//! is written as it is, and the export says so once for each such language. The tag "no
//! proofing" (`zxx`) has no `babel` form either (LaTeX does not check spelling): it is said
//! the same way.

use decker_doc::{Block, BlockId, BlockKind, Diagnostic, Place};

use super::letters::{breaks_anywhere, Engine};
use super::Writer;
use crate::languages::{babel, babel_or_english, same, NO_PROOFING};

impl Writer<'_> {
    /// The `babel` name of a language used in the text, which the preamble then loads.
    /// `None` (and a note in the export, once for each language) when there is none.
    fn babel_name(&mut self, tag: &str, place: Place) -> Option<&'static str> {
        if tag == NO_PROOFING {
            let message = "Text without spell check has no LaTeX form: it takes the language around it.";
            self.not_written(tag, place, message);
            return None;
        }
        let name = babel(tag);
        match name {
            Some(name) => {
                self.languages.insert(name);
            }
            None => {
                let message =
                    format!("babel does not support the language {tag}: its text takes the language around it.");
                self.not_written(tag, place, &message);
            }
        }
        name
    }

    /// Notes that a language could not be written, once for each tag.
    fn not_written(&mut self, tag: &str, place: Place, message: &str) {
        if self.unwritten_languages.insert(tag.to_string()) {
            self.diagnostics.push(Diagnostic::warning("latex.language", place, message));
        }
    }

    /// Words in a language other than the one around them: `\foreignlanguage{french}{…}`.
    /// The words are given back as they are when the language is the one in force or has no
    /// name.
    pub(super) fn foreign(&mut self, tag: &str, words: String, block: BlockId) -> String {
        if tag != NO_PROOFING && same(tag, &self.language) {
            return words;
        }
        match self.babel_name(tag, Place::Block(block)) {
            Some(name) => format!("\\foreignlanguage{{{name}}}{{{words}}}"),
            None => words,
        }
    }

    /// How many of these blocks, from the first, are in a same language that is not the one in force, up to the
    /// next chapter, which may be in a file of its own. 0 or 1 when there is nothing to put together, or no name
    /// for that language in `babel`.
    pub(super) fn in_one_language(&self, blocks: &[Block]) -> usize {
        let Some(language) = blocks.first().and_then(|block| block.attrs.language.as_deref()) else { return 0 };
        if language == NO_PROOFING || same(language, &self.language) || babel(language).is_none() {
            return 0;
        }
        let is_chapter = |block: &Block| matches!(&block.kind, BlockKind::Heading(heading) if heading.level == 1);
        let goes_on = |block: &&Block| block.attrs.language.as_deref() == Some(language) && !is_chapter(block);
        let mut end = 1 + blocks[1..].iter().take_while(goes_on).count();
        // Never in the middle of a list, or of a theorem and its paragraphs, which are written as one.
        let item = |block: &Block| matches!(block.kind, BlockKind::ListItem(_));
        while end > 0
            && blocks.get(end).is_some_and(|next| next.attrs.continues || (item(next) && item(&blocks[end - 1])))
        {
            end -= 1;
        }
        end
    }

    /// Writes a block in its own language: its text is written knowing which language is
    /// in force, and what comes out is put in an `otherlanguage` environment when the block's
    /// language is not the one around it. A block with no language is written as it is.
    pub(super) fn in_block_language(&mut self, block: &Block, write: impl FnOnce(&mut Self) -> String) -> String {
        let wrap =
            |name: &str, inside: &str| format!("\\begin{{otherlanguage}}{{{name}}}\n{inside}\n\\end{{otherlanguage}}");
        self.switched(block, write, wrap)
    }

    /// The same for the text of a list item, which cannot hold an environment: its words
    /// are put in `\foreignlanguage` instead.
    pub(super) fn in_item_language(&mut self, block: &Block, write: impl FnOnce(&mut Self) -> String) -> String {
        self.switched(block, write, |name, inside| format!("\\foreignlanguage{{{name}}}{{{inside}}}"))
    }

    /// What the two functions above share: `wrap` puts the written block in the form that
    /// names the language.
    fn switched(
        &mut self,
        block: &Block,
        write: impl FnOnce(&mut Self) -> String,
        wrap: impl FnOnce(&str, &str) -> String,
    ) -> String {
        let Some(tag) = block.attrs.language.clone().filter(|tag| tag == NO_PROOFING || !same(tag, &self.language))
        else {
            return write(self);
        };
        let Some(name) = self.babel_name(&tag, Place::Block(block.id)) else {
            return write(self);
        };
        let outside = std::mem::replace(&mut self.language, tag);
        let inside = write(self);
        self.language = outside;
        if inside.is_empty() {
            inside
        } else {
            wrap(name, &inside)
        }
    }

    /// The lines that load `babel` with its options.
    ///
    /// For LuaLaTeX, it also breaks the lines of Chinese and Japanese between any two characters, where
    /// `text` has some.
    pub(super) fn babel_lines(&self, options: &str, text: &str) -> String {
        let mut lines = format!("\\usepackage[{options}]{{babel}}\n");
        if self.engine == Engine::Lua && text.chars().any(breaks_anywhere) {
            lines.push_str("\\babelprovide[import,onchar=ids]{japanese}\n");
        }
        lines
    }

    /// The options of `babel`: every language the text uses, the main one (the
    /// document's) last.
    ///
    /// For LuaLaTeX, `babel` also sets Arabic and Hebrew from right to left, where `text` has some.
    pub(super) fn babel_options(&mut self, text: &str) -> String {
        let tag = self.document.meta.language.clone();
        let main = match babel_or_english(&tag) {
            Some(name) => name,
            None => {
                let message = if tag == NO_PROOFING {
                    String::from("A document without spell check has no LaTeX form: the language is set to English.")
                } else {
                    format!("babel does not support the language {tag}: the language is set to English.")
                };
                self.not_written(&tag, Place::Document, &message);
                "english"
            }
        };
        let mut options: Vec<&str> = self.languages.iter().copied().filter(|name| *name != main).collect();
        options.push(main);
        let lua = self.engine == Engine::Lua;
        if lua && text.chars().any(|character| matches!(character, '\u{590}'..='\u{8ff}')) {
            options.insert(0, "bidi=basic");
        }
        options.join(",")
    }
}
