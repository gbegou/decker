//! A text as LaTeX: words with their styles, formulas, notes, citations, references.
//!
//! Everything that is not words becomes a command (`\cite`, `\ref`, `\footnote`), so that LaTeX
//! numbers things itself: a co-author can go on with the file. Words that a tracked change removed
//! are left out.

use decker_doc::{Block, BlockId, BlockKind, Diagnostic, Place};
use decker_science::notations::flat_name;
use decker_text::language::is_french;
use decker_text::{
    Acronym, AcronymForm, Change, CharStyle, Citation, CitationForm, CitationItem, InlineKind, Reference,
    ReferenceForm, Script, Text,
};

use super::blocks::bookmark;
use decker_layout::fill;

use super::formula::formula;
use super::{escape, Writer};

impl Writer<'_> {
    /// A text of the block `block` as LaTeX. What a tracked change removed is left out.
    ///
    /// A formula or an acronym inside a passage in another language is put in that
    /// language too (`\foreignlanguage`), so that the notations' switches
    /// (`\iflanguage`) print that language's symbol.
    pub(super) fn text(&mut self, text: &Text, block: BlockId) -> String {
        let mut out = String::new();
        let languages = text.languages();
        for (inline, language) in text.inlines().iter().zip(languages) {
            // `is_some_and` is true when there is a revision and it is a deletion.
            if inline.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted) {
                continue;
            }
            match &inline.kind {
                InlineKind::Run(run) => out.push_str(&self.run(&run.text, &run.style, block)),
                InlineKind::Math(math) => {
                    let written = {
                        let here = language.map_or_else(|| self.language.clone(), String::from);
                        self.inline_math(&math.source, &here, block)
                    };
                    out.push_str(&self.atom_in(language, written, block));
                }
                InlineKind::Note(note) => {
                    let content = self.text(&note.content, block);
                    out.push_str(&match &mut self.title_notes {
                        Some(notes) => {
                            notes.push(content.clone());
                            let own = &self.layout.latex_class.journal().title_block.title_note;
                            fill(own, &[&content, &notes.len().to_string()])
                        }
                        None => format!("\\footnote{{{content}}}"),
                    });
                }
                InlineKind::Citation(citation) => out.push_str(&self.citation(citation)),
                InlineKind::Reference(reference) => out.push_str(&self.reference(reference)),
                InlineKind::IndexMark(mark) => {
                    self.packages.insert("makeidx");
                    out.push_str(&format!("\\index{{{}}}", index_entry(&mark.entry)));
                }
                InlineKind::Acronym(acronym) => {
                    let written = self.acronym(acronym, block);
                    out.push_str(&self.atom_in(language, written, block));
                }
                // LaTeX has no line to end where nothing is written yet, and stops.
                InlineKind::LineBreak if out.trim().is_empty() => {}
                InlineKind::LineBreak => out.push_str("\\newline\n"),
            }
        }
        out
    }

    /// An atom in the language of the passage it stands in, when it has one.
    fn atom_in(&mut self, language: Option<&str>, written: String, block: BlockId) -> String {
        match language {
            Some(tag) => self.foreign(tag, written, block),
            None => written,
        }
    }

    /// Words with their style: the commands go around the escaped words, the innermost
    /// first.
    fn run(&mut self, text: &str, style: &CharStyle, block: BlockId) -> String {
        let french = is_french(style.language.as_deref().unwrap_or(&self.language)) && !style.code;
        // `babel` sees to the spaces before `;`, `:`, `!` and `?`, and leaves those of « » as they are.
        let mut out =
            if french { escape(&text.replace("« ", "«\u{a0}").replace(" »", "\u{a0}»")) } else { escape(text) };
        // The language is innermost: it names the words, the commands only dress them.
        if let Some(tag) = style.language.as_deref().filter(|_| !style.code) {
            out = self.foreign(tag, out, block);
        }
        // Each line wraps what is there in one more command.
        let mut wrap = |wanted: bool, command: &str| {
            if wanted {
                out = format!("\\{command}{{{out}}}");
            }
        };
        wrap(style.code, "texttt");
        wrap(style.small_caps, "textsc");
        wrap(style.italic, "emph");
        wrap(style.bold, "textbf");
        wrap(style.underline, "uline");
        wrap(style.strike, "sout");
        wrap(style.script == Script::Superscript, "textsuperscript");
        wrap(style.script == Script::Subscript, "textsubscript");
        if style.underline || style.strike {
            self.packages.insert("ulem");
        }
        if let Some(color) = style.color.and_then(decker_text::Paint::fixed) {
            self.packages.insert("xcolor");
            out = format!("\\textcolor[HTML]{{{}}}{{{out}}}", hex(color));
        }
        if let Some(color) = style.highlight.and_then(decker_text::Paint::fixed) {
            self.packages.insert("xcolor");
            out = format!("\\colorbox[HTML]{{{}}}{{{out}}}", hex(color));
        }
        if let Some(link) = &style.link {
            out = format!("\\href{{{}}}{{{out}}}", address(link));
        }
        out
    }

    /// A formula in a line. One that LaTeX cannot be told is written as its source, in
    /// the letters of code, and reported.
    fn inline_math(&mut self, source: &str, language: &str, block: BlockId) -> String {
        match formula(source, language, self.notations) {
            Ok(written) => {
                self.packages.extend(written.packages);
                format!("${}$", written.latex)
            }
            Err(why) => {
                self.unwritten_formula(block, &why);
                format!("\\texttt{{{}}}", escape(source))
            }
        }
    }

    /// Reports a formula that could not be written as LaTeX.
    pub(super) fn unwritten_formula(&mut self, block: BlockId, why: &str) {
        let message = format!("Could not convert a formula to LaTeX: {why}");
        let hint = "The formula source is in the exported file. Rewrite it by hand.";
        self.diagnostics.push(Diagnostic::warning("latex.formula", Place::Block(block), message).with_hint(hint));
    }

    /// Whether a citation in the sentence has to be given the names of the authors as text: the BibTeX style
    /// of the journal does not tell them to `natbib`, which would print "(author?)".
    fn nameless(&self) -> bool {
        let class = &self.layout.latex_class;
        !class.name.is_empty() && class.journal().bibliography.nameless
    }

    /// Whether entries are cited by number, so that a year alone means nothing.
    fn by_number(&self) -> bool {
        let class = &self.layout.latex_class;
        if class.name.is_empty() {
            super::preamble::is_numbered(&self.layout.citation_style)
        } else {
            self.nameless() || class.journal().bibliography.natbib.contains("numbers")
        }
    }

    /// A citation in the sentence with the names written out: `Knuth~\citep{knuth1984}`.
    fn named_citation(&mut self, citation: &Citation) -> String {
        let mut out = Vec::new();
        for item in &citation.items {
            let name = self.beside.names.get(&item.key).map(|name| escape(name)).unwrap_or_default();
            let number = format!("\\citep{}{{{}}}", around(item), item.key);
            out.push(if name.is_empty() { number } else { format!("{name}~{number}") });
        }
        out.join(", ")
    }

    /// A citation, for `natbib`: `\citep{a,b}`, `\citet[p.~3]{a}`.
    fn citation(&mut self, citation: &Citation) -> String {
        self.cited = true;
        if citation.form == CitationForm::Narrative && self.nameless() {
            return self.named_citation(citation);
        }
        let command = match citation.form {
            CitationForm::YearOnly if self.by_number() => "citep",
            CitationForm::Parenthetical => "citep",
            CitationForm::Narrative => "citet",
            CitationForm::YearOnly => "citeyearpar",
        };
        let plain = citation.items.iter().all(|item| item.prefix.is_empty() && item.locator.is_empty());
        if plain {
            // Entries cited together with nothing said of each: one command.
            let keys: Vec<&str> = citation.items.iter().map(|item| item.key.as_str()).collect();
            return format!("\\{command}{{{}}}", keys.join(","));
        }
        let mut commands = Vec::new();
        for item in &citation.items {
            commands.push(format!("\\{command}{}{{{}}}", around(item), item.key));
        }
        commands.join(" ")
    }

    /// An acronym, for `acro`: `\ac{cfd}`. Without notations the document has no
    /// acronyms to print: the name is written, and reported.
    fn acronym(&mut self, acronym: &Acronym, block: BlockId) -> String {
        let known = self.notations.is_some_and(|set| set.acronyms.iter().any(|known| known.name == acronym.key));
        if !known {
            let message = format!("The acronym {} is not in the notations: the name is written instead.", acronym.key);
            self.diagnostics.push(Diagnostic::warning("latex.acronym", Place::Block(block), message));
            return escape(&acronym.key);
        }
        let command = match acronym.form {
            AcronymForm::Auto => "ac",
            AcronymForm::Short => "acs",
            AcronymForm::Long => "acl",
            AcronymForm::Plural => "acp",
        };
        format!("\\{command}{{{}}}", flat_name(&acronym.key))
    }
}

