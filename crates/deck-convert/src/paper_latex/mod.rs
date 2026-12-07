//! A written document as a LaTeX project, with the class of its layout.
//!
//! [`export_latex`] writes the project of a document's folder: `main.tex`,
//! the bibliography, the notations (`notations.tex`), the figures.
//! [`main_tex`] is the text alone, from the document and what its folder
//! brings ([`Sources`]). How a class wants its title block and structure
//! is in [`class`].
//!
//! In a text, as in the Typst view: `$…$` is a formula, `@label` refers to
//! a labelled block (`\ref`, `\eqref`), `@key` cites the bibliography
//! (`\cite`, natbib's `\citep`) and `@name` of an acronym of the notations
//! prints it (`\ac{name}`). `@{name}` is read as well, for these and for a
//! notation (`{\name}`).

pub mod class;
mod journals;
pub(crate) mod text;

#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Component, Path};

use deck_core::model::{Align, Color, RevisionKind, Run, Script};
use deck_core::notations::{flat_name, LatexTarget, NotationSet};
use deck_core::paper::{BlockKind, Linked, Paper};

pub use class::{class_named, Citations, DocumentClass, Package, Referred, TitleAuthor, TitleBlock};
use text::{equation_rows, escape, file_stem, inline_math, label_name, typst_names, url_escape};

/// The export's main file.
pub const MAIN_FILE: &str = "main.tex";
/// The notations, as LaTeX commands, next to the main file.
pub const NOTATIONS_FILE: &str = "notations.tex";

/// What an export wrote and what it could not carry.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LatexExport {
    /// The files written, relative to the output folder.
    pub files: Vec<String>,
    pub warnings: Vec<String>,
}

/// What a document's folder brings to its text.
#[derive(Debug, Default, Clone)]
pub struct Sources {
    /// The keys of the bibliography: `@key` cites them.
    pub bib_keys: Vec<String>,
    /// The BibTeX file `\bibliography` reads, without its extension; `None`
    /// without one.
    pub bibliography: Option<String>,
    /// The notations the document uses: their acronyms are `\ac{name}`, and
    /// [`NOTATIONS_FILE`] is read by the preamble.
    pub notations: Option<NotationSet>,
    /// For a figure's `src`, the file `\includegraphics` reads (relative to
    /// the main file), or why there is none.
    pub figures: HashMap<String, Result<String, String>>,
    /// The citation style of `deck_core::cite::STYLES` nearest to a CSL
    /// file's; `None` to cite with the bibliography's own.
    pub style: Option<String>,
}

/// The LaTeX source of a formula in Typst math syntax. The one place the
/// export converts maths: a converter that resolves the names of the
/// notations (`velocity` to `\velocity`) is given them here.
fn convert_math(source: &str, notations: Option<&NotationSet>) -> Result<crate::typst_math::Converted, String> {
    let arguments = |name: &str| {
        let found = notations?.notations.iter().find(|n| n.name == name)?;
        Some(found.arguments as usize)
    };
    crate::typst_math::convert(source, &arguments)
}

/// The notation file of a document's folder as the document uses it (the
/// entries of its tags), with the language of its texts; `None` without a
/// file, an error for one that cannot be read.
pub fn read_notations(paper: &Paper, paper_dir: &Path) -> Result<Option<(NotationSet, String)>, String> {
    let Some(set) = NotationSet::load(paper_dir).map_err(|e| e.to_string())? else { return Ok(None) };
    let usage = paper.notations.clone().unwrap_or_default();
    let language = if usage.language.is_empty() { paper.meta.language.clone() } else { usage.language };
    Ok(Some((set.subset(&usage.tags), language)))
}

