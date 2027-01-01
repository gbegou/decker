//! A text read from LaTeX: words and their styles, formulas, notes, citations and
//! cross-references.
//!
//! A style may be given in two ways: a command with an argument (`\textbf{…}`) styles what is in
//! the braces, an old switch (`\bf`) styles all that follows in its group. That is why the style is
//! carried along while the nodes are read. A command nobody knows is left out and reported.

use decker_tex::{Command, Math, MathDelimiter, Node, NodeKind};
use decker_text::{
    CharStyle, Citation, CitationForm, CitationItem, Color, Inline, InlineKind, Reference, ReferenceForm, Script, Text,
};

use crate::math::from_latex::math_to_typst;

use super::characters::{accent, accented, dingbat, ligatures, symbol};
use super::{trimmed, Importer};

impl Importer<'_> {
    /// Reads nodes as a text, in the plain style.
    pub(super) fn text(&mut self, nodes: &[Node]) -> Text {
        let mut out = Vec::new();
        self.inlines(nodes, &CharStyle::default(), &mut out);
        trim(Text::from_inlines(out))
    }

    /// Reads nodes as elements of a text, in a style, and adds them to `out`.
    ///
    /// The style is not fixed for all of `nodes`: an old command such as `\bf` changes
    /// it for what follows in the same group.
    pub(super) fn inlines(&mut self, nodes: &[Node], style: &CharStyle, out: &mut Vec<Inline>) {
        let mut style = style.clone();
        let mut index = 0;
        while index < nodes.len() {
            let node = &nodes[index];
            index += 1;
            match &node.kind {
                NodeKind::Text(text) => out.push(Inline::run(&ligatures(text), style.clone())),
                NodeKind::Group(inside) => self.inlines(inside, &style, out),
                NodeKind::Math(math) => {
                    let formula = self.formula(math, node);
                    out.push(Inline::math(&formula.typst));
                }
                NodeKind::Verbatim(text) => out.push(Inline::run(text, CharStyle { code: true, ..style.clone() })),
                // A paragraph cannot break inside a text (a caption, a cell): a space.
                NodeKind::ParagraphBreak => out.push(Inline::run(" ", style.clone())),
                NodeKind::AlignmentTab => out.push(Inline::run("&", style.clone())),
                NodeKind::Superscript(inside) | NodeKind::Subscript(inside) => self.inlines(inside, &style, out),
                NodeKind::Environment(environment) => {
                    // An environment of a language (`otherlanguage`) sets it for its words.
                    let mut inside = style.clone();
                    if let Some(language) = self.environment_language(environment, node) {
                        inside.language = language;
                    }
                    self.inlines(&environment.body, &inside, out);
                }
                NodeKind::Command(command) => {
                    if let Some(mark) = accent(&command.name).filter(|_| command.arguments.is_empty()) {
                        // The accent goes on the letter that follows: the next node.
                        index += usize::from(self.accent(mark, nodes.get(index), &style, out));
                    } else if let Some(changed) = switched(&command.name, &style) {
                        style = changed;
                    } else if let Some(changed) = self.selected(command, node, &style) {
                        style = changed;
                    } else if SKIPS.contains(&command.name.as_str()) {
                        // `\vskip 1cm`: the length is not words of the text.
                        if let Some(NodeKind::Text(text)) = nodes.get(index).map(|next| &next.kind) {
                            out.push(Inline::run(&ligatures(after_length(text)), style.clone()));
                            index += 1;
                        }
                    } else {
                        self.command(command, node, &style, out);
                    }
                }
            }
        }
    }

    /// Puts an accent on the first letter of the node that follows the accent command.
    /// Says whether that node was used.
    fn accent(&mut self, mark: char, next: Option<&Node>, style: &CharStyle, out: &mut Vec<Inline>) -> bool {
        let Some(next) = next else { return false };
        let text = match &next.kind {
            NodeKind::Text(text) => text.clone(),
            NodeKind::Group(inside) => self.text(inside).to_plain(),
            // `\'\i`: the letter is itself a command.
            NodeKind::Command(command) => symbol(&command.name).unwrap_or_default().to_string(),
            _ => return false,
        };
        let mut letters = text.trim_start().chars();
        let Some(letter) = letters.next() else { return false };
        // The dotless `ı` of `\'\i` takes the accent as a plain `i` does.
        let letter = if letter == 'ı' { 'i' } else { letter };
        let rest: String = letters.collect();
        out.push(Inline::run(&format!("{}{}", accented(letter, mark), ligatures(&rest)), style.clone()));
        true
    }

    /// One command inside a text.
    fn command(&mut self, command: &Command, node: &Node, style: &CharStyle, out: &mut Vec<Inline>) {
        let name = command.name.as_str();
        let argument = command.mandatory(0).unwrap_or_default();
        if let Some(character) = symbol(name) {
            out.push(Inline::run(character, style.clone()));
        } else if let Some(styled) = styled(name, style) {
            self.inlines(argument, &styled, out);
        } else if let Some((language, words)) = self.language_command(command, node, style) {
            self.inlines(words, &language, out);
        } else if let Some(form) = citation_form(name) {
            let citation = self.citation(command, form);
            if let InlineKind::Citation(cited) = &citation.kind {
                for item in &cited.items {
                    self.citations.entry(item.key.clone()).or_insert(node.span);
                }
                // `\cite{}`, left to be filled in, cites nothing: brackets around nothing would be text.
                if !cited.items.is_empty() {
                    out.push(citation);
                }
            }
        } else if let Some(form) = reference_form(name) {
            // `\cref{a,b}` (cleveref) names several labels. LaTeX's own commands name one, which may have a comma.
            let whole = trimmed(argument);
            let one = matches!(name, "ref" | "eqref" | "pageref" | "autoref" | "nameref");
            let labels: Vec<&str> = if one { vec![whole.as_str()] } else { whole.split(',').collect() };
            self.reference(labels, form, node, out);
        } else if let Some((label, form)) = referred(command) {
            self.reference(vec![&label], form, node, out);
        } else {
            self.other_command(command, node, style, out);
        }
    }

    /// The notes of a title at a mark, or at several: `\tnoteref{t1,t2}`.
    fn notes_marked(&self, marks: &str) -> Vec<Inline> {
        marks.split(',').filter_map(|mark| self.title_notes.get(mark.trim()).cloned()).map(Inline::note).collect()
    }

    /// The commands that are neither a character, a style, a citation nor a reference.
    fn other_command(&mut self, command: &Command, node: &Node, style: &CharStyle, out: &mut Vec<Inline>) {
        let argument = command.mandatory(0).unwrap_or_default();
        match command.name.as_str() {
            "footnote" | "thanks" | "footnotetext" => out.push(Inline::note(self.text(argument))),
            "\\" | "newline" | "linebreak" => out.push(Inline::new(InlineKind::LineBreak)),
            "href" => {
                let link = CharStyle { link: Some(trimmed(argument)), ..style.clone() };
                self.inlines(command.mandatory(1).unwrap_or_default(), &link, out);
            }
            "url" => {
                let address = trimmed(argument);
                out.push(Inline::run(&address, CharStyle { link: Some(address.clone()), ..style.clone() }));
            }
            "textcolor" => {
                let color = named_color(&trimmed(argument));
                let colored =
                    CharStyle { color: color.map(decker_text::Paint::Fixed).or(style.color), ..style.clone() };
                self.inlines(command.mandatory(1).unwrap_or_default(), &colored, out);
            }
            // What only places or sizes the text is left out; what it holds is kept.
            "mbox" | "fbox" | "textrm" | "textnormal" | "textup" | "textmd" | "textsf" | "text" | "centerline"
            | "rlap" | "smash" | "texorpdfstring" | "makecell" => self.inlines(argument, style, out),
            // The words are the last argument of these.
            "multirow" | "rotatebox" | "raisebox" | "parbox" | "makebox" | "resizebox" | "scalebox" | "hyperlink"
            | "hyperref" | "adjustbox" | "diagbox" => {
                let last = command.arguments.iter().rev().find_map(|argument| argument.value.as_deref());
                self.inlines(last.unwrap_or_default(), style, out);
            }
            "subref" => self.reference(vec![&trimmed(argument)], ReferenceForm::Number, node, out),
            "ding" => out.push(Inline::run(&dingbat(&trimmed(argument)), style.clone())),
            "tnoteref" => out.extend(self.notes_marked(&trimmed(argument))),
            "doi" => {
                let address = format!("https://doi.org/{}", trimmed(argument));
                out.push(Inline::run(&trimmed(argument), CharStyle { link: Some(address), ..style.clone() }));
            }
            "ensuremath" => {
                let math = Math {
                    display: false,
                    delimiter: MathDelimiter::Dollar,
                    arguments: Vec::new(),
                    body: argument.to_vec(),
                };
                let formula = self.formula(&math, node);
                // A sign alone is a character of the text: `\ensuremath{\alpha}` is how the export writes `α`.
                out.push(match crate::math::symbols::sign(&formula.typst) {
                    Some(sign) => Inline::run(sign, style.clone()),
                    None => Inline::math(&formula.typst),
                });
            }
            name if SILENT.contains(&name) => {}
            _ if self.marked(command, style, out) => {}
            name => {
                if self.math_in_text(node, out) {
                    return;
                }
                self.unknown_command(name, node.span);
                // The arguments of a command that is not known are most often words.
                for argument in &command.arguments {
                    self.inlines(argument.value.as_deref().unwrap_or_default(), style, out);
                }
            }
        }
    }

    /// A command of formulas written in the text (`\theta`, `\mathrm{d}`), most often
    /// through an author's macro meant for both: it is a formula of its own when the
    /// conversion of formulas knows it. Says whether it was one.
    fn math_in_text(&mut self, node: &Node, out: &mut Vec<Inline>) -> bool {
        let math =
            Math { display: false, delimiter: MathDelimiter::Dollar, arguments: Vec::new(), body: vec![node.clone()] };
        let converted = math_to_typst(&math);
        if !converted.problems.is_empty() || converted.typst.trim().is_empty() {
            return false;
        }
        out.push(Inline::math(&converted.typst));
        true
    }

    /// A cross-reference to labels, each noted with its place (`node`) so that one nothing has can be said where it is
    /// used (see `checks.rs`).
    fn reference(&mut self, labels: Vec<&str>, form: ReferenceForm, node: &Node, out: &mut Vec<Inline>) {
        let mut labels = labels.into_iter().map(str::trim).filter(|label| !label.is_empty()).map(String::from);
        let Some(label) = labels.next() else { return };
        let reference = Reference { label, more: labels.collect(), form };
        for label in reference.labels() {
            self.references.entry(label.to_string()).or_insert(node.span);
        }
        out.push(Inline::new(InlineKind::Reference(reference)));
    }

    /// A citation: `\citep[see][p.~3]{a,b}`. natbib reads a lone note as what comes
    /// after the work, and two notes as before and after.
    fn citation(&mut self, command: &Command, form: CitationForm) -> Inline {
        let (first, second) = (command.optional(0), command.optional(1));
        let mut note = |nodes: Option<&[Node]>| nodes.map(|nodes| self.text(nodes).to_plain()).unwrap_or_default();
        let (prefix, locator) = match (first, second) {
            (Some(_), Some(_)) => (note(first), note(second)),
            _ => (String::new(), note(first.or(second))),
        };
        let keys = trimmed(command.mandatory(0).unwrap_or_default());
        // `\cite{a,*b}` (the mcite package of revtex) prints `b` in the same entry of
        // the list as `a`: decker cites `b` as an entry of its own.
        let keys: Vec<&str> = keys
            .split(',')
            .map(|key| key.trim().trim_start_matches('*').trim())
            .filter(|key| !key.is_empty())
            .collect();
        let last = keys.len().saturating_sub(1);
        let mut items = Vec::new();
        for (rank, key) in keys.iter().enumerate() {
            // The words before go with the first entry, the place with the last.
            items.push(CitationItem {
                key: (*key).to_string(),
                prefix: if rank == 0 { prefix.clone() } else { String::new() },
                locator: if rank == last { locator.clone() } else { String::new() },
            });
        }
        Inline::new(InlineKind::Citation(Citation { items, form }))
    }
}

