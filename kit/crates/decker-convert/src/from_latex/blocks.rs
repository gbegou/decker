//! The body of a LaTeX document: paragraphs, headings, lists, theorems, formulas on
//! their own line. Figures, tables and code are in `floats`.

use decker_doc::{BlockAttrs, BlockKind, Equation, Heading, ListItem, Listing, Paragraph, Part, Quote, Theorem};
use decker_tex::{Command, Environment, Math, Node, NodeKind};
use decker_text::Text;

use super::{trimmed, Importer};

/// What surrounds the blocks being read: a list, a theorem, a quotation.
#[derive(Clone, Copy, Default)]
pub(super) struct Inside {
    /// Whether the next block continues the block before it (a second paragraph of an
    /// item, of a theorem): it is then marked so.
    pub continues: bool,
}

/// The environments every paper uses for its theorems, with the kind of each.
pub(super) fn usual_theorems() -> Vec<(String, String)> {
    let kinds = ["theorem", "lemma", "proposition", "corollary", "definition", "remark", "example", "proof"];
    let mut known: Vec<(String, String)> =
        kinds.iter().map(|kind| ((*kind).to_string(), (*kind).to_string())).collect();
    // The short names many authors give them.
    for (short, kind) in [
        ("thm", "theorem"),
        ("lem", "lemma"),
        ("prop", "proposition"),
        ("cor", "corollary"),
        ("defn", "definition"),
        ("rem", "remark"),
    ] {
        known.push((short.to_string(), kind.to_string()));
    }
    known
}