/// Writes the document of `paper_dir` as a LaTeX project in `out_dir`:
/// `main.tex`, the bibliography, the notations, the figures.
pub fn export_latex(paper: &Paper, paper_dir: &Path, out_dir: &Path) -> Result<LatexExport, String> {
    let write = |name: &str, bytes: &[u8]| -> Result<(), String> {
        let path = out_dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let mut export = LatexExport { files: vec![MAIN_FILE.to_string()], warnings: vec![] };
    let mut sources = Sources::default();

    if let Some(bib) = &paper.bibliography {
        if deck_core::cite::is_csl_file(&bib.style) {
            let nearest = deck_core::cite::nearest_style(&bib.style, &paper_dir.join("typst"));
            export.warnings.push(format!(
                "citation style {}: BibTeX does not read CSL: cited as {nearest} is, give the journal's .bst in the layout's preamble",
                bib.style
            ));
            sources.style = Some(nearest);
        }
        let path = paper_dir.join("typst").join(&bib.file);
        match std::fs::read_to_string(&path) {
            Err(e) => export.warnings.push(format!("bibliography {}: {e}: its citations stay as text", bib.file)),
            Ok(text) => {
                sources.bib_keys = deck_core::cite::bib_keys(&text);
                let file = Path::new(&bib.file);
                if file.extension().is_some_and(|x| x.eq_ignore_ascii_case("bib")) {
                    let stem = file_stem(&file.file_stem().unwrap_or_default().to_string_lossy());
                    write(&format!("{stem}.bib"), text.as_bytes())?;
                    export.files.push(format!("{stem}.bib"));
                    sources.bibliography = Some(stem);
                } else {
                    export.warnings.push(format!(
                        "bibliography {}: BibTeX reads .bib files only: the references are not listed",
                        bib.file
                    ));
                }
            }
        }
    }

    match read_notations(paper, paper_dir) {
        Err(e) => export.warnings.push(format!("notations: {e}: not exported")),
        Ok(None) => {}
        // `\DeclareRobustCommand` defines a command whether LaTeX has one of that name (`\Re`) or not.
        Ok(Some((set, language))) => match set.to_latex(&language, LatexTarget::NomenclAcro, "DeclareRobustCommand") {
            Err(e) => export.warnings.push(format!("notations: {e}: not exported")),
            Ok(tex) => {
                write(NOTATIONS_FILE, tex.as_bytes())?;
                export.files.push(NOTATIONS_FILE.to_string());
                sources.notations = Some(set);
            }
        },
    }

    let mut pictures = figures::Pictures::new(paper, paper_dir, out_dir);
    for block in &paper.blocks {
        let BlockKind::Figure { src, panels, .. } = &block.kind else { continue };
        let srcs = if panels.is_empty() { vec![src] } else { panels.iter().map(|p| &p.src).collect() };
        for src in srcs {
            if sources.figures.contains_key(src) {
                continue;
            }
            let file = pictures.file(src);
            if let Ok(name) = &file {
                export.files.push(name.clone());
            }
            sources.figures.insert(src.clone(), file);
        }
    }

    // What LaTeX needs beside the main file and the installation lacks: the
    // class of a journal, its bibliography style, a logo.
    let mut beside = vec![];
    latex_files(&paper_dir.join(LATEX_DIR), "", &mut beside);
    for (name, path) in beside {
        if export.files.contains(&name) {
            export.warnings.push(format!("{LATEX_DIR}/{name}: the export writes a file of that name: not copied"));
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        write(&name, &bytes)?;
        export.files.push(name);
    }

    let (tex, warnings) = main_tex(paper, &sources);
    write(MAIN_FILE, tex.as_bytes())?;
    export.warnings.extend(warnings);
    Ok(export)
}

/// The folder of a document whose files are copied beside the main file
/// of its LaTeX export.
pub const LATEX_DIR: &str = "latex";

/// The files of `dir` and of its folders, with their path from it.
fn latex_files(dir: &Path, prefix: &str, out: &mut Vec<(String, std::path::PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if name.starts_with('.') {
            continue;
        }
        if entry.path().is_dir() {
            latex_files(&entry.path(), &format!("{name}/"), out);
        } else {
            out.push((name, entry.path()));
        }
    }
}

/// The document as LaTeX (`main.tex`), with what could not be carried.
pub fn main_tex(paper: &Paper, sources: &Sources) -> (String, Vec<String>) {
    let class_name = paper.layout.latex_class.as_ref().map(|c| c.name.as_str()).unwrap_or("");
    let class_options = paper.layout.latex_class.as_ref().map(|c| c.options.as_slice()).unwrap_or(&[]);
    // Chapters, when the class has them (`article` gives way to `report`).
    let chapters = paper.layout.chapters
        && (matches!(class_name, "" | "article") || crate::latex_layout::has_chapters(class_name));
    let class = class_named(
        if chapters && matches!(class_name, "" | "article") { "report" } else { class_name },
        class_options,
    );
    let style = sources.style.as_deref().or(paper.bibliography.as_ref().map(|b| b.style.as_str())).unwrap_or("");
    let mut labels = HashMap::new();
    let appendices = paper.appendix_start().unwrap_or(usize::MAX);
    for (index, block) in paper.blocks.iter().enumerate() {
        let to = match &block.kind {
            BlockKind::Heading { .. } if index >= appendices => Referred::Appendix,
            BlockKind::Heading { level: 1, .. } if chapters => Referred::Chapter,
            BlockKind::Heading { .. } => Referred::Section,
            BlockKind::Equation { .. } => Referred::Equation,
            BlockKind::Figure { .. } => Referred::Figure,
            BlockKind::Table { .. } => Referred::Table,
            BlockKind::Code { .. } => Referred::Listing,
            BlockKind::Theorem { kind, .. } if kind != "proof" => Referred::Theorem(
                deck_core::paper::THEOREMS.iter().find(|(k, _)| k == kind).map_or("theorem", |(k, _)| k),
            ),
            _ => continue,
        };
        for label in block.labels() {
            labels.entry(label).or_insert(to);
        }
    }
    let mut writer = Writer {
        paper,
        sources,
        citations: class.citations(style),
        class,
        labels,
        warnings: vec![],
        colors: false,
        links: false,
        lines: false,
        highlights: false,
        endnotes: paper.layout.endnotes,
        noted: false,
        notes: 0,
        alt: false,
        landscape: false,
        long_tables: false,
        indexed: false,
        change_authors: vec![],
        math_packages: vec![],
        cited: false,
        chapters,
    };
    if paper.layout.chapters && !chapters {
        writer.warn(format!("the class {class_name} has no chapters: level 1 headings are sections"));
    }
    // The texts first: they tell which packages the preamble loads.
    let title = writer.title_block();
    let body = writer.body();
    if !paper.math_preamble.trim().is_empty() {
        writer.warn("the document's own Typst definitions (its math preamble) are not exported: define them in the LaTeX preamble".into());
    }
    for warning in writer.class.warnings(&title) {
        writer.warn(warning);
    }
    // LaTeX's symbols and letters run out.
    let last = match paper.layout.footnote_numbering.trim() {
        "*" => 9,
        "a" | "A" => 26,
        _ => usize::MAX,
    };
    if !writer.endnotes && writer.notes > last {
        writer.warn(format!(
            "{} footnotes, numbered `{}`: LaTeX has only {last} such marks and stops at the next one",
            writer.notes,
            paper.layout.footnote_numbering.trim()
        ));
    }
    let preamble = writer.preamble(&title);
    let mut out = preamble;
    if writer.endnotes && writer.noted {
        // The title of the notes (the endnotes package's word is English).
        let word = deck_core::cite::notes_word(&paper.meta.language);
        if word != "Notes" {
            let _ = writeln!(out, "\\renewcommand{{\\notesname}}{{{word}}}");
        }
    }
    out.push_str("\\begin{document}\n\n");
    // What captions call figures and tables, and how tables are numbered
    // (after `\\begin{document}`, where babel sets its words).
    let layout = &paper.layout;
    let mut names = crate::latex_layout::within_sections(layout, writer.chapters);
    if !layout.figure_name.trim().is_empty() {
        let _ = writeln!(names, "\\renewcommand{{\\figurename}}{{{}}}", escape(layout.figure_name.trim()));
    }
    if !layout.table_name.trim().is_empty() {
        let _ = writeln!(names, "\\renewcommand{{\\tablename}}{{{}}}", escape(layout.table_name.trim()));
    }
    names.push_str(&crate::latex_layout::roman_tables(layout, writer.chapters));
    if !names.is_empty() {
        out.push_str(&names);
        out.push('\n');
    }
    if paper.main_matter_start().is_some() {
        // The front matter, numbered i, ii…
        out.push_str("\\pagenumbering{roman}\n\n");
    }
    let front = writer.class.front(&title);
    if out.contains("\\fancypagestyle{plain}") && !front.contains("\\maketitle") {
        // Without a title too, the first page has no header.
        out.push_str("\\thispagestyle{plain}\n\n");
    }
    out.push_str(&front);
    out.push_str(&body);
    if writer.endnotes && writer.noted {
        // The notes, after the text, before the references.
        out.push_str("\\theendnotes\n\n");
    }
    if let Some(file) = &sources.bibliography {
        let _ = write!(out, "\\bibliographystyle{{{}}}\n\\bibliography{{{file}}}\n", writer.citations.style);
    }
    out.truncate(out.trim_end().len());
    out.push_str("\n\n\\end{document}\n");
    (out, writer.warnings)
}

/// Whether a preamble loads a package.
fn loads(preamble: &str, package: &str) -> bool {
    ["\\usepackage", "\\RequirePackage"].iter().flat_map(|command| preamble.split(command).skip(1)).any(|rest| {
        let rest = rest.trim_start();
        let rest = if rest.starts_with('[') { rest.split_once(']').map(|(_, r)| r).unwrap_or("") } else { rest };
        rest.trim_start()
            .strip_prefix('{')
            .and_then(|r| r.split_once('}'))
            .is_some_and(|(names, _)| names.split(',').any(|n| n.trim() == package))
    })
}

/// Text that starts a list item or a row: a `[` there would be read as
/// the argument of the command before it.
fn guarded(text: &str) -> String {
    if text.starts_with('[') {
        format!("{{}}{text}")
    } else {
        text.to_string()
    }
}

/// The babel name of a language code.
fn babel_language(language: &str) -> Option<&'static str> {
    Some(match language.split(['-', '_']).next().unwrap_or("") {
        "fr" => "french",
        "de" => "ngerman",
        "es" => "spanish",
        "it" => "italian",
        "pt" => "portuguese",
        "nl" => "dutch",
        _ => return None,
    })
}

/// What `@name` stands for.
#[derive(Clone, Copy)]
enum Target {
    Block(Referred),
    Citation,
    Acronym,
    Notation,
}

struct Writer<'a> {
    paper: &'a Paper,
    /// Level 1 headings are `\chapter`s.
    chapters: bool,
    sources: &'a Sources,
    class: Box<dyn DocumentClass>,
    citations: Citations,
    /// The labels of the blocks.
    labels: HashMap<&'a str, Referred>,
    warnings: Vec<String>,
    /// A text is colored: xcolor is needed.
    colors: bool,
    /// The text has links: hyperref, or url where the class has no hyperref.
    links: bool,
    /// A text is underlined or struck: ulem.
    lines: bool,
    /// A text is highlighted: soul's `\hl`.
    highlights: bool,
    /// The notes are endnotes.
    endnotes: bool,
    /// A note was written.
    noted: bool,
    /// How many notes the text has.
    notes: usize,
    /// A picture has an alternative text: graphicx's `alt` key, made
    /// known to the LaTeX that predates it.
    alt: bool,
    /// A block is on a page turned sideways: pdflscape.
    landscape: bool,
    /// A table goes on over the pages: longtable.
    long_tables: bool,
    /// The text has entries of the index, or the index is printed: makeidx.
    indexed: bool,
    /// The authors of the tracked changes, in the order met: `\added[id=a1]`
    /// is the first one's (the changes package). `None` for changes without author.
    change_authors: Vec<Option<String>>,
    /// The packages the converted formulas need.
    math_packages: Vec<&'static str>,
    /// The text cites.
    cited: bool,
}

