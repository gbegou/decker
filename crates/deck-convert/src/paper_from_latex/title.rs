//! The title block of a LaTeX document: its title, its authors with
//! their affiliations as `article` (with authblk), `jfm`, `elsarticle`,
//! `revtex` and `llncs` write them, its date and its keywords.

use std::collections::HashMap;

use deck_core::paper::Author;

use super::text::{occurrences, split_top, without};
use super::Reader;
use crate::latex_notations::{key_values, Scanner};

/// The commands of the title block, with their number of arguments: they
/// are read apart, and are not text.
pub(super) const COMMANDS: &[(&str, usize)] = &[
    ("title", 1),
    ("author", 1),
    ("date", 1),
    ("affil", 1),
    ("affiliation", 1),
    ("address", 1),
    ("institute", 1),
    ("email", 1),
    ("ead", 1),
    ("keywords", 1),
    ("pacs", 1),
    ("shorttitle", 1),
    ("shortauthor", 1),
    ("titlerunning", 1),
    ("authorrunning", 1),
    ("corres", 1),
    ("cortext", 1),
    ("journal", 1),
    ("subtitle", 1),
];

/// The first use of `\name{…}` in `text`: its optional argument and its
/// argument, taken out of the text.
fn take(text: &mut String, name: &str) -> Option<(Option<String>, String)> {
    let after = occurrences(text, name).next()?;
    let mut s = Scanner { text, at: after };
    let optional = s.optional().map(str::to_string);
    let group = s.group()?.to_string();
    let end = s.at;
    text.replace_range(after - name.len() - 1..end, "");
    Some((optional, group))
}

/// Cuts at `\and`.
fn split_and(text: &str) -> Vec<&str> {
    let mut parts = vec![];
    let mut from = 0;
    for name in ["and", "AND", "And"] {
        if occurrences(text, name).next().is_none() {
            continue;
        }
        for after in occurrences(text, name) {
            parts.push(&text[from..after - name.len() - 1]);
            from = after;
        }
        break;
    }
    parts.push(&text[from..]);
    parts
}

