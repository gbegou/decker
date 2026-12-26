//! Variables in the texts of themes and layouts: `{{slide}} / {{slides}}` in a footer,
//! `{{section}}` before a title.
//!
//! An element of a theme or a layout is drawn on many slides; what it says can depend on
//! the slide. Its texts (and the prefix of a placeholder) are written with these names
//! between double braces, filled in for each slide as it is typeset:
//!
//! | Name | Is |
//! |---|---|
//! | `slide` | the number of the slide, from 1, among the slides of the output; empty on a draft |
//! | `slides` | how many slides the output has |
//! | `section`, `subsection` | the section and the subsection the slide is in |
//! | `title` | the title of the slide ([`decker_slides::Slide::title`]) |
//! | `presentation` | the title of the presentation |
//! | `date` | the date of the presentation's title block |
//! | `credits` | the credits of the pictures of the slide printed at its foot |
//!
//! Several can be joined, with quoted texts between them: `{{section, " | ",
//! subsection}}` gives "Intro | Motivation", or "Intro" alone outside a subsection. A
//! text between two variables shows only when both have a value, a text before the first
//! or after the last only when that one has, so a missing value leaves no dangling
//! separator. Inside quotes, `\"` is a quote and commas are kept.
//!
//! The texts of a slide itself are written as they are, but for the one in its layout's place for
//! the number (`placeholder = "number"`), where presentations of PowerPoint have it.
//!
//! A name decker does not know is left as it is written, braces included, so that a
//! mistake shows on the slide. The date is the one the presentation gives, never the
//! day it is typeset on: a PDF made twice is the same.
//!
//! The numbers count the slides of the output being made ([`Options::output`]): talk
//! numbers in the talk, handout numbers in the handout, so a slide may have two. The
//! editor's pages (no output) show a slide's talk number when it is in the talk, else
//! its handout number, with the count of that output; a draft has no number, and the
//! count of the talk.
//!
//! [`Options::output`]: super::Options::output

use decker_slides::{editor_output, slide_count, slide_number, Output, Presentation};
use decker_text::{Inline, InlineKind, Text};

use super::credits::slide_credits;

/// The values of the variables for one slide.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Variables {
    /// The number of the slide, from 1, in its output; 0 for none (a draft).
    pub slide: usize,
    /// How many slides the output has.
    pub slides: usize,
    /// The section the slide is in; empty for none.
    pub section: String,
    /// The subsection the slide is in; empty for none.
    pub subsection: String,
    /// The title of the slide.
    pub title: String,
    /// The title of the presentation, without its styles.
    pub presentation: String,
    /// The date of the presentation.
    pub date: String,
    /// The credits of its pictures that are printed at its foot, on one line.
    pub credits: String,
    /// Whether the number of the slide is left as `{{slide}}`: for a program that counts by itself.
    pub keeps_slide: bool,
}

impl Variables {
    /// The values for the slide of a rank (from 0) of a presentation, in an output; with
    /// `None`, as the editor shows it (see the top of this module).
    pub fn of(presentation: &Presentation, index: usize, output: Option<Output>) -> Variables {
        let (section, subsection) = presentation.section_of(index);
        let slides = presentation.slides();
        let visibility = slides.get(index).map(|slide| slide.attrs.visibility).unwrap_or_default();
        let numbered = output.or_else(|| editor_output(visibility));
        Variables {
            slide: numbered.and_then(|output| slide_number(slides, index, output)).unwrap_or(0),
            slides: slide_count(slides, numbered.unwrap_or(Output::Talk)),
            section: section.unwrap_or_default().to_string(),
            subsection: subsection.unwrap_or_default().to_string(),
            title: presentation.slides().get(index).map(decker_slides::Slide::title).unwrap_or_default(),
            presentation: presentation.meta.title.to_plain(),
            date: presentation.meta.date.clone(),
            credits: slides.get(index).map(|slide| slide_credits(presentation, slide)).unwrap_or_default(),
            keeps_slide: false,
        }
    }

    /// The value of what is between the braces: one variable, or several joined (see the
    /// top of this module); `None` when a name is not known.
    fn value(&self, inside: &str) -> Option<String> {
        let items = items(inside)?;
        if let [Item::Name(name)] = &items[..] {
            return self.named(name);
        }
        // Each name with its value; texts kept as they are.
        let mut values = Vec::new();
        for item in items {
            values.push(match item {
                Item::Name(name) => Item::Name(self.named(&name)?),
                text => text,
            });
        }
        Some(joined(&values))
    }

