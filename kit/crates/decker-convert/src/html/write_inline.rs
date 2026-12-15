//! The text inside a block, as HTML: runs with their styles, formulas, notes.

use decker_text::{Change, CharStyle, Color, InlineKind, Script, Text};

use crate::math::latex::to_latex;

/// What is gathered while a fragment is written and goes after it: the notes.
#[derive(Debug, Default)]
pub(super) struct Notes {
    /// The HTML of each note, in the order their marks were met.
    pub(super) items: Vec<String>,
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

/// A text as inline HTML. Notes are numbered in `notes`, which the caller writes after
/// the fragment.
pub(super) fn text_html(text: &Text, notes: &mut Notes) -> String {
    let mut out = String::new();
    for inline in text.inlines() {
        // A deleted passage of a tracked change is not part of the text a reader sees.
        if inline.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted) {
            continue;
        }
        match &inline.kind {
            InlineKind::Run(run) => out.push_str(&run_html(&run.text, &run.style)),
            InlineKind::Math(math) => out.push_str(&math_html(&math.source, false)),
            InlineKind::Note(note) => {
                let inner = text_html(&note.content, notes);
                notes.items.push(inner);
                out.push_str(&format!("<sup>[{}]</sup>", notes.items.len()));
            }
            InlineKind::Citation(citation) => {
                let keys: Vec<&str> = citation.items.iter().map(|item| item.key.as_str()).collect();
                out.push_str(&escape(&format!("[{}]", keys.join("; "))));
            }
            InlineKind::Reference(reference) => out.push_str(&escape(&format!("[{}]", reference.label))),
            InlineKind::Acronym(acronym) => out.push_str(&escape(&acronym.key.to_uppercase())),
            InlineKind::LineBreak => out.push_str("<br>"),
            InlineKind::IndexMark(_) => {}
        }
    }
    out
}

/// A formula: its LaTeX between dollar signs, the decker source kept in an attribute.
///
/// `displayed` is for an equation of its own (`$$…$$`).
pub(super) fn math_html(source: &str, displayed: bool) -> String {
    // A formula LaTeX cannot say is written in Typst, which a reader can still follow.
    let written = to_latex(source).unwrap_or_else(|_| source.to_string());
    let fence = if displayed { "$$" } else { "$" };
    format!("<span class=\"math\" data-typst=\"{}\">{fence}{}{fence}</span>", escape(source), escape(&written))
}

/// A run of characters with its style: each look is one element around the characters.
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
    if let Some(css) = colours(style) {
        wrap(format!("<span style=\"{css}\">"), "</span>");
    }
    format!("{open}{}{close}", escape(text))
}

/// The CSS for the colour, highlight and small capitals of a style; `None` for none.
fn colours(style: &CharStyle) -> Option<String> {
    let hex = |color: Color| color.to_hex();
    let mut css = Vec::new();
    if let Some(color) = style.color {
        css.push(format!("color:{}", hex(color)));
    }
    if let Some(color) = style.highlight {
        css.push(format!("background-color:{}", hex(color)));
    }
    if style.small_caps {
        css.push("font-variant:small-caps".to_string());
    }
    (!css.is_empty()).then(|| css.join(";"))
}
