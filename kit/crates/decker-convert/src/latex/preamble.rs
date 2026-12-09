//! What comes before the text: the class and the packages.
//!
//! A document whose layout names a LaTeX class (a journal's) is written for that
//! class, which then decides of the page and of the type. Without one the document is
//! an `article` (a `report` when it has chapters), with the page of its layout.
//!
//! What a journal's class asks of the preamble (the packages it loads itself, its
//! bibliography style) is in the journal's record, found with
//! [`LatexClass::journal`](decker_layout::LatexClass::journal).

use std::fmt::Write as _;

use decker_layout::Journal;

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
        let journal = class.journal();
        // What the class loads itself, or clashes with, is not loaded again.
        let wanted = |package: &str| !journal.latex.not_loaded.iter().any(|name| name == package);
        self.indexed = self.packages.contains("makeidx");
        let mut out = if own { self.own_class() } else { class_line(&class.name, &class.options) };
        out.push_str("\\usepackage[T1]{fontenc}\n\\usepackage[utf8]{inputenc}\n");
        if let Some(language) = babel(&self.document.meta.language) {
            let _ = writeln!(out, "\\usepackage[{language}]{{babel}}");
        }
        for package in ["amsmath", "amssymb"].into_iter().filter(|package| wanted(package)) {
            out.push_str(&usepackage(package, ""));
        }
        if self.notations.is_some() {
            self.packages.extend(["nomencl", "acro"]);
        }
        // First the packages of the table, in its order, then those the formulas asked
        // for, which the table does not know.
        for (package, options) in PACKAGES {
            if self.packages.remove(package) && wanted(package) {
                out.push_str(&usepackage(package, options));
            }
        }
        for package in self.packages.iter().filter(|package| !matches!(**package, "amsmath" | "amssymb")) {
            if wanted(package) {
                out.push_str(&usepackage(package, ""));
            }
        }
        if self.cited {
            out.push_str(&if own { self.natbib() } else { journal_natbib(journal) });
        }
        if wanted("hyperref") {
            out.push_str("\\usepackage{hyperref}\n");
        }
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

    /// The lines that load `natbib` and choose how the works are listed, for a
    /// document that names no class.
    fn natbib(&self) -> String {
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
        // Some journals' classes define the usual theorems themselves.
        let defined = &self.layout.latex_class.journal().latex.defines;
        for kind in &self.theorems {
            // `proof` is an environment `amsthm` already has.
            if kind != "proof" && !defined.contains(&environment_name(kind)) {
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
}

/// The line that names a class, with its options.
fn class_line(name: &str, options: &[String]) -> String {
    if options.is_empty() {
        format!("\\documentclass{{{name}}}\n")
    } else {
        format!("\\documentclass[{}]{{{name}}}\n", options.join(","))
    }
}

/// The line that loads `natbib` for a journal's class, with the options of its
/// record; empty when the class loads it itself. (The style of the works is named
/// with their list, in the body: `blocks.rs`.)
fn journal_natbib(journal: &Journal) -> String {
    if journal.latex.not_loaded.iter().any(|name| name == "natbib") {
        String::new()
    } else {
        usepackage("natbib", &journal.bibliography.natbib)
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
