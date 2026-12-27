//! What a LaTeX document says of itself: its title, its authors, its class, its
//! language, its bibliography.
//!
//! These commands are met in the preamble or in the body, depending on the class and
//! on the author's habits: both are searched.
//!
//! The class is a journal's when a record of `decker-layout` names it
//! ([`decker_layout::Journal`]). The record gives the document its page, and says which
//! commands of the title block name an institution, an e-mail address or keywords.

use decker_layout::{default_journal, journal_of_package, journals, Journal, LatexClass};
use decker_tex::{find_all, Command, Document, Node, NodeKind};
use decker_text::{Inline, Text};

use super::authors::Places;
use super::preamble::Preamble;
use super::{page, trimmed, Importer};

impl Importer<'_> {
    /// Reads the title block and what applies to the whole document.
    pub(super) fn front(&mut self, tree: &Document) {
        let journal = self.class(tree);
        self.document_language(tree);
        // The commands of both parts, in the order of the source.
        let wanted = |node: &Node| node.as_command().is_some_and(|command| is_front_command(journal, &command.name));
        let mut found = find_all(&tree.preamble, &wanted);
        found.extend(find_all(&tree.body, &wanted));
        // The words of the notes a title marks (`\tnoteref`) are written after it.
        let notes = |node: &Node| node.is_command("tnotetext");
        for note in find_all(&tree.preamble, &notes).into_iter().chain(find_all(&tree.body, &notes)) {
            let Some(note) = note.as_command() else { continue };
            let mark = note.arguments.first().and_then(|mark| mark.value.as_deref()).map(trimmed).unwrap_or_default();
            let words = self.text(note.mandatory(0).unwrap_or_default());
            self.title_notes.insert(mark, words);
        }
        let mut places = Places::default();
        for node in found {
            if let Some(command) = node.as_command() {
                self.front_command(command, journal, &mut places);
            }
        }
        self.settle_places(&places);
        self.notes_of_title(tree);
    }

    /// The notes that are of the title without a mark in it: `\titlenote` of the ACM, and a `\thanks` on its own, as the
    /// classes of the AMS have it. They go after its words.
    fn notes_of_title(&mut self, tree: &Document) {
        let own = |node: &Node| node.is_command("titlenote");
        let mut notes = find_all(&tree.preamble, &own);
        notes.extend(find_all(&tree.body, &own));
        if self.thanks_are_of_title() {
            notes.extend(tree.preamble.iter().chain(&tree.body).filter(|node| node.is_command("thanks")));
        }
        if self.document.meta.title.is_empty() {
            return;
        }
        for note in notes.into_iter().filter_map(Node::as_command) {
            let note = Inline::note(self.text(note.mandatory(0).unwrap_or_default()));
            let mut inlines = self.document.meta.title.inlines().to_vec();
            inlines.push(note);
            self.document.meta.title = Text::from_inlines(inlines);
        }
    }

    /// Whether a `\thanks` on its own is a note of the title, as in the classes of the AMS.
    pub(super) fn thanks_are_of_title(&self) -> bool {
        self.document.layout.output.latex_class.name.starts_with("ams")
    }

    /// The class of the document: if it is a journal's, the document takes the
    /// journal's page and keeps the class for the LaTeX export. Gives the journal's
    /// record, `article`'s for a class no record names.
    fn class(&mut self, tree: &Document) -> &'static Journal {
        let Some(class) = &tree.class else {
            return default_journal();
        };
        let mut kept = LatexClass { name: class.name.clone(), options: class.options.clone(), preamble: String::new() };
        // A journal can be a package loaded by a plain class (`jheppub`): the export
        // loads it again.
        if let Some(package) = tree.packages.iter().find(|package| journal_of_package(&package.name).is_some()) {
            kept.preamble = format!("\\usepackage{{{}}}", package.name);
        }
        let journal = kept.journal();
        // The styles of the author's own beside the source set the page too.
        let style = |name: &str| (self.beside.file)(&format!("{name}.sty"));
        let preamble = Preamble::of(tree, &style);
        if journal.is_default() {
            // LaTeX's own classes, and the classes no record names: the page as
            // `article` makes it of their options and the preamble.
            self.document.layout = page::standard_layout(&preamble);
            // LaTeX's own classes are no journal's: there is no class to keep.
            if !journal.latex.classes.contains(&kept.name) {
                self.document.layout.output.latex_class = kept;
            }
        } else {
            self.document.layout = journal.layout(&kept);
            // A package of fonts the preamble loads (`times`) changes the journal's too.
            if let Some((font, fallback)) = page::font_of(&preamble) {
                self.document.layout.text.font = font.to_string();
                self.document.layout.text.fallback = fallback;
            }
        }
        // `\linespread`, `\doublespacing`: on any page.
        let nominal = page::nominal(self.document.layout.text.size.points() / page::PT);
        if let Some(stretch) = page::line_stretch(&preamble, nominal) {
            page::stretch_lines(&mut self.document.layout, stretch);
        }
        self.document.layout.figures.top = super::floats::float(&tree.body);
        journal
    }

    /// One command of the title block. Which commands name an institution, an e-mail
    /// address or keywords is the journal's to say.
    fn front_command(&mut self, command: &Command, journal: &Journal, places: &mut Places) {
        let argument = command.mandatory(0).unwrap_or_default();
        let name = command.name.as_str();
        let reading = &journal.reading;
        if listed(&reading.affiliation, name) {
            self.affiliation(command, journal, places);
        } else if listed(&reading.email, name) {
            self.address(trimmed(argument), places);
        } else if listed(&reading.keywords, name) {
            self.keywords(argument);
        } else {
            self.general_command(command, places);
        }
    }

    /// The keywords of the document. Authors separate them with commas or semicolons, and
    /// some classes with a command (`\sep`, `\and`).
    pub(super) fn keywords(&mut self, nodes: &[Node]) {
        let mut keywords = Vec::new();
        for part in nodes.split(|node| node.is_command("sep") || node.is_command("and")) {
            let words = self.text(part).to_plain();
            keywords.extend(words.split([',', ';']).map(str::trim).filter(|word| !word.is_empty()).map(str::to_string));
        }
        self.document.meta.keywords = keywords;
    }

    /// One command of the title block that every class has.
    fn general_command(&mut self, command: &Command, places: &mut Places) {
        let argument = command.mandatory(0).unwrap_or_default();
        match command.name.as_str() {
            "title" => self.document.meta.title = self.text(argument),
            "date" => self.document.meta.date = self.text(argument).to_plain(),
            "author" => self.authors(command, places),
            // Some classes have it in a command; Astronomy & Astrophysics in five parts, one after the other.
            "abstract" => {
                let mut nodes: Vec<Node> = Vec::new();
                for part in command.arguments.iter().filter_map(|part| part.value.as_deref()) {
                    if !nodes.is_empty() && !part.is_empty() {
                        nodes.push(Node::new(NodeKind::Text(String::from(" ")), part[0].span));
                    }
                    nodes.extend_from_slice(part);
                }
                self.document.meta.summary = self.text(&nodes);
            }
            "bibliography" | "addbibresource" => {
                for name in trimmed(argument).split(',').map(str::trim).filter(|name| !name.is_empty()) {
                    // BibTeX names the files without `.bib`.
                    let file = if name.ends_with(".bib") { name.to_string() } else { format!("{name}.bib") };
                    if !self.document.meta.bibliography.contains(&file) {
                        self.document.meta.bibliography.push(file);
                    }
                }
            }
            "newtheorem" => {
                // `\newtheorem{lem}{Lemma}`: the environment `lem` is a lemma.
                let environment = trimmed(argument);
                let title = trimmed(command.mandatory(1).unwrap_or_default()).to_lowercase();
                if !environment.is_empty() {
                    self.theorems.push((environment, title));
                }
            }
            _ => {}
        }
    }
}

