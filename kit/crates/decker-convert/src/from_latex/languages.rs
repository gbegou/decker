//! The languages of a LaTeX source: the document's, a passage's, a block's.
//!
//! LaTeX says them in two families of packages, and both are read:
//!
//! - `babel`: `\usepackage[french,english]{babel}` (the last language is the main one, or the
//!   one `main=` names; the options of the class count too), `\selectlanguage{french}`,
//!   `\foreignlanguage{french}{words}`, `\begin{otherlanguage}{french}`;
//! - `polyglossia`: `\setmainlanguage[variant=british]{english}` (or `\setdefaultlanguage`),
//!   `\setotherlanguage{french}`, `\textfrench{words}`, `\textlang{french}{words}`,
//!   `\begin{french}`.
//!
//! The names are turned into tags by `crate::languages`. A name it does not know leaves the
//! text in the language around it, and is said once. A passage in the language already in
//! force (the block's, else the document's) carries no language: "as around it".

use decker_tex::{find_all, Command, Document, Environment, Node, Span};
use decker_text::CharStyle;

use super::Importer;
use crate::languages::{from_babel, from_polyglossia, same};

/// The options of `babel` that are not languages.
const OTHER_OPTIONS: [&str; 9] =
    ["activeacute", "activegrave", "strings", "base", "showlanguages", "noconfigs", "safe", "math", "bidi"];