impl Writer<'_> {
    /// A cross-reference. A class that numbers no heading has only the title of one to say.
    fn reference(&self, reference: &Reference) -> String {
        // `\eqref` is for equations: it writes the parentheses upright in a slanted text, too.
        let is_equation = |found: &Block| {
            found.attrs.label.as_ref() == Some(&reference.label) && matches!(found.kind, BlockKind::Equation(_))
        };
        if reference.form == ReferenceForm::Parens && !self.document.blocks().iter().any(is_equation) {
            let number = Reference { form: ReferenceForm::Number, ..reference.clone() };
            return format!("({})", reference_command(&number));
        }
        if reference.form == ReferenceForm::Page || self.layout.latex_class.journal().latex.bare_headings == 0 {
            return reference_command(reference);
        }
        let (label, document) = (&reference.label, self.document);
        let title = document.blocks().iter().find_map(|found| match &found.kind {
            BlockKind::Heading(heading) if found.attrs.label.as_ref() == Some(label) => Some(&heading.text),
            _ => None,
        });
        // The words of the title are enough: it may itself hold a cross-reference.
        title.map_or_else(
            || reference_command(reference),
            |title| format!("\\hyperref[{label}]{{{}}}", escape(&bookmark(title))),
        )
    }
}

/// What is said before and after an entry cited, as `natbib` reads it: `[before][after]`; a lone `[text]` is
/// what comes after.
fn around(item: &CitationItem) -> String {
    match (item.prefix.is_empty(), item.locator.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!("[{}]", escape(&item.locator)),
        (false, _) => format!("[{}][{}]", escape(&item.prefix), escape(&item.locator)),
    }
}

