//! `word/styles.xml`: the named styles, and what a paragraph is from its style.
//!
//! A paragraph names its style by an id (`<w:pStyle w:val="Heading1"/>`); the style has a
//! name (`heading 1`), may be based on another, and may number its paragraphs or give
//! them an outline level. What a paragraph is ([`Role`]) is read from the names of its
//! style and of the styles it is based on, nearest first: Word's own (`heading 1`,
//! `Title`, `caption`, `Quote`), those decker's Word export adds (`Author`, `Abstract`,
//! `Equation`, `Figure`, `Theorem`, `Source Code`…), and those of pandoc (`Image
//! Caption`, `Block Text`). A style the document defines itself is a [`Role::Own`].

use std::collections::HashMap;

use roxmltree::Node;

use super::package::{attr, child, is, value};
use crate::languages::{from_office, NO_PROOFING};

/// A style, as far as the import needs it.
#[derive(Debug, Clone, Default)]
pub(super) struct Style {
    /// Its name as written (`heading 1`, `Key point`).
    pub name: String,
    /// The style it is based on, by its id.
    pub based_on: Option<String>,
    /// Its outline level: 0 for a heading of level 1.
    pub outline: Option<u8>,
    /// The numbering it gives its paragraphs: the id of the instance and the level.
    pub numbering: Option<(String, u8)>,
    /// A style the document defines itself, not one of Word's.
    pub custom: bool,
    /// A style of characters, not of paragraphs.
    pub character: bool,
}

/// The styles of a document, and the language its text is in.
#[derive(Debug, Clone, Default)]
pub(super) struct Styles {
    /// The styles, by their ids.
    by_id: HashMap<String, Style>,
    /// The language of the text (`en`, `en-GB`), from the defaults of the runs; empty when
    /// not said. The region is kept when it is not the usual one of the language.
    pub language: String,
    /// The font of the text, from the defaults of the runs or the default style.
    pub font: TextFont,
}

/// What a file says of the font of its text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) enum TextFont {
    /// Nothing.
    #[default]
    Unsaid,
    /// The one its theme has for the text.
    OfTheTheme,
    /// This one.
    Named(String),
}

/// What a paragraph is, by its style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Role {
    /// The title of the document.
    Title,
    /// What follows the title.
    Subtitle,
    /// The names of the authors.
    Author,
    /// An institution, or the address to write to.
    Affiliation,
    /// The date.
    Date,
    /// The abstract, or the keywords.
    Abstract,
    /// The title over an abstract (pandoc's), which says nothing more.
    AbstractTitle,
    /// A heading of a level, from 1.
    Heading(u8),
    /// A caption of a figure, a table or a listing.
    Caption,
    /// The credit printed under a picture (decker's style).
    Credit,
    /// A line of the list of the credits (decker's style).
    CreditEntry,
    /// A quotation.
    Quote,
    /// A line of code.
    Code,
    /// A displayed formula (decker's style).
    Equation,
    /// The paragraph that holds a picture (decker's style).
    Figure,
    /// An item of a list, or a paragraph under one.
    ListParagraph,
    /// A theorem, a definition or a proof (decker's styles): the id of the style.
    Theorem(&'static str),
    /// The title over a table of contents.
    ContentsTitle,
    /// An entry of a table of contents, or of a list of figures.
    ContentsEntry,
    /// An entry of a printed bibliography.
    Bibliography,
    /// A paragraph in a style of the document's own, by its name.
    Own(String),
    /// The term of a definition list (pandoc's).
    Term,
    /// An ordinary paragraph.
    Normal,
}

impl Styles {
    /// The styles of `word/styles.xml`.
    pub(super) fn read(text: &str) -> Styles {
        let mut styles = Styles::default();
        let Ok(tree) = roxmltree::Document::parse(text) else { return styles };
        let root = tree.root_element();
        if let Some(defaults) = root.descendants().find(|node| is(*node, "rPrDefault")) {
            styles.language_of(defaults);
            styles.font_of(defaults);
        }
        for node in root.children().filter(|node| is(*node, "style")) {
            let Some(id) = attr(node, "styleId") else { continue };
            let properties = child(node, "pPr");
            let style = Style {
                name: value(Some(node), "name").unwrap_or(id).to_string(),
                based_on: value(Some(node), "basedOn").map(str::to_string),
                outline: value(properties, "outlineLvl").and_then(|level| level.parse().ok()),
                numbering: properties.and_then(|properties| child(properties, "numPr")).and_then(numbering),
                custom: attr(node, "customStyle").is_some_and(|custom| custom == "1" || custom == "true"),
                character: attr(node, "type") == Some("character"),
            };
            if attr(node, "type") == Some("paragraph") && attr(node, "default") == Some("1") {
                if let Some(run) = child(node, "rPr") {
                    styles.language_of(run);
                    styles.font_of(run);
                }
            }
            styles.by_id.insert(id.to_string(), style);
        }
        styles
    }

