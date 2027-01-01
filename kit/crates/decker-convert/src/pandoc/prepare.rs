//! The copy of a document that pandoc reads as it is: TeX math, tracked changes accepted,
//! no comments, acronyms as words, no index marks.
//!
//! `mod.rs` says why a copy, and what differs in it. [`Preparer::document`] makes it: `block` for
//! each block, [`Preparer::text`] for each text in one, and a function for each element that changes
//! (`formula`, `acronym`). What pandoc cannot be told is added to the warnings with its place, and
//! the export goes on.

use std::collections::BTreeSet;

use decker_doc::{
    AnswerSpace, Block, BlockAttrs, BlockKind, CreditPlace, Diagnostic, Document, Equation, Figure, Heading,
    InSentence, Listing, Metadata, Paragraph, Place, Raw,
};
use decker_science::notations::NotationSet;
use decker_text::{Acronym, AcronymForm, Change, CharStyle, Inline, InlineKind, Math, Note, Run, Text};

use super::labels::Labels;

/// The extensions of the pictures pandoc can put in what it writes. A decker drawing or
/// a Typst source is not one of them.
const PICTURES: [&str; 11] = ["png", "jpg", "jpeg", "gif", "svg", "pdf", "eps", "webp", "tif", "tiff", "bmp"];

/// What is gathered while the copy is made.
pub(super) struct Preparer<'a> {
    /// The notations of the document, if it has some.
    notations: Option<&'a NotationSet>,
    /// What is known of the pictures of the document.
    meta: &'a Metadata,
    /// The language of the document, for the forms of its acronyms.
    language: &'a str,
    /// The language of the block being prepared, when it has one of its own.
    block_language: Option<String>,
    /// The LaTeX packages the formulas need beyond those pandoc always loads, for the
    /// header when the Markdown is turned into LaTeX.
    pub packages: BTreeSet<&'static str>,
    /// Whether the document prints its table of contents somewhere.
    pub contents: bool,
    /// Whether a listing of code has a caption.
    pub listings: bool,
    /// The labels, and what they stand for.
    pub labels: Labels,
    /// What could not be written as it is.
    pub diagnostics: Vec<Diagnostic>,
}

