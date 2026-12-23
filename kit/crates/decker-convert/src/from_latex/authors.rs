//! The authors of a paper and their institutions, read from its title block.
//!
//! Each class has its way. The institutions stand beside the names with a mark (`\inst{1}`,
//! `$^1$`), follow them in a command of their own (`\affiliation{…}`), or are written on the
//! lines under each name (`Ada \\ London`). [`Places`] keeps what was met until all of it is
//! read, since the marks may come before the institutions they name.

use std::collections::BTreeMap;

use decker_doc::Author;
use decker_layout::Journal;
use decker_tex::{find_all, Command, Node, NodeKind};

use super::floats::key_values;
use super::front::listed;
use super::{trimmed, Importer};

/// Which institutions the authors have, while the title block is read.
#[derive(Default)]
pub(super) struct Places {
    /// The marks beside each author, in the order of the authors: `["1", "2"]`, `["a"]`.
    authors: Vec<Vec<String>>,
    /// The rank of the institution of each mark.
    ranks: BTreeMap<String, usize>,
    /// The first of the authors named together: an institution without a mark is that of
    /// all of them.
    together: usize,
    /// Whether they were given an institution: the next author starts another group.
    placed: bool,
    /// The e-mail addresses written with an institution, as Springer's classes have them:
    /// the rank of the institution, and the address.
    addresses: Vec<(usize, String)>,
}

/// One institution of a command that names several, before its name is read.
#[derive(Default)]
struct InstitutionPart {
    /// The marks that point at it.
    marks: Vec<String>,
    /// What its name is written with.
    name: Vec<Node>,
    /// The e-mail addresses written after the name.
    addresses: Vec<String>,
}

