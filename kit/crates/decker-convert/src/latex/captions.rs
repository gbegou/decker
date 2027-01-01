//! The captions of the layout in the preamble, for the `caption` package.
//!
//! The words are always written out: left to themselves, `babel` and the class would say theirs. A journal's class has
//! captions of its own, which the package would spoil: there, only what the person changed from the journal's layout is
//! written, as far as the class lets it.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use decker_doc::{BlockKind, Diagnostic, Place, Theorem};
use decker_layout::{base, newest_base, resolve, CaptionAlign, CaptionLook, Counted, Layout, NameStyle};

use super::blocks::environment_name;
use super::{escape, Writer};

/// What LaTeX calls the floats that have captions, by the kind of decker, with the command of the word of each.
const FLOATS: [(Counted, &str, &str); 4] = [
    (Counted::Figure, "figure", "figurename"),
    (Counted::Table, "table", "tablename"),
    (Counted::Code, "lstlisting", "lstlistingname"),
    (Counted::Panel, "subfigure", ""),
];

/// How the word and the number are printed when it is not "word number": a name for `caption`, and what it prints.
const NUMBER_ALONE: (&str, &str) = ("number", "#2");

impl Writer<'_> {
    /// What the preamble of a document without a class says of its captions.
    pub(super) fn captions(&self) -> String {
        let used = self.captioned();
        if used.is_empty() {
            return String::new();
        }
        let mut declared = BTreeSet::new();
        let (mut names, mut setups) = (String::new(), String::new());
        for (counted, float, command) in FLOATS.into_iter().filter(|(counted, ..)| used.contains(counted.key())) {
            let look = self.layout.caption(counted.key());
            if !command.is_empty() {
                // A caption without its word still has one in LaTeX, which the format leaves out.
                let name = if look.word.is_empty() { self.layout.name_of(counted.key()) } else { look.word.clone() };
                let _ = write!(names, "\\def\\{command}{{{}}}", escape(&name));
            }
            let options = options(&look, counted, &mut declared);
            let _ = writeln!(setups, "\\captionsetup[{float}]{{{}}}", options.join(","));
            if counted == Counted::Code {
                let _ = writeln!(setups, "\\lstset{{captionpos={}}}", if look.above { "t" } else { "b" });
            }
        }
        let declared: String = declared.iter().map(|line| format!("{line}\n")).collect();
        // `babel` gives its words where the document begins: these come after.
        let names = if names.is_empty() { names } else { format!("\\AtBeginDocument{{{names}}}\n") };
        format!("\\usepackage{{caption}}\n{declared}{setups}{names}")
    }

    /// What the preamble of a journal's class is told of the captions: the words the person changed. The rest is said
    /// to be left out.
    pub(super) fn captions_of_journal(&mut self) -> String {
        let own = &self.document.layout;
        let of_base = base(&own.base, own.base_version).or_else(|| newest_base(&own.base));
        let plain = Layout::default();
        let of_base = resolve(of_base.unwrap_or(&plain), &self.document.meta.language);
        let (mut names, mut is_left) = (String::new(), false);
        let used = self.captioned();
        for (counted, _, command) in FLOATS.into_iter().filter(|(counted, ..)| used.contains(counted.key())) {
            let (look, usual) = (self.layout.caption(counted.key()), of_base.caption(counted.key()));
            if look.word != usual.word && !look.word.is_empty() && !command.is_empty() {
                let _ = write!(names, "\\def\\{command}{{{}}}", escape(&look.word));
            }
            // The side is that of the command in the text, which the class follows.
            let rest = CaptionLook { word: look.word.clone(), above: look.above, ..usual.clone() };
            is_left |= rest != look || (look.word.is_empty() && !usual.word.is_empty());
        }
        if is_left {
            let message = "The journal's class decides how captions look. What you changed in the layout shows in \
                           decker's PDF only.";
            self.diagnostics.push(Diagnostic::note("latex.captions", Place::Document, message));
        }
        if names.is_empty() {
            names
        } else {
            format!("\\AtBeginDocument{{{names}}}\n")
        }
    }

    /// The kinds of captions the document has.
    fn captioned(&self) -> BTreeSet<&'static str> {
        let mut used = BTreeSet::new();
        for block in self.document.blocks() {
            match &block.kind {
                BlockKind::Figure(figure) => {
                    used.insert(Counted::Figure.key());
                    if figure.pictures.len() > 1 {
                        used.insert(Counted::Panel.key());
                    }
                }
                BlockKind::Table(_) => {
                    used.insert(Counted::Table.key());
                }
                BlockKind::Code(_) => {
                    used.insert(Counted::Code.key());
                }
                _ => {}
            }
        }
        used
    }

    /// What is before the number in the margin of an equation, and how it looks; nothing for "(1)".
    pub(super) fn equation_margin(&self) -> String {
        let look = self.layout.caption(Counted::Equation.key());
        if look.word.is_empty() && look.style == NameStyle::Plain {
            return String::new();
        }
        let word = if look.word.is_empty() { String::new() } else { escape(&look.word) + "~" };
        let shown = format!("{word}(\\ignorespaces #1\\unskip\\@@italiccorr)");
        let shown = match font(look.style) {
            Some(font) => format!("{{\\{font} {shown}}}"),
            None => shown,
        };
        format!("\\makeatletter\n\\def\\tagform@#1{{\\maketag@@@{{{shown}}}}}\n\\makeatother\n")
    }

    /// The line that chooses the style of a theorem, when it is not that of LaTeX: a bold name and a period. A journal's
    /// class has its own.
    pub(super) fn theorem_style(&self, kind: &str) -> String {
        let look = self.layout.caption(kind);
        let is_usual = look.style == NameStyle::Bold && look.separator == ". " && look.number && !look.word.is_empty();
        if is_usual || !self.layout.latex_class.name.is_empty() {
            return String::new();
        }
        let name = format!("captions-{}", environment_name(kind, &[]));
        let after = if look.line_break { "\\newline" } else { " " };
        // Without a name and a number, a theorem has what stands between its brackets.
        let head = if look.number { "" } else { "\\thmnote{#3}" };
        format!(
            "\\newtheoremstyle{{{name}}}{{}}{{}}{{\\itshape}}{{}}{{{}}}{{{}}}{{{after}}}{{{head}}}\n\\theoremstyle{{{name}}}\n",
            font(look.style).map(|font| format!("\\{font}")).unwrap_or_default(),
            escape(look.separator.trim_end()),
        )
    }

    /// What a theorem is called in LaTeX: nothing when its number is alone.
    pub(super) fn theorem_word(&self, kind: &str) -> String {
        let is_journal = !self.layout.latex_class.name.is_empty();
        let word = if is_journal { self.layout.name_of(kind) } else { self.layout.caption(kind).word };
        escape(&if kind == Theorem::SOLUTION { self.layout.name_of(kind) } else { word })
    }
}

