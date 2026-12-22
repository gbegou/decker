//! What a LaTeX document says of itself: its title, its authors, its class, its
//! language, its bibliography.
//!
//! These commands are met in the preamble or in the body, depending on the class and
//! on the author's habits: both are searched.
//!
//! The class is a journal's when a record of `decker-layout` names it
//! ([`decker_layout::Journal`]). The record gives the document its page, and says which
//! commands of the title block name an institution, an e-mail address or keywords.

use std::collections::BTreeMap;

use decker_doc::Author;
use decker_layout::{default_journal, journal_of_package, journals, Journal, LatexClass};
use decker_tex::{find_all, Command, Document, Node, NodeKind};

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
        let mut places = Places::default();
        for node in found {
            if let Some(command) = node.as_command() {
                self.front_command(command, journal, &mut places);
            }
        }
        self.settle_places(&places);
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
            if let Some(author) = self.document.meta.authors.last_mut() {
                author.email = trimmed(argument);
            }
        } else if listed(&reading.keywords, name) {
            let words = self.text(argument).to_plain();
            // Authors separate their keywords with commas or semicolons.
            let words = words.split([',', ';']).map(str::trim).filter(|word| !word.is_empty());
            self.document.meta.keywords = words.map(str::to_string).collect();
        } else {
            self.general_command(command, places);
        }
    }

    /// One command of the title block that every class has.
    fn general_command(&mut self, command: &Command, places: &mut Places) {
        let argument = command.mandatory(0).unwrap_or_default();
        match command.name.as_str() {
            "title" => self.document.meta.title = self.text(argument),
            "date" => self.document.meta.date = self.text(argument).to_plain(),
            "author" => self.authors(command, places),
            "abstract" => self.document.meta.summary = self.text(argument),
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

    /// The authors of one `\author` command: `\author{Ana \and Ben}`, or one author
    /// with the marks of their institutions (`\author[1,2]{Ana}`, the `authblk` way, or
    /// `\author{Ana\inst{1,2}}`).
    fn authors(&mut self, command: &Command, places: &mut Places) {
        let journal = self.document.layout.output.latex_class.journal();
        let nodes = command.mandatory(0).unwrap_or_default();
        // `split` cuts the list where the function says yes: at each `\and`.
        for one in nodes.split(|node| node.is_command("and")) {
            // What follows a line break is an address, in the plain classes.
            let name = one.split(|node| node.is_command("\\")).next().unwrap_or_default();
            let beside_command = command.optional_text(0).unwrap_or_default();
            // The AAS classes put the author's ORCID where the others put the marks.
            let orcid = if is_orcid(&beside_command) { beside_command.trim().to_string() } else { String::new() };
            let mut marks = if orcid.is_empty() { marks(&beside_command) } else { Vec::new() };
            let beside = name.iter().filter_map(Node::as_command).filter(|inner| is_place_mark(journal, &inner.name));
            for mark in beside {
                marks.extend(self::marks(&trimmed(mark.mandatory(0).unwrap_or_default())));
            }
            let name: Vec<Node> = name.iter().filter(|node| !is_mark(node, journal)).cloned().collect();
            let name = self.text(&name).to_plain();
            if !name.is_empty() {
                self.document.meta.authors.push(Author { name, orcid, ..Author::default() });
                if places.placed {
                    places.together = places.authors.len();
                    places.placed = false;
                }
                places.authors.push(marks);
            }
            let email =
                |node: &&Node| node.as_command().is_some_and(|inner| listed(&journal.reading.email, &inner.name));
            if let Some(address) = one.iter().find(email).and_then(Node::as_command) {
                self.front_command(address, journal, places);
            }
        }
    }

    /// An institution, or several in one command: `\institute{\inst{1} A \and \inst{2} B}`.
    /// With a mark (`\affil[1]{…}`) the authors point at it; without one it is that of the
    /// authors named together just before (the way of `revtex` and of the AAS classes).
    fn affiliation(&mut self, command: &Command, journal: &Journal, places: &mut Places) {
        let nodes = command.mandatory(0).unwrap_or_default();
        // Each institution starts at a mark or after an `\and`.
        let mut parts: Vec<(Vec<String>, Vec<Node>)> = vec![(Vec::new(), Vec::new())];
        for node in nodes {
            let mark = node.as_command().filter(|inner| is_place_mark(journal, &inner.name));
            if node.is_command("and") || mark.is_some() {
                parts.push((Vec::new(), Vec::new()));
            }
            // `last_mut` cannot be `None`: the list starts with a part.
            let Some(part) = parts.last_mut() else { continue };
            match mark {
                Some(mark) => part.0 = marks(&trimmed(mark.mandatory(0).unwrap_or_default())),
                None if node.is_command("and") => {}
                None => part.1.push(node.clone()),
            }
        }
        let named: Vec<(Vec<String>, String)> = parts
            .into_iter()
            .map(|(marks, nodes)| (marks, self.text(&nodes).to_plain().trim().to_string()))
            .filter(|(_, name)| !name.is_empty())
            .collect();
        let several = named.len() > 1;
        for (rank, (mut marks, name)) in named.into_iter().enumerate() {
            if marks.is_empty() {
                marks = self::marks(&command.optional_text(0).unwrap_or_default());
            }
            if marks.is_empty() && several {
                // In a list without marks, the numbers are the ranks.
                marks.push((rank + 1).to_string());
            }
            self.institution(name, marks, places);
        }
    }

    /// Adds one institution with its marks to the document, once.
    fn institution(&mut self, name: String, marks: Vec<String>, places: &mut Places) {
        let meta = &mut self.document.meta;
        let rank = match meta.affiliations.iter().position(|known| *known == name) {
            Some(rank) => rank,
            None => {
                meta.affiliations.push(name);
                meta.affiliations.len() - 1
            }
        };
        if !marks.is_empty() {
            places.ranks.extend(marks.into_iter().map(|mark| (mark, rank)));
            return;
        }
        for author in meta.authors.iter_mut().skip(places.together) {
            if !author.affiliations.contains(&rank) {
                author.affiliations.push(rank);
            }
        }
        places.placed = true;
    }

    /// Gives each author the institutions their marks name, once all are read.
    fn settle_places(&mut self, places: &Places) {
        let meta = &mut self.document.meta;
        let count = meta.affiliations.len();
        for (author, marks) in meta.authors.iter_mut().zip(&places.authors) {
            for mark in marks {
                // A number no institution has as its mark is its rank, from 1.
                let by_rank = || mark.parse::<usize>().ok().and_then(|rank| rank.checked_sub(1));
                let rank = places.ranks.get(mark).copied().or_else(by_rank).filter(|rank| *rank < count);
                if let Some(rank) = rank.filter(|rank| !author.affiliations.contains(rank)) {
                    author.affiliations.push(rank);
                }
            }
        }
    }
}

/// Which institutions the authors have, while the title block is read: the marks may come
/// before the institutions they name.
#[derive(Default)]
struct Places {
    /// The marks beside each author, in the order of the authors: `["1", "2"]`, `["a"]`.
    authors: Vec<Vec<String>>,
    /// The rank of the institution of each mark.
    ranks: BTreeMap<String, usize>,
    /// The first of the authors named together: an institution without a mark is that of
    /// all of them.
    together: usize,
    /// Whether they were given an institution: the next author starts another group.
    placed: bool,
}

/// Whether a text is an ORCID, `0000-0002-1825-0097`: four groups of four digits, the last of
/// which may be an X.
fn is_orcid(text: &str) -> bool {
    let groups: Vec<&str> = text.trim().split('-').collect();
    let digit = |letter: char| letter.is_ascii_digit() || letter == 'X';
    groups.len() == 4 && groups.iter().all(|group| group.len() == 4 && group.chars().all(digit))
}

/// The marks in a list: `1,2` or `a, b`.
fn marks(list: &str) -> Vec<String> {
    list.split(',').map(str::trim).filter(|mark| !mark.is_empty()).map(str::to_string).collect()
}

/// Whether a command is the one the journal marks institutions with: the one of the template
/// of its title block (`\inst{#1}`).
fn is_place_mark(journal: &Journal, name: &str) -> bool {
    let template = journal.title_block.mark.strip_prefix('\\').and_then(|rest| rest.strip_suffix("{#1}"));
    template == Some(name)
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
const FRONT_COMMANDS: [&str; 6] = ["title", "date", "author", "bibliography", "addbibresource", "newtheorem"];

/// Whether `name` is in a list of names of commands.
fn listed(names: &[String], name: &str) -> bool {
    names.iter().any(|one| one == name)
}

/// Whether a command is one of the title block, in every class or in the journal's.
fn is_front_command(journal: &Journal, name: &str) -> bool {
    let reading = &journal.reading;
    FRONT_COMMANDS.contains(&name)
        || listed(&reading.affiliation, name)
        || listed(&reading.email, name)
        || listed(&reading.keywords, name)
}

/// Whether a node of an author's name is a mark beside it and not part of it: a note
/// of thanks, a raised number, an e-mail address, a mark the journal uses (`\inst`).
fn is_mark(node: &Node, journal: &Journal) -> bool {
    match &node.kind {
        NodeKind::Command(command) => {
            let name = command.name.as_str();
            matches!(name, "thanks" | "textsuperscript" | "footnote" | "orcidlink")
                || listed(&journal.reading.marks, name)
                || listed(&journal.reading.email, name)
        }
        NodeKind::Math(_) | NodeKind::Superscript(_) => true,
        _ => false,
    }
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
