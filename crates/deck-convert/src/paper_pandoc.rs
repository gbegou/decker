//! A written document as pandoc's Markdown: a folder with `paper.md`, its
//! pictures and its bibliography, which pandoc turns into HTML, EPUB, ODT,
//! Word, LaTeX and the rest, and other Markdown tools read.
//!
//! Formulas are LaTeX between dollars, the notations `\newcommand`s pandoc
//! expands; citations are `[@key]`, read by pandoc's citeproc from the
//! bibliography named in the metadata; references to labelled blocks are
//! `@fig:tank`, numbered by the pandoc-crossref filter (`{#fig:tank}`,
//! `{#tab:…}`, `{#eq:…}`, `{#sec:…}` mark the blocks). What only LaTeX or
//! only Typst prints is kept as raw blocks for that output.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::path::{Component, Path};

use deck_core::model::{RevisionKind, Run, Script};
use deck_core::notations::{flat_name, LatexTarget, NotationSet};
use deck_core::paper::{is_page_break, links, notes, BlockKind, Linked, Paper};

use crate::paper_latex::text::{equation_rows, inline_math, typst_names};

/// The Markdown file of the folder.
pub const MAIN_FILE: &str = "paper.md";

/// What the export wrote, and what it could not carry.
#[derive(Debug, Default)]
pub struct PandocExport {
    pub files: Vec<String>,
    pub warnings: Vec<String>,
}

/// What the text refers to besides itself.
#[derive(Default)]
pub struct Sources {
    /// The bibliography's file in the output folder.
    pub bibliography: Option<String>,
    /// The CSL file of the citation style in the output folder.
    pub csl: Option<String>,
    pub bib_keys: Vec<String>,
    /// The notations, in the language of the texts.
    pub notations: Option<(NotationSet, String)>,
    /// For a figure's `src`, its file in the output folder, or why there
    /// is none.
    pub figures: HashMap<String, Result<String, String>>,
}

/// Writes the folder: `paper.md`, the bibliography, the pictures.
pub fn export_pandoc(paper: &Paper, paper_dir: &Path, out_dir: &Path) -> Result<PandocExport, String> {
    let write = |name: &str, bytes: &[u8]| -> Result<(), String> {
        let path = out_dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    std::fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let mut export = PandocExport { files: vec![MAIN_FILE.to_string()], warnings: vec![] };
    let mut sources = Sources::default();

    if let Some(bib) = &paper.bibliography {
        match std::fs::read_to_string(paper_dir.join("typst").join(&bib.file)) {
            Err(e) => export.warnings.push(format!("bibliography {}: {e}: its citations stay as keys", bib.file)),
            Ok(text) => {
                sources.bib_keys = deck_core::cite::bib_keys(&text);
                let name = Path::new(&bib.file).file_name().unwrap_or_default().to_string_lossy().into_owned();
                write(&name, text.as_bytes())?;
                export.files.push(name.clone());
                sources.bibliography = Some(name);
            }
        }
        // A CSL file of one's own is pandoc's `csl`; Typst's built-in
        // styles have no file to give.
        if deck_core::cite::is_csl_file(&bib.style) {
            match std::fs::read(paper_dir.join("typst").join(&bib.style)) {
                Ok(bytes) => {
                    let name = Path::new(&bib.style).file_name().unwrap_or_default().to_string_lossy().into_owned();
                    write(&name, &bytes)?;
                    export.files.push(name.clone());
                    sources.csl = Some(name);
                }
                Err(e) => export.warnings.push(format!("citation style {}: {e}", bib.style)),
            }
        }
    }
    match crate::paper_latex::read_notations(paper, paper_dir) {
        Err(e) => export.warnings.push(format!("notations: {e}: not exported")),
        Ok(None) => {}
        Ok(Some((set, language))) => sources.notations = Some((set, language)),
    }
    let mut pictures = Pictures {
        paper,
        paper_dir,
        out_dir,
        #[cfg(feature = "typst")]
        engine: None,
    };
    for block in &paper.blocks {
        if let BlockKind::Figure { src, panels, .. } = &block.kind {
            let srcs = if panels.is_empty() { vec![src] } else { panels.iter().map(|p| &p.src).collect() };
            for src in srcs {
                if !sources.figures.contains_key(src) {
                    let file = pictures.file(src);
                    if let Ok(name) = &file {
                        export.files.push(name.clone());
                    }
                    sources.figures.insert(src.clone(), file);
                }
            }
        }
    }
    let (text, warnings) = markdown(paper, &sources);
    export.warnings.extend(warnings);
    write(MAIN_FILE, text.as_bytes())?;
    Ok(export)
}

/// The text of `paper.md`.
pub fn markdown(paper: &Paper, sources: &Sources) -> (String, Vec<String>) {
    let mut writer = Writer {
        paper,
        sources,
        labels: paper.labels().into_iter().collect(),
        warnings: vec![],
        expanded: HashSet::new(),
        once: HashSet::new(),
    };
    let mut out = writer.metadata();
    out += &writer.macros();
    out += &writer.body();
    if paper.layout.endnotes && out.contains("^[") {
        writer.warn_once("endnotes", "the notes are pandoc's notes: its writers place them (at the end in HTML, at the foot of the page in LaTeX and Word)");
    }
    if paper.layout.table_grid && paper.blocks.iter().any(|b| matches!(b.kind, BlockKind::Table { .. })) {
        writer.warn_once("grid", "the tables are pandoc's: its writers rule them as they do, not round every cell");
    }
    if paper.layout.equation_numbers_left
        && paper.blocks.iter().any(|b| matches!(b.kind, BlockKind::Equation { numbered: true, .. }))
    {
        writer.warn_once("leqno", "the equation numbers are at the left in LaTeX (`classoption: leqno`), where pandoc's other writers put them elsewhere");
    }
    if !matches!(paper.layout.footnote_numbering.trim(), "1" | "")
        && paper.blocks.iter().any(|b| b.text().contains("^["))
    {
        writer.warn_once("footnotes", "the footnotes are numbered as the layout says in LaTeX (`header-includes`): pandoc's other formats number them 1, 2, 3");
    }
    if !paper.layout.watermark.trim().is_empty() {
        writer.warn_once(
            "watermark",
            "the watermark is printed by LaTeX (`header-includes`): pandoc's other formats print none",
        );
    }
    (out, writer.warnings)
}

impl Writer<'_> {
    /// The marker of a numbered item at a depth, numbered `n`, in the
    /// style of the layout's numbering as pandoc's fancy lists have them:
    /// `1.` `a)` `(i)`; `1.` with a warning for a style they lack.
    fn list_marker(&mut self, depth: usize, n: usize) -> String {
        let (prefix, symbols, suffix) = self.paper.layout.list_label_parts();
        let fancy = matches!((prefix.as_str(), suffix.as_str()), ("", "." | ")") | ("(", ")"));
        if !fancy {
            self.warn_once(
                "list-numbering",
                "the numbered lists are numbered 1., 2.: pandoc's lists have no labels such as these",
            );
            return format!("{n}.");
        }
        let numeral = match symbols.get(depth).or(symbols.last()).copied().unwrap_or('1') {
            // Past z: numbers.
            'a' if n <= 26 => char::from(b'a' + (n - 1) as u8).to_string(),
            'A' if n <= 26 => char::from(b'A' + (n - 1) as u8).to_string(),
            'i' => deck_core::paper::roman(n).to_lowercase(),
            'I' => deck_core::paper::roman(n),
            _ => n.to_string(),
        };
        format!("{prefix}{numeral}{suffix}")
    }
}