impl Reader<'_> {
    pub(super) fn title_block(&mut self, source: &str) {
        if let Some(at) = occurrences(source, "title").last() {
            let mut s = Scanner { text: source, at };
            let _ = s.optional();
            if let Some(title) = s.group() {
                let title = without(title, &[("thanks", 1), ("footnote", 1)]);
                self.paper.meta.title = self.plain(&title.replace("\\\\", " "));
            }
        }
        if let Some(at) = occurrences(source, "date").last() {
            if let Some(date) = (Scanner { text: source, at }).group() {
                self.paper.meta.date = self.plain(date);
            }
        }
        for at in occurrences(source, "keywords") {
            if let Some(words) = (Scanner { text: source, at }).group() {
                self.keywords(words);
            }
        }
        self.authors(source);
    }

    /// The keywords, separated by commas, semicolons or `\sep`.
    pub(super) fn keywords(&mut self, content: &str) {
        let content = content.replace("\\sep", ";").replace("---", ";").replace("\\and", ";");
        let separator = if content.contains(';') { ';' } else { ',' };
        let words: Vec<String> = content
            .split(separator)
            .map(|w| self.plain(w))
            .filter(|w| !w.is_empty())
            .map(|w| w.trim_end_matches('.').to_string())
            .collect();
        if !words.is_empty() {
            self.paper.meta.keywords = words;
        }
    }

    /// An affiliation as one line of text.
    fn affiliation(&mut self, latex: &str) -> String {
        let mut text = without(latex, &[("email", 1), ("ead", 1), ("url", 1), ("thanks", 1)]);
        // elsarticle: organization={…}, city={…}.
        if text.contains("organization=") || text.contains("organization =") {
            text =
                key_values(&text).into_iter().map(|(_, v)| v).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(", ");
        }
        self.plain(&text)
    }

    fn affiliation_index(&mut self, text: String) -> usize {
        let list = &mut self.paper.meta.affiliations;
        match list.iter().position(|a| *a == text) {
            Some(index) => index,
            None => {
                list.push(text);
                list.len() - 1
            }
        }
    }

    /// An author as written in `\author`: the name, with the marks of
    /// the affiliations (`\aff{1}`, `$^{1,2}$`).
    fn author(&mut self, latex: &str) -> (Author, Vec<String>) {
        let mut text = latex.to_string();
        let mut author = Author::default();
        let mut marks: Vec<String> = vec![];
        for name in ["thanks", "footnote", "corresp", "corref", "fnref", "fnmsep", "orcidlink", "orcidID", "orcid"] {
            while let Some((_, mut inside)) = take(&mut text, name) {
                author.corresponding |= matches!(name, "corresp" | "corref") || inside.contains("orrespond");
                for mail in ["email", "ead"] {
                    if let Some((_, address)) = take(&mut inside, mail) {
                        author.email = self.plain(&address);
                    }
                }
                // An address written without a command.
                if author.email.is_empty() {
                    let word = inside
                        .split(|c: char| c.is_whitespace() || "{}()<>,;".contains(c))
                        .find(|w| w.split_once('@').is_some_and(|(name, host)| !name.is_empty() && host.contains('.')));
                    author.email = word.unwrap_or("").trim_end_matches('.').to_string();
                }
            }
        }
        for mail in ["email", "ead"] {
            if let Some((_, address)) = take(&mut text, mail) {
                author.email = self.plain(&address);
            }
        }
        for name in ["aff", "inst", "affmark", "textsuperscript", "affilnum"] {
            while let Some((optional, group)) = take(&mut text, name) {
                marks.extend(optional.iter().chain([&group]).flat_map(|m| m.split(',')).map(|m| m.trim().to_string()));
            }
        }
        // $^{1,2}$
        while let Some(start) = text.find("$^") {
            let Some(end) = text[start + 2..].find('$') else { break };
            let inside = text[start + 2..start + 2 + end].replace(['{', '}'], "");
            let inside = inside.replace("\\ast", "*").replace("\\star", "*").replace("\\dagger", "*");
            marks.extend(inside.split(',').map(|m| m.trim().to_string()));
            text.replace_range(start..start + 2 + end + 1, "");
        }
        marks.retain(|m| !m.is_empty());
        if marks.iter().any(|m| m == "*") {
            author.corresponding = true;
            marks.retain(|m| m != "*");
        }
        author.name = self.plain(&text);
        (author, marks)
    }

    /// The authors and their affiliations, in the order of the source.
    fn authors(&mut self, source: &str) {
        let mut found: Vec<(usize, &str, Option<&str>, &str)> = vec![];
        for name in ["author", "affil", "affiliation", "address", "institute", "email", "ead"] {
            for at in occurrences(source, name) {
                let mut s = Scanner { text: source, at };
                let optional = s.optional();
                if let Some(group) = s.group() {
                    found.push((at, name, optional, group));
                }
            }
        }
        found.sort_by_key(|f| f.0);
        // An address inside an author's or an affiliation's argument is read with it.
        let mut covered = 0;
        found.retain(|(at, _, _, group)| {
            let outside = *at >= covered;
            if outside {
                covered = at + group.len();
            }
            outside
        });
        let one_command = found.iter().filter(|f| f.1 == "author").count() == 1;

        let mut authors: Vec<Author> = vec![];
        let mut marks: Vec<Vec<String>> = vec![];
        let mut labels: HashMap<String, usize> = HashMap::new();
        // Authors waiting for the affiliation written after them, and those of the last one.
        let (mut waiting, mut last): (Vec<usize>, Vec<usize>) = (vec![], vec![]);
        for (_, name, optional, group) in found {
            match name {
                "author" => {
                    // "A. One\aff{1}, B. Two \and C. Three" (jfm), or "A. One, B. Two and
                    // C. Three" in the only argument: the commas separate authors too.
                    let marked = ["\\aff", "\\inst", "$^", "\\textsuperscript"].iter().any(|m| group.contains(m));
                    let listed = one_command && !group.contains("\\\\");
                    let mut parts: Vec<String> = vec![];
                    for part in split_and(group) {
                        let words: Vec<&str> = if listed { part.split(" and ").collect() } else { vec![part] };
                        for part in words {
                            if marked || listed {
                                parts.extend(split_top(part, ','));
                            } else {
                                parts.push(part.to_string());
                            }
                        }
                    }
                    for part in &parts {
                        let (name, own) = match part.split_once("\\\\") {
                            Some((name, own)) => (name, own),
                            None => (part.as_str(), ""),
                        };
                        let (mut author, mut of) = self.author(name);
                        if author.name.is_empty() {
                            continue;
                        }
                        of.extend(optional.iter().flat_map(|o| o.split(',')).map(|o| o.trim().to_string()));
                        let own = self.affiliation(own);
                        if !own.is_empty() {
                            let index = self.affiliation_index(own);
                            author.affiliations.push(index);
                        } else if of.is_empty() {
                            waiting.push(authors.len());
                        }
                        authors.push(author);
                        marks.push(of);
                    }
                }
                "email" | "ead" => {
                    if let Some(author) = authors.last_mut().filter(|a| a.email.is_empty()) {
                        author.email = self.plain(group);
                    }
                }
                _ => {
                    // Each `\aff{n}` starts an affiliation, with or without `\and`.
                    let mut parts: Vec<&str> = vec![];
                    for part in split_and(group) {
                        let mut from = 0;
                        for after in occurrences(part, "aff") {
                            let at = after - "\\aff".len();
                            if !part[from..at].trim().is_empty() {
                                parts.push(&part[from..at]);
                                from = at;
                            }
                        }
                        parts.push(&part[from..]);
                    }
                    for (rank, part) in parts.into_iter().enumerate() {
                        let mut part = part.trim().to_string();
                        let mut label = optional.map(str::to_string);
                        if let Some((_, mark)) = take(&mut part, "aff") {
                            label = Some(mark);
                        }
                        if name == "institute" {
                            label = Some((rank + 1).to_string());
                        }
                        let text = self.affiliation(&part);
                        if text.is_empty() {
                            continue;
                        }
                        let index = self.affiliation_index(text);
                        match label {
                            Some(label) => {
                                for mark in label.split(',') {
                                    labels.insert(mark.trim().to_string(), index);
                                }
                            }
                            None => {
                                if !waiting.is_empty() {
                                    last = std::mem::take(&mut waiting);
                                }
                                for author in &last {
                                    if !authors[*author].affiliations.contains(&index) {
                                        authors[*author].affiliations.push(index);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        for (author, marks) in authors.iter_mut().zip(marks) {
            for mark in marks {
                if let Some(index) = labels.get(&mark) {
                    if !author.affiliations.contains(index) {
                        author.affiliations.push(*index);
                    }
                }
            }
        }
        self.paper.meta.authors = authors;
    }
}
