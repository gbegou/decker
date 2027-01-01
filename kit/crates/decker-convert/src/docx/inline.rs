//! A text as the runs of a paragraph: words with their styles, line breaks, notes,
//! formulas, and the tracked changes and comments around them.
//!
//! Every run goes through [`Writer::run`], which puts it in a tracked change when the
//! text being written is one: `<w:ins>` around an inserted run, `<w:del>` around a
//! deleted one, whose text is then `<w:delText>`, as Word wants.
//!
//! ```xml
//! <w:ins w:id="7" w:author="Ana" w:date="2026-12-07T10:00:00Z">
//!   <w:r><w:t xml:space="preserve">wide</w:t></w:r>
//! </w:ins>
//! ```

use decker_doc::InSentence;
use decker_text::{Change, CharStyle, Inline, InlineKind, Revision, Script, Text};
use decker_typeset::with_printed_quotes;

use super::markup::{color, text, xml};
use super::Writer;
use crate::languages::{office, same, NO_PROOFING};

/// The fonts of code, in the order Word tries them.
const CODE_FONT: &str = "<w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Courier New\"/>";

/// The font of Arabic for a run that has some. The other letters keep that of their style.
fn arabic_font() -> String {
    format!("<w:rFonts w:cs=\"{}\"/>", decker_typeset::ARABIC_FONT)
}

