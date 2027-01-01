//! The front of the file: the TeX definitions it may start with, and the YAML header that
//! gives the title block.
//!
//! ```text
//! \newcommand{\velocity}{\boldsymbol{u}}
//!
//! ---
//! title: "Waves in a *shallow* tank"
//! author:
//!   - name: Ana Le Gall
//!     affiliation: University of Brest
//!     email: ana@example.org
//!   - Ben O'Neil
//! date: 2026
//! lang: en
//! keywords: [waves, tanks]
//! bibliography: references.bib
//! abstract: |
//!   The first sentence.
//! ---
//! ```
//!
//! The authors are a name, a list of names, or a list of maps with a name and what else
//! is known (`affiliation`, `email`, `orcid`, `corresponding`). The names the pandoc
//! export writes carry the numbers of their institutions (`Ana Le Gall^1,2^`), which the
//! list `institute` gives (`^1^University of Brest`): both are read back. A key decker
//! has no use for is left out, and said in one note.

use yaml_rust2::{Yaml, YamlLoader};

use decker_doc::{Author, BlockAttrs, BlockKind, Document, Listing, Metadata};
use decker_text::markdown::{self, Names};
use decker_text::Text;

use super::Importer;

/// The commands that define a TeX macro, at the start of a line.
const DEFINITIONS: [&str; 6] =
    ["\\newcommand", "\\renewcommand", "\\providecommand", "\\def\\", "\\DeclareMathOperator", "\\let\\"];

/// The most lines one definition may take: a brace left open would otherwise take the
/// rest of the file.
const DEFINITION_LINES: usize = 20;

/// Where the parts of the front are.
pub(super) struct Front {
    /// The YAML header, if there is one.
    pub yaml: Option<Header>,
    /// The index of the first line of the body.
    pub body: usize,
}

/// The YAML header, as it is written.
pub(super) struct Header {
    /// Its lines, without the `---` around them.
    text: String,
    /// The number of its first line in the source, from 1.
    number: usize,
}

/// An author as the header gives it, before the institutions are counted.
#[derive(Default)]
struct Person {
    /// What decker keeps of the author, but the institutions.
    author: Author,
    /// The numbers written after the name (`^1,2^`), from 1.
    marks: Vec<usize>,
    /// The institutions named in the author's own entry.
    own: Vec<String>,
}

/// Whether a line starts a TeX definition.
pub(super) fn is_definition(line: &str) -> bool {
    let line = line.trim_start();
    DEFINITIONS.iter().any(|command| line.starts_with(command))
}

/// The keys the pandoc export writes for pandoc-crossref.
const CROSSREF: [&str; 18] = [
    "codeBlockCaptions",
    "eqnPrefix",
    "eqnPrefixTemplate",
    "figPrefix",
    "figureTemplate",
    "figureTitle",
    "linkReferences",
    "listingTemplate",
    "listingTitle",
    "lofTitle",
    "lolTitle",
    "lotTitle",
    "lstPrefix",
    "secPrefix",
    "tableTemplate",
    "tableTitle",
    "tblPrefix",
    "titleDelim",
];