impl Importer<'_> {
    /// Gives an e-mail address to the last author named, unless an author has it already
    /// (it was then read beside that author's name), or it is written with an institution (see
    /// [`Importer::settle_places`]).
    pub(super) fn address(&mut self, address: String, places: &Places) {
        let authors = &mut self.document.meta.authors;
        if places.addresses.iter().any(|(_, one)| address.contains(one.as_str()))
            || authors.iter().any(|author| author.email == address)
        {
            return;
        }
        if let Some(author) = authors.last_mut() {
            author.email = address;
        }
    }

    /// The authors of one `\author` command: `\author{Ana \and Ben}`, or one author
    /// with the marks of their institutions (`\author[1,2]{Ana}`, the `authblk` way, or
    /// `\author{Ana\inst{1,2}}`).
    pub(super) fn authors(&mut self, command: &Command, places: &mut Places) {
        let journal = self.document.layout.output.latex_class.journal();
        let nodes = command.mandatory(0).unwrap_or_default();
        let beside = command.optional_text(0).unwrap_or_default();
        // The first of the authors who wait for an institution.
        let mut waiting = places.authors.len();
        // `split` cuts the list where the function says yes: at each `\and`.
        for one in nodes.split(|node| node.is_command("and") || node.is_command("And") || node.is_command("AND")) {
            let (names, lines) = names_and_lines(one);
            let first = places.authors.len();
            for person in people(&names, journal) {
                self.author(&person, &beside, journal, places);
            }
            if !lines.is_empty() && first < places.authors.len() {
                // What is written under these names is theirs, and that of the names before with
                // nothing under them: `Ada \and Ben \\ London`, one institution for both.
                places.together = waiting;
                self.lines(&lines, first, places);
                waiting = places.authors.len();
            }
        }
    }

    /// One author: the name, the marks beside it, the address.
    fn author(&mut self, nodes: &[Node], beside: &str, journal: &Journal, places: &mut Places) {
        // The AAS classes put the author's ORCID where the others put the marks.
        let orcid = if is_orcid(beside) { beside.trim().to_string() } else { String::new() };
        let mut marks = if orcid.is_empty() { self::marks(beside) } else { Vec::new() };
        for node in nodes {
            let mark = node.as_command().filter(|inner| is_place_mark(journal, &inner.name));
            match mark {
                Some(mark) => marks.extend(self::marks(&trimmed(mark.mandatory(0).unwrap_or_default()))),
                None => marks.extend(raised(node).map(|raised| self::marks(&raised)).unwrap_or_default()),
            }
        }
        let kept: Vec<Node> = nodes.iter().filter(|node| !is_mark(node, journal)).cloned().collect();
        let name = self.text(&kept).to_plain().trim().trim_end_matches(',').to_string();
        if name.is_empty() {
            return;
        }
        // The address may be in what a mark holds: `\corresp{\email{…}}`.
        let address = |node: &Node| node.as_command().is_some_and(|inner| listed(&journal.reading.email, &inner.name));
        let email = find_all(nodes, &address).first().and_then(|node| node.as_command());
        let email = email.map(|email| trimmed(email.mandatory(0).unwrap_or_default())).unwrap_or_default();
        let found = !email.is_empty();
        self.document.meta.authors.push(Author { name, orcid, email, ..Author::default() });
        // Written plainly in a note of thanks: `\thanks{ada@example.org}`.
        for note in nodes.iter().filter(|node| !found && node.is_command("thanks")).filter_map(Node::as_command) {
            self.thanks(note);
        }
        if places.placed {
            places.together = places.authors.len();
            places.placed = false;
        }
        places.authors.push(marks);
    }

    /// The lines under the names in `\author`: an address, and the institution. Several
    /// lines are one institution, unless each starts with its mark (`$^1$ London`).
    /// `first` is the rank of the first of these authors.
    fn lines(&mut self, lines: &[Vec<Node>], first: usize, places: &mut Places) {
        let mut institutions: Vec<(Vec<String>, Vec<String>)> = Vec::new();
        for line in lines {
            let marks = line.iter().find_map(raised).map(|raised| marks(&raised)).unwrap_or_default();
            let kept: Vec<Node> = line.iter().filter(|node| raised(node).is_none()).cloned().collect();
            let words = self.text(&kept).to_plain();
            let words = words.trim().trim_matches(',').trim();
            let address = words.contains('@') && !words.contains(' ');
            if address {
                if let Some(author) = self.document.meta.authors.iter_mut().skip(first).find(|one| one.email.is_empty())
                {
                    author.email = words.to_string();
                }
            } else if !words.is_empty() {
                match institutions.last_mut().filter(|_| marks.is_empty()) {
                    Some((_, parts)) => parts.push(words.to_string()),
                    None => institutions.push((marks, vec![words.to_string()])),
                }
            }
        }
        for (marks, parts) in institutions {
            self.institution(parts.join(", "), marks, places);
        }
    }

    /// An institution, or several in one command: `\institute{\inst{1} A \and \inst{2} B}`.
    /// With a mark (`\affil[1]{…}`) the authors point at it; without one it is that of the
    /// authors named together just before (the way of `revtex` and of the AAS classes).
    pub(super) fn affiliation(&mut self, command: &Command, journal: &Journal, places: &mut Places) {
        let nodes = command.mandatory(0).unwrap_or_default();
        // Each institution starts at a mark or after an `\and`.
        let mut parts = vec![InstitutionPart::default()];
        for node in nodes {
            let mark = node.as_command().filter(|inner| is_place_mark(journal, &inner.name));
            if node.is_command("and") || mark.is_some() {
                parts.push(InstitutionPart::default());
            }
            // `last_mut` cannot be `None`: the list starts with a part.
            let Some(part) = parts.last_mut() else { continue };
            let address = node.as_command().filter(|inner| listed(&journal.reading.email, &inner.name));
            match (mark, address) {
                (Some(mark), _) => part.marks = marks(&trimmed(mark.mandatory(0).unwrap_or_default())),
                // `\email{ana@brest.fr, ben@brest.fr}`: for the authors of the institution, not a
                // part of its name.
                (None, Some(address)) => {
                    let written = trimmed(address.mandatory(0).unwrap_or_default());
                    let one = written.split([',', ';']).map(str::trim).filter(|one| !one.is_empty());
                    part.addresses.extend(one.map(str::to_string));
                }
                (None, None) if node.is_command("and") => {}
                (None, None) => part.name.push(node.clone()),
            }
        }
        let named = parts.into_iter().map(|part| (self.institution_name(&part.name), part));
        let named: Vec<(String, InstitutionPart)> = named.filter(|(name, _)| !name.is_empty()).collect();
        let several = named.len() > 1;
        for (rank, (name, part)) in named.into_iter().enumerate() {
            let mut marks = part.marks;
            if marks.is_empty() {
                marks = self::marks(&command.optional_text(0).unwrap_or_default());
            }
            if marks.is_empty() && several {
                // In a list without marks, the numbers are the ranks.
                marks.push((rank + 1).to_string());
            }
            let rank = self.institution(name, marks, places);
            places.addresses.extend(part.addresses.into_iter().map(|address| (rank, address)));
        }
    }

    /// The name of an institution. Elsevier's class gives it in parts, whose values are kept:
    /// `organization={Analytical Society}, city={London}`.
    fn institution_name(&mut self, nodes: &[Node]) -> String {
        let first = nodes.first().and_then(Node::as_text).unwrap_or_default().trim_start();
        let named = ["organization", "addressline", "city", "country"];
        if named.iter().any(|key| first.strip_prefix(key).is_some_and(|rest| rest.trim_start().starts_with('='))) {
            let values = key_values(nodes).into_iter().map(|(_, value)| value).filter(|value| !value.is_empty());
            return values.collect::<Vec<_>>().join(", ");
        }
        // The comma before an address that follows the name goes with the address.
        self.text(nodes).to_plain().trim().trim_end_matches(',').trim_end().to_string()
    }

    /// Adds one institution with its marks to the document, once, and gives its rank.
    fn institution(&mut self, name: String, marks: Vec<String>, places: &mut Places) -> usize {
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
            return rank;
        }
        for author in meta.authors.iter_mut().skip(places.together) {
            if !author.affiliations.contains(&rank) {
                author.affiliations.push(rank);
            }
        }
        places.placed = true;
        rank
    }

    /// Gives each author the institutions their marks name, once all are read, and the addresses
    /// written with an institution to its authors who have none, in their order.
    pub(super) fn settle_places(&mut self, places: &Places) {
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
        for (rank, address) in &places.addresses {
            let known = meta.authors.iter().any(|author| author.email == *address);
            let theirs = |author: &&mut Author| author.email.is_empty() && author.affiliations.contains(rank);
            if let Some(author) = meta.authors.iter_mut().find(theirs).filter(|_| !known) {
                author.email.clone_from(address);
            }
        }
    }
}

