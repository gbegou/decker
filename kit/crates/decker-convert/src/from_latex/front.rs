//! What a LaTeX document says of itself: its title, its authors, its class, its
//! language, its bibliography.
//!
//! These commands are met in the preamble or in the body, depending on the class and
//! on the author's habits: both are searched.
//!
//! The class is a journal's when a record of `decker-layout` names it
//! ([`decker_layout::Journal`]). The record gives the document its page, and says which
//! commands of the title block name an institution, an e-mail address or keywords.

use decker_doc::Author;
use decker_layout::{default_journal, journal_of_package, journals, Journal, LatexClass};
use decker_tex::{find_all, Command, Document, Node, NodeKind};

use super::preamble::Preamble;
use super::{page, trimmed, Importer};

impl Importer<'_> {
    /// Reads the title block and what applies to the whole document.
    pub(super) fn front(&mut self, tree: &Document) {
        let journal = self.class(tree);
        if let Some(babel) = tree.packages.iter().find(|package| package.name == "babel") {
            // The last language named is the main one.
            let language = babel.options.iter().rev().find_map(|option| language_code(option));
            self.document.meta.language = language.unwrap_or_default().to_string();
        }
        // The commands of both parts, in the order of the source.
        let wanted = |node: &Node| node.as_command().is_some_and(|command| is_front_command(journal, &command.name));
        let mut found = find_all(&tree.preamble, &wanted);
        found.extend(find_all(&tree.body, &wanted));
        for node in found {
            if let Some(command) = node.as_command() {
                self.front_command(command, journal);
            }
        }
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
    fn front_command(&mut self, command: &Command, journal: &Journal) {
        let argument = command.mandatory(0).unwrap_or_default();
        let name = command.name.as_str();
        let reading = &journal.reading;
        if listed(&reading.affiliation, name) {
            self.affiliation(command);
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
            self.general_command(command);
        }
    }

    /// One command of the title block that every class has.
    fn general_command(&mut self, command: &Command) {
        let argument = command.mandatory(0).unwrap_or_default();
        match command.name.as_str() {
            "title" => self.document.meta.title = self.text(argument),
            "date" => self.document.meta.date = self.text(argument).to_plain(),
            "author" => self.authors(command),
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
    /// with the numbers of their institutions (`\author[1,2]{Ana}`, the `authblk` way).
    fn authors(&mut self, command: &Command) {
        let journal = self.document.layout.output.latex_class.journal();
        let numbers = command.optional_text(0).unwrap_or_default();
        // The ranks count from 0 in the document; authors count from 1.
        let affiliations: Vec<usize> = numbers
            .split(',')
            .filter_map(|number| number.trim().parse::<usize>().ok())
            .map(|n| n.saturating_sub(1))
            .collect();
        let nodes = command.mandatory(0).unwrap_or_default();
        // `split` cuts the list where the function says yes: at each `\and`.
        for one in nodes.split(|node| node.is_command("and")) {
            // What follows a line break is an address, in the plain classes.
            let name = one.split(|node| node.is_command("\\")).next().unwrap_or_default();
            let name: Vec<Node> = name.iter().filter(|node| !is_mark(node, journal)).cloned().collect();
            let name = self.text(&name).to_plain();
            if !name.is_empty() {
                let author = Author { name, affiliations: affiliations.clone(), ..Author::default() };
                self.document.meta.authors.push(author);
            }
            let email =
                |node: &&Node| node.as_command().is_some_and(|inner| listed(&journal.reading.email, &inner.name));
            if let Some(address) = one.iter().find(email).and_then(Node::as_command) {
                self.front_command(address, journal);
            }
        }
    }

    /// An institution. With a number (`\affil[1]{…}`) the authors already point at it;
    /// without one it is that of the authors named just before who have none yet (the
    /// way of `revtex` and of the AAS classes).
    fn affiliation(&mut self, command: &Command) {
        let name = self.text(command.mandatory(0).unwrap_or_default()).to_plain();
        if name.is_empty() {
            return;
        }
        let meta = &mut self.document.meta;
        let rank = match meta.affiliations.iter().position(|known| *known == name) {
            Some(rank) => rank,
            None => {
                meta.affiliations.push(name);
                meta.affiliations.len() - 1
            }
        };
        if command.optional(0).is_some() {
            return;
        }
        // `rev` walks the authors from the last one back.
        for author in meta.authors.iter_mut().rev() {
            if !author.affiliations.is_empty() && !author.affiliations.contains(&rank) {
                break;
            }
            if !author.affiliations.contains(&rank) {
                author.affiliations.push(rank);
            }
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

/// The code of a language `babel` names; `None` for a name decker has no code for.
fn language_code(name: &str) -> Option<&'static str> {
    let code = match name.trim() {
        "english" | "american" | "british" | "USenglish" | "UKenglish" => "en",
        "french" | "francais" | "frenchb" => "fr",
        "german" | "ngerman" => "de",
        "spanish" => "es",
        "italian" => "it",
        "portuguese" | "brazilian" => "pt",
        "dutch" => "nl",
        "swedish" => "sv",
        "danish" => "da",
        "polish" => "pl",
        _ => return None,
    };
    Some(code)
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
}