/// A cross-reference: `\autoref` writes the word and the number ("Figure 2").
fn reference_command(reference: &Reference) -> String {
    let command = match reference.form {
        ReferenceForm::Full => "autoref",
        ReferenceForm::Number => "ref",
        ReferenceForm::Parens => "eqref",
        ReferenceForm::Page => "pageref",
    };
    format!("\\{command}{{{}}}", reference.label)
}

/// An entry of the index, for `\index`: the levels are joined by `!`, and the
/// characters `makeindex` reads as commands are quoted with `"`.
fn index_entry(levels: &[String]) -> String {
    let quoted = |level: &String| {
        let mut out = String::new();
        for character in escape(level).chars() {
            if matches!(character, '!' | '@' | '|' | '"') {
                out.push('"');
            }
            out.push(character);
        }
        out
    };
    levels.iter().map(quoted).collect::<Vec<String>>().join("!")
}

/// A color as `xcolor` reads it with `[HTML]`: `1A2B3C`.
fn hex(color: decker_text::Color) -> String {
    color.to_hex().trim_start_matches('#').to_uppercase()
}

/// An address for `\href`: the characters LaTeX would read as commands are escaped;
/// `hyperref` takes the backslash off again.
fn address(link: &str) -> String {
    let mut out = String::new();
    for character in link.chars() {
        if matches!(character, '%' | '#' | '&' | '_' | '{' | '}') {
            out.push('\\');
        }
        out.push(character);
    }
    out
}