/// The arguments of the commands of every journal's title block, as the records give
/// them: (name, signature). The reader is made before the class is known, so it learns
/// those of all the journals.
pub(super) fn journal_signatures() -> Vec<(&'static str, &'static str)> {
    let mut all = Vec::new();
    for journal in journals() {
        all.extend(journal.reading.signatures.iter().map(|(name, letters)| (name.as_str(), letters.as_str())));
    }
    all
}

/// The commands [`Importer::front`] looks for in every class; the journal's record adds
/// its own (see [`is_front_command`]).
const FRONT_COMMANDS: [&str; 7] =
    ["title", "date", "author", "abstract", "bibliography", "addbibresource", "newtheorem"];

/// Whether `name` is in a list of names of commands.
pub(super) fn listed(names: &[String], name: &str) -> bool {
    names.iter().any(|one| one == name)
}

/// Whether a command is one of the title block, in every class or in the journal's.
pub(super) fn is_front_command(journal: &Journal, name: &str) -> bool {
    let reading = &journal.reading;
    FRONT_COMMANDS.contains(&name)
        || listed(&reading.affiliation, name)
        || listed(&reading.email, name)
        || listed(&reading.keywords, name)
}

#[cfg(test)]
mod tests {
    use super::super::read;

    #[test]
    fn a_journal_class_gives_its_page_and_keeps_its_options() {
        let imported =
            read("\\documentclass[aps,preprint]{revtex4-2}\n\\begin{document}\nText.\n\\end{document}\n", "a.tex");
        let layout = &imported.document.layout;
        assert_eq!((layout.base.as_str(), layout.page.columns), ("APS (REVTeX)", 1));
        assert_eq!(layout.output.latex_class.options, ["aps", "preprint"]);
        assert_eq!(layout.citations.style, "american-physics-society");
        // LaTeX's own class keeps no class, but its page is read from its options.
        let plain = read("\\documentclass[twocolumn]{article}\n\\begin{document}\nText.\n\\end{document}\n", "a.tex");
        let layout = &plain.document.layout;
        assert_eq!((layout.page.columns, layout.output.latex_class.name.as_str()), (2, ""));
        assert_eq!(layout.text.font, "New Computer Modern");
    }