impl Writer<'_> {
    /// Adds a warning, once.
    fn warn(&mut self, warning: String) {
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    /// The preamble: the layout's (class, page, fonts), the packages the
    /// text needs, the notations, the title block.
    fn preamble(&self, title: &TitleBlock) -> String {
        let layout = &self.paper.layout;
        let mut out = crate::latex_layout::to_latex(layout);
        if out.trim().is_empty() {
            // No layout writer: the class, as it is.
            let given = layout.latex_class.as_ref();
            let options = given.map(|c| c.options.join(",")).unwrap_or_default();
            let options = if options.is_empty() { String::new() } else { format!("[{options}]") };
            out = format!("\\documentclass{options}{{{}}}\n", self.class.name());
            if !self.class.sets_fonts() {
                out.push_str("\\usepackage[T1]{fontenc}\n");
            }
            if let Some(preamble) = given.map(|c| c.preamble.trim()).filter(|p| !p.is_empty()) {
                out.push_str(preamble);
                out.push('\n');
            }
            if !layout.heading_numbers {
                out.push_str("\\setcounter{secnumdepth}{0}\n");
            }
        } else if !out.ends_with('\n') {
            out.push('\n');
        }

        // Numbered lists inside numbered lists: numbered as on screen
        // (1., 1., 1. unless the layout says otherwise), not (a), i.
        let nested = self
            .paper
            .blocks
            .iter()
            .any(|b| matches!(b.kind, BlockKind::ListItem { ordered: true, level, .. } if level > 0));
        let standard = layout.latex_class.as_ref().is_none_or(|c| crate::latex_layout::is_standard_class(&c.name));
        if nested && standard && !out.contains("\\labelenumii") {
            out += &crate::latex_layout::enumerate_labels(layout);
        }

        let has = |kind: fn(&BlockKind) -> bool| self.paper.blocks.iter().any(|b| kind(&b.kind));
        let mut packages = vec![Package::new("amsmath"), Package::new("amssymb")];
        packages.extend(self.math_packages.iter().map(|name| Package::new(name)));
        if let Some(language) = babel_language(&title.language).filter(|_| self.class.babel()) {
            packages.push(Package::with("babel", language));
        }
        if has(|k| matches!(k, BlockKind::Figure { .. })) {
            packages.push(Package::new("graphicx"));
        }
        if has(|k| matches!(k, BlockKind::Figure { panels, .. } if !panels.is_empty())) {
            packages.push(Package::new("subcaption"));
        }
        if has(|k| matches!(k, BlockKind::Table { .. })) {
            packages.push(Package::new("booktabs"));
        }
        if has(|k| matches!(k, BlockKind::Table { widths, .. } if !widths.is_empty())) {
            packages.push(Package::new("array"));
        }
        if has(|k| matches!(k, BlockKind::Table { spans, .. } if spans.iter().any(|s| s.rows > 1))) {
            packages.push(Package::new("multirow"));
        }
        let listings = has(|k| matches!(k, BlockKind::Code { .. }));
        if listings {
            packages.push(Package::new("listings"));
        }
        if self.colors || self.highlights {
            packages.push(Package::new("xcolor"));
        }
        if self.highlights {
            packages.push(Package::new("soul"));
        }
        if self.endnotes && self.noted {
            packages.push(Package::new("endnotes"));
        }
        if self.links && !self.class.hyperref() {
            packages.push(Package::new("url"));
        }
        if self.landscape {
            packages.push(Package::new("pdflscape"));
        }
        if self.long_tables {
            packages.push(Package::new("longtable"));
        }
        if self.lines {
            // normalem: \emph stays italic.
            packages.push(Package::with("ulem", "normalem"));
        }
        packages.extend(self.class.packages(title));
        if self.cited || self.sources.bibliography.is_some() {
            packages.extend(self.citations.package.clone());
        }
        let mut lines = vec![];
        for p in packages {
            if !loads(&out, p.name) && !lines.contains(&p.line()) && !self.class.brings().contains(&p.name) {
                lines.push(p.line());
            }
        }
        if listings {
            lines.push(LISTINGS_SETUP.into());
        }
        if self.alt {
            lines.push("\\makeatletter\\@ifundefined{KV@Gin@alt}{\\define@key{Gin}{alt}{}}{}\\makeatother".into());
        }
        let styles = style_setup(self.paper);
        if !styles.is_empty() {
            lines.push(styles);
        }
        let theorems = theorem_setup(self.paper);
        if !theorems.is_empty() {
            lines.push(theorems);
        }
        if (self.cited || self.sources.bibliography.is_some()) && !self.citations.setup.is_empty() {
            lines.push(self.citations.setup.into());
        }
        if self.sources.notations.is_some() {
            // What the notation file asks for before it is read.
            if !loads(&out, "nomencl") {
                lines.push("\\usepackage{nomencl}".into());
                lines.push("\\makenomenclature".into());
            }
            if !loads(&out, "acro") {
                lines.push("\\usepackage{acro}".into());
            }
            lines.push(format!("\\input{{{}}}", NOTATIONS_FILE.trim_end_matches(".tex")));
        }
        if self.indexed && !loads(&out, "makeidx") {
            // makeindex main, between two LaTeX runs, sorts the entries.
            lines.push("\\usepackage{makeidx}".into());
            lines.push("\\makeindex".into());
        }
        if !self.change_authors.is_empty() && !loads(&out, "changes") {
            // The tracked changes, marked as on the screen; `final` as the
            // package's option prints the text with them accepted.
            lines.push("\\usepackage[ulem={normalem}]{changes}".into());
            for (n, author) in self.change_authors.iter().enumerate() {
                if let Some(author) = author {
                    let color = deck_core::paper::author_color(author).trim_start_matches('#');
                    lines.push(format!("\\definecolor{{decker-a{}}}{{HTML}}{{{}}}", n + 1, color.to_uppercase()));
                    lines.push(format!(
                        "\\definechangesauthor[name={{{}}}, color=decker-a{}]{{a{}}}",
                        escape(author),
                        n + 1,
                        n + 1
                    ));
                }
            }
        }
        if self.class.hyperref() && !loads(&out, "hyperref") {
            lines.push("\\usepackage{hyperref}".into());
        }
        // What the layout's running head prints of the title block.
        if out.contains("\\providecommand{\\deckertitle}") {
            lines.push(format!("\\renewcommand{{\\deckertitle}}{{{}}}", title.title));
        }
        if out.contains("\\providecommand{\\deckerauthors}") {
            let names: Vec<&str> = title.authors.iter().map(|a| a.name.as_str()).collect();
            lines.push(format!("\\renewcommand{{\\deckerauthors}}{{{}}}", names.join(", ")));
        }
        out.push_str(&lines.join("\n"));
        out.push_str("\n\n");
        out.push_str(&self.class.title(title));
        out.push('\n');
        out
    }

    /// The title block, its texts written for LaTeX.
    fn title_block(&mut self) -> TitleBlock {
        let paper = self.paper;
        let meta = &paper.meta;
        let known = meta.affiliations.len();
        let mut authors = vec![];
        for a in &meta.authors {
            if a.affiliations.iter().any(|&i| i >= known) {
                self.warn(format!("author {}: an affiliation that is not in the list is left out", a.name));
            }
            authors.push(TitleAuthor {
                name: self.inline(&a.name),
                plain: a.name.clone(),
                affiliations: a.affiliations.iter().filter(|&&i| i < known).map(|i| i + 1).collect(),
                email: escape(&a.email),
                corresponding: a.corresponding,
            });
        }
        TitleBlock {
            title: self.inline(&meta.title),
            plain_title: meta.title.clone(),
            authors,
            affiliations: meta.affiliations.iter().map(|t| self.inline(t)).collect(),
            abstract_text: self.inline(meta.abstract_text.trim()),
            keywords: meta.keywords.iter().map(|k| self.inline(k)).collect(),
            date: self.inline(&meta.date),
            language: meta.language.clone(),
        }
    }

    /// A formula in Typst syntax as LaTeX maths, without delimiters. One
    /// that cannot be converted is written as its source, in text.
    fn math(&mut self, source: &str) -> String {
        match convert_math(source, self.sources.notations.as_ref()) {
            // An empty line ends a paragraph, which no formula may hold.
            Ok(done) => {
                for package in done.packages {
                    if !self.math_packages.contains(&package) {
                        self.math_packages.push(package);
                    }
                }
                done.latex.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n")
            }
            Err(e) => {
                self.warn(format!("formula `{source}` is not converted ({e}): its Typst source is written as text"));
                format!("\\text{{{}}}", escape(source))
            }
        }
    }

    /// What `name` after an `@` stands for: a labelled block, else a key of
    /// the bibliography, else an acronym; in braces, a notation as well.
    fn target(&self, name: &str, braced: bool) -> Option<Target> {
        if let Some(to) = self.labels.get(name) {
            return Some(Target::Block(*to));
        }
        if self.sources.bib_keys.iter().any(|k| k == name) {
            return Some(Target::Citation);
        }
        let set = self.sources.notations.as_ref()?;
        if set.acronyms.iter().any(|a| a.name == name) {
            return Some(Target::Acronym);
        }
        (braced && set.notations.iter().any(|n| n.name == name && n.arguments == 0)).then_some(Target::Notation)
    }

    /// Plain text as LaTeX: escaped, its `$…$` formulas converted, its
    /// `@name` references, citations and acronyms written as commands, its
    /// `^[…]` footnotes.
    fn inline(&mut self, text: &str) -> String {
        let mut out = String::new();
        for (note, piece) in deck_core::paper::notes(text) {
            if note {
                // `^[text]` is a footnote, or an endnote (the endnotes package).
                let command = if self.endnotes { "endnote" } else { "footnote" };
                self.noted = true;
                self.notes += 1;
                let _ = write!(out, "\\{command}{{{}}}", self.inline(&piece[2..piece.len() - 1]));
                continue;
            }
            for (math, part) in inline_math(piece) {
                if math {
                    let _ = write!(out, "${}$", self.math(&typst_names(part)));
                    continue;
                }
                for linked in deck_core::paper::links(part) {
                    match linked {
                        Linked::Text(text) => out.push_str(&self.references(text)),
                        Linked::Link { label, url, .. } => {
                            self.links = true;
                            out.push_str(&self.link(label, url));
                        }
                    }
                }
            }
        }
        out
    }

    /// A link: `\href` with hyperref, else its label and the address in
    /// a footnote, which print keeps.
    fn link(&mut self, label: Option<&str>, url: &str) -> String {
        let target = url_escape(&deck_core::paper::link_target(url));
        match (label, self.class.hyperref()) {
            // `www.…` as it is written, going to `https://www.…`.
            (None, true) if target != url_escape(url) => {
                format!("\\href{{{target}}}{{\\nolinkurl{{{}}}}}", url_escape(url))
            }
            (None, _) => format!("\\url{{{}}}", url_escape(url)),
            (Some(label), true) => format!("\\href{{{target}}}{{{}}}", self.references(label)),
            (Some(label), false) => format!("{}\\footnote{{\\url{{{target}}}}}", self.references(label)),
        }
    }

    /// Text without formulas as LaTeX.
    fn references(&mut self, text: &str) -> String {
        let mut spans: Vec<(usize, usize, &str, Target)> =
            deck_core::cite::citations(text, &|k| self.target(k, false).is_some())
                .into_iter()
                .filter_map(|(start, end, key)| Some((start, end, key, self.target(key, false)?)))
                .collect();
        let mut from = 0;
        while let Some(i) = text[from..].find("@{") {
            let start = from + i;
            from = start + 2;
            let Some(len) = text[from..].find('}') else { break };
            let name = &text[from..from + len];
            if let Some(target) = self.target(name, true) {
                from += len + 1;
                spans.push((start, from, name, target));
            }
        }
        spans.sort_by_key(|s| s.0);

        let command = self.citations.command;
        let mut out = String::new();
        // Citations that follow each other are one command.
        let mut keys: Vec<&str> = vec![];
        let flush = |keys: &mut Vec<&str>, out: &mut String| {
            if !keys.is_empty() {
                let _ = write!(out, "\\{command}{{{}}}", keys.join(","));
                keys.clear();
            }
        };
        let mut at = 0;
        for (start, end, name, target) in spans {
            if start < at {
                continue;
            }
            let gap = &text[at..start];
            // `@key[p. 12]`, `@fig:a[Fig.]`, `@fig:a[]`.
            let supplement = match target {
                Target::Citation | Target::Block(_) => deck_core::cite::supplement(text, end),
                _ => None,
            };
            at = supplement.map_or(end, |(after, _)| after);
            let alone = supplement.is_none();
            if matches!(target, Target::Citation) && alone && !keys.is_empty() && gap.chars().all(char::is_whitespace) {
                keys.push(name);
                continue;
            }
            flush(&mut keys, &mut out);
            out.push_str(&escape(gap));
            match (target, supplement) {
                (Target::Citation, Some((_, locator))) => {
                    self.cited = true;
                    let _ = write!(out, "\\{command}[{}]{{{name}}}", escape(locator).replace(". ", ".~"));
                }
                (Target::Citation, None) => {
                    self.cited = true;
                    keys.push(name);
                }
                // `@fig:a[page]`: the page it is on.
                (Target::Block(_), Some((_, word))) if deck_core::cite::is_page(word) => {
                    let word = deck_core::cite::page_word(&self.paper.meta.language);
                    let _ = write!(out, "{word}~\\pageref{{{}}}", label_name(name));
                }
                (Target::Block(to), Some((_, word))) => {
                    let number = if matches!(to, Referred::Equation) { "eqref" } else { "ref" };
                    let word = escape(word);
                    let space = if word.is_empty() { "" } else { "~" };
                    let _ = write!(out, "{word}{space}\\{number}{{{}}}", label_name(name));
                }
                (Target::Block(to), None) => {
                    out.push_str(&self.class.reference(to, &label_name(name), &self.paper.meta.language))
                }
                (Target::Acronym, _) => {
                    let _ = write!(out, "\\ac{{{}}}", flat_name(name));
                }
                (Target::Notation, _) => {
                    let _ = write!(out, "{{\\{}}}", flat_name(name));
                }
            }
        }
        flush(&mut keys, &mut out);
        out.push_str(&escape(&text[at..]));
        out
    }

    /// `body` in the style of a run.
    fn styled(&mut self, run: &Run, mut body: String) -> String {
        if body.is_empty() {
            return body;
        }
        // Innermost: soul's \hl does not take other commands' arguments.
        if run.highlight {
            self.highlights = true;
            body = format!("\\hl{{{body}}}");
        }
        if run.bold {
            body = format!("\\textbf{{{body}}}");
        }
        if run.italic {
            body = format!("\\textit{{{body}}}");
        }
        if run.smallcaps {
            body = format!("\\textsc{{{body}}}");
        }
        match run.script {
            Script::Super => body = format!("\\textsuperscript{{{body}}}"),
            Script::Sub => body = format!("\\textsubscript{{{body}}}"),
            Script::Normal => {}
        }
        if run.strike {
            self.lines = true;
            body = format!("\\sout{{{body}}}");
        }
        if run.underline {
            self.lines = true;
            body = format!("\\uline{{{body}}}");
        }
        if let Some(font) = &run.font {
            let name = font.to_lowercase();
            if ["mono", "courier", "consolas", "menlo"].iter().any(|m| name.contains(m)) {
                body = format!("\\texttt{{{body}}}");
            } else {
                self.warn(format!("the font of a text ({font}) is not exported: LaTeX keeps the document's font"));
            }
        }
        if let Some(size) = run.size {
            let ratio = size / self.paper.layout.size.max(1.0);
            let command = match ratio {
                r if r < 0.6 => "tiny",
                r if r < 0.75 => "scriptsize",
                r if r < 0.85 => "footnotesize",
                r if r < 0.95 => "small",
                r if r <= 1.05 => "",
                r if r < 1.3 => "large",
                r if r < 1.55 => "Large",
                r if r < 1.9 => "LARGE",
                _ => "huge",
            };
            if !command.is_empty() {
                body = format!("{{\\{command} {body}}}");
            }
        }
        if let Some(color) = run.color.filter(|c| *c != Color::BLACK) {
            self.colors = true;
            body = format!("\\textcolor[HTML]{{{}}}{{{body}}}", color.to_hex().trim_start_matches('#'));
        }
        if let Some(style) = &run.style {
            body = format!("{}{{{body}}}", style_command(style));
        }
        body
    }

    /// Styled text as LaTeX. A line break in it is `\\` when `breaks`, a
    /// space otherwise (a heading, a caption, a cell).
    fn runs(&mut self, runs: &[Run], breaks: bool) -> String {
        const BREAK: &str = "\\\\\n";
        let mut out = String::new();
        for run in runs {
            // A tracked change: its text in `\added` or `\deleted`.
            let Some(revision) = &run.revision else {
                self.run_text(run, breaks, &mut out);
                continue;
            };
            {
                let author = Some(revision.author.trim().to_string()).filter(|a| !a.is_empty());
                let n = match self.change_authors.iter().position(|a| *a == author) {
                    Some(n) => n,
                    None => {
                        self.change_authors.push(author.clone());
                        self.change_authors.len() - 1
                    }
                };
                let id = if author.is_some() { format!("[id=a{}]", n + 1) } else { String::new() };
                let command = match revision.kind {
                    RevisionKind::Insertion => "added",
                    RevisionKind::Deletion => "deleted",
                };
                let mut inner = String::new();
                self.run_text(run, breaks, &mut inner);
                let _ = write!(out, "\\{command}{id}{{{inner}}}");
            }
        }
        while let Some(rest) = out.strip_suffix(BREAK) {
            out.truncate(rest.len());
        }
        // `\\` would read a `[` or a `*` after it as its own.
        out.replace("\\\\\n[", "\\\\\n{}[").replace("\\\\\n*", "\\\\\n{}*")
    }

    /// The text of a run, with its style and its entry of the index.
    fn run_text(&mut self, run: &Run, breaks: bool, out: &mut String) {
        const BREAK: &str = "\\\\\n";
        if run.math {
            let formula = format!("${}$", self.math(&run.text));
            out.push_str(&self.styled(run, formula));
            return;
        }
        for (i, piece) in run.text.split('\n').enumerate() {
            if i > 0 {
                // LaTeX has no line to end before the first word.
                if breaks && !out.trim().is_empty() {
                    out.push_str(BREAK);
                } else if !out.is_empty() && !out.ends_with(char::is_whitespace) {
                    out.push(' ');
                }
            }
            let body = self.inline(piece);
            out.push_str(&self.styled(run, body));
        }
        // An entry of the index, after its words; makeidx's own
        // characters quoted.
        if let Some(term) = deck_core::paper::index_term(run) {
            self.indexed = true;
            let mut quoted = String::new();
            for c in escape(&term).chars() {
                if matches!(c, '!' | '@' | '|' | '"') {
                    quoted.push('"');
                }
                quoted.push(c);
            }
            let _ = write!(out, "\\index{{{quoted}}}");
        }
    }

    /// A display formula: one line, or lines in `aligned` (with alignment
    /// points) or `gathered`, under one number.
    fn equation(&mut self, source: &str) -> String {
        let rows = equation_rows(source);
        if let [row] = rows.as_slice() {
            if let [cell] = row.as_slice() {
                return format!("  {}\n", self.math(cell).replace('\n', "\n  "));
            }
        }
        let environment = if rows.iter().any(|r| r.len() > 1) { "aligned" } else { "gathered" };
        let lines: Vec<String> = rows
            .iter()
            .map(|row| {
                let cells: Vec<String> =
                    row.iter().map(|c| if c.is_empty() { String::new() } else { self.math(c) }).collect();
                format!("    {}", cells.join(" & ").trim())
            })
            .collect();
        format!("  \\begin{{{environment}}}\n{}\n  \\end{{{environment}}}\n", lines.join(" \\\\\n"))
    }

    /// The blocks, in order.
    fn body(&mut self) -> String {
        let (paper, sources) = (self.paper, self.sources);
        let mut out = String::new();
        // The open lists, outermost first: (numbered, has an item).
        let mut lists: Vec<(bool, bool)> = vec![];
        fn close(out: &mut String, lists: &mut Vec<(bool, bool)>, depth: usize) {
            while lists.len() > depth {
                let (ordered, _) = lists.pop().expect("an open list");
                let _ = writeln!(
                    out,
                    "{}\\end{{{}}}",
                    "  ".repeat(lists.len()),
                    if ordered { "enumerate" } else { "itemize" }
                );
            }
            if depth == 0 && out.ends_with("}\n") && !out.ends_with("\n\n") {
                out.push('\n');
            }
        }
        let mut appendices = false;
        let main_matter = paper.main_matter_start().map(|i| paper.blocks[i].id);
        let mut sideways = false;
        for block in &paper.blocks {
            if std::mem::take(&mut sideways) {
                out.push_str("\\end{landscape}\n\n");
            }
            if !matches!(block.kind, BlockKind::ListItem { .. }) && !lists.is_empty() {
                close(&mut out, &mut lists, 0);
            }
            if main_matter == Some(block.id) {
                // The main matter, on a page of its own, numbered from 1.
                out.push_str("\\cleardoublepage\n\\pagenumbering{arabic}\n\n");
            }
            // A page of its own turned sideways: pdflscape's.
            sideways = block.landscape();
            if sideways {
                self.landscape = true;
                out.push_str("\\begin{landscape}\n");
            }
            // Across the columns: the starred float (the same as the plain
            // one in a single column); not on a page turned sideways.
            let star = if block.wide() && !sideways { "*" } else { "" };
            match &block.kind {
                BlockKind::Heading { level, runs, numbered, label, appendix } => {
                    if *appendix && *level == 1 && !std::mem::replace(&mut appendices, true) {
                        let _ = write!(out, "{}\n\n", self.class.appendix());
                    }
                    let title = self.runs(runs, false);
                    if title.trim().is_empty() {
                        continue;
                    }
                    let star = if *numbered { "" } else { "*" };
                    let command = match (self.chapters, *level) {
                        (true, 1) => "chapter",
                        (true, level) => self.class.heading(level - 1),
                        (false, level) => self.class.heading(level),
                    };
                    let _ = write!(out, "\\{command}{star}{{{}}}", title.trim());
                    if !label.is_empty() {
                        let _ = write!(out, "\\label{{{}}}", label_name(label));
                    }
                    out.push_str("\n\n");
                }
                BlockKind::Paragraph(p) => {
                    let text = self.runs(&p.runs, true);
                    if text.trim().is_empty() {
                        continue;
                    }
                    let _ = match p.align {
                        Align::Center => write!(out, "\\begin{{center}}\n{}\n\\end{{center}}\n\n", text.trim()),
                        Align::Right => write!(out, "\\begin{{flushright}}\n{}\n\\end{{flushright}}\n\n", text.trim()),
                        Align::Left | Align::Justify => write!(out, "{}\n\n", text.trim()),
                    };
                }
                BlockKind::ListItem { level, ordered, runs, start } => {
                    // LaTeX nests four lists at most.
                    let level = if *level > 3 {
                        self.warn("lists nested more than four deep are flattened to four".into());
                        3
                    } else {
                        *level as usize
                    };
                    close(&mut out, &mut lists, level + 1);
                    if lists.len() == level + 1 && lists[level].0 != *ordered {
                        close(&mut out, &mut lists, level);
                    }
                    while lists.len() < level + 1 {
                        // A list starts in an item of the one around it.
                        if let Some(parent) = lists.last_mut().filter(|l| !l.1) {
                            parent.1 = true;
                            let _ = writeln!(out, "{}\\item[]", "  ".repeat(lists.len()));
                        }
                        let _ = writeln!(
                            out,
                            "{}\\begin{{{}}}",
                            "  ".repeat(lists.len()),
                            if *ordered { "enumerate" } else { "itemize" }
                        );
                        lists.push((*ordered, false));
                    }
                    lists[level].1 = true;
                    // An item numbered on its own: the counter of its depth
                    // among the numbered lists, set to the number before.
                    if let Some(n) = start.filter(|_| *ordered) {
                        let depth = lists[..=level].iter().filter(|l| l.0).count();
                        let counter = ["enumi", "enumii", "enumiii", "enumiv"][depth.clamp(1, 4) - 1];
                        let _ = writeln!(
                            out,
                            "{}\\setcounter{{{counter}}}{{{}}}",
                            "  ".repeat(level + 1),
                            n.saturating_sub(1)
                        );
                    }
                    let text = self.runs(runs, true);
                    let _ = writeln!(out, "{}\\item {}", "  ".repeat(level + 1), guarded(text.trim()));
                }
                BlockKind::Equation { source, numbered, label } => {
                    if source.trim().is_empty() {
                        continue;
                    }
                    let environment = if *numbered { "equation" } else { "equation*" };
                    let _ = writeln!(out, "\\begin{{{environment}}}");
                    out.push_str(&self.equation(source));
                    if *numbered && !label.is_empty() {
                        let _ = writeln!(out, "  \\label{{{}}}", label_name(label));
                    } else if !label.is_empty() {
                        self.warn(format!("equation {label} has no number: references to it are undefined"));
                    }
                    let _ = write!(out, "\\end{{{environment}}}\n\n");
                }
                BlockKind::Figure { src, caption, label, width, panels, alt, crop, .. } => {
                    let _ = writeln!(out, "\\begin{{figure{star}}}{}\n  \\centering", self.class.float_placement());
                    if panels.is_empty() {
                        let natural = width.is_none();
                        let width = match width.filter(|w| *w > 0.0 && *w < 1.0) {
                            Some(w) => format!("{w:.2}\\linewidth"),
                            None => "\\linewidth".to_string(),
                        };
                        out.push_str(&self.graphic(sources, src, &width, natural, alt, *crop));
                    } else {
                        // Panels: subfigures of subcaption, side by side.
                        let whole = width.filter(|w| *w > 0.0 && *w < 1.0).unwrap_or(1.0);
                        let row = panels.len().min(4);
                        let each = (whole / row as f64 - 0.02).max(0.1);
                        for (k, panel) in panels.iter().enumerate() {
                            if k > 0 {
                                out.push_str(if k % row == 0 { "\n" } else { "\\hfill\n" });
                            }
                            let _ = writeln!(out, "  \\begin{{subfigure}}[b]{{{each:.2}\\linewidth}}\n  \\centering");
                            out.push_str(&self.graphic(sources, &panel.src, "\\linewidth", false, "", None));
                            let text = self.runs(&panel.caption, false);
                            let _ = writeln!(out, "  \\caption{{{}}}", text.trim());
                            if !panel.label.is_empty() {
                                let _ = writeln!(out, "  \\label{{{}}}", label_name(&panel.label));
                            }
                            out.push_str("  \\end{subfigure}");
                        }
                        out.push('\n');
                    }
                    out.push_str(&self.caption(caption, label));
                    let _ = write!(out, "\\end{{figure{star}}}\n\n");
                }
                BlockKind::Table { rows, header, align, spans, widths, caption, label, .. } => {
                    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
                    // A merged cell does not cross the rule under the header.
                    let spans: Vec<&deck_core::paper::Span> =
                        spans.iter().filter(|s| !*header || s.row > 0 || s.rows == 1).collect();
                    let letters: Vec<char> = column_spec(align, columns).chars().collect();
                    if columns == 0 {
                        continue;
                    }
                    let float = !caption.is_empty() || !label.is_empty() || !star.is_empty();
                    // Ruled around every cell, else with booktabs' rules.
                    let grid = self.paper.layout.table_grid;
                    let above = self.class.table_caption_above();
                    // A table longer than a page: longtable's, which goes on
                    // over the pages with its header repeated (in one column).
                    if rows.len() > LONG_TABLE && self.paper.layout.columns < 2 && star.is_empty() {
                        self.long_tables = true;
                        let spec = column_widths(&column_spec(align, columns), widths, grid);
                        let mut lines = vec![];
                        for (i, row) in rows.iter().enumerate() {
                            let mut cells: Vec<String> =
                                row.iter().map(|cell| self.runs(cell, false).trim().to_string()).collect();
                            cells.resize(columns, String::new());
                            cells[0] = guarded(&cells[0]);
                            if !spans.is_empty() {
                                cells = merged(&spans, i, cells, &letters, grid);
                            }
                            let rule = if grid { format!(" {}", grid_rule(&spans, i, columns)) } else { String::new() };
                            lines.push(format!("  {} \\\\{rule}\n", cells.join(" & ")));
                        }
                        let caption = if float {
                            let text = self.runs(caption, false);
                            let label = if label.is_empty() {
                                String::new()
                            } else {
                                format!("\\label{{{}}}", label_name(label))
                            };
                            format!("  \\caption{{{}}}{label}\\\\\n", text.trim())
                        } else {
                            String::new()
                        };
                        let _ = writeln!(out, "\\begin{{longtable}}{{{spec}}}");
                        if above {
                            out.push_str(&caption);
                        }
                        let head = if *header && rows.len() > 1 { lines.remove(0) } else { String::new() };
                        let (top, mid, bottom) =
                            if grid { ("\\hline", "", "") } else { ("\\toprule", "  \\midrule\n", "  \\bottomrule\n") };
                        let mid = if head.is_empty() { "" } else { mid };
                        let _ = write!(
                            out,
                            "  {top}\n{head}{mid}  \\endfirsthead\n  {top}\n{head}{mid}  \\endhead\n{bottom}  \\endlastfoot\n",
                        );
                        lines.iter().for_each(|l| out.push_str(l));
                        if !above {
                            out.push_str(&caption);
                        }
                        out.push_str("\\end{longtable}\n\n");
                        continue;
                    }
                    let caption = self.caption(caption, label);
                    if float {
                        let _ = writeln!(out, "\\begin{{table{star}}}{}\n  \\centering", self.class.float_placement());
                        if above {
                            out.push_str(&caption);
                        }
                    } else {
                        out.push_str("\\begin{center}\n");
                    }
                    let _ = writeln!(
                        out,
                        "  \\begin{{tabular}}{{{}}}\n    {}",
                        column_widths(&column_spec(align, columns), widths, grid),
                        if grid { "\\hline" } else { "\\toprule" }
                    );
                    for (i, row) in rows.iter().enumerate() {
                        let mut cells: Vec<String> =
                            row.iter().map(|cell| self.runs(cell, false).trim().to_string()).collect();
                        cells.resize(columns, String::new());
                        cells[0] = guarded(&cells[0]);
                        if !spans.is_empty() {
                            cells = merged(&spans, i, cells, &letters, grid);
                        }
                        let _ = writeln!(out, "    {} \\\\", cells.join(" & "));
                        if grid {
                            let _ = writeln!(out, "    {}", grid_rule(&spans, i, columns));
                        } else if i == 0 && *header && rows.len() > 1 {
                            out.push_str("    \\midrule\n");
                        }
                    }
                    if !grid {
                        out.push_str("    \\bottomrule\n");
                    }
                    out.push_str("  \\end{tabular}\n");
                    if float {
                        if !above {
                            out.push_str(&caption);
                        }
                        let _ = write!(out, "\\end{{table{star}}}\n\n");
                    } else {
                        out.push_str("\\end{center}\n\n");
                    }
                }
                BlockKind::Quote { runs } => {
                    let text = self.runs(runs, true);
                    let _ = write!(out, "\\begin{{quote}}\n{}\n\\end{{quote}}\n\n", text.trim());
                }
                BlockKind::Styled { style, runs } => {
                    let text = self.runs(runs, true);
                    let _ = write!(out, "\\begin{{{style}}}\n{}\n\\end{{{style}}}\n\n", text.trim());
                }
                BlockKind::Theorem { kind, name, runs, label } => {
                    let env = if kind == "proof" { "proof".to_string() } else { theorem_environment(kind) };
                    let name =
                        if name.trim().is_empty() { String::new() } else { format!("[{}]", escape(name.trim())) };
                    let label = if label.is_empty() || kind == "proof" {
                        String::new()
                    } else {
                        format!("\\label{{{}}}", label_name(label))
                    };
                    let text = self.runs(runs, false);
                    let _ = write!(out, "\\begin{{{env}}}{name}{label}\n{}\n\\end{{{env}}}\n\n", text.trim());
                }
                BlockKind::Code { source, language, caption, label } => {
                    let mut options = vec![];
                    match listings_language(language) {
                        Some(name) => options.push(format!("language={name}")),
                        None if !language.is_empty() => self.warn(format!(
                            "listing in {language}: the listings package does not know this language, its syntax is not coloured"
                        )),
                        None => {}
                    }
                    let text = self.runs(caption, false);
                    if !text.trim().is_empty() {
                        options.push(format!("caption={{{}}}", text.trim()));
                    }
                    if !label.is_empty() {
                        options.push(format!("label={{{}}}", label_name(label)));
                    }
                    if !source.is_ascii() {
                        self.warn(format!(
                            "a listing{} has characters other than ASCII, which the listings package of pdfLaTeX does not take",
                            if label.is_empty() { String::new() } else { format!(" ({label})") }
                        ));
                    }
                    let options = if options.is_empty() { String::new() } else { format!("[{}]", options.join(", ")) };
                    let source = source.trim_end_matches('\n').replace("\\end{lstlisting}", "\\end {lstlisting}");
                    let _ = write!(out, "\\begin{{lstlisting}}{options}\n{source}\n\\end{{lstlisting}}\n\n");
                }
                BlockKind::Raw { typst, latex } => {
                    if latex.trim().is_empty() {
                        let first = typst.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
                        self.warn(format!(
                            "a block of Typst markup has no LaTeX version (`{first}`…): a comment takes its place"
                        ));
                        out.push_str("% Typst markup without a LaTeX version:\n");
                        for line in typst.lines() {
                            let _ = writeln!(out, "% {line}");
                        }
                        out.push('\n');
                    } else {
                        self.indexed |= deck_core::paper::is_index(typst);
                        let _ = write!(out, "{}\n\n", latex.trim_end());
                    }
                }
            }
        }
        if sideways {
            out.push_str("\\end{landscape}\n\n");
        }
        close(&mut out, &mut lists, 0);
        out
    }

    /// The caption and label lines of a float.
    /// The picture of a figure, its file included at a width.
    fn graphic(
        &mut self,
        sources: &Sources,
        src: &str,
        width: &str,
        natural: bool,
        alt: &str,
        crop: Option<[f64; 4]>,
    ) -> String {
        let missing = Err("no file is given for it".to_string());
        let mut alt = if alt.trim().is_empty() {
            String::new()
        } else {
            self.alt = true;
            format!(",alt={{{}}}", escape(alt.trim()))
        };
        // What is cut off, in big points (graphicx's unit).
        if let Some(crop) = crop {
            let points: Vec<String> = crop.iter().map(|v| format!("{v}")).collect();
            alt = format!(",trim={},clip{alt}", points.join(" "));
        }
        match sources.figures.get(src).unwrap_or(&missing) {
            // A drawing or an SVG picture without a width has its own
            // size, as on the page, unless the line is narrower.
            Ok(file) if natural && (file.ends_with("-drawing.pdf") || file.ends_with("-svg.pdf")) => format!(
                "  \\sbox0{{\\includegraphics[{}]{{{file}}}}}\\ifdim\\wd0>\\linewidth\\includegraphics[width=\\linewidth{alt}]{{{file}}}\\else\\usebox0\\fi\n",
                alt.trim_start_matches(',')
            ),
            Ok(file) => format!("  \\includegraphics[width={width}{alt}]{{{file}}}\n"),
            Err(why) => {
                self.warn(format!("figure {src}: {why}: a frame takes its place"));
                format!("  \\fbox{{\\parbox{{{width}}}{{\\centering\\texttt{{{}}}}}}}\n", escape(src))
            }
        }
    }

    fn caption(&mut self, caption: &[Run], label: &str) -> String {
        let mut out = String::new();
        let text = self.runs(caption, false);
        if !text.trim().is_empty() || !label.is_empty() {
            let _ = writeln!(out, "  \\caption{{{}}}", text.trim());
        }
        if !label.is_empty() {
            let _ = writeln!(out, "  \\label{{{}}}", label_name(label));
        }
        out
    }
}

