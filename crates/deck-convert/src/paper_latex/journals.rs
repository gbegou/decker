//! The classes of publishers, each after its own template: Elsevier
//! (`elsarticle`), the American Physical Society (`revtex4-2`), IEEE
//! (`IEEEtran`), Springer's Lecture Notes (`llncs`) and journals
//! (`svjour3`), the American Mathematical Society (`amsart`) and the ACM
//! (`acmart`).

use super::class::{author_date, numbers, Citations, DocumentClass, Jfm, TitleAuthor, TitleBlock};

fn abstract_of(title: &TitleBlock) -> String {
    if title.abstract_text.is_empty() {
        String::new()
    } else {
        format!("\\begin{{abstract}}\n{}\n\\end{{abstract}}\n", title.abstract_text)
    }
}

/// Elsevier's `elsarticle`: the whole title block is the `frontmatter`
/// environment that starts the document, with `\author[1]`,
/// `\address[1]`, `\ead`, `\cortext` and a `keyword` environment. The
/// class brings natbib and the publisher's bibliography styles.
pub struct Elsarticle;

impl DocumentClass for Elsarticle {
    fn name(&self) -> &str {
        "elsarticle"
    }

    fn citations(&self, style: &str) -> Citations {
        if author_date(style) {
            Citations { package: None, command: "citep", style: "elsarticle-harv", setup: "\\biboptions{authoryear}" }
        } else {
            Citations { package: None, command: "cite", style: "elsarticle-num", setup: "" }
        }
    }

    fn title(&self, _title: &TitleBlock) -> String {
        String::new()
    }

    fn front(&self, title: &TitleBlock) -> String {
        let mut out = String::from("\\begin{frontmatter}\n\n");
        out.push_str(&format!("\\title{{{}}}\n\n", title.title));
        let mut corresponding = false;
        for a in &title.authors {
            let marks =
                if a.affiliations.is_empty() { String::new() } else { format!("[{}]", numbers(&a.affiliations)) };
            let mark = if a.corresponding { "\\corref{cor}" } else { "" };
            corresponding |= a.corresponding;
            out.push_str(&format!("\\author{marks}{{{}{mark}}}\n", a.name));
            if !a.email.is_empty() {
                out.push_str(&format!("\\ead{{{}}}\n", a.email));
            }
        }
        if corresponding {
            out.push_str("\\cortext[cor]{Corresponding author}\n");
        }
        for (i, text) in title.affiliations.iter().enumerate() {
            out.push_str(&format!("\\address[{}]{{{text}}}\n", i + 1));
        }
        if !title.date.is_empty() {
            out.push_str(&format!("\\date{{{}}}\n", title.date));
        }
        out.push('\n');
        let summary = abstract_of(title);
        if !summary.is_empty() {
            out.push_str(&summary);
            out.push('\n');
        }
        if !title.keywords.is_empty() {
            out.push_str(&format!("\\begin{{keyword}}\n{}\n\\end{{keyword}}\n\n", title.keywords.join(" \\sep ")));
        }
        out.push_str("\\end{frontmatter}\n\n");
        out
    }
}

/// The American Physical Society's REVTeX (also the American Institute
/// of Physics'): each `\author` is followed by its `\email` and its
/// `\affiliation`s, the abstract and `\keywords` come before
/// `\maketitle`, all of it in the document. The class brings natbib and its bibliography style.
pub struct Revtex {
    pub name: String,
}

impl DocumentClass for Revtex {
    fn name(&self) -> &str {
        &self.name
    }

    fn citations(&self, _style: &str) -> Citations {
        let style = match self.name.as_str() {
            "revtex4" => "apsrev",
            "revtex4-1" => "apsrev4-1",
            _ => "apsrev4-2",
        };
        Citations { package: None, command: "cite", style, setup: "" }
    }

    /// The class reads the title block in the document, not in the preamble.
    fn title(&self, _title: &TitleBlock) -> String {
        String::new()
    }

    fn front(&self, title: &TitleBlock) -> String {
        let mut out = format!("\\title{{{}}}\n", title.title);
        for a in &title.authors {
            out.push_str(&format!("\\author{{{}}}\n", a.name));
            if !a.email.is_empty() {
                let what = if a.corresponding { "[Corresponding author: ]" } else { "" };
                out.push_str(&format!("\\email{what}{{{}}}\n", a.email));
            }
            for n in &a.affiliations {
                if let Some(text) = title.affiliations.get(n - 1) {
                    out.push_str(&format!("\\affiliation{{{text}}}\n"));
                }
            }
        }
        out.push_str(&format!("\\date{{{}}}\n", title.date));
        out.push_str(&abstract_of(title));
        if !title.keywords.is_empty() {
            out.push_str(&format!("\\keywords{{{}}}\n", title.keywords.join(", ")));
        }
        out.push_str("\\maketitle\n\n");
        out
    }
}