    /// The value of a variable; `None` for a name decker does not know.
    fn named(&self, name: &str) -> Option<String> {
        match name.trim() {
            // `number` is in presentations that an earlier decker read from PowerPoint.
            "slide" | "number" if self.keeps_slide => Some(String::from("{{slide}}")),
            // 0 is no number: the slide is a draft, or not in the output.
            "slide" | "number" if self.slide == 0 => Some(String::new()),
            "slide" | "number" => Some(self.slide.to_string()),
            "slides" => Some(self.slides.to_string()),
            "section" => Some(self.section.clone()),
            "subsection" => Some(self.subsection.clone()),
            "title" => Some(self.title.clone()),
            "presentation" => Some(self.presentation.clone()),
            "date" => Some(self.date.clone()),
            "credits" => Some(self.credits.clone()),
            _ => None,
        }
    }

    /// A string with each `{{name}}` it holds replaced by its value.
    ///
    /// ```
    /// use decker_typeset::slides::Variables;
    ///
    /// let variables = Variables { slide: 3, slides: 12, ..Variables::default() };
    /// assert_eq!(variables.fill("{{slide}} / {{slides}}"), "3 / 12");
    /// assert_eq!(variables.fill("{{number}}"), "3");
    /// assert_eq!(variables.fill("{{nothing}} {{slide"), "{{nothing}} {{slide");
    /// ```
    pub fn fill(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        // Each turn copies what comes before the next `{{`, then the value of what is
        // between the braces (or the braces themselves, for a name not known).
        while let Some(start) = rest.find("{{") {
            out.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            let Some(end) = after.find("}}") else {
                // An opening without its end: the rest is copied as it is.
                out.push_str(&rest[start..]);
                return out;
            };
            match self.value(&after[..end]) {
                Some(value) => out.push_str(&value),
                None => out.push_str(&rest[start..start + 2 + end + 2]),
            }
            rest = &after[end + 2..];
        }
        out.push_str(rest);
        out
    }

    /// A text with the variables of its characters filled in. Only characters of one
    /// style can hold a variable: `{{sl*ide*}}` is not one.
    pub fn text(&self, text: &Text) -> Text {
        let inlines = text.inlines().iter().map(|inline| match &inline.kind {
            InlineKind::Run(run) if run.text.contains("{{") => {
                let mut filled = run.clone();
                filled.text = self.fill(&run.text);
                Inline { kind: InlineKind::Run(filled), ..inline.clone() }
            }
            _ => inline.clone(),
        });
        Text::from_inlines(inlines.collect())
    }
}

/// One part of what is between the braces: a variable's name (or, once looked up, its
/// value), or a quoted text.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    /// A variable.
    Name(String),
    /// A text written between quotes.
    Quoted(String),
}

/// The parts of what is between the braces, split at the commas outside quotes; `None`
/// when a quote is not closed.
fn items(inside: &str) -> Option<Vec<Item>> {
    let mut items = Vec::new();
    let mut chars = inside.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        if chars.next_if_eq(&'"').is_some() {
            let mut text = String::new();
            loop {
                match chars.next()? {
                    '\\' if chars.peek() == Some(&'"') => text.push(chars.next()?),
                    '"' => break,
                    c => text.push(c),
                }
            }
            items.push(Item::Quoted(text));
            while chars.next_if(|c| c.is_whitespace()).is_some() {}
        } else {
            let name: String = std::iter::from_fn(|| chars.next_if(|c| *c != ',')).collect();
            items.push(Item::Name(name.trim().to_string()));
        }
        if chars.next().is_none() {
            return Some(items);
        }
    }
}

/// Joins values and texts: a text between two values shows only when both are not empty,
/// a text before the first value or after the last only when that value is not empty.
fn joined(items: &[Item]) -> String {
    let mut out = String::new();
    for (index, item) in items.iter().enumerate() {
        match item {
            Item::Name(value) => out.push_str(value),
            Item::Quoted(text) => {
                // The nearest values on either side; a side without a value does not count.
                let before = items[..index].iter().rev().find_map(value_of);
                let after = items[index + 1..].iter().find_map(value_of);
                let shown = before.is_none_or(|value| !value.is_empty()) && after.is_none_or(|value| !value.is_empty());
                if shown {
                    out.push_str(text);
                }
            }
        }
    }
    out
}

/// The value of an item that is a variable.
fn value_of(item: &Item) -> Option<&str> {
    match item {
        Item::Name(value) => Some(value),
        Item::Quoted(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joined_variables_leave_no_dangling_separator() {
        let mut variables = Variables { slide: 3, slides: 12, section: "Intro".into(), ..Variables::default() };
        assert_eq!(variables.fill("{{section, \" | \", subsection}}"), "Intro");
        variables.subsection = "Motivation".into();
        assert_eq!(variables.fill("{{section, \" | \", subsection}}"), "Intro | Motivation");
        assert_eq!(variables.fill("{{slide, \" / \", slides}}"), "3 / 12");
        variables.section.clear();
        assert_eq!(variables.fill("{{\"Part \", section}}"), "");
        assert_eq!(variables.fill("{{\"a \\\"b\\\", c\", slide}}"), "a \"b\", c3");
        assert_eq!(variables.fill("{{slide, nothing}}"), "{{slide, nothing}}");
    }
}