/// The cells of row `row` of a table with merged cells: the first cell
/// of a merge in `\multicolumn` and `\multirow`, the other cells of its
/// row left out, those below it left empty.
fn merged(
    spans: &[&deck_core::paper::Span],
    row: usize,
    cells: Vec<String>,
    letters: &[char],
    grid: bool,
) -> Vec<String> {
    let mut out = vec![];
    for (c, cell) in cells.into_iter().enumerate() {
        // Ruled: the rule after the cell, and before it in the first column.
        let letter = |c: usize| {
            let letter = letters.get(c).copied().unwrap_or('l');
            match (grid, c) {
                (false, _) => letter.to_string(),
                (true, 0) => format!("|{letter}|"),
                (true, _) => format!("{letter}|"),
            }
        };
        if let Some(s) = spans.iter().find(|s| s.contains(row, c)) {
            if c != s.column {
                continue;
            }
            let text = if row != s.row {
                String::new()
            } else if s.rows > 1 {
                format!("\\multirow{{{}}}{{*}}{{{cell}}}", s.rows)
            } else {
                cell
            };
            out.push(if s.columns > 1 {
                format!("\\multicolumn{{{}}}{{{}}}{{{text}}}", s.columns, letter(c))
            } else {
                text
            });
        } else {
            out.push(cell);
        }
    }
    out
}