impl Importer<'_> {
    /// Reads the body of the document.
    pub(super) fn body(&mut self, nodes: &[Node]) {
        self.blocks(nodes, Inside::default());
    }

    /// Reads nodes as blocks. The nodes of a paragraph follow each other until an
    /// empty line or something that is a block by itself (a heading, a figure).
    fn blocks(&mut self, nodes: &[Node], mut inside: Inside) {
        let mut paragraph: Vec<Node> = Vec::new();
        for node in nodes {
            if self.is_block(node) {
                self.paragraph(&mut paragraph, &mut inside);
                self.block(node, &mut inside);
            } else if matches!(node.kind, NodeKind::ParagraphBreak) {
                self.paragraph(&mut paragraph, &mut inside);
            } else if let Some(label) = label_of(node) {
                // A label names the block before it (the heading just written), unless
                // words of a paragraph are waiting: it is then theirs.
                self.paragraph(&mut paragraph, &mut inside);
                self.label_last(label);
            } else {
                paragraph.push(node.clone());
            }
        }
        self.paragraph(&mut paragraph, &mut inside);
    }

    /// Ends the paragraph being gathered: a block when it holds words.
    fn paragraph(&mut self, nodes: &mut Vec<Node>, inside: &mut Inside) {
        // `take` moves the nodes out and leaves an empty list in their place.
        let nodes = std::mem::take(nodes);
        let text = self.text(&nodes);
        if !text.is_empty() {
            self.add(BlockKind::Paragraph(Paragraph { text }), inside);
        }
    }

    /// Adds a block, marked as continuing the one before it when it is inside one.
    pub(super) fn add(&mut self, kind: BlockKind, inside: &mut Inside) {
        let attrs = BlockAttrs { continues: inside.continues, ..BlockAttrs::default() };
        self.blocks.push((attrs, kind));
    }

    /// Gives a label to the last block, when it has none.
    pub(super) fn label_last(&mut self, label: String) {
        if let Some((attrs, _)) = self.blocks.last_mut() {
            // `get_or_insert` keeps the label that is there, or puts this one.
            attrs.label.get_or_insert(label);
        }
    }

    /// Whether a node is a block by itself and not part of a paragraph.
    fn is_block(&self, node: &Node) -> bool {
        match &node.kind {
            NodeKind::Command(command) => is_block_command(&command.name),
            NodeKind::Environment(_) | NodeKind::Verbatim(_) => true,
            NodeKind::Math(math) => math.display,
            _ => false,
        }
    }

    /// One block.
    fn block(&mut self, node: &Node, inside: &mut Inside) {
        match &node.kind {
            NodeKind::Command(command) => self.block_command(command, inside),
            NodeKind::Environment(environment) => self.environment(environment, node, inside),
            NodeKind::Math(math) => self.equation(math, node, inside),
            NodeKind::Verbatim(source) => self.verbatim(source, "", inside),
            _ => {}
        }
    }

    /// A command that is a block: a heading, a page break, one of the lists LaTeX
    /// prints.
    fn block_command(&mut self, command: &Command, inside: &mut Inside) {
        let listing = match command.name.as_str() {
            "tableofcontents" => Some(Listing::Contents),
            "listoffigures" => Some(Listing::Figures),
            "listoftables" => Some(Listing::Tables),
            "printindex" => Some(Listing::Index),
            "bibliography" | "printbibliography" => Some(Listing::Bibliography),
            _ => None,
        };
        if let Some(listing) = listing {
            return self.add(BlockKind::Listing(listing), inside);
        }
        match command.name.as_str() {
            "newpage" | "clearpage" | "pagebreak" | "cleardoublepage" => self.add(BlockKind::PageBreak, inside),
            "appendix" => self.appendix = true,
            name => {
                if let Some(level) = heading_level(name) {
                    let text = self.text(command.mandatory(0).unwrap_or_default());
                    let heading = Heading { level, text, numbered: !command.star, appendix: self.appendix };
                    self.add(BlockKind::Heading(heading), inside);
                }
                // The others (`\maketitle`, `\bibliographystyle`…) print nothing here.
            }
        }
    }

    /// An environment.
    fn environment(&mut self, environment: &Environment, node: &Node, inside: &mut Inside) {
        let name = environment.name.trim_end_matches('*');
        // `cloned` copies the kind out, so that `self` can be used again below.
        let theorem = self.theorems.iter().find(|(known, _)| known == name).map(|(_, kind)| kind.clone());
        if let Some(kind) = theorem {
            return self.theorem(environment, &kind, inside);
        }
        match name {
            "itemize" | "enumerate" | "description" => self.list(environment, 0, inside),
            "figure" | "wrapfigure" | "subfigure" => self.figure(environment, inside),
            "table" => self.table_float(environment, node, inside),
            "tabular" | "tabularx" | "longtable" | "array" => self.tabular(environment, None, inside),
            "lstlisting" | "verbatim" | "Verbatim" | "minted" => self.code(environment, inside),
            "abstract" => self.document.meta.summary = self.text(&environment.body),
            "quote" | "quotation" | "verse" => self.container(environment, BlockKind::Quote(Quote::default()), inside),
            "thebibliography" => {
                let message = "The works listed in the source itself (thebibliography) were not read: use a .bib file.";
                self.remark("latex.thebibliography", node.span, message.to_string());
            }
            _ => self.other_environment(environment, node, inside),
        }
    }

    /// The environments that are not a block of decker by themselves.
    fn other_environment(&mut self, environment: &Environment, node: &Node, inside: &mut Inside) {
        match environment.name.trim_end_matches('*') {
            // What only places or sizes what it holds is gone through.
            "center" | "flushleft" | "flushright" | "minipage" | "multicols" | "small" | "frontmatter"
            | "titlepage" | "sloppypar" | "spacing" | "document" | "tiny" | "footnotesize" | "large" | "Large"
            | "LARGE" | "framed" | "subequations" | "widetext" | "landscape" => self.blocks(&environment.body, *inside),
            "comment" | "CCSXML" => {}
            "keywords" | "keyword" | "IEEEkeywords" => {
                let words = self.text(&environment.body).to_plain();
                let words = words.split([',', ';']).map(str::trim).filter(|word| !word.is_empty());
                self.document.meta.keywords = words.map(str::to_string).collect();
            }
            "appendix" | "appendices" => {
                self.appendix = true;
                self.blocks(&environment.body, *inside);
            }
            "acknowledgments" | "acknowledgements" | "acks" => {
                let heading = Heading { text: Text::plain("Acknowledgments"), numbered: false, ..Heading::default() };
                self.add(BlockKind::Heading(heading), inside);
                self.blocks(&environment.body, *inside);
            }
            // Pseudo-code is written with commands of its own: its source is kept as
            // a listing, which is closer to it than words run together.
            "algorithm" | "algorithmic" | "algorithm2e" => {
                let source = node.span.slice(self.source).to_string();
                self.verbatim(&source, "latex", inside);
            }
            name => {
                if self.unknown_environments.insert(name.to_string()) {
                    let message = format!("The environment {name} is not known: what it holds was read as text.");
                    self.remark("latex.unknown-environment", node.span, message);
                }
                self.blocks(&environment.body, *inside);
            }
        }
    }

    /// A block that holds others (a quotation): its first paragraph is its text, and
    /// the blocks after it continue it.
    fn container(&mut self, environment: &Environment, kind: BlockKind, inside: &mut Inside) {
        let before = self.blocks.len();
        self.blocks(&environment.body, Inside { continues: true });
        self.adopt(before, kind, inside);
    }

    /// Makes the first block added since `before` the head of a container: when it is
    /// a paragraph, its text becomes the text of `kind` (added to what `kind` already
    /// holds), and the blocks after it stay marked as continuing it. With no
    /// paragraph first, the container is added before them with the text it has.
    pub(super) fn adopt(&mut self, before: usize, mut kind: BlockKind, inside: &mut Inside) {
        let attrs = BlockAttrs { continues: inside.continues, ..BlockAttrs::default() };
        let first = match self.blocks.get(before) {
            Some((_, BlockKind::Paragraph(paragraph))) => Some(paragraph.text.clone()),
            _ => None,
        };
        match (first, kind.text_mut(&Part::Body)) {
            (Some(text), Some(slot)) => {
                slot.append(text);
                self.blocks[before] = (attrs, kind);
            }
            _ => self.blocks.insert(before, (attrs, kind)),
        }
    }

    /// A theorem, a proof…: `\begin{theorem}[Stokes]`.
    fn theorem(&mut self, environment: &Environment, kind: &str, inside: &mut Inside) {
        let name = environment.optional_text(0).unwrap_or_default().trim().to_string();
        let theorem = Theorem { kind: kind.to_string(), name, text: Text::new() };
        let before = self.blocks.len();
        self.blocks(&environment.body, Inside { continues: true });
        self.adopt(before, BlockKind::Theorem(theorem), inside);
        self.label_inside(environment, before);
    }

    /// Gives the block at rank `rank` the label written inside its environment.
    pub(super) fn label_inside(&mut self, environment: &Environment, rank: usize) {
        let label = environment.body.iter().find_map(label_of);
        if let (Some(label), Some((attrs, _))) = (label, self.blocks.get_mut(rank)) {
            attrs.label = Some(label);
        }
    }

    /// A list: its `\item`s, each with the blocks that belong to it; a list inside an
    /// item is a deeper level of the same list.
    fn list(&mut self, environment: &Environment, level: u8, inside: &mut Inside) {
        let ordered = environment.name == "enumerate";
        // The nodes before the first `\item` are not part of any item.
        let items = environment.body.split(|node| node.is_command("item")).skip(1);
        let marks = environment.body.iter().filter(|node| node.is_command("item"));
        for (nodes, mark) in items.zip(marks) {
            let before = self.blocks.len();
            // `\item[Term]` of a description: the term opens the item, in bold.
            let term = mark.as_command().and_then(|command| command.optional(0)).map(|term| self.text(term));
            self.item_blocks(nodes, level);
            let mut item = ListItem { level, ordered, start: None, text: Text::new() };
            if let Some(term) = term.filter(|term| !term.is_empty()) {
                item.text = Text::styled(
                    &format!("{} ", term.to_plain()),
                    decker_text::CharStyle { bold: true, ..Default::default() },
                );
            }
            self.adopt(before, BlockKind::ListItem(item), inside);
        }
    }

    /// The blocks of one item: its paragraphs, and the lists inside it one level deeper.
    fn item_blocks(&mut self, nodes: &[Node], level: u8) {
        let mut run: Vec<Node> = Vec::new();
        for node in nodes {
            let nested = node
                .as_environment()
                .filter(|inner| matches!(inner.name.as_str(), "itemize" | "enumerate" | "description"));
            match nested {
                Some(inner) => {
                    self.blocks(&std::mem::take(&mut run), Inside { continues: true });
                    self.list(inner, level + 1, &mut Inside { continues: false });
                }
                None => run.push(node.clone()),
            }
        }
        self.blocks(&run, Inside { continues: true });
    }

    /// A formula on a line of its own.
    fn equation(&mut self, math: &Math, node: &Node, inside: &mut Inside) {
        let formula = self.formula(math, node);
        // An environment with a star, `\[…\]` and `$$…$$` have no number.
        let numbered = math.environment().is_some_and(|name| !name.ends_with('*'));
        self.add(BlockKind::Equation(Equation { source: formula.typst, numbered }), inside);
        if let Some(label) = math.body.iter().find_map(label_of) {
            self.label_last(label);
        }
    }
}