/// The command that starts a style of letters; `None` for plain ones. Capitals are in the words already.
fn font(style: NameStyle) -> Option<&'static str> {
    match style {
        NameStyle::Bold => Some("bfseries"),
        NameStyle::Italic => Some("itshape"),
        NameStyle::SmallCaps => Some("scshape"),
        NameStyle::Auto | NameStyle::Plain | NameStyle::Capitals => None,
    }
}

/// The options of `\captionsetup` for a kind. `declared` gets the lines they need before them.
fn options(look: &CaptionLook, counted: Counted, declared: &mut BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut format = |name: &str, shown: &str| {
        declared.insert(format!("\\DeclareCaptionLabelFormat{{{name}}}{{{shown}}}"));
        format!("labelformat={name}")
    };
    let is_panel = counted == Counted::Panel;
    if !look.number {
        out.push(String::from("labelformat=empty"));
    } else if is_panel && !look.word.is_empty() {
        out.push(format("panel", &format!("{}~(#2)", escape(&look.word))));
    } else if !is_panel && look.word.is_empty() {
        out.push(format(NUMBER_ALONE.0, NUMBER_ALONE.1));
    }
    out.push(match (look.separator.as_str(), look.line_break) {
        _ if !look.number => String::from("labelsep=none"),
        (_, true) => String::from("labelsep=newline"),
        (". ", _) => String::from("labelsep=period"),
        (": ", _) => String::from("labelsep=colon"),
        (" ", _) => String::from("labelsep=space"),
        ("\u{a0}– ", _) => String::from("labelsep=endash"),
        (other, _) => {
            // The name says nothing of the sign: one separator is enough for a kind.
            let name = format!("after-{}", counted.key());
            declared.insert(format!("\\DeclareCaptionLabelSeparator{{{name}}}{{{}}}", escape(other)));
            format!("labelsep={name}")
        }
    });
    if let Some(font) = font(look.style) {
        out.push(format!("labelfont={}", font.trim_end_matches("series").trim_end_matches("shape")));
    }
    if let Some(size) = size(look.size) {
        out.push(format!("font={size}"));
    }
    out.extend(
        match look.align {
            CaptionAlign::Centered => vec!["justification=centering"],
            CaptionAlign::Left => vec!["justification=raggedright", "singlelinecheck=false"],
            CaptionAlign::Justified => vec!["justification=justified", "singlelinecheck=false"],
            CaptionAlign::Auto | CaptionAlign::OneLine => Vec::new(),
        }
        .into_iter()
        .map(String::from),
    );
    if look.above && !is_panel {
        // The room is then between the caption and what is under it.
        out.push(String::from("position=top"));
    }
    out
}

/// The name LaTeX has for a size, as a share of that of the text; `None` for the same size.
fn size(share: f64) -> Option<&'static str> {
    match share {
        share if share < 0.75 => Some("scriptsize"),
        share if share < 0.85 => Some("footnotesize"),
        share if share < 0.95 => Some("small"),
        share if share <= 1.05 => None,
        share if share <= 1.2 => Some("large"),
        _ => Some("Large"),
    }
}