    #[test]
    fn the_notes_of_a_title_are_read_as_each_class_writes_them() {
        let title = |class: &str, front: &str| {
            let source = format!(
                "\\documentclass{{{class}}}\n{front}\n\\begin{{document}}\n\\maketitle\nText.\n\\end{{document}}\n"
            );
            let imported = read(&source, "a.tex");
            assert_eq!(imported.diagnostics, [], "{class}");
            assert_eq!(imported.document.blocks().len(), 1, "{class}");
            decker_text::markdown::write_on_one_line(&imported.document.meta.title)
        };
        assert_eq!(title("acmart", "\\title{Waves at sea}\n\\titlenote{A grant.}"), "Waves at sea^[A grant.]");
        assert_eq!(title("amsart", "\\title{Waves at sea}\n\\thanks{A grant.}"), "Waves at sea^[A grant.]");
        let marked = "\\title{Waves\\tnoteref{t1,t2} at sea}\n\\tnotetext[t1]{A grant.}\n\\tnotetext[t2]{Two.}";
        assert_eq!(title("elsarticle", marked), "Waves^[A grant.]^[Two.] at sea");
        assert_eq!(title("article", "\\title{Waves\\thanks{A grant.} at sea}"), "Waves^[A grant.] at sea");
    }

    #[test]
    fn an_option_of_a_journal_class_chooses_its_page_and_a_package_its_font() {
        let source = "\\documentclass[5p,times]{elsarticle}\n\\usepackage{mathptmx}\n\
                      \\begin{document}\nText.\n\\end{document}\n";
        let layout = read(source, "a.tex").document.layout;
        assert_eq!((layout.base.as_str(), layout.page.columns), ("Elsevier 5p", 2));
        assert_eq!(layout.text.font, "Times New Roman");
    }