/// TeX's commands that move what follows by a length written after them, without
/// braces: `\vskip 1cm`, `\hskip -2pt plus 1fil`, `\kern3pt`.
const SKIPS: [&str; 3] = ["vskip", "hskip", "kern"];

/// What follows the length at the start of a text, with its stretch (`plus 1fil`) and
/// shrink (`minus 2pt`): ` 1cm plus 2pt Text` gives ` Text`. A text that does not start
/// with a length is given whole.
fn after_length(text: &str) -> &str {
    let mut rest = text;
    for (rank, word) in ["", "plus", "minus"].into_iter().enumerate() {
        let Some(after) = rest.trim_start().strip_prefix(word) else { continue };
        let after = after.trim_start();
        // A number, then the letters of its unit (`cm`, `fil`, `fill`).
        let digits = after.find(|character: char| !(character.is_ascii_digit() || ".-+".contains(character)));
        let digits = digits.unwrap_or(after.len());
        let letters = after[digits..].find(|character: char| !character.is_ascii_alphabetic());
        let unit = letters.unwrap_or(after.len() - digits);
        // The length itself must be there; `plus` and `minus` may not be.
        if digits == 0 || unit == 0 {
            if rank == 0 {
                return text;
            }
            continue;
        }
        rest = &after[digits + unit..];
    }
    rest
}