impl Importer<'_> {
    /// Reads the front of the file: its definitions go to the macros, and its YAML
    /// header is found.
    pub(super) fn front(&mut self, lines: &[&str]) -> Front {
        let mut at = 0;
        loop {
            at += lines[at..].iter().take_while(|line| line.trim().is_empty()).count();
            if at < lines.len() && is_definition(lines[at]) {
                at = self.definition(lines, at);
            } else {
                break;
            }
        }
        // A header opens with `---` followed by something: `---` before an empty line
        // is a horizontal rule.
        if lines.get(at).map(|line| line.trim_end()) == Some("---")
            && lines.get(at + 1).is_some_and(|line| !line.trim().is_empty())
        {
            let closes = |line: &&str| matches!(line.trim_end(), "---" | "...");
            if let Some(count) = lines[at + 1..].iter().position(closes) {
                let text = lines[at + 1..at + 1 + count].join("\n");
                return Front { yaml: Some(Header { text, number: at + 2 }), body: at + 2 + count };
            }
        }
        Front { yaml: None, body: at }
    }

    /// Takes the TeX definition that starts at line `at` into the macros, up to the line
    /// where its braces are closed. Gives the line after it.
    pub(super) fn definition(&mut self, lines: &[&str], at: usize) -> usize {
        let mut open = 0_i64;
        let mut next = at;
        while next < lines.len() && next < at + DEFINITION_LINES {
            let line = lines[next];
            self.macros.push_str(line);
            self.macros.push('\n');
            next += 1;
            let mut escaped = false;
            for character in line.chars() {
                match character {
                    '{' if !escaped => open += 1,
                    '}' if !escaped => open -= 1,
                    _ => {}
                }
                escaped = character == '\\' && !escaped;
            }
            if open <= 0 {
                break;
            }
        }
        next
    }

    /// Reads the YAML header into the metadata of the document.
    pub(super) fn metadata(&mut self, header: &Header, document: &mut Document) {
        let parsed = match YamlLoader::load_from_str(&header.text) {
            Ok(parsed) => parsed,
            Err(error) => {
                let message = format!("Could not read the YAML header ({error}): it was left out.");
                self.report("pandoc.header", header.number, message);
                return;
            }
        };
        let Some(Yaml::Hash(map)) = parsed.first() else {
            self.report("pandoc.header", header.number, "The YAML header is not a map: it was left out.".into());
            return;
        };
        let mut meta = Metadata::default();
        let (mut people, mut institutes, mut ignored) = (Vec::new(), Vec::new(), Vec::new());
        for (key, value) in map {
            let Some(key) = key.as_str() else { continue };
            let number = header.line_of(key);
            match key {
                "title" => meta.title = self.header_text(value, number),
                "abstract" => meta.summary = self.header_text(value, number),
                "author" | "authors" => people = persons(value),
                "institute" => institutes = strings(value).iter().map(|name| unmarked(name)).collect(),
                "date" => meta.date = scalar(value),
                "lang" => meta.language = scalar(value),
                "keywords" => meta.keywords = keywords(value),
                "bibliography" => meta.bibliography = strings(value),
                "toc" | "table-of-contents" => {
                    // The pandoc export writes `toc` for a document that has its
                    // table of contents already.
                    let listed =
                        document.blocks().iter().any(|block| block.kind == BlockKind::Listing(Listing::Contents));
                    if value.as_bool() == Some(true) && !listed {
                        document.insert(0, BlockAttrs::default(), BlockKind::Listing(Listing::Contents));
                    }
                }
                // What pandoc-crossref is told: decker has the words of each language.
                other if CROSSREF.contains(&other) => {}
                other => ignored.push(other.to_string()),
            }
        }
        place_authors(people, institutes, &mut meta);
        document.meta = meta;
        if !ignored.is_empty() {
            let message = format!("These keys of the YAML header were left out: {}.", ignored.join(", "));
            self.mention("header", "pandoc.header-key", header.number, message);
        }
    }

    /// A text of the header (the title, the abstract): Markdown, whose formulas are TeX.
    fn header_text(&mut self, value: &Yaml, number: usize) -> Text {
        let source = match value {
            Yaml::Array(items) => items.iter().map(scalar).collect::<Vec<_>>().join("\n\n"),
            other => scalar(other),
        };
        if source.trim().contains("\n\n") {
            let message = "A header text with several paragraphs was joined into one.".to_string();
            self.mention("paragraphs", "pandoc.paragraphs", number, message);
        }
        let rewritten = self.inline(source.trim(), number);
        markdown::read(rewritten.trim(), &Names::default())
    }
}

impl Header {
    /// The number of the line where a key of the header is written; its first line when
    /// the key is not found at the start of a line.
    fn line_of(&self, key: &str) -> usize {
        let found = self.text.lines().position(|line| line.strip_prefix(key).is_some_and(|rest| rest.starts_with(':')));
        self.number + found.unwrap_or(0)
    }
}

/// A value written as one string: a string, a number, a truth value; empty for anything
/// else.
fn scalar(value: &Yaml) -> String {
    match value {
        Yaml::String(text) | Yaml::Real(text) => text.clone(),
        Yaml::Integer(number) => number.to_string(),
        Yaml::Boolean(truth) => truth.to_string(),
        _ => String::new(),
    }
}

