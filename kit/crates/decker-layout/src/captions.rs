//! How captions, numbered titles and references to them are printed, kind by kind.
//!
//! Every kind of thing that has a number has a *key*: `figure`, `equation`, `lemma`. The layout gives a set of options
//! for the whole document and, under the key of a kind, what differs for it:
//!
//! ```toml
//! [layout.captions]
//! separator = "period"
//!
//! [layout.captions.kinds.table]
//! position = "above"
//! ```
//!
//! An option left to `auto` goes to the next that has something to say: the kind, the document, what the kind has by
//! itself (tables have their caption above), the language of the document. "Auto" is a value and not an absence, so
//! that a person can take back what a base layout sets. See `docs/dev/architecture/captions-and-references.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::resolve::ResolvedLayout;
use crate::words::Words;

/// Declares the kinds with their keys, so that none is in the list without the other.
macro_rules! kinds {
    ($($(#[$about:meta])* $kind:ident => $key:literal,)*) => {
        /// What a number counts.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Counted { $($(#[$about])* $kind,)* }

        impl Counted {
            /// All of them, in the order a person chooses from.
            pub const ALL: &'static [Counted] = &[$(Counted::$kind),*];

            /// The name of its options in a layout. A theorem has those of its own kind, `lemma`: see [`Kind::key`].
            pub fn key(self) -> &'static str {
                match self { $(Counted::$kind => $key,)* }
            }
        }
    };
}

kinds! {
    /// A figure.
    Figure => "figure",
    /// A panel of a figure ("Figure 2b").
    Panel => "panel",
    /// A table.
    Table => "table",
    /// A listing of code.
    Code => "listing",
    /// A displayed equation.
    Equation => "equation",
    /// A section, of any level.
    Section => "section",
    /// A heading of level 1 when the layout has chapters.
    Chapter => "chapter",
    /// A section of the appendices.
    Appendix => "appendix",
    /// A theorem, a lemma, a definition…, and the kinds an author makes up.
    Theorem => "theorem",
}

/// A kind whose captions or references have options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kind {
    /// What it is.
    pub counted: Counted,
    /// The name of its options: `figure`, `lemma`.
    pub key: String,
}

/// Which options of a caption a kind has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS, schemars::JsonSchema)]
#[allow(clippy::struct_excessive_bools)]
pub struct CaptionHas {
    /// It prints its name and its number. The title of a section has the options of headings.
    pub label: bool,
    /// Words follow the number.
    pub text: bool,
    /// They are above or below it.
    pub position: bool,
    /// They are lines of their own, with a size and an alignment.
    pub lines: bool,
    /// A reference can lead to it.
    pub reference: bool,
}

impl Kind {
    /// The kind of this key. One that is no other's is a kind of theorem that the author made up.
    pub fn of(key: &str) -> Kind {
        let counted = Counted::ALL.iter().copied().find(|counted| counted.key() == key).unwrap_or(Counted::Theorem);
        Kind { counted, key: key.to_string() }
    }

    /// Every kind decker knows, in the order a person chooses from: those of [`Counted`], and every kind of theorem
    /// that has a word.
    pub fn all() -> Vec<Kind> {
        let theorems = crate::words("en").theorems.keys().map(String::as_str).filter(|key| *key != "theorem");
        Counted::ALL.iter().map(|counted| counted.key()).chain(theorems).map(Kind::of).collect()
    }

    /// The options of a caption it has.
    pub fn has(&self) -> CaptionHas {
        let all = CaptionHas { label: true, text: true, position: true, lines: true, reference: true };
        match self.counted {
            Counted::Figure | Counted::Table | Counted::Code => all,
            Counted::Panel => CaptionHas { position: false, ..all },
            Counted::Equation => CaptionHas { text: false, position: false, lines: false, ..all },
            Counted::Section | Counted::Chapter | Counted::Appendix => {
                CaptionHas { label: false, text: false, position: false, lines: false, reference: true }
            }
            // These have no number to refer to.
            Counted::Theorem => CaptionHas {
                position: false,
                lines: false,
                reference: !matches!(self.key.as_str(), "proof" | "solution" | "remark" | "example"),
                ..all
            },
        }
    }
}

