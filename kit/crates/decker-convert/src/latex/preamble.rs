//! What comes before the text: the class, the packages, the title and its authors.
//!
//! A document whose layout names a LaTeX class (a journal's) is written for that
//! class, which then decides of the page and of the type. Without one the document is
//! an `article` (a `report` when it has chapters), with the page of its layout.

use std::fmt::Write as _;

use super::blocks::environment_name;
use super::floats::number;
use super::{escape, Writer};

/// The packages the body can ask for, in the order they are loaded, with the options
/// of each. `hyperref` is not here: it is always loaded, and last.
const PACKAGES: [(&str, &str); 14] = [
    ("amsthm", ""),
    ("graphicx", ""),
    ("adjustbox", "export"),
    ("subcaption", ""),
    ("pdflscape", ""),
    ("array", ""),
    ("booktabs", ""),
    ("multirow", ""),
    ("listings", ""),
    ("xcolor", ""),
    // Without `normalem`, `ulem` would underline what `\emph` slants.
    ("ulem", "normalem"),
    ("makeidx", ""),
    ("nomencl", ""),
    ("acro", ""),
];

impl Writer<'_> {
    /// The preamble: everything before `\begin{document}`. It is written after the
    /// body, which tells what it has to declare.
    pub(super) fn preamble(&mut self) -> String {
        let class = self.layout.latex_class.clone();
        let own = class.name.is_empty();
        self.indexed = self.packages.contains("makeidx");
        let mut out = if own { self.own_class() } else { class_line(&class.name, &class.options) };
        out.push_str("\\usepackage[T1]{fontenc}\n\\usepackage[utf8]{inputenc}\n");
        if let Some(language) = babel(&self.document.meta.language) {
            let _ = writeln!(out, "\\usepackage[{language}]{{babel}}");
        }
        out.push_str("\\usepackage{amsmath}\n\\usepackage{amssymb}\n");
        if self.notations.is_some() {
            self.packages.extend(["nomencl", "acro"]);
        }
        // First the packages of the table, in its order, then those the formulas asked
        // for, which the table does not know.
        for (package, options) in PACKAGES {
            if self.packages.remove(package) {
                out.push_str(&usepackage(package, options));
            }
        }
        for package in self.packages.iter().filter(|package| !matches!(**package, "amsmath" | "amssymb")) {
            out.push_str(&usepackage(package, ""));
        }
        if self.cited {
            out.push_str(&self.natbib(own));
        }
        out.push_str("\\usepackage{hyperref}\n");
        out.push_str(&self.declarations());
        if !class.preamble.is_empty() {
            let _ = writeln!(out, "{}", class.preamble.trim_end());
        }
        out
    }

    /// The class and the page of a document that names no class: `article` or `report`,
    /// with the paper and the margins of the layout.
    fn own_class(&self) -> String {
        let (page, text) = (&self.layout.page, &self.layout.text);
        // The classes of LaTeX know three sizes of type: the nearest is taken.
        let size =
            [10.0, 11.0, 12.0].into_iter().min_by(|a, b| (a - text.size).abs().total_cmp(&(b - text.size).abs()));
        let mut options = vec![format!("{}pt", size.unwrap_or(10.0))];
        if page.columns > 1 {
            options.push(String::from("twocolumn"));
        }
        if page.two_sided {
            options.push(String::from("twoside"));
        }
        let class = if self.layout.headings.chapters { "report" } else { "article" };
        let mut out = class_line(class, &options);
        // `bp` is the point of PDF, which is the point the layout counts in.
        let sides = [
            ("paperwidth", page.width),
            ("paperheight", page.height),
            ("top", page.top),
            ("bottom", page.bottom),
            ("left", page.left),
            ("right", page.right),
        ];
        let sides: Vec<String> = sides.iter().map(|(name, value)| format!("{name}={}bp", number(*value))).collect();
        let _ = writeln!(out, "\\usepackage[{}]{{geometry}}", sides.join(", "));
        out
    }

    /// The lines that load `natbib` and choose how the works are listed. A journal's
    /// class chooses for itself: only the package is loaded then.
    fn natbib(&self, own: bool) -> String {
        if !own {
            return String::from("\\usepackage{natbib}\n");
        }
        // The layout names a CSL style; LaTeX has its own. What matters most is kept:
        // whether works are cited by number or by author and year.
        let style = self.layout.citation_style.to_lowercase();
        let numbered =
            ["ieee", "numeric", "vancouver", "nature", "science", "ama"].iter().any(|name| style.contains(name));
        if numbered {
            String::from("\\usepackage[numbers,sort&compress]{natbib}\n\\bibliographystyle{unsrtnat}\n")
        } else {
            String::from("\\usepackage{natbib}\n\\bibliographystyle{plainnat}\n")
        }
    }

    /// What the body needs declared: the kinds of theorems, the index, the notations.
    fn declarations(&mut self) -> String {
        let mut out = String::new();
        for kind in &self.theorems {
            // `proof` is an environment `amsthm` already has.
            if kind != "proof" {
                let title = escape(&self.layout.words.theorem(kind));
                let _ = writeln!(out, "\\newtheorem{{{}}}{{{title}}}", environment_name(kind));
            }
        }
        if self.notations.is_some() {
            let _ = writeln!(out, "\\makenomenclature\n\\input{{{}}}", super::NOTATIONS_FILE.trim_end_matches(".tex"));
        }
        if self.indexed {
            out.push_str("\\makeindex\n");
        }
        out
    }

    /// The title, the authors and the abstract: the lines after `\begin{document}`.
    /// Empty for a document that has no title.
    pub(super) fn title(&mut self) -> String {
        let meta = &self.document.meta;
        let mut out = String::new();
        if !meta.title.is_empty() {
            let block = self.document.blocks().first().map_or(decker_doc::BlockId(0), |block| block.id);
            let title = self.text(&meta.title.clone(), block);
            let _ = writeln!(out, "\\title{{{title}}}");
            out.push_str(&self.authors());
            let _ = writeln!(out, "\\date{{{}}}\n\\maketitle\n", escape(&self.document.meta.date));
        }
        let meta = &self.document.meta;
        if !meta.summary.is_empty() {
            let block = self.document.blocks().first().map_or(decker_doc::BlockId(0), |block| block.id);
            let summary = self.text(&meta.summary.clone(), block);
            let _ = writeln!(out, "\\begin{{abstract}}\n{summary}\n\\end{{abstract}}\n");
        }
        let keywords = &self.document.meta.keywords;
        if !keywords.is_empty() {
            let words: Vec<String> = keywords.iter().map(|word| escape(word)).collect();
            let title = escape(&self.layout.words.keywords);
            let _ = writeln!(out, "\\noindent\\textbf{{{title}}} {}\n", words.join(", "));
        }
        out
    }

    /// The authors, for `\maketitle`: each with the numbers of their institutions, and
    /// the institutions under them. Classes each have their own commands for this;
    /// these lines are what every class reads.
    fn authors(&self) -> String {
        let meta = &self.document.meta;
        let numbered = meta.affiliations.len() > 1;
        let mut names = Vec::new();
        for author in &meta.authors {
            let mut name = escape(&author.name);
            if numbered && !author.affiliations.is_empty() {
                // The ranks count from 0; readers count from 1.
                let ranks: Vec<String> = author.affiliations.iter().map(|rank| (rank + 1).to_string()).collect();
                let _ = write!(name, "\\textsuperscript{{{}}}", ranks.join(","));
            }
            if !author.email.is_empty() {
                let _ = write!(name, "\\thanks{{\\texttt{{{}}}}}", escape(&author.email));
            }
            names.push(name);
        }
        let mut lines: Vec<String> = Vec::new();
        for (rank, affiliation) in meta.affiliations.iter().enumerate() {
            let mark = if numbered { format!("\\textsuperscript{{{}}}", rank + 1) } else { String::new() };
            // Smaller than the names. Each line of `\author` is a cell of a table, and
            // a size lasts to the end of its cell: it is said again on each line.
            lines.push(format!("\\small {mark}{}", escape(affiliation)));
        }
        let mut out = format!("\\author{{{}", names.join(" \\and "));
        if !lines.is_empty() {
            // Under the names: `\\` starts a line inside `\author`.
            let _ = write!(out, "\\\\[1ex]\n  {}", lines.join("\\\\\n  "));
        }
        out.push_str("}\n");
        out
    }
}

/// The line that names a class, with its options.
fn class_line(name: &str, options: &[String]) -> String {
    if options.is_empty() {
        format!("\\documentclass{{{name}}}\n")
    } else {
        format!("\\documentclass[{}]{{{name}}}\n", options.join(","))
    }
}

/// The line that loads a package, with its options.
fn usepackage(package: &str, options: &str) -> String {
    if options.is_empty() {
        format!("\\usepackage{{{package}}}\n")
    } else {
        format!("\\usepackage[{options}]{{{package}}}\n")
    }
}

/// The name `babel` knows a language by; `None` for one decker has no name for, which
/// is then set as English.
fn babel(language: &str) -> Option<&'static str> {
    // `fr-CA` is French: only what is before the dash counts.
    let code = language.split(['-', '_']).next().unwrap_or(language);
    let name = match code {
        "en" | "" => "english",
        "fr" => "french",
        "de" => "ngerman",
        "es" => "spanish",
        "it" => "italian",
        "pt" => "portuguese",
        "nl" => "dutch",
        "sv" => "swedish",
        "da" => "danish",
        "pl" => "polish",
        _ => return None,
    };
    Some(name)
}
