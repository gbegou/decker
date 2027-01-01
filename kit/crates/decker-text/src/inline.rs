//! The inline elements: what a text is made of.
//!
//! A formula or a citation is an element with fields of its own, never characters with a special
//! meaning inside a string. Nobody has to scan the text again to find the formulas, and no
//! character typed by a person can be mistaken for one.

use crate::style::CharStyle;
use crate::text::Text;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One element of a text, with the tracked change it may carry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Inline {
    /// What the element is.
    pub kind: InlineKind,
    /// The tracked change the element is part of: it was inserted or deleted by someone,
    /// and that is still to accept or reject. `None` for ordinary content.
    pub revision: Option<Revision>,
    /// The comments whose passage this element is part of, by their ids, in increasing
    /// order. The comments themselves (who said what) belong to the document; the text only
    /// carries where they apply, so that a passage follows its words through every edit.
    pub comments: Vec<u64>,
    /// The attributes decker does not know on an element that is not a run: those of a run are in its style (see
    /// [`CharStyle::unread`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unread: Option<String>,
}

/// What an inline element is.
///
/// A [`Run`] is a stretch of characters; every other kind is an **atom**: one indivisible
/// thing that the caret steps over, and that counts as one place in the text (see
/// [`Text::len`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(tag = "type", content = "value")]
pub enum InlineKind {
    /// Characters with one style.
    Run(Run),
    /// A formula in the line.
    Math(Math),
    /// A note: its mark stands here, its content is printed at the foot of the page or at
    /// the end, as the layout says.
    Note(Note),
    /// A citation of entries of the bibliography.
    Citation(Citation),
    /// A cross-reference to something that has a label: "Figure 3", "(12)".
    Reference(Reference),
    /// A mark that sends this place to the index. It prints nothing here.
    IndexMark(IndexMark),
    /// An acronym of the notations, printed in its long or short form.
    Acronym(Acronym),
    /// The line ends here and the paragraph continues on the next one.
    LineBreak,
}

/// Characters that share one style.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Run {
    /// The characters.
    pub text: String,
    /// Their style.
    pub style: CharStyle,
}

/// A formula inside a line of text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Math {
    /// The formula in Typst's math syntax, without the dollars around it: `a^2 + b^2`.
    pub source: String,
}

/// A footnote or endnote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Note {
    /// What the note says: a text of its own, edited like any other.
    pub content: Text,
}

/// A citation: one or several entries, cited together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Citation {
    /// The entries, in the order written.
    pub items: Vec<CitationItem>,
    /// How the citation reads in the sentence.
    pub form: CitationForm,
}

/// One entry of a citation.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct CitationItem {
    /// The key of the work in the bibliography: `knuth1984`.
    pub key: String,
    /// Words printed before the work, such as "see"; empty for none.
    pub prefix: String,
    /// Words printed after it, usually where to look: "p. 12", "chap. 3"; empty for none.
    pub locator: String,
}

/// How a citation reads in its sentence. The examples are in an author-year style; a
/// numeric style prints numbers, and the form still decides what goes around them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum CitationForm {
    /// Aside from the sentence: "(Knuth 1984)".
    #[default]
    Parenthetical,
    /// Part of the sentence: "Knuth (1984) showed".
    Narrative,
    /// Without the author, who is named in the sentence: "(1984)".
    YearOnly,
}

/// A cross-reference to labeled blocks: figures, tables, equations, sections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Reference {
    /// The label of the target: `fig:tank`.
    pub label: String,
    /// The labels of the others, when it says several at once: "Figures 1 and 2".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub more: Vec<String>,
    /// What is printed of the target.
    pub form: ReferenceForm,
}

impl Reference {
    /// A reference to one thing.
    pub fn to(label: impl Into<String>, form: ReferenceForm) -> Reference {
        Reference { label: label.into(), more: Vec::new(), form }
    }

    /// The labels of all it leads to, in order.
    pub fn labels(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.label).chain(&self.more)
    }

    /// The same, to change them.
    pub fn labels_mut(&mut self) -> impl Iterator<Item = &mut String> {
        std::iter::once(&mut self.label).chain(&mut self.more)
    }
}