/// The columns of a tabular: `l`, `c` or `r` each.
/// A tabular's columns with their widths: `p{0.3\linewidth}` (after
/// `>{\centering\arraybackslash}` for a centred one, as the array package
/// writes it) where a width is set.
fn column_widths(letters: &str, widths: &[f32], grid: bool) -> String {
    let columns: Vec<String> = letters
        .chars()
        .enumerate()
        .map(|(c, letter)| match widths.get(c) {
            Some(w) if *w > 0.0 => {
                let before = match letter {
                    'c' => "\\centering",
                    'r' => "\\raggedleft",
                    _ => "\\raggedright",
                };
                format!(">{{{before}\\arraybackslash}}p{{{}\\linewidth}}", (w * 1000.0).round() / 1000.0)
            }
            _ => letter.to_string(),
        })
        .collect();
    // Ruled: a rule between the columns and around them.
    if grid {
        format!("|{}|", columns.join("|"))
    } else {
        columns.concat()
    }
}

/// The rule under row `row` of a ruled table: `\hline`, or `\cline`s
/// that go round the cells merged across it.
fn grid_rule(spans: &[&deck_core::paper::Span], row: usize, columns: usize) -> String {
    let crossed = |c: usize| spans.iter().any(|s| s.contains(row, c) && s.row + s.rows - 1 > row);
    if !(0..columns).any(crossed) {
        return "\\hline".into();
    }
    let mut out = vec![];
    let mut c = 0;
    while c < columns {
        if crossed(c) {
            c += 1;
            continue;
        }
        let start = c;
        while c < columns && !crossed(c) {
            c += 1;
        }
        out.push(format!("\\cline{{{}-{}}}", start + 1, c));
    }
    out.concat()
}