/// The commands that print nothing in a text: they place it, size it, or say something
/// the importer reads elsewhere.
const SILENT: &[&str] = &[
    "label",
    "vspace",
    "hspace",
    "nocite",
    "centering",
    "small",
    "footnotesize",
    "large",
    "Large",
    "LARGE",
    "huge",
    "Huge",
    "normalsize",
    "scriptsize",
    "tiny",
    "raggedright",
    "raggedleft",
    "protect",
    "nobreak",
    "sloppy",
    "hfill",
    "vfill",
    "smallskip",
    "medskip",
    "bigskip",
    "relax",
    "xspace",
    "footnotemark",
    "color",
    "caption",
    "pagerange",
    "bsp",
    "onecolumngrid",
    "twocolumngrid",
    "onecolumn",
    "twocolumn",
    "preprint",
    "vskip",
    "textwidth",
    "linewidth",
    "columnwidth",
    "rule",
    "boldmath",
    "unboldmath",
    "sffamily",
    "sf",
    "selectfont",
    "fontsize",
    "fontfamily",
    "flushbottom",
    "goodbreak",
    "keywords",
    "correspondingauthor",
    "definechangesauthor",
    "newacronym",
    "DeclareAcronym",
    "acrodef",
    "authorrunning",
    "titlerunning",
    "shorttitle",
    "shortauthor",
    "shortauthors",
    "pacs",
    "lstset",
    "qed",
    "qedhere",
    "and",
    // The words between the parts of an entry in a list BibTeX made.
    "newblock",
    // Groups and spacing written as commands.
    "begingroup",
    "endgroup",
    "bgroup",
    "egroup",
    "unskip",
    "ignorespaces",
    "balance",
    "makeatletter",
    "makeatother",
    // Settings of captions, tables and counters.
    "captionsetup",
    "addlinespace",
    "addcontentsline",
    "refstepcounter",
    "newcolumntype",
    "tablewidth",
    "mathsurround",
];