/// The level of a heading command: `\section` is 1, `\subsection` 2. A chapter is 1
/// too, and the sections under it are then one too high: books are rare, and their
/// levels are put right in the outline. `None` for a command that is not a heading.
fn heading_level(name: &str) -> Option<u8> {
    let level = match name {
        "part" | "chapter" | "section" => 1,
        "subsection" => 2,
        "subsubsection" => 3,
        "paragraph" => 4,
        "subparagraph" => 5,
        _ => return None,
    };
    Some(level)
}

/// Whether a command is a block by itself.
fn is_block_command(name: &str) -> bool {
    heading_level(name).is_some()
        || matches!(
            name,
            "tableofcontents"
                | "listoffigures"
                | "listoftables"
                | "printindex"
                | "bibliography"
                | "printbibliography"
                | "newpage"
                | "clearpage"
                | "pagebreak"
                | "cleardoublepage"
                | "appendix"
                | "maketitle"
                | "bibliographystyle"
                | "title"
                | "author"
                | "date"
                | "affiliation"
                | "affil"
                | "address"
                | "institute"
                | "email"
                | "keywords"
                | "newtheorem"
                | "usepackage"
                | "pagestyle"
                | "thispagestyle"
                | "setcounter"
                | "setlength"
                | "addbibresource"
                | "makeatletter"
                | "makeatother"
                | "acknowledgments"
        )
}

/// The name a `\label` node gives; `None` for another node.
pub(super) fn label_of(node: &Node) -> Option<String> {
    let command = node.as_command().filter(|command| command.name == "label")?;
    Some(trimmed(command.mandatory(0)?)).filter(|label| !label.is_empty())
}