/// IEEE's `IEEEtran`. A journal names its authors in a line, their
/// affiliations and addresses in the first page's footnote; a
/// conference (the class option `conference`) prints the affiliations
/// under the names. Keywords are the `IEEEkeywords` environment.
pub struct Ieeetran {
    pub conference: bool,
}

impl Ieeetran {
    fn conference_authors(title: &TitleBlock) -> String {
        const MARKS: usize = 9;
        // One affiliation for all: no marks.
        let marked = title.affiliations.len() > 1;
        let names: Vec<String> = title
            .authors
            .iter()
            .map(|a| {
                let marks: String = a
                    .affiliations
                    .iter()
                    .filter(|n| marked && **n <= MARKS)
                    .map(|n| format!("\\IEEEauthorrefmark{{{n}}}"))
                    .collect();
                format!("{}{marks}", a.name)
            })
            .collect();
        let mut out = format!("\\IEEEauthorblockN{{{}}}", Jfm::enumerate(&names, ", ", " and "));
        for (i, text) in title.affiliations.iter().enumerate() {
            let mark = if marked && i < MARKS { format!("\\IEEEauthorrefmark{{{}}}", i + 1) } else { String::new() };
            out.push_str(&format!("\n\\IEEEauthorblockA{{{mark}{text}}}"));
        }
        let mails: Vec<&str> = title.authors.iter().map(|a| a.email.as_str()).filter(|m| !m.is_empty()).collect();
        if !mails.is_empty() {
            out.push_str(&format!("\n\\IEEEauthorblockA{{{}}}", mails.join(", ")));
        }
        out
    }

    /// `A. One is with the …, and with the … (e-mail: …).`
    fn membership(title: &TitleBlock, a: &TitleAuthor) -> Option<String> {
        let places: Vec<String> =
            a.affiliations.iter().filter_map(|n| title.affiliations.get(n - 1)).cloned().collect();
        let mail = if a.email.is_empty() { String::new() } else { format!(" (e-mail: {})", a.email) };
        match (places.is_empty(), mail.is_empty()) {
            (true, true) => None,
            (true, false) => Some(format!("{}{mail}.", a.name)),
            _ => Some(format!("{} is with {}{mail}.", a.name, Jfm::enumerate(&places, ", ", ", and with "))),
        }
    }
}

impl DocumentClass for Ieeetran {
    fn name(&self) -> &str {
        "IEEEtran"
    }

    fn citations(&self, _style: &str) -> Citations {
        Citations { package: None, command: "cite", style: "IEEEtran", setup: "" }
    }

    fn title(&self, title: &TitleBlock) -> String {
        let mut out = format!("\\title{{{}}}\n", title.title);
        if self.conference {
            out.push_str(&format!("\\author{{{}}}\n", Self::conference_authors(title)));
        } else {
            let names: Vec<String> = title.authors.iter().map(|a| a.name.clone()).collect();
            let notes: Vec<String> = title
                .authors
                .iter()
                .filter_map(|a| Self::membership(title, a))
                .map(|note| format!("%\n\\thanks{{{note}}}"))
                .collect();
            out.push_str(&format!("\\author{{{}{}}}\n", Jfm::enumerate(&names, ", ", " and "), notes.concat()));
        }
        out
    }

    fn front(&self, title: &TitleBlock) -> String {
        let mut out = String::from("\\maketitle\n\n");
        let summary = abstract_of(title);
        if !summary.is_empty() {
            out.push_str(&summary);
            out.push('\n');
        }
        if !title.keywords.is_empty() {
            out.push_str(&format!("\\begin{{IEEEkeywords}}\n{}\n\\end{{IEEEkeywords}}\n\n", title.keywords.join(", ")));
        }
        out
    }

    fn float_placement(&self) -> &'static str {
        "[!t]"
    }

    /// Lettered appendices, each with its title.
    fn appendix(&self) -> &'static str {
        "\\appendices"
    }
}

/// Springer's Lecture Notes in Computer Science (`llncs`): authors with
/// `\inst` marks separated by `\and`, one `\institute` with the
/// addresses, the keywords inside the abstract.
pub struct Llncs;

impl DocumentClass for Llncs {
    fn name(&self) -> &str {
        "llncs"
    }

