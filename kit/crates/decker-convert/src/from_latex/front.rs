//! What a LaTeX document says of itself: its title, its authors, its class, its
//! language, its bibliography.
//!
//! These commands are met in the preamble or in the body, depending on the class and
//! on the author's habits: both are searched.

use decker_doc::Author;
use decker_tex::{find_all, Command, Document, Node, NodeKind};

use super::{trimmed, Importer};

/// The classes of LaTeX itself: a document of one of them has no class to keep.
const PLAIN_CLASSES: [&str; 5] = ["article", "report", "book", "scrartcl", "scrreprt"];

impl Importer<'_> {
    /// Reads the title block and what applies to the whole document.
    pub(super) fn front(&mut self, tree: &Document) {
        if let Some(class) = &tree.class {
            if !PLAIN_CLASSES.contains(&class.name.as_str()) {
                // The LaTeX export writes the document for this class again.
                let kept = &mut self.document.layout.output.latex_class;
                kept.name = class.name.clone();
                kept.options = class.options.clone();
            }
        }
        if let Some(babel) = tree.packages.iter().find(|package| package.name == "babel") {
            // The last language named is the main one.
            let language = babel.options.iter().rev().find_map(|option| language_code(option));
            self.document.meta.language = language.unwrap_or_default().to_string();
        }
        // The commands of both parts, in the order of the source.
        let wanted =
            |node: &Node| node.as_command().is_some_and(|command| FRONT_COMMANDS.contains(&command.name.as_str()));
        let mut found = find_all(&tree.preamble, &wanted);
        found.extend(find_all(&tree.body, &wanted));
        for node in found {
            if let Some(command) = node.as_command() {
                self.front_command(command);
            }
        }
    }

    /// One command of the title block.
    fn front_command(&mut self, command: &Command) {
        let argument = command.mandatory(0).unwrap_or_default();
        match command.name.as_str() {
            "title" => self.document.meta.title = self.text(argument),
            "date" => self.document.meta.date = self.text(argument).to_plain(),
            "author" => self.authors(command),
            "affiliation" | "affil" | "address" | "institute" => self.affiliation(command),
            "email" => {
                if let Some(author) = self.document.meta.authors.last_mut() {
                    author.email = trimmed(argument);
                }
            }
            "keywords" => {
                let words = self.text(argument).to_plain();
                // Authors separate their keywords with commas or semicolons.
                let words = words.split([',', ';']).map(str::trim).filter(|word| !word.is_empty());
                self.document.meta.keywords = words.map(str::to_string).collect();
            }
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
            let name: Vec<Node> = name.iter().filter(|node| !is_mark(node)).cloned().collect();
            let name = self.text(&name).to_plain();
            if !name.is_empty() {
                let author = Author { name, affiliations: affiliations.clone(), ..Author::default() };
                self.document.meta.authors.push(author);
            }
            if let Some(thanks) = one.iter().find(|node| node.is_command("email")).and_then(Node::as_command) {
                self.front_command(thanks);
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

/// The commands [`Importer::front`] looks for.
const FRONT_COMMANDS: [&str; 12] = [
    "title",
    "date",
    "author",
    "affiliation",
    "affil",
    "address",
    "institute",
    "email",
    "keywords",
    "bibliography",
    "addbibresource",
    "newtheorem",
];

/// Whether a node of an author's name is a mark beside it and not part of it: a note
/// of thanks, a raised number, an e-mail address.
fn is_mark(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Command(command) => {
            matches!(command.name.as_str(), "thanks" | "textsuperscript" | "footnote" | "email" | "inst" | "orcidlink")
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