/// The style an old command (`\bf`, `\it`, `\em`) switches to for the rest of its
/// group; `None` for another command.
fn switched(name: &str, style: &CharStyle) -> Option<CharStyle> {
    let mut style = style.clone();
    match name {
        "bf" | "bfseries" => style.bold = true,
        "it" | "itshape" | "sl" | "slshape" => style.italic = true,
        "em" => style.italic = !style.italic,
        "tt" | "ttfamily" => style.code = true,
        "sc" | "scshape" => style.small_caps = true,
        "rm" | "rmfamily" | "normalfont" | "upshape" | "mdseries" => {
            style = CharStyle { link: style.link, ..CharStyle::default() }
        }
        _ => return None,
    }
    Some(style)
}

/// The style a command gives to its argument (`\textbf{…}`); `None` for a command
/// that is not a style.
fn styled(name: &str, style: &CharStyle) -> Option<CharStyle> {
    let mut style = style.clone();
    match name {
        "textbf" => style.bold = true,
        "textit" | "textsl" => style.italic = true,
        // Emphasis inside emphasis is upright again.
        "emph" => style.italic = !style.italic,
        "texttt" | "code" => style.code = true,
        "textsc" => style.small_caps = true,
        "underline" | "uline" => style.underline = true,
        "sout" | "st" => style.strike = true,
        "textsuperscript" => style.script = Script::Superscript,
        "textsubscript" => style.script = Script::Subscript,
        _ => return None,
    }
    Some(style)
}