fn column_spec(align: &[deck_core::model::Align], columns: usize) -> String {
    (0..columns)
        .map(|c| match align.get(c) {
            Some(deck_core::model::Align::Center) => 'c',
            Some(deck_core::model::Align::Right) => 'r',
            _ => 'l',
        })
        .collect()
}

/// The LaTeX environment of a theorem-like block's kind: its letters.
fn theorem_environment(kind: &str) -> String {
    let name: String = kind.chars().filter(char::is_ascii_alphabetic).collect();
    if name.is_empty() {
        "theorem".into()
    } else {
        name
    }
}

/// The environments of the paragraph styles the document uses, that the
/// class or the preamble does not define: paragraphs of their own, to be
/// styled there; and the commands of its character styles, the text as
/// it is unless defined there.
fn style_setup(paper: &Paper) -> String {
    let mut styles: Vec<&str> = vec![];
    for block in &paper.blocks {
        if let BlockKind::Styled { style, .. } = &block.kind {
            if !styles.contains(&style.as_str()) {
                styles.push(style);
            }
        }
    }
    let mut chars: Vec<&str> = vec![];
    for run in paper.blocks.iter().filter_map(|b| b.runs()).flatten() {
        if let Some(style) = &run.style {
            if !chars.contains(&style.as_str()) {
                chars.push(style);
            }
        }
    }
    if styles.is_empty() && chars.is_empty() {
        return String::new();
    }
    let mut out = String::from("\\makeatletter\n");
    for style in styles {
        out += &format!("\\@ifundefined{{{style}}}{{\\newenvironment{{{style}}}{{\\par}}{{\\par}}}}{{}}\n");
    }
    for style in chars {
        let command = style_command(style);
        if command.starts_with("\\csname") {
            out += &format!("\\expandafter\\providecommand{command}[1]{{#1}}\n");
        } else {
            out += &format!("\\providecommand{command}[1]{{#1}}\n");
        }
    }
    out += "\\makeatother";
    out
}