/// What a caption prints before its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CaptionLabel {
    /// What the document says; for the document, what the kind has by itself.
    #[default]
    Auto,
    /// The word and the number: *Figure 1*.
    Word,
    /// The word cut short: *Fig. 1*.
    Short,
    /// The number alone.
    Number,
    /// Nothing.
    None,
}

/// What is between the number and the words of a caption.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Separator {
    /// What the document says; for the document, what its language has.
    #[default]
    Auto,
    /// *Figure 1. The tank*.
    Period,
    /// *Figure 1: The tank*.
    Colon,
    /// *Figure 1 – The tank*.
    EnDash,
    /// *Figure 1 — The tank*.
    EmDash,
    /// *Figure 1 The tank*.
    Space,
    /// The words on the next line.
    LineBreak,
}

/// How `Figure 2.1` is printed at the start of a caption.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum NameStyle {
    /// What the document says; for the document, what the kind has by itself.
    #[default]
    Auto,
    /// As the rest of the caption.
    Plain,
    /// In bold.
    Bold,
    /// In italics.
    Italic,
    /// In small capitals, as LaTeX prints it in French. Only some fonts have them.
    SmallCaps,
    /// In capitals, *TABLE I*, as some journals print it.
    Capitals,
}

impl NameStyle {
    /// Its name in a file.
    pub fn name(self) -> &'static str {
        match self {
            NameStyle::Auto => "auto",
            NameStyle::Plain => "plain",
            NameStyle::Bold => "bold",
            NameStyle::Italic => "italic",
            NameStyle::SmallCaps => "small-caps",
            NameStyle::Capitals => "capitals",
        }
    }
}

/// On which side of the thing its caption is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CaptionPosition {
    /// What the document says; for the document, above tables and below the rest.
    #[default]
    Auto,
    /// Above it.
    Above,
    /// Below it.
    Below,
}

/// Where the lines of a caption start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CaptionAlign {
    /// What the document says; for the document, as `one-line`.
    #[default]
    Auto,
    /// Centered when it has one line, justified when it has more.
    OneLine,
    /// Centered.
    Centered,
    /// At the left.
    Left,
    /// As a paragraph, from the left to the right.
    Justified,
}

impl CaptionAlign {
    /// Its name in a file.
    pub fn name(self) -> &'static str {
        match self {
            CaptionAlign::Auto => "auto",
            CaptionAlign::OneLine => "one-line",
            CaptionAlign::Centered => "centered",
            CaptionAlign::Left => "left",
            CaptionAlign::Justified => "justified",
        }
    }
}

/// Captions and numbered titles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Captions {
    /// What is printed before the words: *Figure 1*, *Fig. 1*, *1* or nothing.
    pub label: CaptionLabel,
    /// What is between the number and the words.
    pub separator: Separator,
    /// How the name and the number are printed.
    pub style: NameStyle,
    /// The size of captions, as a share of the size of the text.
    pub size: f64,
    /// Above or below.
    pub position: CaptionPosition,
    /// Where the lines start.
    pub align: CaptionAlign,
    /// What differs for some kinds, each by its key: `figure`, `table`, `lemma`.
    pub kinds: BTreeMap<String, CaptionOptions>,
}

impl Default for Captions {
    /// What each kind and the language have by themselves.
    fn default() -> Captions {
        Captions {
            label: CaptionLabel::Auto,
            separator: Separator::Auto,
            style: NameStyle::Auto,
            size: 1.0,
            position: CaptionPosition::Auto,
            align: CaptionAlign::Auto,
            kinds: BTreeMap::new(),
        }
    }
}

/// What differs in the captions of one kind.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CaptionOptions {
    /// What it is called in captions and references; empty for the word of the language.
    pub name: String,
    /// The same cut short (`Fig.`); empty for that of the language.
    pub short_name: String,
    /// What several are called in references (`Figures`); empty for that of the language, which knows none for a word
    /// of the person's own.
    pub plural_name: String,
    /// The same cut short (`Figs.`).
    pub short_plural_name: String,
    /// What is printed before the words.
    pub label: CaptionLabel,
    /// What is between the number and the words.
    pub separator: Separator,
    /// How the name and the number are printed.
    pub style: NameStyle,
    /// The size, as a share of the size of the text; 0 for that of the document.
    pub size: f64,
    /// Above or below.
    pub position: CaptionPosition,
    /// Where the lines start.
    pub align: CaptionAlign,
}