    fn citations(&self, _style: &str) -> Citations {
        Citations { package: None, command: "cite", style: "splncs04", setup: "" }
    }

    fn title(&self, title: &TitleBlock) -> String {
        let mut out = format!("\\title{{{}}}\n", title.title);
        // An address goes with its author's first institute.
        let mut institutes: Vec<(String, Vec<&str>)> =
            title.affiliations.iter().map(|text| (text.clone(), vec![])).collect();
        let mut names = vec![];
        for a in &title.authors {
            let mut of: Vec<usize> = a.affiliations.iter().copied().filter(|n| *n <= institutes.len()).collect();
            if !a.email.is_empty() {
                if of.is_empty() {
                    if institutes.len() == title.affiliations.len() {
                        institutes.push((String::new(), vec![]));
                    }
                    of.push(institutes.len());
                }
                institutes[of[0] - 1].1.push(&a.email);
            }
            let marks = if institutes.len() > 1 && !of.is_empty() {
                format!("\\inst{{{}}}", numbers(&of))
            } else {
                String::new()
            };
            names.push(format!("{}{marks}", a.name));
        }
        out.push_str(&format!("\\author{{{}}}\n", names.join(" \\and\n  ")));
        if title.authors.len() > 2 {
            let short: Vec<String> = title.authors.iter().map(|a| Jfm::short_name(&a.plain)).collect();
            let running = if short.len() > 3 { format!("{} et al.", short[0]) } else { short.join(" \\and ") };
            out.push_str(&format!("\\authorrunning{{{}}}\n", super::text::escape(&running)));
        }
        let lines: Vec<String> = institutes
            .iter()
            .map(|(text, mails)| {
                let mails = if mails.is_empty() { String::new() } else { format!("\\email{{{}}}", mails.join(", ")) };
                let between = if text.is_empty() || mails.is_empty() { "" } else { "\\\\\n  " };
                format!("{text}{between}{mails}")
            })
            .collect();
        if !lines.is_empty() {
            out.push_str(&format!("\\institute{{{}}}\n", lines.join(" \\and\n  ")));
        }
        out
    }

    fn front(&self, title: &TitleBlock) -> String {
        let mut out = String::from("\\maketitle\n\n");
        if !title.abstract_text.is_empty() || !title.keywords.is_empty() {
            out.push_str(&format!("\\begin{{abstract}}\n{}\n", title.abstract_text));
            if !title.keywords.is_empty() {
                out.push_str(&format!("\\keywords{{{}}}\n", title.keywords.join(" \\and ")));
            }
            out.push_str("\\end{abstract}\n\n");
        }
        out
    }
}

/// The American Mathematical Society's `amsart` and `amsproc`: each
/// `\author` with its `\address` and `\email`, `\keywords`, and the
/// abstract before `\maketitle`.
pub struct Amsart {
    pub name: String,
}

impl DocumentClass for Amsart {
    fn name(&self) -> &str {
        &self.name
    }

    fn citations(&self, style: &str) -> Citations {
        Citations {
            package: None,
            command: "cite",
            style: if author_date(style) { "amsalpha" } else { "amsplain" },
            setup: "",
        }
    }

    fn title(&self, title: &TitleBlock) -> String {
        let mut out = format!("\\title{{{}}}\n", title.title);
        for a in &title.authors {
            out.push_str(&format!("\\author{{{}}}\n", a.name));
            for n in &a.affiliations {
                if let Some(text) = title.affiliations.get(n - 1) {
                    out.push_str(&format!("\\address{{{text}}}\n"));
                }
            }
            if !a.email.is_empty() {
                out.push_str(&format!("\\email{{{}}}\n", a.email));
            }
        }
        if !title.keywords.is_empty() {
            out.push_str(&format!("\\keywords{{{}}}\n", title.keywords.join(", ")));
        }
        out.push_str(&format!("\\date{{{}}}\n", title.date));
        out
    }

    fn front(&self, title: &TitleBlock) -> String {
        let mut out = abstract_of(title);
        out.push_str("\\maketitle\n\n");
        out
    }
}

/// The ACM's `acmart`: each `\\author` with its `\\email` and its
/// `\\affiliation` (an `\\institution`, and a `\\country` the class
/// asks for), then in the document the abstract and `\\keywords` before
/// `\\maketitle`. The class brings its fonts (with their own maths
/// symbols), natbib, hyperref and the ACM bibliography style.
pub struct Acmart;