/// The rows past which a table goes on over the pages in LaTeX.
const LONG_TABLE: usize = 30;

/// The command of a character style: `\term`, or `\csname key-point\endcsname`
/// for a name that is not all letters.
pub(crate) fn style_command(style: &str) -> String {
    if style.chars().all(|c| c.is_ascii_alphabetic()) {
        format!("\\{style}")
    } else {
        format!("\\csname {style}\\endcsname")
    }
}

/// amsthm, unless the class has its proofs, and the theorem-like
/// environments the document uses that the class does not define, all
/// numbered with the theorems.
fn theorem_setup(paper: &Paper) -> String {
    let mut kinds: Vec<&str> = vec![];
    for block in &paper.blocks {
        if let BlockKind::Theorem { kind, .. } = &block.kind {
            if !kinds.contains(&kind.as_str()) {
                kinds.push(kind);
            }
        }
    }
    if kinds.is_empty() {
        return String::new();
    }
    let language = &paper.meta.language;
    let mut out = String::from("\\makeatletter\n\\@ifundefined{proof}{\\usepackage{amsthm}}{}\n");
    // The theorem first: the others share its counter.
    out += &format!(
        "\\@ifundefined{{theorem}}{{\\newtheorem{{theorem}}{{{}}}}}{{}}\n",
        deck_core::paper::theorem_word("theorem", language)
    );
    let mut upright = false;
    for kind in kinds.iter().filter(|k| !matches!(**k, "theorem" | "proof")) {
        let env = theorem_environment(kind);
        if env == "theorem" {
            continue;
        }
        if matches!(*kind, "definition" | "remark" | "example") && !upright {
            // amsthm's style for them: an upright text.
            out += "\\@ifundefined{theoremstyle}{}{\\theoremstyle{definition}}\n";
            upright = true;
        }
        out += &format!(
            "\\@ifundefined{{{env}}}{{\\newtheorem{{{env}}}[theorem]{{{}}}}}{{}}\n",
            deck_core::paper::theorem_word(kind, language)
        );
    }
    out += "\\makeatother";
    out
}