impl<'a> Preparer<'a> {
    /// A preparer for a document, with its notations.
    pub fn new(notations: Option<&'a NotationSet>, document: &'a Document) -> Preparer<'a> {
        Preparer {
            notations,
            meta: &document.meta,
            language: &document.meta.language,
            block_language: None,
            packages: BTreeSet::new(),
            contents: false,
            listings: false,
            labels: Labels::of(document),
            diagnostics: Vec::new(),
        }
    }

    /// The copy of the blocks of `document`, in a document of its own that has no title
    /// block, no layout and no comments.
    ///
    /// A block a tracked change removed is left out, and with it the blocks that belong
    /// to it (the paragraphs of a removed theorem).
    pub fn document(&mut self, document: &Document) -> Document {
        let mut copy = Document::new();
        // How deep the block being left out is: what it holds goes with it.
        let mut dropping: Option<u8> = None;
        for block in document.blocks() {
            if dropping.is_some_and(|depth| block.attrs.depth() > depth) {
                continue;
            }
            let removed = block.attrs.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted);
            dropping = (removed && block.kind.holds_blocks()).then_some(block.attrs.depth());
            if removed {
                continue;
            }
            if let BlockKind::Listing(Listing::Credits) = &block.kind {
                self.credit_list(document, &mut copy);
                continue;
            }
            if let BlockKind::Answer(answer) = &block.kind {
                self.answer(block, answer, &mut copy);
                continue;
            }
            let (attrs, mut kind) = self.block(block);
            if let (true, BlockKind::Heading(heading)) = (self.labels.is_apart(block), &mut kind) {
                heading.numbered = false;
            }
            // `usize::MAX` puts the block at the end.
            copy.insert(usize::MAX, attrs, kind);
        }
        copy
    }

    /// The points of a question, and the space for its answer, which only LaTeX can draw.
    fn answer(&mut self, block: &Block, answer: &AnswerSpace, copy: &mut Document) {
        let inside =
            || BlockAttrs { continues: block.attrs.continues, deeper: block.attrs.deeper, ..BlockAttrs::default() };
        let language = block.attrs.language.as_deref().unwrap_or(self.language);
        if let Some(points) = answer.points_said(language) {
            copy.insert(usize::MAX, inside(), BlockKind::Paragraph(Paragraph { text: Text::plain(&points) }));
        }
        let latex = crate::answers::spelled_out(answer);
        if !latex.is_empty() {
            copy.insert(usize::MAX, inside(), BlockKind::Raw(Raw { latex, ..Raw::default() }));
            // Said once.
            if self.diagnostics.iter().all(|one| one.code != "pandoc.answer") {
                let message = String::from("Pandoc draws the answer spaces in LaTeX and PDF only.");
                self.warn(
                    "pandoc.answer",
                    &Place::Block(block.id),
                    message,
                    "Export to Word from decker to have them there.",
                );
            }
        }
    }

    /// The credits of the pictures, a paragraph each under their title: pandoc has no such list.
    fn credit_list(&mut self, document: &Document, copy: &mut Document) {
        let text = Text::plain(&self.labels.words.credits);
        copy.push(BlockKind::Heading(Heading { text, numbered: false, ..Heading::default() }));
        let layout = decker_layout::resolve(&document.layout, &document.meta.language);
        for text in crate::credits::listed(document, &layout) {
            copy.push(BlockKind::Paragraph(Paragraph { text }));
        }
    }

    /// Puts the credit printed under each picture at the end of the caption: the only words Markdown has under a
    /// picture.
    fn credits(&self, figure: &mut Figure) {
        let alone = figure.pictures.len() == 1;
        for picture in &mut figure.pictures {
            let Some(credit) = crate::credits::shown(self.meta, picture) else { continue };
            picture.credit = CreditPlace::Hidden;
            let caption = if alone { &mut figure.caption } else { &mut picture.caption };
            caption.append(Text::plain(if caption.is_empty() { "" } else { " (" }));
            let closed = !caption.is_empty();
            caption.append(credit);
            caption.append(Text::plain(if closed { ")" } else { "" }));
        }
    }

    /// The copy of one block. Only its label, its language and the blocks it is inside of
    /// are kept of its attributes: the others are layout, or a tracked change.
    fn block(&mut self, block: &Block) -> (BlockAttrs, BlockKind) {
        let attrs = BlockAttrs {
            label: block.attrs.label.as_ref().map(|label| self.labels.name(label)),
            continues: block.attrs.continues,
            deeper: block.attrs.deeper,
            language: block.attrs.language.clone(),
            ..BlockAttrs::default()
        };
        let place = Place::Block(block.id);
        self.block_language = block.attrs.language.clone();
        if let BlockKind::Equation(equation) = &block.kind {
            let (mut attrs, mut kind) = self.equation(attrs, equation, &place);
            if let (Some(number), BlockKind::Equation(equation)) = (self.labels.apart(block), &mut kind) {
                equation.source.push_str(&format!(" \\tag{{{}}}", number.text));
                attrs.label = None;
            }
            return (attrs, kind);
        }
        self.check(&block.kind, &place);
        let mut kind = block.kind.clone();
        if let BlockKind::Figure(figure) = &mut kind {
            self.credits(figure);
        }
        self.for_crossref(block, &mut kind);
        if let Some(number) = self.labels.apart(block) {
            let caption = match &mut kind {
                BlockKind::Figure(figure) => Some(&mut figure.caption),
                BlockKind::Table(table) => Some(&mut table.caption),
                BlockKind::Code(code) => Some(&mut code.caption),
                _ => None,
            };
            if let Some(caption) = caption {
                let look = self.labels.layout.caption(&number.key);
                let name = look.name(&number.text);
                let mut named = Text::plain(&if caption.is_empty() { name } else { look.head(&number.text) });
                named.append(std::mem::take(caption));
                *caption = named;
            }
        }
        for part in kind.parts() {
            if let Some(text) = kind.text_mut(&part) {
                // `std::mem::take` moves the text out and leaves an empty one in its place,
                // so that it can be given away and its copy put back.
                *text = self.text(std::mem::take(text), &place);
            }
        }
        if let (BlockKind::Theorem(was), BlockKind::Theorem(theorem)) = (&block.kind, &mut kind) {
            let heading = self.labels.theorem_heading(block, was);
            let text = std::mem::take(&mut theorem.text).into_inlines();
            // A text that starts in the same style would join the heading: it goes on a line of its own.
            let style = |inline: &Inline| match &inline.kind {
                InlineKind::Run(run) => Some((run.style.bold, run.style.italic)),
                _ => None,
            };
            let joins = text.first().is_some_and(|first| style(first) == style(&heading));
            let heading = [
                heading,
                if joins { Inline::new(InlineKind::LineBreak) } else { Inline::run(" ", CharStyle::default()) },
            ];
            theorem.text = Text::from_inlines(heading.into_iter().chain(text).collect());
        }
        (attrs, kind)
    }

    /// Writes what is around the texts of a block as pandoc-crossref has it.
    fn for_crossref(&mut self, block: &Block, kind: &mut BlockKind) {
        match kind {
            BlockKind::Figure(figure) => {
                for label in figure.pictures.iter_mut().filter_map(|picture| picture.label.as_mut()) {
                    *label = self.labels.name(label);
                }
            }
            BlockKind::Table(table) => {
                table.merges.clear();
                table.header_rows = table.header_rows.min(1);
                table.columns.iter_mut().for_each(|column| column.width = None);
            }
            BlockKind::Code(code) => self.listings |= !code.caption.is_empty() || block.attrs.label.is_some(),
            BlockKind::Listing(list) => {
                let command = match list {
                    Listing::Figures => "\\listoffigures",
                    Listing::Tables => "\\listoftables",
                    Listing::Codes => "\\listoflistings",
                    _ => return,
                };
                // pandoc-crossref makes the list where this command is, whatever the output.
                *kind = BlockKind::Raw(Raw { latex: command.to_string(), ..Raw::default() });
            }
            _ => {}
        }
    }

    /// Notes what pandoc cannot be told of a block, which is written all the same.
    fn check(&mut self, kind: &BlockKind, place: &Place) {
        match kind {
            BlockKind::Figure(figure) => {
                for picture in &figure.pictures {
                    let extension = picture.source.rsplit_once('.').map(|(_, after)| after.to_lowercase());
                    if !extension.is_some_and(|extension| PICTURES.contains(&extension.as_str())) {
                        let message = format!("Pandoc cannot show the picture {}.", picture.source);
                        let hint = "Convert the picture to PNG or SVG, then replace it in the figure.";
                        self.warn("pandoc.picture", place, message, hint);
                    }
                }
            }
            BlockKind::Table(table) if !table.merges.is_empty() => {
                let message = "Pandoc tables have no merged cells: merged cells were split.";
                self.warn("pandoc.merged-cells", place, message.to_string(), "");
            }
            BlockKind::Listing(Listing::Contents) => self.contents = true,
            _ => {}
        }
    }

    /// A text as pandoc reads it: tracked changes accepted, comments and index marks
    /// dropped, formulas in TeX, acronyms as words. Notes are prepared in the same way.
    pub fn text(&mut self, text: Text, place: &Place) -> Text {
        let mut inlines = Vec::new();
        // The language of each element: a formula or an acronym takes its passage's.
        let languages: Vec<Option<String>> = text.languages().into_iter().map(|one| one.map(String::from)).collect();
        let said = {
            let whole = self.block_language.as_deref().unwrap_or(self.language);
            InSentence::of(&text, whole, &|label| self.labels.numbers.labels.get(label), &self.labels.layout)
        };
        let mut at = 0;
        for (inline, language) in text.into_inlines().into_iter().zip(languages) {
            let here_at = at;
            at += inline.len();
            if inline.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted) {
                continue;
            }
            let here = language.or_else(|| self.block_language.clone());
            let kind = match inline.kind {
                InlineKind::Math(math) => self.inline_math(&math.source, here.as_deref(), place),
                InlineKind::Note(note) => InlineKind::Note(Note { content: self.text(note.content, place) }),
                InlineKind::IndexMark(_) => continue,
                InlineKind::Reference(_) => {
                    let (kinds, warning) = self.labels.reference(said.pieces(here_at), place);
                    self.diagnostics.extend(warning);
                    inlines.extend(kinds.into_iter().map(Inline::new));
                    continue;
                }
                InlineKind::Run(mut run) => {
                    run.text = said.letters(&run.text, here_at, "").into_owned();
                    InlineKind::Run(run)
                }
                InlineKind::Acronym(acronym) => self.acronym(&acronym, here.as_deref(), place),
                // Anything else is written by pandoc as decker writes it.
                other => other,
            };
            // `Inline::new` gives the element no tracked change and no comment.
            inlines.push(Inline::new(kind));
        }
        Text::from_inlines(inlines)
    }

    /// A formula in a line, in TeX; its Typst source in a code span when it cannot be
    /// converted.
    fn inline_math(&mut self, source: &str, language: Option<&str>, place: &Place) -> InlineKind {
        match self.formula(source, language) {
            Ok(converted) => InlineKind::Math(Math { source: converted.latex }),
            Err(why) => {
                self.unconverted(place, &why);
                InlineKind::Run(Run { text: source.replace('\n', " "), style: code() })
            }
        }
    }

    /// A displayed formula, in TeX; its Typst source in a code span, in a paragraph,
    /// when it cannot be converted.
    fn equation(&mut self, attrs: BlockAttrs, equation: &Equation, place: &Place) -> (BlockAttrs, BlockKind) {
        let language = self.block_language.clone();
        let converted = match self.formula(&equation.source, language.as_deref()) {
            Ok(converted) => converted,
            Err(why) => {
                self.unconverted(place, &why);
                let text = Text::styled(&equation.source.replace('\n', " "), code());
                // A paragraph has no label to give: what referred to the formula will say
                // so in pandoc-crossref's way.
                let attrs = BlockAttrs { label: None, ..attrs };
                return (attrs, BlockKind::Paragraph(Paragraph { text }));
            }
        };
        // Several lines go in an environment of their own inside `$$`: `aligned` when
        // they are aligned at a point, `gathered` when only one under the other.
        let inside = match (converted.aligned, converted.multiline) {
            (true, _) => Some("aligned"),
            (false, true) => Some("gathered"),
            (false, false) => None,
        };
        let source = match inside {
            Some(environment) => format!("\\begin{{{environment}}}\n{}\n\\end{{{environment}}}", converted.latex),
            None => converted.latex,
        };
        // A formula has a number when it has a label: `{.unnumbered}` would be printed.
        let attrs = BlockAttrs { label: attrs.label.filter(|_| equation.numbered), ..attrs };
        (attrs, BlockKind::Equation(Equation { source, numbered: true, ..Equation::default() }))
    }

    /// Converts a formula from Typst to TeX math, the names of the notations becoming
    /// the commands the file defines at its top. In a passage in `language` (`None`: the
    /// document's), the notations whose symbol differs there are written out with that
    /// language's symbol, since the commands at the top are the document's. Notes the
    /// packages it needs.
    ///
    /// # Errors
    ///
    /// A sentence saying what TeX cannot be told, or which name is unknown.
    fn formula(&mut self, source: &str, language: Option<&str>) -> Result<crate::math::latex::Converted, String> {
        let arguments = |name: &str| crate::notation_latex::arguments_in(self.notations, name);
        let source = crate::math::latex::of_language(source, language.unwrap_or(self.language));
        let mut converted = crate::math::latex::convert(&source, &arguments).map_err(|error| error.to_string())?;
        if let Some(set) = self.notations {
            let (here, document) = (set.language_at(language, self.language), set.language_at(None, self.language));
            converted.latex = crate::notation_latex::in_language(set, &converted.latex, here, document);
        }
        // Pandoc's LaTeX template loads these two itself.
        let extra = converted.packages.iter().filter(|package| !matches!(**package, "amsmath" | "amssymb"));
        self.packages.extend(extra);
        Ok(converted)
    }

    /// Reports a formula that could not be converted.
    fn unconverted(&mut self, place: &Place, why: &str) {
        let message = format!("Could not convert a formula to TeX math: {why}");
        let hint = "The Typst source is in the exported file, as code. Rewrite it by hand.";
        self.warn("pandoc.formula", place, message, hint);
    }

    /// An acronym as words: its short form, its long form when the text asks for it, or
    /// its key when the notations do not have it.
    fn acronym(&mut self, acronym: &Acronym, language: Option<&str>, place: &Place) -> InlineKind {
        let found = self.notations.and_then(|set| {
            let known = set.acronyms.iter().find(|known| known.name == acronym.key)?;
            // The forms of the language of the place; the Typst spelling of a form is its
            // plain words.
            let here = set.language_at(language, self.language);
            let short = set.text_in(&known.short, here).map(|form| form.typst.clone());
            let long = set.text_in(&known.long, here).map(|form| form.typst.clone());
            short.map(|short| (short, long))
        });
        let text = match (found, acronym.form) {
            (None, _) => {
                let message =
                    format!("The acronym {} is not in the notations: the key is written instead.", acronym.key);
                self.warn("pandoc.acronym", place, message, "");
                acronym.key.clone()
            }
            (Some((_, Some(long))), AcronymForm::Long) => long,
            (Some((short, _)), AcronymForm::Plural) => format!("{short}s"),
            (Some((short, _)), _) => short,
        };
        // The words keep the language of their passage, when it is not their block's.
        let own = language.filter(|tag| Some(*tag) != self.block_language.as_deref()).map(String::from);
        let style = CharStyle { language: own, ..CharStyle::default() };
        InlineKind::Run(Run { text, style })
    }

    /// Adds a warning, with its hint when there is one.
    fn warn(&mut self, code: &'static str, place: &Place, message: String, hint: &str) {
        let diagnostic = Diagnostic::warning(code, place.clone(), message);
        self.diagnostics.push(if hint.is_empty() { diagnostic } else { diagnostic.with_hint(hint) });
    }
}

/// The style of a code span.
fn code() -> CharStyle {
    CharStyle { code: true, ..CharStyle::default() }
}