/// What a cross-reference prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum ReferenceForm {
    /// What the layout says for the target's kind.
    #[default]
    Auto,
    /// The word of the target's kind and its number: "Figure 3".
    Full,
    /// The word cut short: "Fig. 3".
    Short,
    /// The number alone: "3".
    Number,
    /// The number between parentheses, "(3)": how a sentence names an equation.
    Parens,
    /// The title of a section. Anything else has the word and the number.
    Title,
    /// The page the target is on: "12".
    Page,
    /// What the layout says, and the page: "Figure 3 on page 12".
    WithPage,
}

impl ReferenceForm {
    /// All of them, in the order a person chooses from, with the class of the span that writes each: nothing for
    /// those that `@label` and `-@label` write.
    pub const ALL: [(ReferenceForm, &'static str); 8] = [
        (ReferenceForm::Auto, ""),
        (ReferenceForm::Full, "word"),
        (ReferenceForm::Short, "short"),
        (ReferenceForm::Number, ""),
        (ReferenceForm::Parens, "parens"),
        (ReferenceForm::Title, "title"),
        (ReferenceForm::Page, "page"),
        (ReferenceForm::WithPage, "with-page"),
    ];

    /// The class of the span that writes it; empty for none.
    pub(crate) fn class(self) -> &'static str {
        ReferenceForm::ALL.iter().find(|(form, _)| *form == self).map_or("", |(_, class)| class)
    }
}

/// An index mark: the page of this place is listed in the index under the entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct IndexMark {
    /// The entry, from the main heading to its sub-entries: `["tide", "spring"]` lists the
    /// page under "tide", sub-entry "spring".
    pub entry: Vec<String>,
}

/// A use of an acronym defined in the notations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Acronym {
    /// The key of the acronym: `dns`.
    pub key: String,
    /// Which form is printed.
    pub form: AcronymForm,
}

/// Which form of an acronym is printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum AcronymForm {
    /// The long form with the short one in brackets at its first use in the document, the
    /// short form after that.
    #[default]
    Auto,
    /// The short form: "DNS".
    Short,
    /// The long form: "direct numerical simulation".
    Long,
    /// The plural of what `Auto` would print: "DNSs".
    Plural,
}

/// A tracked change: who inserted or deleted an element, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub struct Revision {
    /// Whether the element was inserted or deleted.
    pub change: Change,
    /// The name of who made the change.
    pub author: String,
    /// When, as an ISO 8601 date and time in UTC (`2026-12-07T14:30:00Z`); empty when not
    /// known, as for changes imported from formats that do not say. Written this way, two
    /// dates compare as texts in the order of time.
    pub date: String,
}

/// The two kinds of tracked change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, schemars::JsonSchema)]
pub enum Change {
    /// The element was added. Accepting keeps it, rejecting removes it.
    Inserted,
    /// The element was removed, and is still shown, struck. Accepting removes it,
    /// rejecting keeps it.
    Deleted,
}

impl Inline {
    /// An element without a tracked change.
    pub fn new(kind: InlineKind) -> Inline {
        Inline { kind, revision: None, comments: Vec::new(), unread: None }
    }

    /// A run of characters with a style.
    pub fn run(text: &str, style: CharStyle) -> Inline {
        Inline::new(InlineKind::Run(Run { text: text.to_string(), style }))
    }

    /// A formula, given in Typst's math syntax.
    pub fn math(source: &str) -> Inline {
        Inline::new(InlineKind::Math(Math { source: source.to_string() }))
    }

    /// A note with its content.
    pub fn note(content: Text) -> Inline {
        Inline::new(InlineKind::Note(Note { content }))
    }

    /// How many places the element takes in its text: the number of characters of a run,
    /// one for an atom.
    pub fn len(&self) -> usize {
        match &self.kind {
            // `chars()` goes through the characters of a text; a character can take several
            // bytes, so the count is not the length in bytes that `text.len()` would give.
            InlineKind::Run(run) => run.text.chars().count(),
            _ => 1,
        }
    }

    /// Whether the element takes no place: a run without characters.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The run, when the element is one.
    pub fn as_run(&self) -> Option<&Run> {
        match &self.kind {
            InlineKind::Run(run) => Some(run),
            _ => None,
        }
    }
}