impl Acmart {
    /// An affiliation as the class wants it: the last part after a comma
    /// is the country when there are several.
    fn affiliation(text: &str) -> String {
        match text.rsplit_once(',') {
            Some((place, country)) if !place.trim().is_empty() => {
                format!("\\affiliation{{\\institution{{{}}}\\country{{{}}}}}\n", place.trim(), country.trim())
            }
            // The class refuses an empty country, not an empty group.
            _ => format!(
                "\\affiliation{{\\institution{{{}}}\\country{{{{}}}}}} % ACM asks for the country\n",
                text.trim()
            ),
        }
    }
}

impl DocumentClass for Acmart {
    fn name(&self) -> &str {
        "acmart"
    }

    fn brings(&self) -> &'static [&'static str] {
        &["amssymb", "natbib", "hyperref"]
    }

    fn sets_fonts(&self) -> bool {
        true
    }

    fn hyperref(&self) -> bool {
        false
    }

    fn warnings(&self, title: &TitleBlock) -> Vec<String> {
        let missing = title.affiliations.iter().filter(|a| !a.contains(',')).count();
        if missing == 0 {
            vec![]
        } else {
            vec![format!(
                "the ACM class asks for the country of each affiliation: {missing} of them have none (write it last, after a comma)"
            )]
        }
    }

    fn citations(&self, _style: &str) -> Citations {
        Citations { package: None, command: "cite", style: "ACM-Reference-Format", setup: "" }
    }

    fn title(&self, title: &TitleBlock) -> String {
        let mut out = format!("\\title{{{}}}\n", title.title);
        for a in &title.authors {
            out.push_str(&format!("\\author{{{}}}\n", a.name));
            if !a.email.is_empty() {
                out.push_str(&format!("\\email{{{}}}\n", a.email));
            }
            for n in &a.affiliations {
                if let Some(text) = title.affiliations.get(n - 1) {
                    out.push_str(&Self::affiliation(text));
                }
            }
        }
        if !title.keywords.is_empty() {
            out.push_str(&format!("\\keywords{{{}}}\n", title.keywords.join(", ")));
        }
        out
    }

    fn front(&self, title: &TitleBlock) -> String {
        let mut out = abstract_of(title);
        out.push_str("\\maketitle\n\n");
        out
    }
}

/// Springer's journals (`svjour3`): authors separated by `\\and`, one
/// `\\institute` with each author's addresses after `\\at`, the keywords
/// inside the abstract. Its bibliography styles (`spmpsci`, `spbasic`)
/// come with the journal's template, in the document's `latex` folder.
pub struct Svjour3;

impl DocumentClass for Svjour3 {
    fn name(&self) -> &str {
        "svjour3"
    }

    fn citations(&self, style: &str) -> Citations {
        if author_date(style) {
            Citations {
                package: Some(super::class::Package::new("natbib")),
                command: "citep",
                style: "spbasic",
                setup: "",
            }
        } else {
            Citations { package: None, command: "cite", style: "spmpsci", setup: "" }
        }
    }

    fn title(&self, title: &TitleBlock) -> String {
        let mut out = format!("\\title{{{}}}\n", title.title);
        let names: Vec<String> = title.authors.iter().map(|a| a.name.clone()).collect();
        out.push_str(&format!("\\author{{{}}}\n", names.join(" \\and ")));
        let institutes: Vec<String> = title
            .authors
            .iter()
            .filter(|a| !a.affiliations.is_empty() || !a.email.is_empty())
            .map(|a| {
                let places: Vec<String> =
                    a.affiliations.iter().filter_map(|n| title.affiliations.get(n - 1)).cloned().collect();
                let mut line = a.name.clone();
                if !places.is_empty() {
                    line.push_str(&format!(" \\at {}", places.join(" \\\\ ")));
                }
                if !a.email.is_empty() {
                    line.push_str(&format!(" \\\\\n  \\email{{{}}}", a.email));
                }
                line
            })
            .collect();
        if !institutes.is_empty() {
            out.push_str(&format!("\\institute{{{}}}\n", institutes.join(" \\and\n  ")));
        }
        out.push_str(&format!("\\date{{{}}}\n", title.date));
        out
    }

    fn front(&self, title: &TitleBlock) -> String {
        let mut out = String::from("\\maketitle\n\n");
        if !title.abstract_text.is_empty() || !title.keywords.is_empty() {
            out.push_str(&format!("\\begin{{abstract}}\n{}\n", title.abstract_text));
            if !title.keywords.is_empty() {
                out.push_str(&format!("\\keywords{{{}}}\n", title.keywords.join(" \\and ")));
            }
            out.push_str("\\end{abstract}\n\n");
        }
        out
    }
}
