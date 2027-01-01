//! The text inside a block, as HTML: runs with their styles, formulas, notes.

use std::borrow::Cow;
use std::collections::BTreeSet;

use decker_science::notations::NotationSet;
use decker_science::values::{For, Values};
use decker_text::language::has_decimal_comma;
use decker_text::{Acronym, AcronymForm, Change, CharStyle, Color, InlineKind, Script, Text};

use crate::math::latex::{convert, of_language, to_latex};

/// What a fragment is written with, and what it gathers as it goes.
#[derive(Debug, Default)]
pub(super) struct Fragment<'a> {
    /// The HTML of each note, in the order their marks were met: written after the fragment.
    pub(super) items: Vec<String>,
    /// The notations of the document, if it has some: formulas print their symbols and
    /// acronyms their forms, in the language of their place.
    pub(super) notations: Option<&'a NotationSet>,
    /// Its named values: formulas print their numbers.
    pub(super) values: Option<&'a Values>,
    /// The language of the document.
    pub(super) language: String,
    /// The language of the block being written, when it has one of its own.
    pub(super) block: Option<String>,
    /// The acronyms already spelled out in this fragment.
    pub(super) expanded: BTreeSet<String>,
}

/// Escapes the characters that mean something in HTML, so that text shows as written.
pub(super) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}

/// A text as inline HTML. Notes are numbered in `fragment`, which the caller writes after
/// the fragment.
pub(super) fn text_html(text: &Text, fragment: &mut Fragment<'_>) -> String {
    let mut out = String::new();
    for (inline, language) in text.inlines().iter().zip(text.languages()) {
        // A deleted passage of a tracked change is not part of the text a reader sees.
        if inline.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted) {
            continue;
        }
        match &inline.kind {
            InlineKind::Run(run) => out.push_str(&run_html(&run.text, &run.style)),
            InlineKind::Math(math) => out.push_str(&fragment.math(&math.source, false, language)),
            InlineKind::Note(note) => {
                let inner = text_html(&note.content, fragment);
                fragment.items.push(inner);
                out.push_str(&format!("<sup>[{}]</sup>", fragment.items.len()));
            }
            InlineKind::Citation(citation) => {
                let keys: Vec<&str> = citation.items.iter().map(|item| item.key.as_str()).collect();
                out.push_str(&escape(&format!("[{}]", keys.join("; "))));
            }
            InlineKind::Reference(reference) => {
                let labels: Vec<&str> = reference.labels().map(String::as_str).collect();
                out.push_str(&escape(&format!("[{}]", labels.join("; "))));
            }
            InlineKind::Acronym(acronym) => out.push_str(&escape(&fragment.acronym(acronym, language))),
            InlineKind::LineBreak => out.push_str("<br>"),
            InlineKind::IndexMark(_) => {}
        }
    }
    out
}

impl Fragment<'_> {
    /// The language of the set a place takes: `own` (the passage's), else the block's,
    /// else the document's. `None` without notations.
    fn language_at(&self, own: Option<&str>) -> Option<&str> {
        let set = self.notations?;
        Some(set.language_at(own.or(self.block.as_deref()), &self.language))
    }

    /// A formula: its LaTeX between dollar signs, the decker source kept in an attribute.
    /// The notations are written out with the symbols of the language of the place, since
    /// the program the HTML goes to knows no command of decker's.
    ///
    /// `displayed` is for an equation of its own (`$$…$$`); `own` is the language of the
    /// formula's passage.
    pub(super) fn math(&self, source: &str, displayed: bool, own: Option<&str>) -> String {
        // A formula LaTeX cannot say is written in Typst, which a reader can still follow.
        let here = own.or(self.block.as_deref()).unwrap_or(&self.language);
        let form = For::Files { comma: has_decimal_comma(here) };
        let valued = self.values.map_or(Cow::Borrowed(source), |values| values.in_formula(source, form));
        let asked = of_language(&valued, here);
        let written = match (self.notations, self.language_at(own)) {
            (Some(set), Some(here)) => {
                let arguments = |name: &str| crate::notation_latex::arguments_in(Some(set), name);
                convert(&asked, &arguments)
                    .map(|converted| crate::notation_latex::written_out(set, &converted.latex, here))
                    .unwrap_or_else(|_| source.to_string())
            }
            _ => to_latex(&asked).unwrap_or_else(|_| source.to_string()),
        };
        let fence = if displayed { "$$" } else { "$" };
        format!("<span class=\"math\" data-typst=\"{}\">{fence}{}{fence}</span>", escape(source), escape(&written))
    }

    /// An acronym as words, in the language of its place: the long form with the short one
    /// at its first use in the fragment, the short one after. Its key in capitals when the
    /// notations do not have it.
    fn acronym(&mut self, acronym: &Acronym, own: Option<&str>) -> String {
        let here = self.language_at(own).map(String::from);
        let found = self.notations.zip(here).and_then(|(set, here)| {
            let entry = set.acronyms.iter().find(|known| known.name == acronym.key)?;
            let form = |text| set.text_in(text, &here).map(|found| found.typst.clone()).unwrap_or_default();
            Some((form(&entry.short), form(&entry.long), entry.abbreviation))
        });
        let Some((short, long, abbreviation)) = found else { return acronym.key.to_uppercase() };
        let first = !abbreviation && !long.is_empty() && self.expanded.insert(acronym.key.clone());
        match acronym.form {
            AcronymForm::Short => short,
            AcronymForm::Long => long,
            AcronymForm::Auto if first => format!("{long} ({short})"),
            AcronymForm::Auto => short,
            AcronymForm::Plural if first => format!("{long}s ({short}s)"),
            AcronymForm::Plural => format!("{short}s"),
        }
    }
}

/// A run of characters with its style: each style is one element around the characters.
fn run_html(text: &str, style: &CharStyle) -> String {
    let mut open = String::new();
    let mut close = String::new();
    let mut wrap = |opening: String, closing: &str| {
        open.push_str(&opening);
        close.insert_str(0, closing);
    };
    if let Some(address) = &style.link {
        wrap(format!("<a href=\"{}\">", escape(address)), "</a>");
    }
    for (on, tag) in [(style.bold, "strong"), (style.italic, "em"), (style.underline, "u"), (style.strike, "s")] {
        if on {
            wrap(format!("<{tag}>"), &format!("</{tag}>"));
        }
    }
    if style.code {
        wrap("<code>".to_string(), "</code>");
    }
    match style.script {
        Script::Superscript => wrap("<sup>".to_string(), "</sup>"),
        Script::Subscript => wrap("<sub>".to_string(), "</sub>"),
        Script::Normal => {}
    }
    if let Some(css) = colors(style) {
        wrap(format!("<span style=\"{css}\">"), "</span>");
    }
    format!("{open}{}{close}", escape(text))
}

/// The CSS for the color, highlight and small capitals of a style; `None` for none.
fn colors(style: &CharStyle) -> Option<String> {
    let hex = |color: Color| color.to_hex();
    let mut css = Vec::new();
    if let Some(color) = style.color.and_then(decker_text::Paint::fixed) {
        css.push(format!("color:{}", hex(color)));
    }
    if let Some(color) = style.highlight.and_then(decker_text::Paint::fixed) {
        css.push(format!("background-color:{}", hex(color)));
    }
    if style.small_caps {
        css.push("font-variant:small-caps".to_string());
    }
    (!css.is_empty()).then(|| css.join(";"))
}