/// What a reference in the text prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ReferenceStyle {
    /// What the document says; for the document, `full`.
    #[default]
    Auto,
    /// The word and the number: *Figure 1*, *Equation (1)*.
    Full,
    /// The word cut short: *Fig. 1*, *Eq. (1)*.
    Short,
    /// The number alone: *1*.
    Number,
    /// The number between brackets: *(1)*.
    Parens,
    /// The title of a section; the word and the number of anything else.
    Title,
}

/// A yes or a no that can be left to the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Choice {
    /// What the document says; for the document, no.
    #[default]
    Auto,
    /// Yes.
    Yes,
    /// No.
    No,
}

/// The first letter of the word of a reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Capitals {
    /// What the document says; for the document, what its language does.
    #[default]
    Auto,
    /// A capital everywhere: *see Figure 1*.
    Always,
    /// A capital where a sentence starts only: *see figure 1*.
    SentenceStart,
}

/// References to what has a number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CrossReferences {
    /// What is printed.
    pub form: ReferenceStyle,
    /// The page is said after it: *Figure 1 on page 12*.
    pub page: Choice,
    /// Whether the word has a capital inside a sentence.
    pub capitals: Capitals,
    /// The word and its number stay on one line.
    pub no_break: bool,
    /// A click on a reference goes to the thing, in the PDF and the other exports that have links.
    pub links: bool,
    /// What differs for some kinds, each by its key.
    pub kinds: BTreeMap<String, ReferenceOptions>,
}

impl Default for CrossReferences {
    /// The word and the number, as the language says them.
    fn default() -> CrossReferences {
        CrossReferences {
            form: ReferenceStyle::Auto,
            page: Choice::Auto,
            capitals: Capitals::Auto,
            no_break: true,
            links: true,
            kinds: BTreeMap::new(),
        }
    }
}

/// What differs in the references to one kind.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ReferenceOptions {
    /// What is printed.
    pub form: ReferenceStyle,
    /// The page is said after it.
    pub page: Choice,
    /// Whether the word has a capital inside a sentence.
    pub capitals: Capitals,
}

/// How the captions of a kind are printed, with nothing left to find.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptionLook {
    /// The word before the number; empty when there is none.
    pub word: String,
    /// Whether the number is printed.
    pub number: bool,
    /// What is between the number and the words, with its spaces. Empty for a line break.
    pub separator: String,
    /// Whether the words start on the next line.
    pub line_break: bool,
    /// How the name, the number and the separator are printed; never `Auto`.
    pub style: NameStyle,
    /// The size, as a share of that of the text.
    pub size: f64,
    /// Whether it is above the thing.
    pub above: bool,
    /// Where its lines start; never `Auto`.
    pub align: CaptionAlign,
}

impl CaptionLook {
    /// What is printed before the separator, for this number: *Figure 1*. Empty when nothing is.
    pub fn name(&self, number: &str) -> String {
        match (self.word.as_str(), self.number && !number.is_empty()) {
            (word, false) => word.to_string(),
            ("", true) => number.to_string(),
            (word, true) => format!("{word}\u{a0}{number}"),
        }
    }

    /// The name with what separates it from words that follow; empty when there is no name.
    pub fn head(&self, number: &str) -> String {
        let name = self.name(number);
        if name.is_empty() {
            name
        } else {
            name + &self.separator
        }
    }
}

/// How the references to a kind are printed, with nothing left to find.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceLook {
    /// The word before one number.
    pub word: String,
    /// The word before several; `None` when only the word of one is known.
    pub plural: Option<String>,
    /// The word cut short.
    pub short: String,
    /// The same before several numbers.
    pub short_plural: Option<String>,
    /// What is printed; never `Auto`.
    pub form: ReferenceStyle,
    /// Whether the page is said after it.
    pub page: bool,
    /// Whether the word has a capital where a sentence starts only.
    pub lowers: bool,
}