    #[test]
    fn a_class_no_record_names_is_set_as_article_and_kept() {
        let source = "\\documentclass[12pt]{labreport}\n\\usepackage{setspace}\n\\doublespacing\n\
                      \\begin{document}\nText.\n\\end{document}\n";
        let layout = read(source, "a.tex").document.layout;
        assert_eq!(layout.output.latex_class.name, "labreport");
        assert!((layout.text.size.points() - 12.0 * super::page::PT).abs() < 0.01);
        // Double spacing: the baselines 1.655 times as far apart as `article`'s 14.5 pt.
        let baselines = (layout.text.leading + 0.67) * 12.0;
        assert!((baselines - 1.655 * 14.5).abs() < 0.05, "{baselines}");
    }

    #[test]
    fn the_journal_says_which_commands_name_institutions_and_addresses() {
        let source = "\\documentclass{elsarticle}\n\\begin{document}\n\\begin{frontmatter}\n\\title{T}\n\
                      \\author[a]{Ada Lovelace\\corref{cor}}\n\\ead{ada@example.org}\n\\address[a]{London}\n\
                      \\end{frontmatter}\nText.\n\\end{document}\n";
        let meta = read(source, "a.tex").document.meta;
        assert_eq!(
            (meta.authors[0].name.as_str(), meta.authors[0].email.as_str()),
            ("Ada Lovelace", "ada@example.org")
        );
        assert_eq!(meta.affiliations, ["London"]);
        let source = "\\documentclass{amsart}\n\\begin{document}\n\\title{T}\n\\author{Ada Lovelace}\n\
                      \\address{London}\n\\email{ada@example.org}\n\\keywords{waves; tides}\n\\maketitle\nText.\n\\end{document}\n";
        let meta = read(source, "a.tex").document.meta;
        assert_eq!(
            (meta.authors[0].affiliations.as_slice(), meta.affiliations.as_slice()),
            ([0].as_slice(), ["London".to_string()].as_slice())
        );
        assert_eq!(meta.keywords, ["waves", "tides"]);
    }

    #[test]
    fn a_journal_that_is_a_package_keeps_it_for_the_export() {
        let source = "\\documentclass[a4paper,11pt]{article}\n\\usepackage{jheppub}\n\\title{T}\n\\author[a]{Ada}\n\
                      \\affiliation[a]{London}\n\\emailAdd{ada@example.org}\n\\begin{document}\nText.\n\\end{document}\n";
        let imported = read(source, "a.tex");
        let class = &imported.document.layout.output.latex_class;
        assert_eq!((class.name.as_str(), class.preamble.as_str()), ("article", "\\usepackage{jheppub}"));
        assert_eq!(class.journal().name, "Journal of High Energy Physics");
        assert_eq!(imported.document.meta.authors[0].email, "ada@example.org");
    }

    #[test]
    fn an_address_written_with_an_institution_goes_to_its_authors() {
        let source = "\\documentclass{llncs}\n\\begin{document}\n\\title{T}\n\\author{Ana\\inst{1} \\and Ben\\inst{2} \\and \
                      Cleo\\inst{1}}\n\\institute{Brest, \\email{ana@brest.fr, cleo@brest.fr} \\and Ifremer \\email{ben@ifremer.fr}}\n\
                      \\maketitle\nText.\n\\end{document}\n";
        let meta = read(source, "a.tex").document.meta;
        assert_eq!(meta.affiliations, ["Brest", "Ifremer"]);
        let emails: Vec<&str> = meta.authors.iter().map(|author| author.email.as_str()).collect();
        assert_eq!(emails, ["ana@brest.fr", "ben@ifremer.fr", "cleo@brest.fr"]);
        // One institution, no mark: it is everyone's.
        let source = "\\documentclass{llncs}\n\\begin{document}\n\\author{Ana \\and Ben}\n\\institute{Brest \
                      \\email{ana@brest.fr}}\nText.\n\\end{document}\n";
        let meta = read(source, "a.tex").document.meta;
        let emails: Vec<&str> = meta.authors.iter().map(|author| author.email.as_str()).collect();
        assert_eq!(emails, ["ana@brest.fr", ""]);
    }

