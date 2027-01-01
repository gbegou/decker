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

use decker_doc::{FileMetadata, Theorem};
use decker_layout::{Journal, Numeral};

use super::blocks::environment_name;
use super::floats::number;
use super::letters::{Engine, FALLBACK};
use super::styles::count;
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

/// What counts apart. The counters are kept where a part starts and put back where it ends, so it stands in a group;
/// `\@ifundefined` passes over those the document has no package for. A part in another is counted with it.
const APART: &str = r"\makeatletter
\newcommand{\apartcounters}[1]{\@for\apartcounter:=COUNTERS\do{\@ifundefined{c@\apartcounter}{}{%
  \expandafter#1\expandafter{\apartcounter}}}}
\newcommand{\enterapart}[1]{%
  \@ifundefined{c@apart\apartletter#1}{\newcounter{apart\apartletter#1}}{}%
  \@ifundefined{c@text#1}{\newcounter{text#1}}{}%
  \setcounter{text#1}{\value{#1}}\setcounter{#1}{\value{apart\apartletter#1}}%
  \@namedef{the#1}{\apartletter\arabic{#1}}\@namedef{theH#1}{\apartletter\arabic{#1}}}
\newcommand{\leaveapart}[1]{\setcounter{apart\apartletter#1}{\value{#1}}\setcounter{#1}{\value{text#1}}}
\newcommand{\startapart}[1]{\ifdefined\apartletter\let\stopapart\relax\else
  \def\apartletter{#1}\def\stopapart{\apartcounters\leaveapart}\apartcounters\enterapart
  MARK\fi}
\makeatother
";

/// The environment of what is only in some editions, with the letter before its numbers.
const APART_BLOCK: &str = r"\newenvironment{apart}[1]{\startapart{#1}\ignorespaces}{\par\stopapart}
";

/// The environment of a solution: upright.
const SOLUTION: &str = r"\newenvironment{solution}[1][]{\par\addvspace{\medskipamount}\startapart{LETTER}%
  \noindent\textbf{WORD\if\relax\detokenize{#1}\relax\else\ (#1)\fi.}\ \ignorespaces}%
  {\par\stopapart\addvspace{\medskipamount}}
";

impl Writer<'_> {
    /// The lines of the packages that the body asked for, but those the class loads itself or clashes with.
    fn package_lines(&mut self, journal: &Journal) -> String {
        let wanted = |package: &str| !journal.latex.not_loaded.iter().any(|name| name == package);
        let mut out = String::new();
        // First the packages of the table, in its order, then those the formulas asked
        // for, which the table does not know.
        for (package, options) in PACKAGES {
            if self.packages.remove(package) && wanted(package) {
                match journal.latex.package_lines.get(package) {
                    Some(line) => out.push_str(&format!("{line}\n")),
                    None => out.push_str(&usepackage(package, options)),
                }
            }
        }
        for package in self.packages.iter().filter(|package| !matches!(**package, "amsmath" | "amssymb")) {
            if wanted(package) {
                out.push_str(&usepackage(package, ""));
            }
        }
        out
    }

    /// The preamble: everything before `\begin{document}`. It is written after the
    /// body, which tells what it has to declare.
    /// `text` is what follows it, whose characters say what LuaLaTeX has to be told.
    pub(super) fn preamble(&mut self, text: &str) -> String {
        let class = self.layout.latex_class.clone();
        let own = class.name.is_empty();
        let journal = class.journal();
        // What the class loads itself, or clashes with, is not loaded again.
        let wanted = |package: &str| !journal.latex.not_loaded.iter().any(|name| name == package);
        self.listings = self.packages.contains("listings");
        let styles = if own { self.styles() } else { String::new() };
        self.indexed = self.packages.contains("makeidx");
        // Editors read this line, and run the program it names.
        let mut out = String::from(if self.engine == Engine::Lua { "% !TEX program = lualatex\n" } else { "" });
        let languages = self.babel_options(text);
        if journal.latex.loads_babel {
            // Before the class: a package loaded a second time with other options is an error.
            out.push_str(&format!("\\PassOptionsToPackage{{{languages}}}{{babel}}\n"));
        }
        out.push_str(&if own { self.own_class() } else { class_line(&class.name, &class.options) });
        out.push_str(match self.engine {
            Engine::Pdf => "\\usepackage[T1]{fontenc}\n\\usepackage[utf8]{inputenc}\n",
            Engine::Lua => FALLBACK,
        });
        if wanted("babel") {
            out.push_str(&self.babel_lines(&languages, text));
        }
        for package in ["amsmath", "amssymb"].into_iter().filter(|package| wanted(package)) {
            out.push_str(&usepackage(package, ""));
        }
        if self.notations.is_some() {
            self.packages.extend(["nomencl", "acro"]);
        }
        out.push_str(&self.package_lines(journal));
        if own {
            out.push_str(&self.captions());
            out.push_str(&self.paragraphs());
        }
        if self.cited {
            out.push_str(&if own { self.natbib() } else { journal_natbib(journal) });
        }
        if wanted("hyperref") {
            out.push_str("\\usepackage{hyperref}\n");
        }
        if !own {
            out.push_str(&self.captions_of_journal());
        }
        out.push_str(&self.equation_margin());
        if !journal.latex.preamble.is_empty() {
            let _ = writeln!(out, "{}", journal.latex.preamble);
        }
        out.push_str(&styles);
        out.push_str(&self.declarations());
        out.push_str(&self.properties());
        if !class.preamble.is_empty() {
            let _ = writeln!(out, "{}", class.preamble.trim_end());
        }
        out
    }

    /// How paragraphs are told apart: by a space between them, or by their first line. The classes of LaTeX push the
    /// first line in.
    fn paragraphs(&self) -> String {
        let text = &self.layout.text;
        if text.indent > 0.0 {
            return format!("{}\\setlength{{\\parindent}}{{{}bp}}\n", self.first_paragraphs(), number(text.indent));
        }
        // LaTeX counts from the usual place of the next line, decker from the foot of the letters.
        let skip = (text.paragraph_spacing - text.leading).max(0.0) * text.size;
        format!("\\usepackage[skip={}bp, indent=0bp]{{parskip}}\n", number(skip))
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
            if self.layout.headings.chapters {
                // `report` starts its chapters on any page unless it is told.
                options.push(String::from("openright"));
            }
        }
        // `report` puts the title on a page of its own unless it is told, `article` only when it is.
        match (page.title_page, self.layout.headings.chapters) {
            (true, false) => options.push(String::from("titlepage")),
            (false, true) => options.push(String::from("notitlepage")),
            _ => {}
        }
        if self.layout.numbering.equations_left {
            options.push(String::from("leqno"));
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
        let mut sides: Vec<String> = sides.iter().map(|(name, value)| format!("{name}={}bp", number(*value))).collect();
        if !self.layout.header.is_empty() {
            // The line of the running head is higher than what LaTeX leaves for it.
            sides.push(String::from("headheight=15bp, headsep=12bp"));
        }
        let _ = writeln!(out, "\\usepackage[{}]{{geometry}}", sides.join(", "));
        out
    }

    /// Whether the first paragraph after a heading is pushed in, where the layout and LaTeX do not agree:
    /// LaTeX does it in French and in Spanish only, as decker unless it is told otherwise.
    fn first_paragraphs(&self) -> &'static str {
        let text = &self.layout.text;
        let french = crate::languages::same("fr", &self.language);
        match (text.indent > 0.0, text.indent_first, self.layout.words.indents_first) {
            (true, true, false) => "\\usepackage{indentfirst}\n",
            (true, false, true) if french => "\\frenchsetup{IndentFirst=false}\n",
            _ => "",
        }
    }

    /// The lines that load `natbib` and choose how the entries are listed, for a
    /// document that names no class.
    fn natbib(&self) -> String {
        // The layout names a CSL style; LaTeX has its own. What matters most is kept:
        // whether entries are cited by number or by author and year.
        if is_numbered(&self.layout.citation_style) {
            String::from("\\usepackage[numbers,sort&compress]{natbib}\n\\bibliographystyle{unsrtnat}\n")
        } else {
            String::from("\\usepackage{natbib}\n\\bibliographystyle{plainnat}\n")
        }
    }

    /// What the PDF is to say of itself, when the document asks for something of its own; nothing
    /// otherwise.
    ///
    /// An anonymous file needs more than empty fields: pdfTeX copies the title and the author of
    /// each PDF drawing into the PDF it makes, with the name of its file, unless it is told not to.
    fn properties(&self) -> String {
        let meta = &self.document.meta;
        if meta.file == FileMetadata::default() {
            return String::new();
        }
        let written = meta.written();
        let fields = [
            ("title", written.title),
            ("author", written.authors.join("; ")),
            ("subject", written.subject),
            ("keywords", written.keywords.join(", ")),
        ];
        let fields: Vec<String> =
            fields.iter().map(|(name, value)| format!("pdf{name}={{{}}}", escape(value))).collect();
        let mut out = String::from("% What the PDF says of itself.\n");
        if written.anonymous {
            out.push_str(match self.engine {
                Engine::Pdf => {
                    "\\ifdefined\\pdfsuppressptexinfo\\pdfsuppressptexinfo=-1 \\fi\n\
                     \\ifdefined\\pdfinfoomitdate\\pdfinfoomitdate=1 \\fi\n"
                }
                Engine::Lua => "\\pdfvariable suppressoptionalinfo 1023\\relax\n",
            });
        }
        // The classes of some journals load `hyperref` themselves, or not at all.
        let _ = writeln!(out, "\\AtBeginDocument{{\\ifdefined\\hypersetup\\hypersetup{{{}}}\\fi}}", fields.join(","));
        out
    }

    /// What the parts counted apart need: counters of their own for the formulas, the figures, the notes and the
    /// theorems they hold, S1, S2…. Those of the text find their numbers again after them.
    fn apart(&self) -> String {
        let defined = &self.layout.latex_class.journal().latex.defines;
        let mut counters: Vec<String> =
            ["equation", "figure", "table", "lstlisting", "footnote"].map(String::from).into();
        let is_numbered = |kind: &&String| Theorem { kind: (*kind).clone(), ..Theorem::default() }.is_numbered();
        counters.extend(self.theorems.iter().filter(is_numbered).map(|kind| environment_name(kind, defined)));
        let mark = match self.layout.notes.numeral {
            Numeral::Arabic => String::new(),
            other => format!("\\renewcommand{{\\thefootnote}}{{\\apartletter {}}}%\n  ", count(other, "footnote")),
        };
        let mut out = String::new();
        if self.has_apart || self.solution_letter.is_some() {
            out = APART.replace("COUNTERS", &counters.join(",")).replace("MARK", &mark);
        }
        if self.has_apart {
            out.push_str(APART_BLOCK);
        }
        if self.theorems.contains(Theorem::SOLUTION) {
            let word = escape(&self.layout.words.theorem(Theorem::SOLUTION));
            let solution = SOLUTION.replace("WORD", &word);
            out.push_str(&match &self.solution_letter {
                Some(letter) => solution.replace("LETTER", &escape(letter)),
                // Counted with the rest: there is nothing to start nor to stop.
                None => solution.replace("\\startapart{LETTER}", "").replace("\\stopapart", ""),
            });
        }
        out
    }

    /// What the body needs declared: the kinds of theorems, the index, the notations.
    fn declarations(&mut self) -> String {
        let mut out = String::new();
        // Some journals' classes define the usual theorems themselves.
        let journal = self.layout.latex_class.journal();
        let defined = &journal.latex.defines;
        // The class of Astronomy & Astrophysics has a `\newtheorem` of its own, which takes two fonts as well.
        let fonts =
            if journal.latex.classes.iter().any(|class| class == "aa") { "{\\bfseries}{\\itshape}" } else { "" };
        let mut chosen = String::new();
        for kind in &self.theorems {
            let environment = environment_name(kind, defined);
            if kind == Theorem::SOLUTION {
                continue;
            }
            // `proof` is an environment `amsthm` already has.
            if kind != "proof" && !defined.contains(&environment) {
                let title = self.theorem_word(kind);
                let style = self.theorem_style(kind);
                // A style is that of all that is declared after it.
                if style != chosen {
                    out.push_str(if style.is_empty() { "\\theoremstyle{plain}\n" } else { &style });
                    chosen.clone_from(&style);
                }
                // With the star, no number: remarks and examples have none on the pages.
                let is_numbered = (Theorem { kind: kind.clone(), ..Theorem::default() }).is_numbered();
                let star = if is_numbered { "" } else { "*" };
                // As the figures: Theorem 2.1.
                let within = match (self.layout.numbering.figures_by_section, self.layout.headings.chapters) {
                    (true, chapters) if is_numbered => {
                        if chapters {
                            "[chapter]"
                        } else {
                            "[section]"
                        }
                    }
                    _ => "",
                };
                let _ = writeln!(out, "\\newtheorem{star}{{{}}}{{{title}}}{within}{fonts}", environment);
            }
        }
        if self.has_apart || self.theorems.contains(Theorem::SOLUTION) {
            out.push_str(&self.apart());
        }
        self.answers.iter().for_each(|drawn| out.push_str(&drawn.defined()));
        if !self.answers.is_empty() {
            // A formula that ends a question is not cut from the space for its answer.
            out.push_str("\\postdisplaypenalty=10000\n");
        }
        if self.notations.is_some() {
            let _ = writeln!(out, "\\makenomenclature\n\\input{{{}}}", super::NOTATIONS_FILE.trim_end_matches(".tex"));
            let _ = writeln!(out, "\\renewcommand{{\\nomname}}{{{}}}", escape(&self.layout.symbols_title));
        }
        if self.indexed {
            out.push_str("\\makeindex\n");
        }
        out
    }
}

/// Whether a block is a figure of several pictures, with a caption each.
/// Whether a citation style cites by number, by its name.
pub(super) fn is_numbered(style: &str) -> bool {
    let style = style.to_lowercase();
    ["ieee", "numeric", "vancouver", "nature", "science", "ama"].iter().any(|name| style.contains(name))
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
/// record; empty when the class loads it itself. (The style of the entries is named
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