/// The first value that is not the "auto" of its type.
fn first<T: PartialEq + Default + Copy>(values: &[T], usual: T) -> T {
    values.iter().copied().find(|value| *value != T::default()).unwrap_or(usual)
}

/// The space that no line is cut at.
const NO_BREAK: char = '\u{a0}';

impl Separator {
    /// How it is printed in a language, with the space after it.
    fn printed(self, words: &Words) -> String {
        match self {
            Separator::Auto | Separator::Period => String::from(". "),
            Separator::Colon => words.captions.colon.clone(),
            Separator::EnDash => format!("{NO_BREAK}– "),
            Separator::EmDash => format!("{NO_BREAK}— "),
            Separator::Space => String::from(" "),
            Separator::LineBreak => String::new(),
        }
    }
}

impl ResolvedLayout {
    /// How the captions of a kind are printed.
    ///
    /// ```
    /// let layout = decker_layout::Layout::default();
    /// let caption = |language: &str| decker_layout::resolve(&layout, language).caption("figure").head("1");
    /// assert_eq!(caption("en"), "Figure\u{a0}1. ");
    /// assert_eq!(caption("fr"), "Figure\u{a0}1\u{a0}– ");
    /// ```
    pub fn caption(&self, key: &str) -> CaptionLook {
        let (all, kind, words) = (&self.captions, Kind::of(key), self.words);
        let own = all.kinds.get(key).cloned().unwrap_or_default();
        let (is_panel, is_equation) = (kind.counted == Counted::Panel, kind.counted == Counted::Equation);
        let is_theorem = kind.counted == Counted::Theorem;
        // A panel has its letter and an equation its number, unless they say otherwise themselves: "Figure" before
        // each letter is not what a person wants who asks for "Fig." in the captions.
        let alone = is_panel || is_equation;
        let label = match first(&[own.label, if alone { CaptionLabel::Auto } else { all.label }], CaptionLabel::Auto) {
            CaptionLabel::Auto if alone => CaptionLabel::Number,
            CaptionLabel::Auto => CaptionLabel::Word,
            other => other,
        };
        let separator = match (is_panel, is_theorem) {
            (true, _) => first(&[own.separator], Separator::Space),
            (_, true) => first(&[own.separator, all.separator], Separator::Period),
            _ => first(&[own.separator, all.separator], words.captions.separator),
        };
        let usual_style = match key {
            "proof" => NameStyle::Italic,
            _ if is_theorem => NameStyle::Bold,
            _ => NameStyle::Plain,
        };
        let style = first(&[own.style, if alone { NameStyle::Auto } else { all.style }], usual_style);
        let above = if key == "table" { CaptionPosition::Above } else { CaptionPosition::Below };
        let word = match label {
            CaptionLabel::Word | CaptionLabel::Auto => self.name_of(key),
            CaptionLabel::Short => self.short_of(key),
            CaptionLabel::Number | CaptionLabel::None => String::new(),
        };
        CaptionLook {
            word: if style == NameStyle::Capitals { word.to_uppercase() } else { word },
            number: label != CaptionLabel::None,
            separator: if label == CaptionLabel::None { String::new() } else { separator.printed(words) },
            line_break: separator == Separator::LineBreak && label != CaptionLabel::None,
            style,
            // The captions in small letters leave the numbers of equations and the titles of theorems as the text.
            size: match own.size {
                size if size > 0.0 => size,
                _ if is_equation || is_theorem => 1.0,
                _ => all.size,
            },
            above: kind.has().position && first(&[own.position, all.position], above) == CaptionPosition::Above,
            align: if is_panel {
                first(&[own.align], CaptionAlign::Centered)
            } else {
                first(&[own.align, all.align], CaptionAlign::OneLine)
            },
        }
    }