impl Writer<'_> {
    /// The runs of a text, with the passages of its comments when it is in the body.
    pub(super) fn text(&mut self, text: &Text) -> String {
        let mut out = String::new();
        let whole = self.block_language.clone().unwrap_or_else(|| self.document.meta.language.clone());
        // Word changes the marks as they are typed, not those of a file it opens.
        let text = &*with_printed_quotes(text, &whole);
        let said = {
            let target_of = |label: &str| self.numbers.labels.get(label);
            InSentence::of(text, &whole, &target_of, &self.layout)
        };
        let mut at = 0;
        for (inline, language) in text.inlines().iter().zip(text.languages()) {
            self.atom_language = language.map(String::from);
            if !self.in_note {
                out.push_str(&self.marks.before(&inline.comments));
            }
            // A change of the element itself wins over one of its whole block.
            self.revision = inline.revision.clone().or_else(|| self.block_revision.clone());
            out.push_str(&self.inline(inline, &said, at));
            at += inline.len();
            self.revision = None;
            self.atom_language = None;
            if !self.in_note {
                out.push_str(&self.marks.after(&inline.comments));
            }
        }
        out
    }

    /// One element of a text, at the place `at` of it. `said` is how the text says its references.
    fn inline(&mut self, inline: &Inline, said: &InSentence, at: usize) -> String {
        match &inline.kind {
            InlineKind::Run(run) => self.styled(&said.letters(&run.text, at, ""), &run.style),
            InlineKind::Math(math) => self.inline_formula(&math.source),
            InlineKind::Note(note) => self.note(&note.content),
            InlineKind::Citation(citation) => self.citation(citation),
            InlineKind::Reference(_) => self.reference(said.pieces(at)),
            InlineKind::IndexMark(mark) => self.index_mark(&mark.entry),
            InlineKind::Acronym(acronym) => self.acronym(acronym),
            InlineKind::LineBreak => self.run("", "<w:br/>"),
        }
    }

    /// A run: its properties (the inside of `<w:rPr>`) and its content, in the tracked
    /// change being written if there is one.
    pub(super) fn run(&mut self, properties: &str, content: &str) -> String {
        let run = if properties.is_empty() {
            format!("<w:r>{content}</w:r>")
        } else {
            format!("<w:r><w:rPr>{properties}</w:rPr>{content}</w:r>")
        };
        match self.revision.clone() {
            Some(revision) => self.tracked(&revision, &run),
            None => run,
        }
    }

    /// Runs put in a tracked change: `w:ins`, or `w:del` with their text as deleted text.
    pub(super) fn tracked(&mut self, revision: &Revision, runs: &str) -> String {
        let id = self.next_id();
        let author = match revision.author.trim() {
            "" => "Unknown",
            author => author,
        };
        let date =
            if revision.date.is_empty() { String::new() } else { format!(" w:date=\"{}\"", xml(&revision.date)) };
        let head = format!("w:id=\"{id}\" w:author=\"{}\"{date}", xml(author));
        match revision.change {
            Change::Inserted => format!("<w:ins {head}>{runs}</w:ins>"),
            Change::Deleted => {
                let runs = runs
                    .replace("<w:t ", "<w:delText ")
                    .replace("</w:t>", "</w:delText>")
                    .replace("<w:instrText ", "<w:delInstrText ")
                    .replace("</w:instrText>", "</w:delInstrText>");
                format!("<w:del {head}>{runs}</w:del>")
            }
        }
    }

    /// A field: Word's instruction, and its result as runs, which Word shows until it
    /// computes the field again.
    pub(super) fn field(&mut self, instruction: &str, result: &str) -> String {
        let begin = self.run("", "<w:fldChar w:fldCharType=\"begin\"/>");
        let code = self.run("", &format!("<w:instrText xml:space=\"preserve\"> {} </w:instrText>", xml(instruction)));
        let separate = self.run("", "<w:fldChar w:fldCharType=\"separate\"/>");
        let end = self.run("", "<w:fldChar w:fldCharType=\"end\"/>");
        format!("{begin}{code}{separate}{result}{end}")
    }

    /// A run of words, unstyled but in the tracked change being written.
    pub(super) fn words(&mut self, words: &str) -> String {
        if words.is_empty() {
            return String::new();
        }
        let font = if words.chars().any(decker_typeset::is_arabic) { arabic_font() } else { String::new() };
        self.run(&font, &text(words))
    }

    /// Characters with their style. A link is a `HYPERLINK` field around them, which needs
    /// no relationship and so works in notes as well as in the body.
    pub(super) fn styled(&mut self, characters: &str, style: &CharStyle) -> String {
        let mut properties = self.run_properties(style);
        if !style.code && characters.chars().any(decker_typeset::is_arabic) {
            // After the style of the characters, if there is one: the order of the schema.
            let at =
                if properties.starts_with("<w:rStyle ") { properties.find("/>").map_or(0, |at| at + 2) } else { 0 };
            properties.insert_str(at, &arabic_font());
        }
        let mut content = String::new();
        // A tab is an element of its own in Word, not a character of `w:t`.
        for (rank, piece) in characters.split('\t').enumerate() {
            if rank > 0 {
                content.push_str("<w:tab/>");
            }
            if !piece.is_empty() {
                content.push_str(&text(piece));
            }
        }
        if content.is_empty() {
            return String::new();
        }
        let runs = self.run(&properties, &content);
        match &style.link {
            Some(link) => self.field(&format!("HYPERLINK \"{}\"", link.replace('"', "%22")), &runs),
            None => runs,
        }
    }

    /// The properties of characters, in the order of Word's schema.
    ///
    /// A run has one character style: a named style of the document's own first, else
    /// the style of links, else that of code; what then has no style of its own is
    /// written as direct formatting.
    fn run_properties(&self, style: &CharStyle) -> String {
        let mut out = String::new();
        let named = style.named.as_ref().map(|name| self.own.character_id(name));
        let link = style.link.is_some() && named.is_none();
        let code = style.code && named.is_none() && !link;
        if let Some(id) = &named {
            out.push_str(&format!("<w:rStyle w:val=\"{}\"/>", xml(id)));
        } else if link {
            out.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
        } else if code {
            out.push_str("<w:rStyle w:val=\"VerbatimChar\"/>");
        }
        if style.code && !code {
            out.push_str(CODE_FONT);
        }
        // Each switch is written when on, in the schema's order.
        let switches = [
            (style.bold, "<w:b/>"),
            (style.italic, "<w:i/>"),
            (style.small_caps, "<w:smallCaps/>"),
            (style.strike, "<w:strike/>"),
        ];
        for (on, element) in switches {
            if on {
                out.push_str(element);
            }
        }
        // The language of the words, besides the document's: "no proofing" is a switch
        // of its own, a language is written last.
        let language = style.language.as_ref().or(self.block_language.as_ref()).filter(|_| !style.code);
        let no_proofing = language.is_some_and(|tag| tag == NO_PROOFING);
        if no_proofing {
            out.push_str("<w:noProof/>");
        }
        if let Some(value) = style.color.and_then(decker_text::Paint::fixed) {
            out.push_str(&format!("<w:color w:val=\"{}\"/>", color(value)));
        }
        if style.underline {
            out.push_str("<w:u w:val=\"single\"/>");
        }
        if let Some(value) = style.highlight.and_then(decker_text::Paint::fixed) {
            // `w:highlight` knows sixteen colors only; a shading takes any.
            out.push_str(&format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{}\"/>", color(value)));
        }
        match style.script {
            Script::Superscript => out.push_str("<w:vertAlign w:val=\"superscript\"/>"),
            Script::Subscript => out.push_str("<w:vertAlign w:val=\"subscript\"/>"),
            Script::Normal => {}
        }
        let own = language.filter(|tag| !no_proofing && !same(tag, &self.document.meta.language));
        if let Some(tag) = own.and_then(|tag| office(tag)) {
            out.push_str(&format!("<w:lang w:val=\"{}\"/>", xml(&tag)));
        }
        out
    }

    /// A note: its content goes to the part of the notes, its mark stands here.
    fn note(&mut self, content: &Text) -> String {
        // The mark of a note counted apart is written, and Word does not count it.
        let mark = self.letter.clone().map(|letter| {
            let count = self.notes_apart.entry(letter.clone()).or_default();
            *count += 1;
            format!("{letter}{}", self.layout.notes.numeral.write(*count))
        });
        // The content is written as a text of its own: no comment is marked in it, and a
        // note added as a tracked change has all its content added too.
        let outer = (self.in_note, self.block_revision.take(), self.revision.clone());
        self.in_note = true;
        self.block_revision = outer.2.clone();
        let runs = self.text(content);
        // Assigning to a tuple of fields puts back the three values kept in `outer`.
        (self.in_note, self.block_revision, self.revision) = outer;
        self.notes.push((mark.clone(), runs));
        let (element, style) = if self.layout.notes.endnotes {
            ("endnoteReference", "EndnoteReference")
        } else {
            ("footnoteReference", "FootnoteReference")
        };
        let id = self.notes.len();
        let mark = match mark {
            Some(mark) => format!("<w:{element} w:customMarkFollows=\"1\" w:id=\"{id}\"/><w:t>{mark}</w:t>"),
            None => format!("<w:{element} w:id=\"{id}\"/>"),
        };
        self.run(&format!("<w:rStyle w:val=\"{style}\"/>"), &mark)
    }

    /// A formula in the line, as Office Math.
    ///
    /// Word cannot mark a formula as inserted or deleted: an inserted one is written as it
    /// is; a deleted one as its source, deleted, so that the co-author sees what went.
    pub(super) fn inline_formula(&mut self, source: &str) -> String {
        if self.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted) {
            return self.words(&format!("${source}$"));
        }
        match self.omml(source) {
            Ok(omml) => format!("<m:oMath>{omml}</m:oMath>"),
            Err(why) => {
                self.unwritten_formula(&why);
                self.run(CODE_FONT, &text(source))
            }
        }
    }
}