    /// Reads the language from run properties (`<w:lang w:val="fr-FR"/>`): the tag, without
    /// the region when it is the usual one (`fr`, `en-GB`). Only `w:val` counts: the languages
    /// of East Asian and right-to-left text (`w:eastAsia`, `w:bidi`) are left alone. A document
    /// whose defaults switch proofing off is in "no proofing".
    fn language_of(&mut self, node: Node<'_, '_>) {
        let found = node.descendants().find(|node| is(*node, "lang")).and_then(|node| attr(node, "val"));
        if let Some(language) = found.and_then(from_office) {
            self.language = language;
        }
        if node.descendants().any(|node| is(node, "noProof")) && self.language.is_empty() {
            self.language = NO_PROOFING.to_string();
        }
    }

    /// Reads the font of Latin letters from run properties. That of the theme wins, as in Word.
    fn font_of(&mut self, node: Node<'_, '_>) {
        let Some(fonts) = node.descendants().find(|node| is(*node, "rFonts")) else { return };
        if attr(fonts, "asciiTheme").is_some_and(|name| name.starts_with("minor")) {
            self.font = TextFont::OfTheTheme;
        } else if let Some(font) = attr(fonts, "ascii") {
            self.font = TextFont::Named(font.to_string());
        }
    }

    /// A style by its id.
    pub(super) fn get(&self, id: &str) -> Option<&Style> {
        self.by_id.get(id)
    }

    /// A style and those it is based on, nearest first.
    pub(super) fn chain(&self, id: Option<&str>) -> Vec<&Style> {
        let mut found = Vec::new();
        let mut next = id.map(str::to_string);
        while let Some(id) = next {
            // A style based on itself, directly or not, would never end.
            let Some(style) = self.by_id.get(&id).filter(|_| found.len() < 12) else { break };
            found.push(style);
            next = style.based_on.clone();
        }
        found
    }

    /// What a paragraph in the style `id` is. `outline` is the outline level the
    /// paragraph sets itself, which wins over its style's.
    pub(super) fn role(&self, id: Option<&str>, outline: Option<u8>) -> Role {
        let chain = self.chain(id);
        let level = outline
            .or_else(|| chain.iter().find_map(|style| style.outline))
            .or_else(|| chain.iter().find_map(|style| heading_level(&style.name.to_lowercase())));
        if let Some(level) = level.filter(|level| *level < 9) {
            return Role::Heading(level + 1);
        }
        // Only by its own name: a style of the person's own may well be based on the body text.
        let name = chain.first().map(|style| style.name.to_lowercase()).unwrap_or_default();
        if ["first paragraph", "compact", "body text", "definition term"].contains(&name.as_str()) {
            return if name == "definition term" { Role::Term } else { Role::Normal };
        }
        for style in &chain {
            if let Some(role) = named_role(&style.name.to_lowercase()) {
                return role;
            }
        }
        match chain.first() {
            Some(style) if style.custom && !style.character => Role::Own(style.name.clone()),
            _ => Role::Normal,
        }
    }

    /// The numbering a paragraph of this style has by its style.
    pub(super) fn numbering(&self, id: Option<&str>) -> Option<(String, u8)> {
        self.chain(id).iter().find_map(|style| style.numbering.clone())
    }
}

/// The level of Word's `heading N` styles, from 0.
fn heading_level(name: &str) -> Option<u8> {
    name.strip_prefix("heading ")?.trim().parse::<u8>().ok()?.checked_sub(1)
}

/// What a paragraph of a style of this name (in lower case) is, when the name says.
fn named_role(name: &str) -> Option<Role> {
    Some(match name {
        "title" => Role::Title,
        "subtitle" => Role::Subtitle,
        "author" => Role::Author,
        "affiliation" => Role::Affiliation,
        "date" => Role::Date,
        "abstract" => Role::Abstract,
        "abstract title" | "abstracttitle" => Role::AbstractTitle,
        "quote" | "intense quote" | "block text" => Role::Quote,
        "source code" | "html preformatted" | "plain text" => Role::Code,
        "equation" => Role::Equation,
        "figure" => Role::Figure,
        "picture credit" => Role::Credit,
        "picture credits" => Role::CreditEntry,
        "list paragraph" => Role::ListParagraph,
        "theorem" => Role::Theorem("Theorem"),
        "definition" => Role::Theorem("Definition"),
        "proof" => Role::Theorem("Proof"),
        "toc heading" => Role::ContentsTitle,
        "table of figures" => Role::ContentsEntry,
        "bibliography" => Role::Bibliography,
        // Word's `caption`, pandoc's `Image Caption` and `Table Caption`.
        caption if caption.ends_with("caption") => Role::Caption,
        entry if entry.strip_prefix("toc ").is_some_and(|level| level.parse::<u8>().is_ok()) => Role::ContentsEntry,
        _ => return None,
    })
}

/// The numbering of a paragraph or a style (`<w:numPr>`): the id of the instance and the
/// level.
pub(super) fn numbering(node: Node<'_, '_>) -> Option<(String, u8)> {
    let id = value(Some(node), "numId")?.to_string();
    let level = value(Some(node), "ilvl").and_then(|level| level.parse().ok()).unwrap_or(0);
    Some((id, level))
}