    /// How the references to a kind are printed.
    pub fn reference(&self, key: &str) -> ReferenceLook {
        let all = &self.references;
        let own = all.kinds.get(key).cloned().unwrap_or_default();
        let named = self.captions.kinds.get(named_as(key)).cloned().unwrap_or_default();
        // The plural of a word of the person's own is known when they say it.
        let many = |word: &str, plural: &str, words: &BTreeMap<String, String>| match (word.trim(), plural.trim()) {
            ("", "") => words.get(named_as(key)).cloned(),
            (_, "") => None,
            (_, plural) => Some(plural.to_string()),
        };
        let plural = many(&named.name, &named.plural_name, &self.words.plural);
        let has_short = self.words.short.contains_key(named_as(key));
        let short_plural = if has_short || !named.short_name.trim().is_empty() {
            many(&named.short_name, &named.short_plural_name, &self.words.short_plural)
        } else {
            plural.clone()
        };
        ReferenceLook {
            word: self.name_of(key),
            plural,
            short: self.short_of(key),
            short_plural,
            form: first(&[own.form, all.form], ReferenceStyle::Full),
            page: first(&[own.page, all.page], Choice::No) == Choice::Yes,
            lowers: match first(&[own.capitals, all.capitals], Capitals::Auto) {
                Capitals::Auto => self.words.sentence.lower,
                Capitals::Always => false,
                Capitals::SentenceStart => true,
            },
        }
    }

    /// What a kind is called: the name the layout gives it, or the word of the language.
    pub fn name_of(&self, key: &str) -> String {
        let key = named_as(key);
        let own = self.captions.kinds.get(key).map(|own| own.name.trim()).filter(|name| !name.is_empty());
        own.map_or_else(|| self.words.of_kind(key), String::from)
    }

    /// The same cut short. Without a short form, it is the whole word.
    pub fn short_of(&self, key: &str) -> String {
        let key = named_as(key);
        let own = self.captions.kinds.get(key).map(|own| own.short_name.trim()).filter(|name| !name.is_empty());
        own.map(String::from).or_else(|| self.words.short.get(key).cloned()).unwrap_or_else(|| self.name_of(key))
    }
}