/// What one part of `\author` holds: the names, and the lines under them. The conference
/// papers of the IEEE give both in commands, `\IEEEauthorblockN{…}` and
/// `\IEEEauthorblockA{…}`; the other classes cut the lines with `\\`.
fn names_and_lines(nodes: &[Node]) -> (Vec<Node>, Vec<Vec<Node>>) {
    let blocks = |name: &str| -> Vec<Node> {
        let found = nodes.iter().filter(|node| node.is_command(name)).filter_map(Node::as_command);
        found.flat_map(|command| command.mandatory(0).unwrap_or_default().to_vec()).collect()
    };
    let cut = |nodes: &[Node]| -> Vec<Vec<Node>> {
        nodes.split(|node| node.is_command("\\")).map(<[Node]>::to_vec).collect()
    };
    let names = blocks("IEEEauthorblockN");
    if !names.is_empty() {
        // The template numbers the authors, `1\textsuperscript{st} Ada`: no part of the name.
        let ordinal = names.first().and_then(Node::as_text).is_some_and(|text| text.trim().parse::<u8>().is_ok())
            && names.get(1).is_some_and(|node| node.is_command("textsuperscript"));
        let names = if ordinal { names[2..].to_vec() } else { names };
        return (names, cut(&blocks("IEEEauthorblockA")));
    }
    let mut lines = cut(nodes);
    let names = if lines.is_empty() { Vec::new() } else { lines.remove(0) };
    (names, lines)
}

/// The authors named one after the other with their marks, `Ada$^1$, Ben$^2$ and Cleo$^1$`,
/// each with their own nodes. Names without marks are not cut: a comma may be part of one
/// (`Ada Lovelace, Jr.`).
fn people(nodes: &[Node], journal: &Journal) -> Vec<Vec<Node>> {
    let mut people = vec![Vec::new()];
    let mut marked = false;
    for node in nodes {
        let rest = node.as_text().filter(|_| marked).and_then(after_separator);
        if let Some(rest) = rest {
            let rest = Node::new(NodeKind::Text(rest.to_string()), node.span);
            people.push(vec![rest]);
            marked = false;
            continue;
        }
        marked |= is_mark(node, journal);
        // `last_mut` cannot be `None`: the list starts with a person.
        if let Some(person) = people.last_mut() {
            person.push(node.clone());
        }
    }
    people
}

/// What follows the comma or the "and" a text starts with; `None` when it starts with
/// neither.
fn after_separator(text: &str) -> Option<&str> {
    let text = text.trim_start();
    let after_comma = text.strip_prefix(',').map(str::trim_start);
    let rest = after_comma.unwrap_or(text);
    let after_and = rest.strip_prefix("and ").or_else(|| rest.strip_prefix("& ")).map(str::trim_start);
    after_and.or(after_comma)
}

/// The marks a node raises beside a name: `$^{1,*}$`, `\textsuperscript{a}`. `None` for a node
/// that raises nothing, or something longer than a mark.
fn raised(node: &Node) -> Option<String> {
    let nodes = match &node.kind {
        NodeKind::Superscript(nodes) => nodes,
        NodeKind::Command(command) if command.name == "textsuperscript" => command.mandatory(0)?,
        // `$^1$`: a formula that is only raised, with nothing before.
        NodeKind::Math(math) => {
            let mut inside = math.body.iter().filter(|node| node.as_text().is_none_or(|text| !text.trim().is_empty()));
            return inside.next().filter(|_| inside.next().is_none()).and_then(raised);
        }
        _ => return None,
    };
    let marks = trimmed(nodes);
    marks.split(',').all(|mark| mark.trim().chars().count() <= 2).then_some(marks)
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