/// How a citation command cites; `None` for a command that is not a citation.
fn citation_form(name: &str) -> Option<CitationForm> {
    match name {
        "cite" | "citep" | "citealp" | "parencite" | "autocite" | "footcite" | "onlinecite" | "citepalias" => {
            Some(CitationForm::Parenthetical)
        }
        "citet" | "citealt" | "textcite" | "citeauthor" | "newcite" | "citetalias" => Some(CitationForm::Narrative),
        "citeyear" | "citeyearpar" => Some(CitationForm::YearOnly),
        _ => None,
    }
}

/// The label a `\hyperref` leads to, when its words are a word and the number of that label, with what it prints:
/// `\hyperref[fig:a]{Fig.~\ref*{fig:a}}`.
fn referred(command: &Command) -> Option<(String, ReferenceForm)> {
    let label = trimmed(command.optional(0).filter(|_| command.name == "hyperref")?);
    let words = command.mandatory(0)?;
    let is_number = |node: &Node| match &node.kind {
        NodeKind::Command(inside) => inside.name == "ref" && trimmed(inside.mandatory(0).unwrap_or_default()) == label,
        _ => false,
    };
    let at = words.iter().position(is_number)?;
    let (before, after) = (trimmed(&words[..at]), trimmed(&words[at + 1..]));
    if at > 2 || !matches!(after.as_str(), "" | ")") {
        return None;
    }
    let word = before.trim_end_matches('(').trim_end_matches(|c: char| c == '~' || c.is_whitespace());
    let form = match word {
        "" if after == ")" => ReferenceForm::Parens,
        "" => ReferenceForm::Number,
        word if word.ends_with('.') => ReferenceForm::Short,
        _ => ReferenceForm::Auto,
    };
    Some((label, form))
}

/// What a reference command prints; `None` for a command that is not a reference.
fn reference_form(name: &str) -> Option<ReferenceForm> {
    match name {
        "autoref" | "cref" | "Cref" => Some(ReferenceForm::Auto),
        "nameref" => Some(ReferenceForm::Title),
        "ref" => Some(ReferenceForm::Number),
        "eqref" => Some(ReferenceForm::Parens),
        "pageref" => Some(ReferenceForm::Page),
        _ => None,
    }
}

/// The color of a name LaTeX knows (`red`); `None` for another name.
fn named_color(name: &str) -> Option<Color> {
    let hex = match name {
        "red" => "#ff0000",
        "green" => "#00ff00",
        "blue" => "#0000ff",
        "cyan" => "#00ffff",
        "magenta" => "#ff00ff",
        "yellow" => "#ffff00",
        "orange" => "#ff8000",
        "purple" => "#bf0040",
        "brown" => "#bf8040",
        "gray" | "grey" => "#808080",
        "black" => "#000000",
        _ => return None,
    };
    Color::from_hex(hex)
}

/// A text without the spaces at its ends, and with the runs of spaces LaTeX reads as
/// one written as one.
pub(super) fn trim(text: Text) -> Text {
    let mut inlines = text.into_inlines();
    let mut after_space = true;
    for inline in &mut inlines {
        match &mut inline.kind {
            InlineKind::Run(run) => {
                let mut kept = String::with_capacity(run.text.len());
                for character in run.text.chars() {
                    // A line end is a space for LaTeX; a space that does not break
                    // (`~`) is kept as it is.
                    let space = character == ' ' || character == '\n' || character == '\t';
                    if !(space && after_space) {
                        kept.push(if space { ' ' } else { character });
                    }
                    after_space = space;
                }
                run.text = kept;
            }
            InlineKind::LineBreak => after_space = true,
            _ => after_space = false,
        }
    }
    // The space left at the end, if any, is in the last run.
    if let Some(InlineKind::Run(run)) = inlines.last_mut().map(|inline| &mut inline.kind) {
        run.text.truncate(run.text.trim_end_matches(' ').len());
    }
    Text::from_inlines(inlines)
}
