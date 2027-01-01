//! The blocks of a document as LaTeX: paragraphs, headings, lists, formulas, theorems,
//! and the lists a document prints (contents, entries cited…). Figures, tables and code
//! are in `floats`.

use decker_doc::{from_inside, Block, BlockAttrs, BlockKind, Diagnostic, Heading, ListItem, Listing, Place, Theorem};
use decker_text::{Change, InlineKind, Text};
use decker_typeset::printed_quotes;

use super::equations::starts_lettered;
use super::{escape, Writer};
use crate::answers;

/// The names, without their ending, no chapter can have: those of the files of the export itself.
const OWN_NAMES: [&str; 2] = ["main", "notations"];

/// The commands of the headings, from the first level.
pub(super) const HEADINGS: [&str; 6] =
    ["chapter", "section", "subsection", "subsubsection", "paragraph", "subparagraph"];

impl Writer<'_> {
    /// The body of the document: every block, then the entries cited when the document
    /// cites some and does not say where to list them.
    pub(super) fn body(&mut self) -> String {
        let document = self.document;
        let mut out = String::new();
        let mut written = 0;
        if self.layout.page.letter {
            written = decker_doc::before_subject(document.blocks());
            self.blocks(&document.blocks()[..written], &mut out);
            out.push_str(&self.subject());
        }
        for (name, blocks) in document.exported_chapters(&OWN_NAMES) {
            self.blocks(&document.blocks()[written..blocks.start], &mut out);
            self.opener.clear();
            let start = out.len();
            self.blocks(&document.blocks()[blocks.clone()], &mut out);
            // What starts the main matter or the appendices is for all that follows: it stays in main.tex.
            let opener = if out[start..].starts_with(&self.opener) { self.opener.len() } else { 0 };
            self.chapters.push((name, start + opener..out.len()));
            written = blocks.end;
        }
        self.blocks(&document.blocks()[written..], &mut out);
        if self.cited && !self.listed {
            out.push_str(&self.bibliography());
            out.push_str("\n\n");
        }
        out
    }

    /// Writes blocks one after the other, a blank line after each. A block that holds
    /// others (a theorem and its paragraphs, the items of a list) is written with them:
    /// they follow it in the document, marked as continuing it.
    fn blocks(&mut self, blocks: &[Block], out: &mut String) {
        let mut index = 0;
        while index < blocks.len() {
            let block = &blocks[index];
            // A section in another language is one environment, not one for each of its paragraphs.
            let section = self.in_one_language(&blocks[index..]);
            if section > 1 {
                let inside = &blocks[index..index + section];
                let written = self.in_block_language(block, |writer| {
                    let mut out = String::new();
                    writer.blocks(inside, &mut out);
                    out.trim_end().to_string()
                });
                out.push_str(&written);
                out.push_str("\n\n");
                index += section;
                continue;
            }
            // What is counted apart has rows of its own.
            let apart = |one: &Block| self.numbers.letters.get(one.id);
            let row = decker_doc::row_length(&blocks[index..]);
            let row = blocks[index..index + row].iter().take_while(|one| apart(one) == apart(block)).count();
            if row > 1 || starts_lettered(block) || self.numbers.ranks.contains_key(&block.id) {
                out.push_str(&self.equations(&blocks[index..index + row]));
                index += row;
                continue;
            }
            let mut end = index + 1;
            let list = matches!(block.kind, BlockKind::ListItem(_));
            // A list is its items, whatever their level, and what continues them.
            while end < blocks.len()
                && (blocks[end].attrs.continues && block.kind.holds_blocks()
                    || (list && matches!(blocks[end].kind, BlockKind::ListItem(_))))
            {
                end += 1;
            }
            let written = if list {
                self.list(&blocks[index..end])
            } else if removed(&block.attrs) {
                String::new()
            } else {
                self.placed(block, |writer| {
                    writer.in_block_language(block, |writer| {
                        writer.counted(block, |writer| writer.block(block, &blocks[index + 1..end]))
                    })
                })
            };
            if !written.is_empty() {
                out.push_str(&written);
                // What a blank line separates from a formula is a new paragraph to LaTeX, which pushes it in. On the
                // pages the text goes on after a formula, a list or a quotation: so it does here, without one.
                let goes_on = matches!(
                    block.kind,
                    BlockKind::Equation(_) | BlockKind::ListItem(_) | BlockKind::Quote(_) | BlockKind::Theorem(_)
                ) && blocks.get(end).is_some_and(is_text);
                out.push_str(if goes_on { "\n" } else { "\n\n" });
            }
            index = end;
        }
    }

    /// What `write` gives for a block that may start a part counted apart: then in the environment that counts so, when
    /// something in it has a number. The entries of the text are cited before, for the numbers they have without it.
    pub(super) fn counted(&mut self, block: &Block, write: impl FnOnce(&mut Self) -> String) -> String {
        let letter = self.numbers.letters.get(block.id).filter(|_| !self.in_apart).map(String::from);
        let Some(letter) = letter else { return write(self) };
        self.in_apart = true;
        let written = write(self);
        self.in_apart = false;
        let cites = written.contains("\\cite");
        let first = if cites { std::mem::take(&mut self.cited_first).join(",") } else { String::new() };
        let first = if first.is_empty() { first } else { format!("\\nocite{{{first}}}\n") };
        let has_numbers = ["\\begin{", "\\footnote", "\\caption"].iter().any(|sign| written.contains(sign));
        // A solution has an environment of its own, which counts apart too.
        if block.kind.is_solution() && self.solution_letter.as_ref() == Some(&letter) || !has_numbers {
            return first + &written;
        }
        self.has_apart = true;
        format!("{first}\\begin{{apart}}{{{}}}\n{}\n\\end{{apart}}", escape(&letter), written.trim_end())
    }

    /// One block, with the blocks that belong to it.
    fn block(&mut self, block: &Block, inside: &[Block]) -> String {
        let label = label(&block.attrs);
        match &block.kind {
            BlockKind::Paragraph(paragraph) => format!("{}{label}", self.text(&paragraph.text, block.id)),
            BlockKind::Heading(heading) => self.heading(block, heading),
            // Lists are written by `list`; an item met alone is a list of one.
            BlockKind::ListItem(_) => self.list(std::slice::from_ref(block)),
            BlockKind::Equation(equation) => self.equation(block, equation),
            BlockKind::Figure(figure) => self.figure(block, figure),
            BlockKind::Table(table) => self.table(block, table),
            BlockKind::Code(code) => self.code(block, code),
            BlockKind::Theorem(theorem) => self.theorem(block, theorem, inside),
            BlockKind::Quote(quote) => {
                let text = self.text(&quote.text, block.id);
                format!("\\begin{{quote}}\n{}\\end{{quote}}", self.with_inside(text, inside))
            }
            BlockKind::Styled(styled) => {
                // A style of one's own is a matter of layout, which LaTeX is not told:
                // the name stays as a comment for whoever wants to give it a meaning.
                let text = self.text(&styled.text, block.id);
                if let Some(part) = decker_doc::letter_part(block).filter(|_| self.layout.page.letter) {
                    let text = self.with_inside(text, inside);
                    return self.letter_part(part, text.trim_end());
                }
                format!("% style: {}\n{}", styled.style.replace('\n', " "), self.with_inside(text, inside).trim_end())
            }
            BlockKind::Answer(answer) => {
                self.answers.extend(answers::macro_of(answer.form));
                answers::written(answer, answer.points_said(&self.language).as_deref())
            }
            BlockKind::PageBreak => String::from("\\newpage"),
            BlockKind::Listing(listing) => self.listing(block, *listing),
            BlockKind::Raw(raw) => {
                if raw.latex.is_empty() && !raw.typst.is_empty() {
                    let message = "A block of raw Typst has no LaTeX form: it was left out.";
                    self.diagnostics.push(Diagnostic::warning("latex.raw", Place::Block(block.id), message));
                }
                raw.latex.clone()
            }
        }
    }

    /// A first paragraph, then the blocks that belong to the same block, each ended by a
    /// line break so that an `\end{…}` can follow.
    fn with_inside(&mut self, first: String, inside: &[Block]) -> String {
        let mut out = format!("{first}\n");
        if !inside.is_empty() {
            out.push('\n');
            let mut rest = String::new();
            self.blocks(&from_inside(inside), &mut rest);
            out.push_str(rest.trim_end());
            out.push('\n');
        }
        out
    }

    /// A heading: `\section{…}`, with a star when it is not numbered.
    fn heading(&mut self, block: &Block, heading: &Heading) -> String {
        // Without chapters, the first level is the section.
        let rank = usize::from(heading.level.max(1)) - usize::from(self.layout.headings.chapters);
        // Some classes number no heading, and stop at a star, at a deeper level, at an appendix.
        let bare = self.layout.latex_class.journal().latex.bare_headings;
        let deepest = if bare > 0 { bare } else { HEADINGS.len() - 1 };
        let command = HEADINGS[rank.min(deepest)];
        let mut out = String::new();
        if self.front && block.kind.starts_main_matter() {
            self.front = false;
            // The pages before keep their Roman numbers only when a new page starts first.
            let right = self.layout.page.two_sided && self.layout.headings.chapters;
            let page = if right { "cleardoublepage" } else { "clearpage" };
            out.push_str(&format!("\\{page}\n\\pagenumbering{{arabic}}\n\n"));
        }
        if heading.appendix && !self.appendix && bare == 0 {
            // From here on LaTeX numbers the headings with letters.
            self.appendix = true;
            out.push_str("\\appendix\n\n");
        }
        if self.opener.is_empty() {
            self.opener.clone_from(&out);
        }
        let star = if heading.numbered && !self.in_apart || bare > 0 { "" } else { "*" };
        let mut title = self.text(&heading.text, block.id);
        if heading.text.inlines().iter().any(|inline| matches!(inline.kind, InlineKind::Math(_))) {
            // The bookmarks of the PDF are plain letters: some commands of a formula (`\bm`) stop LaTeX there.
            title = format!("\\texorpdfstring{{{title}}}{{{}}}", escape(&bookmark(&heading.text)));
        }
        out.push_str(&format!("\\{command}{star}{{{title}}}{}", label(&block.attrs)));
        if !star.is_empty() && heading.level <= 3 && self.heads_say_headings() {
            // LaTeX tells the running heads of numbered sections only.
            let words = escape(&bookmark(&heading.text));
            out.push_str(&format!("\n\\headingmark{{{}}}{{}}{{{words}}}", heading.level.max(1)));
        }
        out
    }

    /// A theorem, a proof…: an environment named after its kind, which the preamble
    /// declares.
    fn theorem(&mut self, block: &Block, theorem: &Theorem, inside: &[Block]) -> String {
        self.packages.insert("amsthm");
        let environment = environment_name(&theorem.kind, &self.layout.latex_class.journal().latex.defines);
        self.theorems.insert(theorem.kind.clone());
        let name = escape(&printed_quotes(&theorem.name, &self.language));
        let name = if name.is_empty() { name } else { format!("[{name}]") };
        let text = self.text(&theorem.text, block.id);
        let body = self.with_inside(text, inside);
        format!("\\begin{{{environment}}}{name}{}\n{body}\\end{{{environment}}}", label(&block.attrs))
    }

    /// One of the lists a document prints.
    fn listing(&mut self, block: &Block, listing: Listing) -> String {
        match listing {
            Listing::Contents => String::from("\\tableofcontents"),
            Listing::Figures => String::from("\\listoffigures"),
            Listing::Tables => String::from("\\listoftables"),
            Listing::Codes => {
                self.packages.insert("listings");
                String::from("\\lstlistoflistings")
            }
            Listing::Credits => {
                let text = Text::plain(&self.layout.words.credits);
                let title = self.heading(block, &Heading { text, numbered: false, ..Heading::default() });
                let lines = crate::credits::listed(self.document, &self.layout);
                let lines: String = lines.iter().map(|line| format!("{}\\par\n", self.text(line, block.id))).collect();
                format!("{title}\n\n{{\\parindent=0pt\\raggedright\n{lines}}}")
            }
            Listing::Index => {
                self.packages.insert("makeidx");
                String::from("\\printindex")
            }
            // `notations.tex` defines both commands; without notations there is nothing
            // to list.
            Listing::Symbols if self.notations.is_some() => String::from("\\notationnomenclature\n\\printnomenclature"),
            Listing::Acronyms if self.notations.is_some() => String::from("\\notationacronyms"),
            Listing::Symbols | Listing::Acronyms => String::new(),
            Listing::Bibliography => self.bibliography(),
        }
    }

    /// The command that prints the entries cited, from the files the document names.
    fn bibliography(&mut self) -> String {
        self.listed = true;
        let files = &self.document.meta.bibliography;
        if files.is_empty() {
            return String::new();
        }
        // BibTeX wants the names without `.bib`.
        let names: Vec<&str> = files.iter().map(|file| file.trim_end_matches(".bib")).collect();
        let listing = format!("\\bibliography{{{}}}", names.join(","));
        // A journal's style is named here, where its template names it: some classes
        // (`amsart`) do not take it in the preamble. A document without a class of its
        // own has it named in the preamble, with natbib.
        let class = &self.layout.latex_class;
        let style = &class.journal().bibliography.latex;
        if class.name.is_empty() || style.is_empty() {
            listing
        } else {
            format!("\\bibliographystyle{{{style}}}\n{listing}")
        }
    }

    /// The items of a list and what continues them. The document keeps the items one
    /// after the other with their level; LaTeX wants lists inside lists.
    fn list(&mut self, blocks: &[Block]) -> String {
        let mut items = Vec::new();
        let mut index = 0;
        while index < blocks.len() {
            let block = &blocks[index];
            let mut end = index + 1;
            while end < blocks.len() && blocks[end].attrs.continues {
                end += 1;
            }
            if let (BlockKind::ListItem(item), false) = (&block.kind, removed(&block.attrs)) {
                let written = self.placed(block, |writer| {
                    let content = writer.counted(block, |writer| {
                        let text = writer.in_item_language(block, |writer| {
                            format!("{}{}", writer.text(&item.text, block.id), label(&block.attrs))
                        });
                        writer.with_inside(text, &blocks[index + 1..end])
                    });
                    format!("\\item {}\n", content.trim_end_matches('\n'))
                });
                items.push(Item { item: item.clone(), written });
            }
            index = end;
        }
        let lowest = items.iter().map(|item| item.item.level).min().unwrap_or(0);
        let mut out = String::new();
        nest(&items, &mut 0, lowest, 0, &mut out);
        out.trim_end().to_string()
    }
}