impl Importer<'_> {
    /// Reads the language of the document: from `babel` (its options and the class's) or from
    /// `polyglossia`'s `\setmainlanguage`. A document with neither keeps no language.
    pub(super) fn document_language(&mut self, tree: &Document) {
        let babel = tree.packages.iter().find(|package| package.name == "babel");
        if let Some(babel) = babel {
            let classes = tree.class.iter().flat_map(|class| class.options.iter());
            let options: Vec<&String> = classes.chain(babel.options.iter()).collect();
            let main = options.iter().find_map(|option| option.strip_prefix("main=")).map(str::trim);
            // The last option that is a language: the class's options (`a4paper`) are not.
            let last =
                options.iter().map(|option| option.as_str()).filter(|option| from_babel(option).is_some()).next_back();
            // A name of babel's own options that is no known language is said, so that
            // nobody wonders why the document has none.
            let unknown = babel.options.iter().map(String::as_str).filter(|option| {
                !option.contains('=') && !OTHER_OPTIONS.contains(option) && from_babel(option).is_none()
            });
            let unknown = unknown.last().filter(|_| main.is_none() && last.is_none());
            if let Some(name) = main.or(last).or(unknown) {
                self.document.meta.language = self.name_to_tag(name, babel.span).unwrap_or_default();
            }
        }
        let polyglossia = tree.packages.iter().find(|package| package.name == "polyglossia");
        if polyglossia.is_some() {
            self.polyglossia_language(tree);
        }
    }

    /// The language of `\setmainlanguage[variant=…]{name}`, or of `\setdefaultlanguage`.
    fn polyglossia_language(&mut self, tree: &Document) {
        let wanted = |node: &Node| node.is_command("setmainlanguage") || node.is_command("setdefaultlanguage");
        let found = find_all(&tree.preamble, &wanted);
        let Some(command) = found.last().and_then(|node| node.as_command()) else { return };
        let name = command.mandatory_text(0).unwrap_or_default();
        let options = command.optional_text(0).unwrap_or_default();
        let variant = options.split(',').find_map(|option| option.trim().strip_prefix("variant=")).unwrap_or_default();
        let span = found.last().map(|node| node.span).unwrap_or_default();
        match from_polyglossia(name.trim(), variant) {
            Some(tag) => self.document.meta.language = tag,
            None => self.unknown_language(name.trim(), span),
        }
    }

    /// The tag of a language name `babel` or `polyglossia` knows, said once when it is not
    /// known.
    fn name_to_tag(&mut self, name: &str, span: Span) -> Option<String> {
        let tag = from_babel(name).or_else(|| from_polyglossia(name, ""));
        if tag.is_none() {
            self.unknown_language(name, span);
        }
        tag
    }

    /// Says that a language name is not known, once for each name.
    fn unknown_language(&mut self, name: &str, span: Span) {
        if self.unknown.insert(format!("language {name}")) {
            let message =
                format!("The language {name} has no tag in decker's list: its text keeps the language around it.");
            self.remark("latex.language", span, message);
        }
    }

    /// The language in force where the reading is: the block's, else the document's.
    fn language_in_force(&self) -> String {
        self.block_language.clone().unwrap_or_else(|| self.document.meta.language.clone())
    }

    /// The language a style gets for a passage in the language `name`: `Some(None)` when it is
    /// the language in force (nothing to say), `Some(Some(tag))` when it is another, and `None`
    /// when the name is not known.
    fn style_language(&mut self, name: &str, span: Span) -> Option<Option<String>> {
        let tag = self.name_to_tag(name, span)?;
        Some((!same(&tag, &self.language_in_force())).then_some(tag))
    }

    /// The style for the words of a command that names a language, and the nodes of its
    /// words: `\foreignlanguage{french}{words}`, `\textlang{french}{words}`,
    /// `\textfrench{words}`. `None` for another command.
    pub(super) fn language_command<'n>(
        &mut self,
        command: &'n Command,
        node: &Node,
        style: &CharStyle,
    ) -> Option<(CharStyle, &'n [Node])> {
        let (name, words) = match command.name.as_str() {
            "foreignlanguage" | "textlang" => (command.mandatory_text(0)?, command.mandatory(1)?),
            other => {
                let language = other.strip_prefix("text").filter(|rest| is_language_name(rest))?;
                (language.to_string(), command.mandatory(0)?)
            }
        };
        let mut style = style.clone();
        if let Some(language) = self.style_language(name.trim(), node.span) {
            style.language = language;
        }
        Some((style, words))
    }

    /// The style after `\selectlanguage{name}`, for the rest of the group.
    pub(super) fn selected(&mut self, command: &Command, node: &Node, style: &CharStyle) -> Option<CharStyle> {
        if command.name != "selectlanguage" {
            return None;
        }
        let mut style = style.clone();
        let name = command.mandatory_text(0).unwrap_or_default();
        if let Some(language) = self.style_language(name.trim(), node.span) {
            style.language = language;
        }
        Some(style)
    }

    /// The language an environment sets for its body: `otherlanguage` and the environment of
    /// each language of `polyglossia`. `None` for another environment; `Some(None)` for a
    /// language that is not known or is already in force.
    pub(super) fn environment_language(&mut self, environment: &Environment, node: &Node) -> Option<Option<String>> {
        let name = environment.name.trim_end_matches('*');
        let wanted = if name == "otherlanguage" {
            environment.mandatory(0).map(|nodes| decker_tex::text_of(nodes)).unwrap_or_default()
        } else if is_language_name(name) {
            name.to_string()
        } else {
            return None;
        };
        Some(self.style_language(wanted.trim(), node.span).flatten())
    }

    /// Reads the body of an environment that sets a language: its blocks carry it when it is
    /// another than the one in force.
    pub(super) fn in_language(&mut self, language: Option<String>, body: &[Node], inside: super::blocks::Inside) {
        let outer = self.block_language.clone();
        if let Some(tag) = &language {
            self.block_language = Some(tag.clone());
        }
        let before = self.blocks.len();
        self.blocks(body, inside);
        self.block_language = outer;
        self.mark_language(before, language.as_deref());
    }

    /// Gives the language to the blocks from `start` on that have none of their own.
    pub(super) fn mark_language(&mut self, start: usize, language: Option<&str>) {
        let Some(tag) = language else { return };
        for (attrs, _) in self.blocks.iter_mut().skip(start) {
            if attrs.language.is_none() {
                attrs.language = Some(tag.to_string());
            }
        }
    }

    /// The name `\selectlanguage` gives at the top of a flow of blocks, when `node` is that
    /// command.
    pub(super) fn selected_name(node: &Node) -> Option<String> {
        let command = node.as_command().filter(|command| command.name == "selectlanguage")?;
        command.mandatory_text(0).map(|name| name.trim().to_string())
    }

    /// Switches the language of the blocks that follow, as `\selectlanguage` does: the blocks
    /// read since `start` keep what they had, and the language in force becomes `name`'s.
    /// Gives the tag the next blocks are to be given, and where they start.
    pub(super) fn select_language(
        &mut self,
        name: &str,
        span: Span,
        start: usize,
        was: Option<&str>,
    ) -> Option<String> {
        self.mark_language(start, was);
        let tag = self.name_to_tag(name, span)?;
        let document = self.document.meta.language.clone();
        let wanted = (!same(&tag, &document)).then_some(tag);
        self.block_language = wanted.clone();
        wanted
    }
}

/// Whether a name is that of a language: the name of an environment of `polyglossia`, the
/// end of `\textfrench`.
fn is_language_name(name: &str) -> bool {
    !name.is_empty() && (from_babel(name).is_some() || from_polyglossia(name, "").is_some())
}