    #[test]
    fn an_abstract_in_a_command_is_read_in_the_preamble_and_in_its_parts() {
        let source =
            "\\documentclass{epl2}\n\\title{T}\n\\shortauthor{A.}\n\\abstract{We \\emph{measure} h.}\n\\begin{document}\n\
                      \\shorttitle{S}\n\\maketitle\n\\section{Tank}\nText.\n\\end{document}\n";
        let imported = read(source, "a.tex");
        assert_eq!(imported.document.meta.summary.to_plain(), "We measure h.");
        assert_eq!(imported.document.blocks().len(), 2, "{:?}", imported.document.blocks());
        assert!(imported.diagnostics.is_empty(), "{:?}", imported.diagnostics);
        let source =
            "\\documentclass{aa}\n\\begin{document}\n\\title{T}\n\\abstract\n{Context.}\n{Aims.}\n{Methods.}\n\
                      {Results.}{}\n\\keywords{waves}\n\\maketitle\nText.\n\\end{document}\n";
        let document = read(source, "a.tex").document;
        assert_eq!(document.meta.summary.to_plain(), "Context. Aims. Methods. Results.");
        assert_eq!(document.blocks().len(), 1, "{:?}", document.blocks());
    }

    #[test]
    fn a_heading_stays_one_when_the_preamble_changes_its_looks() {
        let source = "\\documentclass{article}\n\\makeatletter\n\\renewcommand{\\section}{\\@startsection{section}{1}{0pt}\
                      {-2ex}{1ex}{\\bfseries}}\n\\makeatother\n\\begin{document}\n\\section{Tank}\nText.\n\\end{document}\n";
        let document = read(source, "a.tex").document;
        assert!(
            matches!(&document.blocks()[0].kind, decker_doc::BlockKind::Heading(heading) if heading.text.to_plain() == "Tank")
        );
    }

    #[test]
    fn marks_give_each_author_their_institutions() {
        let of = |source: &str| {
            let meta = read(source, "a.tex").document.meta;
            let ranks: Vec<Vec<usize>> = meta.authors.iter().map(|author| author.affiliations.clone()).collect();
            (meta.affiliations, ranks)
        };
        let source = "\\documentclass{epl2}\n\\title{T}\n\\author{Ana\\inst{1,2} \\and Ben\\inst{2}}\n\\institute{\n\
                      \\inst{1} Brest\\\\\n\\inst{2} Ifremer\n}\n\\begin{document}\nText.\n\\end{document}\n";
        let expected = (vec!["Brest".to_string(), "Ifremer".to_string()], vec![vec![0, 1], vec![1]]);
        assert_eq!(of(source), expected);
        // Springer lists them without marks; Elsevier marks them with letters.
        let source = "\\documentclass{llncs}\n\\begin{document}\n\\author{Ana\\inst{1,2} \\and Ben\\inst{2}}\n\
                      \\institute{Brest \\and Ifremer}\nText.\n\\end{document}\n";
        assert_eq!(of(source), expected);
        let source = "\\documentclass{elsarticle}\n\\begin{document}\n\\author[a,b]{Ana}\n\\author[b]{Ben}\n\
                      \\affiliation[a]{Brest}\n\\affiliation[b]{Ifremer}\nText.\n\\end{document}\n";
        assert_eq!(of(source), expected);
        // The AAS gives the ORCID there, and the institutions after each author.
        let source = "\\documentclass{aastex631}\n\\begin{document}\n\\author[0000-0002-1825-0097]{Ana}\n\
                      \\affiliation{Brest}\n\\affiliation{Ifremer}\n\\author{Ben}\n\\affiliation{Ifremer}\nText.\n\
                      \\end{document}\n";
        assert_eq!(of(source), expected);
        assert_eq!(read(source, "a.tex").document.meta.authors[0].orcid, "0000-0002-1825-0097");
    }
}