/// Whether a block is a paragraph with something in it, in the language around.
fn is_text(block: &Block) -> bool {
    matches!(&block.kind, BlockKind::Paragraph(paragraph) if !paragraph.text.is_empty())
        && !removed(&block.attrs)
        && block.attrs.language.is_none()
}

/// An item of a list, written.
struct Item {
    /// The item: its level, whether it is numbered.
    item: ListItem,
    /// `\item`, its text and the blocks that belong to it, as LaTeX, ended by a line break.
    written: String,
}

/// Writes lists of the items from `next` on that are at `level` or deeper, and moves
/// `next` past them. `numbered` counts the numbered lists this one is inside of: LaTeX
/// names their counters `enumi`, `enumii`…
///
/// Items of one kind (numbered or not) that follow each other at the same level make
/// one list; deeper items go in a list inside the item before them.
fn nest(items: &[Item], next: &mut usize, level: u8, numbered: usize, out: &mut String) {
    const COUNTERS: [&str; 4] = ["enumi", "enumii", "enumiii", "enumiv"];
    let pad = "  ".repeat(usize::from(level));
    while *next < items.len() && items[*next].item.level >= level {
        let (ordered, start) = (items[*next].item.ordered, items[*next].item.start);
        let environment = if ordered { "enumerate" } else { "itemize" };
        out.push_str(&format!("{pad}\\begin{{{environment}}}\n"));
        if let (true, Some(start), Some(counter)) = (ordered, start, COUNTERS.get(numbered)) {
            // The counter holds the number of the item before the next one.
            out.push_str(&format!("{pad}\\setcounter{{{counter}}}{{{}}}\n", start.saturating_sub(1)));
        }
        let inner = numbered + usize::from(ordered);
        let mut first = true;
        while *next < items.len() && items[*next].item.level >= level {
            let item = &items[*next];
            if item.item.level > level {
                // Deeper than the list with no item above it: a list in an item of its own.
                out.push_str(&format!("{pad}\\item\n"));
                nest(items, next, level + 1, inner, out);
                continue;
            }
            // Another kind of list, or a number to start again from, ends this list.
            if item.item.ordered != ordered || (!first && item.item.start.is_some()) {
                break;
            }
            first = false;
            out.push_str(&format!("{pad}{}", item.written));
            *next += 1;
            if *next < items.len() && items[*next].item.level > level {
                nest(items, next, level + 1, inner, out);
            }
        }
        out.push_str(&format!("{pad}\\end{{{environment}}}\n"));
    }
}