/// A value that is one string or a list of them.
fn strings(value: &Yaml) -> Vec<String> {
    match value {
        Yaml::Array(items) => items.iter().map(scalar).filter(|item| !item.is_empty()).collect(),
        other => Some(scalar(other)).filter(|item| !item.is_empty()).into_iter().collect(),
    }
}

/// The keywords: a list, or one string where they are separated by commas.
fn keywords(value: &Yaml) -> Vec<String> {
    match value {
        Yaml::Array(_) => strings(value),
        other => scalar(other).split([',', ';']).map(str::trim).filter(|word| !word.is_empty()).map(plain).collect(),
    }
}

/// Words written as Markdown, as plain words: `O\'Neil` is `O'Neil`.
fn plain(words: &str) -> String {
    markdown::read(words.trim(), &Names::default()).to_plain()
}

/// The authors of the header: a name, a list of names, a list of maps.
fn persons(value: &Yaml) -> Vec<Person> {
    match value {
        Yaml::Array(items) => items.iter().map(person).collect(),
        other => vec![person(other)],
    }
}

/// One author: a name, perhaps with the numbers of its institutions after it, or a map.
fn person(value: &Yaml) -> Person {
    let Yaml::Hash(_) = value else {
        let (name, marks) = marked(&scalar(value));
        return Person { author: Author { name: plain(&name), ..Author::default() }, marks, own: Vec::new() };
    };
    let field = |key: &str| scalar(&value[key]);
    let (name, marks) = marked(&field("name"));
    let mut own = Vec::new();
    for key in ["affiliation", "affiliations", "institute"] {
        let found = match &value[key] {
            // A list of maps (`- name: University of Brest`) or of names.
            Yaml::Array(items) => items
                .iter()
                .map(|item| if item["name"].is_badvalue() { scalar(item) } else { scalar(&item["name"]) })
                .collect(),
            other => strings(other),
        };
        own.extend(found.into_iter().filter(|name| !name.is_empty()));
    }
    let corresponding = ["corresponding", "correspondence"].iter().any(|key| value[*key].as_bool() == Some(true));
    let author =
        Author { name: plain(&name), email: field("email"), orcid: field("orcid"), corresponding, ..Author::default() };
    Person { author, marks, own }
}

/// A name and the numbers written after it, `Ana Le Gall^1,2^`.
fn marked(name: &str) -> (String, Vec<usize>) {
    let name = name.trim();
    if let Some(before) = name.strip_suffix('^') {
        if let Some((name, numbers)) = before.rsplit_once('^') {
            let marks: Option<Vec<usize>> = numbers.split(',').map(|number| number.trim().parse().ok()).collect();
            if let Some(marks) = marks {
                return (name.trim().to_string(), marks);
            }
        }
    }
    (name.to_string(), Vec::new())
}

/// An institution without the number written before it, `^1^University of Brest`.
fn unmarked(name: &str) -> String {
    let rest = name.trim().strip_prefix('^').and_then(|rest| rest.split_once('^')).map(|(_, rest)| rest);
    plain(rest.unwrap_or(name))
}

/// Puts the authors in the metadata, with the rank of each one's institutions: those of
/// the list `institute` first, then those the authors name themselves.
fn place_authors(people: Vec<Person>, institutes: Vec<String>, meta: &mut Metadata) {
    meta.affiliations = institutes;
    let alone = meta.affiliations.len() == 1;
    for person in people {
        let mut author = person.author;
        // The numbers count from 1; ranks from 0.
        author.affiliations = person
            .marks
            .iter()
            .filter(|mark| (1..=meta.affiliations.len()).contains(*mark))
            .map(|mark| mark - 1)
            .collect();
        // One institution without numbers is everyone's.
        if alone && person.marks.is_empty() && person.own.is_empty() {
            author.affiliations.push(0);
        }
        for name in person.own {
            let name = plain(&name);
            let rank = match meta.affiliations.iter().position(|known| *known == name) {
                Some(rank) => rank,
                None => {
                    meta.affiliations.push(name);
                    meta.affiliations.len() - 1
                }
            };
            if !author.affiliations.contains(&rank) {
                author.affiliations.push(rank);
            }
        }
        meta.authors.push(author);
    }
}