/// How listings look: in a small monospace font, framed, long lines broken.
const LISTINGS_SETUP: &str = "\\lstset{basicstyle=\\ttfamily\\small, columns=fullflexible, keepspaces=true, \
                              breaklines=true, frame=single, upquote=true}";

/// The name the listings package knows a language by.
pub(crate) fn listings_language(language: &str) -> Option<&'static str> {
    Some(match language.to_ascii_lowercase().as_str() {
        "python" | "py" => "Python",
        "c" => "C",
        "c++" | "cpp" | "cxx" => "C++",
        "java" => "Java",
        "fortran" | "f90" | "f" => "Fortran",
        "matlab" | "m" => "Matlab",
        "octave" => "Octave",
        "r" => "R",
        "bash" | "sh" | "shell" | "zsh" => "bash",
        "html" => "HTML",
        "xml" => "XML",
        "sql" => "SQL",
        "ruby" | "rb" => "Ruby",
        "perl" => "Perl",
        "haskell" | "hs" => "Haskell",
        "lisp" => "Lisp",
        "tex" | "latex" => "TeX",
        "make" | "makefile" => "make",
        "pascal" => "Pascal",
        "ada" => "Ada",
        "lua" => "Lua",
        "php" => "PHP",
        _ => return None,
    })
}

/// The files of the figures: pictures copied, vector sources made PDF.
mod figures {
    use super::*;

    pub struct Pictures<'a> {
        #[cfg_attr(not(feature = "typst"), allow(dead_code))]
        paper: &'a Paper,
        paper_dir: &'a Path,
        out_dir: &'a Path,
        #[cfg(feature = "typst")]
        engine: Option<deck_typst::Engine>,
    }

    impl<'a> Pictures<'a> {
        pub fn new(paper: &'a Paper, paper_dir: &'a Path, out_dir: &'a Path) -> Self {
            Self {
                paper,
                paper_dir,
                out_dir,
                #[cfg(feature = "typst")]
                engine: None,
            }
        }

        /// Puts the file of a figure in the output folder, in a form
        /// pdfLaTeX includes: its name there, or why there is none.
        pub fn file(&mut self, src: &str) -> Result<String, String> {
            let relative = Path::new(src);
            if src.is_empty() || !relative.components().all(|c| matches!(c, Component::Normal(_))) {
                return Err("its file is not in the document's folder".into());
            }
            let source = self.paper_dir.join(relative);
            if !source.is_file() {
                return Err("its file is missing".into());
            }
            let name = relative.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            let (stem, extension) = match name.strip_suffix(".fig.json") {
                Some(stem) => (stem, "fig.json"),
                None => name.rsplit_once('.').unwrap_or((&name, "")),
            };
            let mut folders: Vec<String> = relative
                .parent()
                .map(|p| p.components().map(|c| file_stem(&c.as_os_str().to_string_lossy())).collect())
                .unwrap_or_default();
            let mut target = |file: String| {
                folders.push(file);
                folders.join("/")
            };
            let prepare = |target: &str| -> Result<std::path::PathBuf, String> {
                let path = self.out_dir.join(target);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
                }
                Ok(path)
            };
            match extension {
                "png" | "jpg" | "jpeg" | "pdf" | "eps" => {
                    let target = target(format!("{}.{extension}", file_stem(stem)));
                    std::fs::copy(&source, prepare(&target)?).map_err(|e| format!("{src}: {e}"))?;
                    Ok(target)
                }
                "svg" | "typ" => {
                    let target = target(format!("{}-{extension}.pdf", file_stem(stem)));
                    let path = prepare(&target)?;
                    let text = std::fs::read_to_string(&source).map_err(|e| e.to_string())?;
                    self.vector(extension, &text, &path)?;
                    Ok(target)
                }
                "fig.json" => {
                    let target = target(format!("{}-drawing.pdf", file_stem(stem)));
                    let path = prepare(&target)?;
                    let text = std::fs::read_to_string(&source).map_err(|e| e.to_string())?;
                    self.vector("fig.json", &text, &path)?;
                    Ok(target)
                }
                other => Err(format!("pdfLaTeX includes no .{other} picture (PNG, JPEG, PDF and EPS only)")),
            }
        }

        /// Writes an SVG picture or a Typst figure as a PDF.
        #[cfg(not(feature = "typst"))]
        fn vector(&mut self, extension: &str, _text: &str, _out: &Path) -> Result<(), String> {
            if extension == "fig.json" {
                return Err("this build cannot draw decker drawings (deck-convert's typst feature does)".into());
            }
            Err(format!(
                "pdfLaTeX includes no .{extension} file, and this build cannot convert it to PDF (deck-convert's typst feature does)"
            ))
        }

        /// Writes an SVG picture or a Typst figure as a PDF, with the
        /// Typst engine: a one-page document the size of the picture.
        #[cfg(feature = "typst")]
        fn vector(&mut self, extension: &str, text: &str, out: &Path) -> Result<(), String> {
            let layout = &self.paper.layout;
            let engine = self.engine.get_or_insert_with(|| deck_typst::Engine::for_deck(self.paper_dir));
            let (svg, width, height) = if extension == "typ" {
                let defaults =
                    deck_core::TextDefaults { font: layout.font.clone(), size: Some(layout.size), color: None };
                let text_width = (layout.width - layout.margins.left - layout.margins.right).max(72.0);
                let image = engine
                    .render_figure(&self.paper.math_preamble, text, text_width, &defaults)
                    .map_err(|e| format!("Typst cannot typeset it ({e})"))?;
                let svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{}</svg>"#,
                    image.content,
                    w = image.width,
                    h = image.height
                );
                (svg, image.width, image.height)
            } else if extension == "fig.json" {
                // A decker drawing: the picture the slide renderer makes of it.
                let drawing = deck_core::paper::drawing::Drawing::from_json(text)
                    .map_err(|e| format!("it is not a drawing ({e})"))?;
                let dir = self.paper_dir;
                let svg = engine.drawing_svg(self.paper, text, |name| std::fs::read(dir.join(name)).ok())?;
                (svg, drawing.width, drawing.height)
            } else {
                let (width, height) = svg_size(text).ok_or("the size of the SVG picture is not known")?;
                (text.to_string(), width, height)
            };
            let mut page = deck_core::Deck::new("");
            page.width = width;
            page.height = height;
            page.slides.push(Default::default());
            engine
                .export_pdf_pages(&page, &[(0, 0)], |_, _| svg.clone(), out)
                .map_err(|e| format!("it cannot be converted to PDF ({e})"))
        }
    }

    /// The size of an SVG picture: its `width` and `height`, else its
    /// `viewBox`.
    #[cfg(feature = "typst")]
    fn svg_size(svg: &str) -> Option<(f64, f64)> {
        let document = roxmltree::Document::parse(svg).ok()?;
        let root = document.root_element();
        let length = |name: &str| -> Option<f64> {
            let value = root.attribute(name)?.trim();
            let number = value.trim_end_matches(|c: char| c.is_ascii_alphabetic());
            number.trim().parse::<f64>().ok().filter(|v| *v > 0.0 && !value.ends_with('%'))
        };
        if let (Some(w), Some(h)) = (length("width"), length("height")) {
            return Some((w, h));
        }
        let view: Vec<f64> = root
            .attribute("viewBox")?
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter_map(|v| v.parse().ok())
            .collect();
        (view.len() == 4 && view[2] > 0.0 && view[3] > 0.0).then(|| (view[2], view[3]))
    }
}