/// Whether a tracked change removed the block: it is then left out.
pub(super) fn removed(attrs: &BlockAttrs) -> bool {
    attrs.revision.as_ref().is_some_and(|revision| revision.change == Change::Deleted)
}

/// The `\label` of a block; empty when it has none.
pub(super) fn label(attrs: &BlockAttrs) -> String {
    attrs.label.as_ref().map(|label| format!("\\label{{{label}}}")).unwrap_or_default()
}

/// The name of the environment of a kind of theorem: its letters only, since LaTeX
/// names are made of letters. `defined` are the environments the class has itself. A case is
/// `onecase` in the other classes: those of the physicists and the astronomers have a command `\case`.
pub(super) fn environment_name(kind: &str, defined: &[String]) -> String {
    let letters: String = kind.chars().filter(char::is_ascii_alphabetic).collect();
    if letters.is_empty() {
        String::from("theorem")
    } else if letters.eq_ignore_ascii_case("case") && !defined.iter().any(|name| name == "case") {
        String::from("onecase")
    } else {
        letters.to_lowercase()
    }
}

/// The words of a heading for the bookmarks of the PDF: a formula as it is typed.
pub(super) fn bookmark(text: &Text) -> String {
    let words = text.inlines().iter().map(|inline| match &inline.kind {
        InlineKind::Run(run) => run.text.as_str(),
        InlineKind::Math(math) => math.source.as_str(),
        _ => "",
    });
    words.collect()
}