/// The kind whose name a kind has: a panel is called a figure.
fn named_as(key: &str) -> &str {
    if key == Counted::Panel.key() {
        Counted::Figure.key()
    } else {
        key
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{newest_base, resolve, Layout};

    /// A layout with these options, in a language.
    fn layout(options: &str, language: &str) -> ResolvedLayout {
        let table = options.parse().expect("TOML");
        resolve(&Layout::from_table(&table).expect("a layout"), language)
    }

    #[test]
    fn each_language_has_its_separator() {
        let head = |language: &str| layout("", language).caption("figure").head("1").replace(NO_BREAK, "_");
        let found = ["en", "fr", "de", "es", "it", "pt"].map(head);
        assert_eq!(found, ["Figure_1. ", "Figure_1_– ", "Abbildung_1: ", "Figura_1. ", "Figura_1. ", "Figura_1_– "]);
    }

    #[test]
    fn a_kind_goes_before_the_document_and_the_document_before_the_language() {
        let options = "[captions]\nseparator = \"colon\"\nlabel = \"short\"\n[captions.kinds.table]\nseparator = \"line-break\"\nposition = \"below\"\n";
        let layout = layout(options, "fr");
        assert_eq!(layout.caption("figure").head("1"), "Fig.\u{a0}1\u{a0}: ");
        let table = layout.caption("table");
        assert_eq!((table.head("1").as_str(), table.line_break, table.above), ("Tab.\u{a0}1", true, false));
        // A language without a short word for a listing says the whole one.
        assert_eq!(layout.caption("listing").name("2"), "Listing\u{a0}2");
        // A panel keeps its letter alone, and an equation its number.
        assert_eq!(layout.caption("panel").head("(a)"), "(a) ");
        assert_eq!(layout.caption("equation").name("(1)"), "(1)");
    }

    #[test]
    fn theorems_have_captions_too() {
        let layout = layout("[captions.kinds.lemma]\nstyle = \"small-caps\"\nname = \"Lemme-clé\"\n", "fr");
        let lemma = layout.caption("lemma");
        assert_eq!((lemma.head("3").as_str(), lemma.style), ("Lemme-clé\u{a0}3. ", NameStyle::SmallCaps));
        assert_eq!(layout.caption("theorem").style, NameStyle::Bold);
        assert_eq!(layout.caption("proof").style, NameStyle::Italic);
        // A kind the author made up has the same options.
        assert_eq!(layout.caption("puzzle").head("1"), "Puzzle\u{a0}1. ");
        assert_eq!(layout.reference("lemma").plural, None);
        assert_eq!(layout.reference("theorem").plural.as_deref(), Some("Théorèmes"));
    }

    #[test]
    fn references_follow_the_language_and_the_layout() {
        assert!(layout("", "fr").reference("figure").lowers && !layout("", "de").reference("figure").lowers);
        let layout = layout("[references]\nform = \"short\"\n[references.kinds.equation]\nform = \"parens\"\n", "en");
        let figure = layout.reference("panel");
        assert_eq!((figure.short.as_str(), figure.short_plural.as_deref()), ("Fig.", Some("Figs.")));
        assert_eq!((figure.form, layout.reference("equation").form), (ReferenceStyle::Short, ReferenceStyle::Parens));
        // A theorem too, as its title does when the captions are short.
        assert_eq!(layout.reference("lemma").form, ReferenceStyle::Short);
    }

    #[test]
    fn a_journal_cuts_short_what_it_wants() {
        for base in ["A&A", "APS (REVTeX)", "Springer journal", "Springer LNCS"] {
            let base = newest_base(base).expect("a base");
            let form = |key: &str| resolve(base, "en").reference(key).form;
            let found = ["figure", "section", "table", "theorem", "definition"].map(form);
            let (short, full) = (ReferenceStyle::Short, ReferenceStyle::Full);
            assert_eq!(found, [short, short, full, full, full]);
        }
    }

    #[test]
    fn a_word_of_ones_own_has_the_plural_one_gives() {
        let named = |more: &str| layout(&format!("[captions.kinds.figure]\nname = \"Board\"\n{more}"), "en");
        assert_eq!(named("").reference("figure").plural, None);
        let boards = named("plural_name = \"Boards\"\nshort_name = \"Bd.\"\nshort_plural_name = \"Bds.\"\n");
        let found = boards.reference("figure");
        assert_eq!((found.plural.as_deref(), found.short_plural.as_deref()), (Some("Boards"), Some("Bds.")));
    }

    #[test]
    fn what_a_base_sets_for_a_kind_can_be_taken_back() {
        let mut layout = newest_base("IEEE journal").expect("a base").clone();
        assert_eq!(resolve(&layout, "en").caption("table").name("I"), "TABLE\u{a0}I");
        assert!(resolve(&layout, "en").caption("table").line_break);
        layout.captions.kinds.insert(String::from("table"), CaptionOptions::default());
        let table = layout.to_table().expect("a table");
        assert_eq!(Layout::from_table(&table).expect("a layout"), layout);
        assert!(!resolve(&layout, "en").caption("table").line_break);
    }

    #[test]
    fn a_kind_is_saved_as_what_it_changes() {
        let mut layout = Layout::default();
        let own = CaptionOptions { label: CaptionLabel::Short, ..CaptionOptions::default() };
        layout.captions.kinds.insert(String::from("figure"), own);
        layout.captions.kinds.insert(String::from("lemma"), CaptionOptions::default());
        let saved = toml::to_string(&layout.to_table().expect("a table")).expect("TOML");
        assert!(saved.ends_with("[captions.kinds.figure]\nlabel = \"short\"\n"), "{saved}");
    }

    #[test]
    fn every_kind_has_its_words_in_every_language() {
        for code in ["en", "fr", "de", "es", "it", "pt"] {
            let words = crate::words(code);
            for kind in Kind::all() {
                let key = named_as(&kind.key);
                assert!(!words.of_kind(key).is_empty() && words.plural.contains_key(key), "{code}: {key}");
                assert_eq!(words.short.contains_key(key), words.short_plural.contains_key(key), "{code}: {key}");
            }
        }
    }
}