struct Writer<'a> {
    paper: &'a Paper,
    sources: &'a Sources,
    labels: HashSet<&'a str>,
    warnings: Vec<String>,
    /// The acronyms already written in full.
    expanded: HashSet<String>,
    /// The warnings given once.
    once: HashSet<&'static str>,
}

impl Writer<'_> {
    fn warn_once(&mut self, key: &'static str, warning: &str) {
        if self.once.insert(key) {
            self.warnings.push(warning.to_string());
        }
    }

    // ----- the metadata -----

    /// The YAML block: title, authors, date, abstract, keywords, language,
    /// bibliography.
    fn metadata(&mut self) -> String {
        let meta = &self.paper.meta;
        let mut out = String::from("---\n");
        let block = |out: &mut String, indent: &str, key: &str, text: &str| {
            let _ = writeln!(out, "{indent}{key}: |");
            for line in text.lines() {
                let _ = writeln!(out, "{indent}  {line}");
            }
        };
        if !meta.title.trim().is_empty() {
            let title = self.inline(&meta.title);
            block(&mut out, "", "title", &title);
        }
        if !meta.authors.is_empty() {
            out += "author:\n";
            for author in &meta.authors {
                let _ = writeln!(out, "  - name: {}", yaml_string(&author.name));
                let affiliations: Vec<&str> =
                    author.affiliations.iter().filter_map(|i| meta.affiliations.get(*i)).map(String::as_str).collect();
                if !affiliations.is_empty() {
                    out += "    affiliation:\n";
                    for a in affiliations {
                        let _ = writeln!(out, "      - {}", yaml_string(a));
                    }
                }
                if !author.email.is_empty() {
                    let _ = writeln!(out, "    email: {}", yaml_string(&author.email));
                }
                if author.corresponding {
                    out += "    corresponding: true\n";
                }
            }
        }
        if !meta.date.trim().is_empty() {
            let _ = writeln!(out, "date: {}", yaml_string(&meta.date));
        }
        if !meta.abstract_text.trim().is_empty() {
            let text = self.inline(&meta.abstract_text);
            block(&mut out, "", "abstract", &text);
        }
        if !meta.keywords.is_empty() {
            let keywords: Vec<String> = meta.keywords.iter().map(|k| yaml_string(k)).collect();
            let _ = writeln!(out, "keywords: [{}]", keywords.join(", "));
        }
        if !meta.language.is_empty() {
            let _ = writeln!(out, "lang: {}", yaml_string(&meta.language));
        }
        if let Some(file) = &self.sources.bibliography {
            let _ = writeln!(out, "bibliography: {}", yaml_string(file));
            if let Some(csl) = &self.sources.csl {
                let _ = writeln!(out, "csl: {}", yaml_string(csl));
            }
            out += "link-citations: true\n";
        }
        if self.paper.layout.heading_numbers {
            out += "numbersections: true\n";
        }
        // Chapters: a class that has them, which pandoc's LaTeX and PDF
        // outputs then start level 1 headings with.
        if self.paper.layout.chapters {
            let class = self.paper.layout.latex_class.as_ref().map(|c| c.name.as_str()).unwrap_or("");
            let class = if crate::latex_layout::has_chapters(class) { class } else { "report" };
            let _ = writeln!(out, "documentclass: {class}");
        }
        // The page, the size, the spacing and the class's options, as
        // pandoc's LaTeX template takes them.
        for (key, values) in crate::latex_layout::pandoc_variables(&self.paper.layout) {
            match (key, values.as_slice()) {
                ("header-includes", lines) => {
                    let _ = writeln!(out, "header-includes:\n  - |\n    ```{{=latex}}");
                    for line in lines {
                        let _ = writeln!(out, "    {line}");
                    }
                    out += "    ```\n";
                }
                ("geometry" | "classoption", values) => {
                    let _ = writeln!(out, "{key}:");
                    for value in values {
                        let _ = writeln!(out, "  - {}", yaml_string(value));
                    }
                }
                (_, [value]) => {
                    let _ = writeln!(out, "{key}: {}", yaml_string(value));
                }
                _ => {}
            }
        }
        if let Some(font) = self.paper.layout.font.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
            // For xelatex and lualatex (`--pdf-engine`).
            let _ = writeln!(out, "mainfont: {}", yaml_string(font));
        }
        if self.paper.main_matter_start().is_some() {
            self.warn_once(
                "front matter",
                "the front matter numbered i, ii… is not exported to Markdown: pandoc numbers all pages alike",
            );
        }
        // What the layout calls figures and tables, for pandoc-crossref.
        let layout = &self.paper.layout;
        if !layout.figure_name.trim().is_empty() {
            let name = yaml_string(layout.figure_name.trim());
            let _ = writeln!(out, "figureTitle: {name}\nfigPrefix: {name}");
        }
        if !layout.table_name.trim().is_empty() {
            let name = yaml_string(layout.table_name.trim());
            let _ = writeln!(out, "tableTitle: {name}\ntblPrefix: {name}");
        }
        if layout.roman_tables {
            out += "tblLabels: Roman\n";
        }
        // pandoc-crossref numbers all of them within level 1 sections, or none.
        let (equations, figures) = (layout.equations_by_section, layout.figures_by_section);
        if equations || figures {
            out += "chapters: true\nchaptersDepth: 1\n";
        }
        if equations != figures {
            let warning = if figures {
                "pandoc-crossref numbers equations within sections too, as it does figures and tables"
            } else {
                "pandoc-crossref numbers figures and tables within sections too, as it does equations"
            };
            self.warn_once("by section", warning);
        }
        out += "---\n\n";
        out
    }

    /// The notations as `\newcommand`s: pandoc expands them in the
    /// formulas, and keeps them for LaTeX.
    fn macros(&mut self) -> String {
        let Some((set, language)) = &self.sources.notations else { return String::new() };
        let Ok(tex) = set.to_latex(language, LatexTarget::NomenclAcro, "newcommand") else { return String::new() };
        // The styles and notations: one definition a line, after their
        // heading and up to a blank line (the lists' commands follow).
        let lines: Vec<String> = tex
            .lines()
            .skip_while(|l| *l != "% Styles and notations")
            .skip(1)
            .take_while(|l| !l.trim().is_empty())
            .filter(|l| l.starts_with("\\newcommand{"))
            .map(|l| {
                // `\ensuremath{…}` is for text; in maths it is the body alone.
                match l.find("{\\ensuremath{") {
                    Some(i) if l.ends_with("}}") => format!("{}{{{}}}", &l[..i], &l[i + 13..l.len() - 2]),
                    _ => l.to_string(),
                }
            })
            .collect();
        if lines.is_empty() {
            String::new()
        } else {
            format!("{}\n\n", lines.join("\n"))
        }
    }

    // ----- the blocks -----

    fn body(&mut self) -> String {
        let paper = self.paper;
        let mut out = String::new();
        let mut in_list = false;
        let appendix = paper.appendix_start();
        for (index, block) in paper.blocks.iter().enumerate() {
            let item = matches!(block.kind, BlockKind::ListItem { .. });
            if in_list && !item {
                out.push('\n');
            }
            in_list = item;
            if appendix == Some(index) {
                out += "```{=latex}\n\\appendix\n```\n\n";
            }
            if block.landscape() {
                self.warn_once(
                    "landscape",
                    "pages turned sideways are not exported for pandoc: their figures and tables are upright",
                );
            }
            if block.wide() && self.paper.layout.columns > 1 {
                self.warn_once(
                    "wide",
                    "figures and tables across the columns are written as the others for pandoc, in one column",
                );
            }
            match &block.kind {
                BlockKind::Heading { level, runs, numbered, label, .. } => {
                    let mut attributes = vec![];
                    if !label.is_empty() {
                        attributes.push(format!("#{}", crossref_label(label, "sec")));
                    }
                    if !numbered {
                        attributes.push(".unnumbered".into());
                    }
                    let attributes =
                        if attributes.is_empty() { String::new() } else { format!(" {{{}}}", attributes.join(" ")) };
                    let _ = writeln!(
                        out,
                        "{} {}{attributes}\n",
                        "#".repeat(usize::from(*level).clamp(1, 6)),
                        self.runs(runs)
                    );
                }
                BlockKind::Paragraph(p) => {
                    let text = self.runs(&p.runs);
                    if !text.trim().is_empty() {
                        let _ = writeln!(out, "{text}\n");
                    }
                }
                BlockKind::ListItem { level, ordered, runs, start } => {
                    // pandoc numbers a list from its first number, in the
                    // style of its marker (its fancy lists: `a.`, `(i)`, `1)`).
                    let marker = match (ordered, start) {
                        (false, _) => "-".to_string(),
                        (true, start) => self.list_marker(usize::from(*level), start.unwrap_or(1) as usize),
                    };
                    // `A.` wants two spaces after it, not to be read as an initial.
                    let space = if marker.len() == 2
                        && marker.starts_with(|c: char| c.is_ascii_uppercase())
                        && marker.ends_with('.')
                    {
                        "  "
                    } else {
                        " "
                    };
                    let text = self.runs(runs).replace('\n', &format!("\n{}", "    ".repeat(usize::from(*level) + 1)));
                    let _ = writeln!(out, "{}{marker}{space}{text}", "    ".repeat(usize::from(*level)));
                }
                BlockKind::Equation { source, label, .. } => {
                    let latex = self.equation(source);
                    let label =
                        if label.is_empty() { String::new() } else { format!(" {{#{}}}", crossref_label(label, "eq")) };
                    let _ = writeln!(out, "$${latex}$${label}\n");
                }
                BlockKind::Figure { caption, label, panels, .. } if !panels.is_empty() => {
                    // Subfigures as pandoc-crossref reads them: a div of
                    // pictures, then the caption of the whole.
                    let id =
                        if label.is_empty() { String::new() } else { format!("#{} ", crossref_label(label, "fig")) };
                    let _ = writeln!(out, "::: {{{id}.subfigures}}");
                    for panel in panels {
                        let text = self.runs(&panel.caption);
                        let id = if panel.label.is_empty() {
                            String::new()
                        } else {
                            format!("{{#{}}}", crossref_label(&panel.label, "fig"))
                        };
                        match self.sources.figures.get(&panel.src) {
                            Some(Ok(file)) => {
                                let _ = writeln!(out, "![{text}]({}){id}", file.replace(' ', "%20"));
                            }
                            other => {
                                let why = match other {
                                    Some(Err(e)) => e.clone(),
                                    _ => "its file is not known".into(),
                                };
                                self.warnings.push(format!("figure {}: {why}: left out", panel.src));
                            }
                        }
                    }
                    let _ = writeln!(out, "\n{}\n:::\n", self.runs(caption));
                }
                BlockKind::Figure { src, caption, label, width, alt, .. } => {
                    let caption = self.runs(caption);
                    match self.sources.figures.get(src) {
                        Some(Ok(file)) => {
                            let mut attributes = vec![];
                            if !label.is_empty() {
                                attributes.push(format!("#{}", crossref_label(label, "fig")));
                            }
                            if let Some(w) = width {
                                attributes.push(format!("width={}%", (w * 100.0).round()));
                            }
                            // pandoc's alternative text, which its writers keep.
                            if !alt.trim().is_empty() {
                                attributes.push(format!(
                                    "fig-alt=\"{}\"",
                                    alt.trim().replace('\\', "\\\\").replace('"', "\\\"")
                                ));
                            }
                            let attributes = if attributes.is_empty() {
                                String::new()
                            } else {
                                format!("{{{}}}", attributes.join(" "))
                            };
                            let _ = writeln!(out, "![{caption}]({}){attributes}\n", file.replace(' ', "%20"));
                        }
                        other => {
                            let why = match other {
                                Some(Err(e)) => e.clone(),
                                _ => "its file is not known".into(),
                            };
                            self.warnings.push(format!("figure {src}: {why}: its caption is written alone"));
                            if !caption.trim().is_empty() {
                                let _ = writeln!(out, "{caption}\n");
                            }
                        }
                    }
                }
                BlockKind::Table { rows, header, align, spans, caption, label, .. } => {
                    if !spans.is_empty() {
                        self.warn_once(
                            "spans",
                            "merged table cells: a Markdown table has none, each merge is written in its first cell, the others left empty",
                        );
                    }
                    out += &self.table(rows, *header, align, caption, label)
                }
                BlockKind::Quote { runs } => {
                    let text = self.runs(runs);
                    for line in text.trim().lines() {
                        let _ = writeln!(out, "> {line}");
                    }
                    out.push('\n');
                }
                // pandoc's div of a style: Word's paragraph style in a .docx.
                BlockKind::Styled { style, runs } => {
                    let text = self.runs(runs);
                    let _ = write!(out, "::: {{custom-style=\"{style}\"}}\n{}\n:::\n\n", text.trim());
                }
                BlockKind::Theorem { kind, name, runs, label } => {
                    let language = &paper.meta.language;
                    let name = name.trim();
                    let head = if kind == "proof" {
                        let word =
                            if name.is_empty() { deck_core::paper::theorem_word(kind, language) } else { name.into() };
                        format!("*{}.*", escape(&word))
                    } else {
                        let word = theorem_head(paper, block.id).unwrap_or_default();
                        let name = if name.is_empty() { String::new() } else { format!(" ({})", escape(name)) };
                        format!("**{}{name}.**", escape(&word))
                    };
                    let label = if label.is_empty() { String::new() } else { format!(" #{}", label_id(label)) };
                    let text = self.runs(runs);
                    let end = if kind == "proof" { " \u{220e}" } else { "" };
                    let _ = writeln!(out, "::: {{.{kind}{label}}}\n{head} {}{end}\n:::\n", text.trim());
                }
                BlockKind::Code { source, language, caption, label } => {
                    let mut attributes = vec![];
                    if !label.is_empty() {
                        attributes.push(format!("#{}", crossref_label(label, "lst")));
                    }
                    if !language.is_empty() {
                        attributes.push(format!(".{language}"));
                    }
                    let caption = self.runs(caption);
                    if !caption.trim().is_empty() {
                        attributes
                            .push(format!("caption=\"{}\"", caption.trim().replace('\\', "\\\\").replace('"', "\\\"")));
                    }
                    let longest =
                        source.lines().map(|l| l.trim_start().chars().take_while(|c| *c == '`').count()).max();
                    let fence = "`".repeat(longest.unwrap_or(0).max(2) + 1);
                    let attributes =
                        if attributes.is_empty() { String::new() } else { format!(" {{{}}}", attributes.join(" ")) };
                    let _ = writeln!(out, "{fence}{attributes}\n{}\n{fence}\n", source.trim_end_matches('\n'));
                }
                BlockKind::Raw { typst, latex } => {
                    if is_page_break(typst) {
                        out += "```{=latex}\n\\newpage\n```\n\n";
                        continue;
                    }
                    if deck_core::paper::is_index(typst) {
                        self.warn_once("index", "the index is not exported to Markdown: pandoc has none");
                        continue;
                    }
                    if deck_core::paper::notation_list(typst).is_some() {
                        self.warn_once("lists", "the lists of notations and acronyms are not exported to Markdown");
                        continue;
                    }
                    if !latex.trim().is_empty() {
                        let _ = writeln!(out, "```{{=latex}}\n{}\n```\n", latex.trim_end());
                    }
                    if !typst.trim().is_empty() {
                        let _ = writeln!(out, "```{{=typst}}\n{}\n```\n", typst.trim_end());
                    }
                }
            }
        }
        while out.ends_with("\n\n") {
            out.pop();
        }
        out
    }

    /// A pipe table, its caption after it.
    fn table(
        &mut self,
        rows: &[Vec<Vec<Run>>],
        header: bool,
        align: &[deck_core::model::Align],
        caption: &[Run],
        label: &str,
    ) -> String {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        if columns == 0 {
            return String::new();
        }
        let line = |cells: Vec<String>| format!("| {} |\n", cells.join(" | "));
        let mut cells: Vec<Vec<String>> = rows
            .iter()
            .map(|row| {
                (0..columns)
                    .map(|c| {
                        row.get(c)
                            .map(|cell| self.runs(cell).replace('|', "\\|").replace('\n', " "))
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect();
        let head = if header && !cells.is_empty() { cells.remove(0) } else { vec![String::new(); columns] };
        let mut out = line(head);
        out += &line(
            (0..columns)
                .map(|c| match align.get(c) {
                    Some(deck_core::model::Align::Center) => ":-:".into(),
                    Some(deck_core::model::Align::Right) => "--:".into(),
                    _ => "---".into(),
                })
                .collect(),
        );
        for row in cells {
            out += &line(row);
        }
        let caption = self.runs(caption);
        if !caption.trim().is_empty() || !label.is_empty() {
            let label =
                if label.is_empty() { String::new() } else { format!(" {{#{}}}", crossref_label(label, "tab")) };
            let _ = write!(out, "\n: {caption}{label}\n");
        }
        out.push('\n');
        out
    }

    /// A display formula as LaTeX: lines in `aligned` or `gathered`.
    fn equation(&mut self, source: &str) -> String {
        let rows = equation_rows(source);
        if let [row] = rows.as_slice() {
            if let [cell] = row.as_slice() {
                return self.math(cell);
            }
        }
        let environment = if rows.iter().any(|r| r.len() > 1) { "aligned" } else { "gathered" };
        let lines: Vec<String> = rows
            .iter()
            .map(|row| {
                let cells: Vec<String> =
                    row.iter().map(|c| if c.is_empty() { String::new() } else { self.math(c) }).collect();
                cells.join(" & ").trim().to_string()
            })
            .collect();
        format!("\\begin{{{environment}}}\n{}\n\\end{{{environment}}}", lines.join(" \\\\\n"))
    }

    /// A formula in Typst syntax as LaTeX.
    fn math(&mut self, source: &str) -> String {
        let notations = self.sources.notations.as_ref().map(|(set, _)| set);
        let arguments = |name: &str| {
            let found = notations?.notations.iter().find(|n| n.name == name)?;
            Some(found.arguments as usize)
        };
        match crate::typst_math::convert(source, &arguments) {
            Ok(converted) => converted.latex.replace('\n', " "),
            Err(e) => {
                self.warnings.push(format!("formula {source}: {e}: kept as it is"));
                format!("\\text{{{}}}", source.replace(['{', '}'], ""))
            }
        }
    }

    // ----- the text -----

    /// Styled runs.
    fn runs(&mut self, runs: &[Run]) -> String {
        let mut out = String::new();
        for run in runs {
            if run.math {
                let _ = write!(out, "${}$", self.math(&run.text));
                continue;
            }
            let mut body = self.inline(&run.text);
            if body.is_empty() {
                continue;
            }
            if run.index.is_some() {
                self.warn_once("index", "the index is not exported to Markdown: pandoc has none");
            }
            if run.smallcaps {
                body = wrap(&body, "[", "]{.smallcaps}");
            }
            // Highlighted: pandoc's `mark` (HTML's <mark>).
            if run.highlight {
                body = wrap(&body, "[", "]{.mark}");
            }
            // A character style: pandoc's, which its Word writer makes a
            // character style of.
            if let Some(style) = &run.style {
                body = wrap(&body, "[", &format!("]{{custom-style=\"{style}\"}}"));
            }
            match run.script {
                // Spaces end a superscript: they are escaped inside.
                Script::Super => body = wrap(&body.replace(' ', "\\ "), "^", "^"),
                Script::Sub => body = wrap(&body.replace(' ', "\\ "), "~", "~"),
                Script::Normal => {}
            }
            if run.underline {
                body = wrap(&body, "[", "]{.underline}");
            }
            if run.strike {
                body = wrap(&body, "~~", "~~");
            }
            if run.italic {
                body = wrap(&body, "*", "*");
            }
            if run.bold {
                body = wrap(&body, "**", "**");
            }
            // A tracked change: pandoc's span, which its Word writer makes
            // a revision of.
            if let Some(revision) = &run.revision {
                let class = match revision.kind {
                    RevisionKind::Insertion => "insertion",
                    RevisionKind::Deletion => "deletion",
                };
                let mut attrs = format!(".{class}");
                for (key, value) in [("author", &revision.author), ("date", &revision.date)] {
                    if !value.is_empty() {
                        let _ = write!(attrs, " {key}=\"{}\"", value.replace('"', "'"));
                    }
                }
                body = format!("[{body}]{{{attrs}}}");
            }
            out += &body;
        }
        out
    }

    /// Text with its formulas, footnotes, links, references, citations and
    /// acronyms.
    fn inline(&mut self, text: &str) -> String {
        let mut out = String::new();
        for (note, piece) in notes(text) {
            if note {
                let inner = self.inline(&piece[2..piece.len() - 1]);
                let _ = write!(out, "^[{inner}]");
                continue;
            }
            for (math, part) in inline_math(piece) {
                if math {
                    let _ = write!(out, "${}$", self.math(&typst_names(part)));
                    continue;
                }
                for linked in links(part) {
                    match linked {
                        Linked::Text(t) => out += &self.references(t),
                        Linked::Link { label, url, .. } => {
                            let target = deck_core::paper::link_target(url);
                            match label {
                                Some(label) => {
                                    let _ = write!(out, "[{}]({})", escape(label), target.replace(' ', "%20"));
                                }
                                None => {
                                    let _ = write!(out, "<{target}>");
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }

    fn is_acronym(&self, name: &str) -> bool {
        self.sources.notations.as_ref().is_some_and(|(set, _)| set.acronyms.iter().any(|a| a.name == name))
    }

    /// Text without formulas: `@` names as pandoc reads them.
    fn references(&mut self, text: &str) -> String {
        let cites = |k: &str| self.sources.bib_keys.iter().any(|b| b == k);
        let known = |k: &str| self.labels.contains(k) || cites(k) || self.is_acronym(k);
        let mut spans: Vec<(usize, usize, String)> = deck_core::cite::citations(text, &known)
            .into_iter()
            .map(|(start, end, key)| (start, end, key.to_string()))
            .collect();
        // `@{name}`: an acronym or a notation.
        let mut from = 0;
        while let Some(i) = text[from..].find("@{") {
            let start = from + i;
            from = start + 2;
            let Some(len) = text[from..].find('}') else { break };
            let name = text[from..from + len].to_string();
            from += len + 1;
            spans.push((start, from, name));
        }
        spans.sort_by_key(|s| s.0);

        let mut out = String::new();
        let mut at = 0;
        let mut i = 0;
        while i < spans.len() {
            let (start, end, name) = spans[i].clone();
            i += 1;
            if start < at {
                continue;
            }
            out += &escape(&text[at..start]);
            at = end;
            let theorem = self
                .paper
                .blocks
                .iter()
                .find(|b| b.label() == name && matches!(b.kind, BlockKind::Theorem { .. }))
                .and_then(|b| theorem_head(self.paper, b.id));
            if let Some(head) = theorem {
                // pandoc-crossref has no theorems: a link to its block.
                let _ = write!(out, "[{}](#{})", escape(&head), label_id(&name));
            } else if self.labels.contains(name.as_str()) {
                let kind =
                    self.paper.blocks.iter().find(|b| b.labels().contains(&name.as_str())).map(|b| match b.kind {
                        BlockKind::Figure { .. } => "fig",
                        BlockKind::Table { .. } => "tab",
                        BlockKind::Code { .. } => "lst",
                        BlockKind::Equation { .. } => "eq",
                        _ => "sec",
                    });
                let label = crossref_label(&name, kind.unwrap_or("sec"));
                match deck_core::cite::supplement(text, end) {
                    // The page: pandoc has none, the reference stays.
                    Some((after, word)) if deck_core::cite::is_page(word) => {
                        at = after;
                        self.warn_once("page", "references to pages are not exported for pandoc, which has no pages: they refer to the blocks");
                        let _ = write!(out, "@{label}");
                    }
                    // Another word, or none: pandoc-crossref's number alone after it.
                    Some((after, word)) => {
                        at = after;
                        if !word.is_empty() {
                            out += &escape(word);
                            out.push('\u{a0}');
                        }
                        let _ = write!(out, "[-@{label}]");
                    }
                    None => {
                        let _ = write!(out, "@{label}");
                    }
                }
            } else if cites(&name) {
                // Citations that follow each other are one; a locator
                // follows its key (`[@smith, p. 12]`).
                let located = |key: &str, end: usize, at: &mut usize| match deck_core::cite::supplement(text, end) {
                    Some((after, locator)) if !locator.is_empty() => {
                        *at = after;
                        format!("@{key}, {locator}")
                    }
                    _ => format!("@{key}"),
                };
                let mut keys = vec![located(&name, end, &mut at)];
                while let Some((next_start, next_end, next)) = spans.get(i).cloned() {
                    if next_start < at {
                        i += 1;
                        continue;
                    }
                    let gap = &text[at..next_start];
                    if !cites(&next) || self.labels.contains(next.as_str()) || !gap.chars().all(char::is_whitespace) {
                        break;
                    }
                    at = next_end;
                    keys.push(located(&next, next_end, &mut at));
                    i += 1;
                }
                let _ = write!(out, "[{}]", keys.join("; "));
            } else if self.is_acronym(&name) {
                let (set, language) = self.sources.notations.as_ref().expect("acronyms come with notations");
                let acronym = set.acronyms.iter().find(|a| a.name == name).expect("a known acronym").clone();
                let default = set.default_language().to_string();
                let form = |t: &deck_core::notations::Translated| {
                    t.resolve(language, &default).map(|r| r.typst.clone()).unwrap_or_default()
                };
                let (short, long) = (form(&acronym.short), form(&acronym.long));
                let shown = if !acronym.abbreviation && !long.is_empty() && self.expanded.insert(name.clone()) {
                    format!("{long} ({short})")
                } else {
                    short
                };
                out += &self.inline(&shown);
            } else {
                // A notation in the text: its symbol.
                let _ = write!(out, "$\\{}$", flat_name(&name));
            }
        }
        out += &escape(&text[at..]);
        out
    }
}

/// A label as pandoc-crossref reads it: `fig:`, `tab:`, `eq:` or `sec:`
/// before it, as decker's labels usually have.
/// A theorem's word and number (`Lemma 2`): they share one counter.
fn theorem_head(paper: &Paper, id: u64) -> Option<String> {
    let mut n = 0;
    for block in &paper.blocks {
        if let BlockKind::Theorem { kind, .. } = &block.kind {
            if kind != "proof" {
                n += 1;
            }
            if block.id == id {
                return (kind != "proof")
                    .then(|| format!("{} {n}", deck_core::paper::theorem_word(kind, &paper.meta.language)));
            }
        }
    }
    None
}

/// A label as an identifier of HTML: `thm:main` stays as it is.
fn label_id(label: &str) -> String {
    label.chars().map(|c| if c.is_alphanumeric() || "-_:.".contains(c) { c } else { '-' }).collect()
}

fn crossref_label(label: &str, prefix: &str) -> String {
    if label.starts_with(&format!("{prefix}:")) {
        label.to_string()
    } else {
        format!("{prefix}:{label}")
    }
}

/// Marks around text, its spaces at the ends left outside them.
fn wrap(body: &str, open: &str, close: &str) -> String {
    let trimmed = body.trim_start();
    let lead = &body[..body.len() - trimmed.len()];
    let inner = trimmed.trim_end();
    let tail = &trimmed[inner.len()..];
    if inner.is_empty() {
        return body.to_string();
    }
    format!("{lead}{open}{inner}{close}{tail}")
}

/// Plain text, what Markdown would read as markup escaped.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '>' | '#' | '~' | '^' | '$' | '@' | '|' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\\n"),
            c => out.push(c),
        }
    }
    out
}

/// A string as YAML writes it in double quotes.
fn yaml_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The files of the figures: pictures copied, decker drawings and Typst
/// figures drawn as SVG.
struct Pictures<'a> {
    #[cfg_attr(not(feature = "typst"), allow(dead_code))]
    paper: &'a Paper,
    paper_dir: &'a Path,
    out_dir: &'a Path,
    #[cfg(feature = "typst")]
    engine: Option<deck_typst::Engine>,
}

impl Pictures<'_> {
    fn file(&mut self, src: &str) -> Result<String, String> {
        let relative = Path::new(src);
        if src.is_empty() || !relative.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err("its file is not in the document's folder".into());
        }
        let source = self.paper_dir.join(relative);
        if !source.is_file() {
            return Err("its file is missing".into());
        }
        let lower = src.to_lowercase();
        let copy = |target: &str| -> Result<(), String> {
            let path = self.out_dir.join(target);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            std::fs::copy(&source, &path).map(|_| ()).map_err(|e| format!("{src}: {e}"))
        };
        let extension = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        match extension {
            "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "pdf" => {
                copy(src)?;
                Ok(src.replace('\\', "/"))
            }
            "typ" | "json" if extension == "typ" || lower.ends_with(".fig.json") => {
                let stem = src.strip_suffix(".fig.json").or_else(|| src.strip_suffix(".typ")).unwrap_or(src);
                let target = format!("{stem}{}.svg", if extension == "typ" { "-typ" } else { "-drawing" });
                let text = std::fs::read_to_string(&source).map_err(|e| e.to_string())?;
                let svg = self.drawn(extension, &text)?;
                let path = self.out_dir.join(&target);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
                }
                std::fs::write(&path, svg).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(target.replace('\\', "/"))
            }
            other => Err(format!("a .{other} file is not a picture")),
        }
    }

    #[cfg(not(feature = "typst"))]
    fn drawn(&mut self, _extension: &str, _text: &str) -> Result<String, String> {
        Err("this build cannot draw decker drawings and Typst figures (deck-convert's typst feature does)".into())
    }

    /// A decker drawing or a Typst figure as SVG.
    #[cfg(feature = "typst")]
    fn drawn(&mut self, extension: &str, text: &str) -> Result<String, String> {
        let layout = &self.paper.layout;
        let engine = self.engine.get_or_insert_with(|| deck_typst::Engine::for_deck(self.paper_dir));
        if extension == "json" {
            let dir = self.paper_dir;
            return engine.drawing_svg(self.paper, text, |name| std::fs::read(dir.join(name)).ok());
        }
        let defaults = deck_core::TextDefaults { font: layout.font.clone(), size: Some(layout.size), color: None };
        let width = (layout.width - layout.margins.left - layout.margins.right).max(72.0);
        let image = engine
            .render_figure(&self.paper.math_preamble, text, width, &defaults)
            .map_err(|e| format!("Typst cannot typeset it ({e})"))?;
        Ok(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{}</svg>"#,
            image.content,
            w = image.width,
            h = image.height
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paper_latex::tests::{everything, folders};

    #[test]
    fn everything_as_pandoc_markdown() {
        let (dir, out) = folders("pandoc");
        let mut paper = everything("");
        paper.notations = Some(deck_core::notations::NotationUse::default());
        let export = export_pandoc(&paper, &dir, &out).unwrap();
        let md = std::fs::read_to_string(out.join(MAIN_FILE)).unwrap();
        for expected in [
            "title: |\n  Costs & benefits of 100% wave\\_tanks\n",
            "  - name: \"Jean-Pierre O'Neil\"\n    affiliation:\n      - \"Waves & Tanks Lab, Somewhere\"",
            "abstract: |\n  We test everything, with $x^2$ and [@smith2020], at 50% cost.",
            "bibliography: \"refs.bib\"",
            "# Introduction {#sec:intro}\n",
            "See @sec:intro, @eq:energy, @fig:tank and @tab:data; cited in [@smith2020; @doe:book-1].",
            "- first\n    1. sub one\n    1. sub two\n- second\n1. numbered\n        - deep\n",
            "$$E = m c^2$$ {#eq:energy}",
            "\\begin{aligned}",
            "![The tank, 50% full.](assets/tank.png){#fig:tank width=80% fig-alt=\"A tank of water, 50% full & calm\"}",
            "::: {#fig:panels .subfigures}\n![Calm.](assets/tank.png){#fig:calm}\n",
            "\nTwo panels.\n:::\n",
            "Panel @fig:calm of @fig:panels.",
            "| Name\\_1 | Share |\n| --- | --- |\n| A&B | 50% |\n| alone |  |\n\n: Data & more. {#tab:data}",
            "```{=latex}\n\\newpage\n```",
            "```{=typst}\n#circle(radius: 1cm)\n```",
            "# Acknowledgements {.unnumbered}",
        ] {
            assert!(md.contains(expected), "{expected}\n---\n{md}");
        }
        assert!(out.join("refs.bib").is_file() && out.join("assets/tank.png").is_file());
        assert!(export.warnings.iter().any(|w| w.contains("missing.png")), "{:?}", export.warnings);
        if cfg!(feature = "typst") {
            assert!(out.join("figures/drawing-drawing.svg").is_file() && out.join("figures/sketch-typ.svg").is_file());
        }
        // pandoc reads it, when it is installed.
        for to in ["html", "latex"] {
            let Ok(run) = std::process::Command::new("pandoc")
                .current_dir(&out)
                .args([MAIN_FILE, "--citeproc", "-s", "-t", to, "-o", &format!("out.{to}")])
                .output()
            else {
                return;
            };
            assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        }
        let html = std::fs::read_to_string(out.join("out.html")).unwrap();
        assert!(html.contains("<strong>bold</strong>") && html.contains("Smith"), "{html}");
    }

    #[test]
    fn character_styles_are_pandoc_s() {
        let paper = crate::paper_latex::tests::character_styles();
        let (md, _) = markdown(&paper, &Sources::default());
        assert!(
            md.trim_end()
                .ends_with("E = mc^2^, H~2~O, [under]{.underline} and **~~struck~~** in [Small Caps]{.smallcaps}, [marked]{.mark}."),
            "{md}"
        );
    }

    #[test]
    fn tracked_changes_are_pandoc_s_spans_and_come_back() {
        let paper = crate::paper_latex::tests::tracked_changes();
        let (md, _) = markdown(&paper, &Sources::default());
        assert!(
            md.contains("Deep [cold ]{.insertion author=\"Ana Ruiz\"}[warm ]{.deletion author=\"Bo\"}[and 100% ]{.insertion}~~struck~~ water."),
            "{md}"
        );
        let (dir, _) = crate::paper_latex::tests::folders("pandoc-changes");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("in.md");
        std::fs::write(&file, &md).unwrap();
        let back = crate::paper_from_pandoc::import_document(&file, &dir.join("back")).unwrap();
        assert_eq!(back.paper.blocks[0].runs(), paper.blocks[0].runs());
    }

    #[test]
    fn listings_are_fenced_code_with_crossref_captions() {
        let (md, _) = markdown(&crate::paper_latex::tests::listings(), &Sources::default());
        assert!(md.contains("The solver is in @lst:solve."), "{md}");
        assert!(
            md.contains("``` {#lst:solve .python caption=\"The *solver*.\"}\ndef solve(a, b):\n    return b / a  # {braces} \\ and `ticks`\n```\n"),
            "{md}"
        );
        assert!(md.contains("```\n  plain [text]\n```"), "{md}");
    }

    #[test]
    fn theorems_are_divs_with_their_heads() {
        let (md, _) = markdown(&crate::paper_latex::tests::theorems(), &Sources::default());
        assert!(md.contains("By [Theorem 1](#thm:main) and [Definition 2](#def:wave)."), "{md}");
        assert!(md.contains("::: {.theorem #thm:main}\n**Theorem 1 (Stokes).** Every $x$ is fine.\n:::\n"), "{md}");
        assert!(md.contains("::: {.proof}\n*Proof.* Obvious. \u{220e}\n:::\n"), "{md}");
        if std::process::Command::new("pandoc").arg("--version").output().is_ok() {
            let mut child = std::process::Command::new("pandoc")
                .args(["-f", "markdown", "-t", "html"])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            use std::io::Write;
            child.stdin.take().unwrap().write_all(md.as_bytes()).unwrap();
            let html = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
            assert!(html.contains("<div id=\"thm:main\" class=\"theorem\">"), "{html}");
            assert!(html.contains("<a href=\"#thm:main\">Theorem 1</a>"), "{html}");
        }
    }

    #[test]
    fn helpers() {
        assert_eq!(wrap(" bold words ", "**", "**"), " **bold words** ");
        assert_eq!(escape("a*b_[c]#$1 @x"), "a\\*b\\_\\[c\\]\\#\\$1 \\@x");
        assert_eq!(crossref_label("fig:tank", "fig"), "fig:tank");
        assert_eq!(crossref_label("intro", "sec"), "sec:intro");
        assert_eq!(yaml_string("A \"quoted\" title"), "\"A \\\"quoted\\\" title\"");
    }
}
