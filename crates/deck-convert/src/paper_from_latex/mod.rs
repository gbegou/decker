//! A LaTeX document read into a written document: the text of a `.tex`
//! file (with the files it inputs) becomes headings, paragraphs, lists,
//! equations, figures and tables; its title block becomes the document's;
//! its class and preamble become the layout; the commands its formulas
//! use become notations; its bibliography and pictures are copied.
//!
//! The formulas are converted to Typst. What the structure does not
//! describe (a TikZ picture, an unknown environment) is kept as LaTeX for
//! the export, with a note on the page, and reported.

mod math;
mod text;
mod title;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use deck_core::cite::Bibliography;
use deck_core::model::{Paragraph, Run};
use deck_core::notations::{NotationSet, NotationUse};
use deck_core::paper::{tidy_spans, BlockKind, Contents, Panel, Paper, Span, PAPER_FILE};

use crate::latex_notations::{
    definitions, import_latex, key_values, strip_comments, value, Formulas, ImportOptions, Scanner,
};

/// What reading a LaTeX document gives.
#[derive(Debug)]
pub struct LatexImport {
    pub paper: Paper,
    /// The notations made of the commands of the formulas, if any.
    pub notations: Option<NotationSet>,
    /// The files to copy: their path in the document's folder, and where
    /// they are.
    pub files: Vec<(String, PathBuf)>,
    /// The files to write: their path in the document's folder, and
    /// their text.
    pub written: Vec<(String, String)>,
    /// What was not carried, or is to check, one sentence each.
    pub warnings: Vec<String>,
}

/// Reads the LaTeX document `tex` and writes it as a document folder in
/// `out` (which must not hold a document already).
pub fn import_document(tex: &Path, out: &Path) -> Result<LatexImport, String> {
    let bytes = std::fs::read(tex).map_err(|e| format!("{}: {e}", tex.display()))?;
    let source = String::from_utf8_lossy(&bytes);
    let dir = tex.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let import = read_latex(&source, dir)?;
    save_import(&import, out)?;
    Ok(import)
}

/// Writes an import into the new document folder `out`: the files it
/// copies and writes, the notations, `paper.md`.
pub fn save_import(import: &LatexImport, out: &Path) -> Result<(), String> {
    if out.join(PAPER_FILE).exists() {
        return Err(format!("{} already holds a document", out.display()));
    }
    let write = |name: &str, bytes: &[u8]| -> Result<(), String> {
        let path = out.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (name, from) in &import.files {
        let bytes = std::fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
        write(name, &bytes)?;
    }
    for (name, text) in &import.written {
        write(name, text.as_bytes())?;
    }
    if let Some(set) = &import.notations {
        set.save(out).map_err(|e| e.to_string())?;
    }
    write(PAPER_FILE, deck_core::paper::markdown::to_markdown(&import.paper).as_bytes())?;
    Ok(())
}

/// The page the document's own packages (a `.sty` file beside it, such
/// as arXiv's or a conference's template) set: their `geometry` options,
/// `\geometry`, `\newgeometry`, the lengths of the page and
/// `\twocolumn`, as lines of the preamble. They are read last, as a
/// `\newgeometry` at the start of the document is.
fn local_geometry(source: &str, dir: &Path) -> String {
    let preamble = &source[..source.find("\\begin{document}").unwrap_or(source.len())];
    let mut lines = local_class(preamble, dir);
    for name in ["usepackage", "RequirePackage"] {
        for at in text::occurrences(preamble, name) {
            let mut s = Scanner { text: preamble, at };
            let _ = s.optional();
            let Some(packages) = s.group() else { continue };
            for package in packages.split(',').map(str::trim) {
                let path = dir.join(format!("{package}.sty"));
                if let Some(sty) = std::fs::read_to_string(&path).ok().filter(|t| t.len() < 500_000) {
                    page_setup(&strip_comments(&sty), &mut lines, &[], &mut false);
                }
            }
        }
    }
    centred(&lines)
}

/// The lines of [`local_geometry`]: a size of the text with no margins
/// becomes geometry's, which centres the text on the page (a class that
/// sets `\textwidth` alone has its margins worked out elsewhere).
fn centred(lines: &str) -> String {
    // A length worked out from others is left to the class: all its lines.
    let worked: Vec<&str> = lines.lines().filter_map(|l| l.strip_prefix("% worked out: ")).collect();
    let lines: String = lines
        .lines()
        .filter(|l| !l.starts_with("% ") && !worked.iter().any(|w| l.contains(&format!("{{{w}}}"))))
        .map(|l| format!("{l}\n"))
        .collect();
    let lines = lines.as_str();
    let margins = ["oddsidemargin", "evensidemargin", "topmargin", "geometry"];
    if margins.iter().any(|m| lines.contains(m)) {
        return lines.to_string();
    }
    let mut size = vec![];
    let mut kept = String::new();
    for line in lines.lines() {
        let value = |register: &str| {
            line.strip_prefix(&format!("\\setlength{{\\{register}}}{{"))
                .and_then(|v| v.strip_suffix('}'))
                .map(|v| format!("{register}={v}"))
        };
        match value("textwidth").or_else(|| value("textheight")) {
            Some(setting) => size.push(setting),
            None => {
                kept.push_str(line);
                kept.push('\n');
            }
        }
    }
    if size.is_empty() {
        return lines.to_string();
    }
    // The last of each.
    let width = size.iter().rev().find(|s| s.starts_with("textwidth"));
    let height = size.iter().rev().find(|s| s.starts_with("textheight"));
    let settings: Vec<&str> = width.iter().chain(height.iter()).map(|s| s.as_str()).collect();
    kept.push_str(&format!("\\geometry{{{}}}\n", settings.join(", ")));
    kept
}

/// The page of the document's own class (a `.cls` file beside it, as a
/// journal gives): what its options set (`\DeclareOption{doublecol}{…}`,
/// its defaults of `\ExecuteOptions` unless an option of the document
/// sets the same), then its lengths, reading in its `\if…\fi` only the
/// branch the options choose.
fn local_class(preamble: &str, dir: &Path) -> String {
    let mut lines = String::new();
    let Some(at) = text::occurrences(preamble, "documentclass").next() else { return lines };
    let mut s = Scanner { text: preamble, at };
    let given: Vec<String> = s
        .optional()
        .map(|o| o.split(',').map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect())
        .unwrap_or_default();
    let Some(name) = s.group() else { return lines };
    // A journal whose look is known: what is read of its class would only
    // blur it.
    if crate::latex_layout::has_journal_look(name.trim()) {
        return lines;
    }
    let Some(cls) =
        std::fs::read_to_string(dir.join(format!("{}.cls", name.trim()))).ok().filter(|t| t.len() < 500_000)
    else {
        return lines;
    };
    let cls = strip_comments(&cls).replace("\\p@", "pt");
    // Each option and what its declaration says.
    let declared = |option: &str| -> Option<String> {
        text::occurrences(&cls, "DeclareOption").find_map(|after| {
            let mut s = Scanner { text: &cls, at: after };
            (s.group()?.trim() == option).then(|| s.group().map(str::to_string)).flatten()
        })
    };
    // The macros a declaration sets (`\let\epl@styleC\doublecol`).
    let sets = |body: &str| -> Vec<String> {
        let mut out = vec![];
        for word in ["let", "def", "renewcommand"] {
            for after in text::occurrences(body, word) {
                let target: String = body[after..]
                    .trim_start()
                    .trim_start_matches('{')
                    .chars()
                    .skip(1)
                    .take_while(|c| c.is_ascii_alphabetic() || *c == '@')
                    .collect();
                out.push(target);
            }
        }
        if body.contains("@twocolumntrue") || body.contains("@twocolumnfalse") {
            out.push("@twocolumn".into());
        }
        out
    };
    let mine: Vec<(String, String)> = given.iter().filter_map(|o| Some((o.clone(), declared(o)?))).collect();
    let taken: Vec<String> = mine.iter().flat_map(|(_, body)| sets(body)).collect();
    let defaults: Vec<(String, String)> = text::occurrences(&cls, "ExecuteOptions")
        .next()
        .and_then(|after| (Scanner { text: &cls, at: after }).group().map(str::to_string))
        .map(|list| {
            list.split(',')
                .map(str::trim)
                .filter_map(|o| Some((o.to_string(), declared(o)?)))
                .filter(|(_, body)| !sets(body).iter().any(|t| taken.contains(t)))
                .collect()
        })
        .unwrap_or_default();
    let options: Vec<String> = defaults.iter().chain(&mine).map(|(o, _)| o.clone()).collect();
    let mut two = false;
    for (_, body) in defaults.iter().chain(&mine) {
        page_setup(body, &mut lines, &options, &mut two);
    }
    page_setup(&cls, &mut lines, &options, &mut two);
    lines
}

/// The `\if…` at `start` (after its name): where its condition ends (the
/// end of its line), its `\else`, and its `\fi`, with the end of it.
fn if_block(text: &str, start: usize) -> Option<(usize, Option<usize>, usize, usize)> {
    let condition_end = text[start..].find('\n').map_or(text.len(), |i| start + i);
    let mut depth = 0usize;
    let mut otherwise = None;
    let mut i = condition_end;
    while let Some(found) = text[i..].find('\\') {
        let at = i + found;
        let name: String = text[at + 1..].chars().take_while(|c| c.is_ascii_alphabetic() || *c == '@').collect();
        let end = at + 1 + name.len().max(1);
        if name.starts_with("if") {
            depth += 1;
        } else if name == "else" && depth == 0 {
            otherwise = Some(at);
        } else if name == "fi" {
            if depth == 0 {
                return Some((condition_end, otherwise, at, end));
            }
            depth -= 1;
        }
        i = end;
    }
    None
}

/// The lengths of the page [`page_setup`] reads.
const LENGTHS: [&str; 12] = [
    "textwidth",
    "textheight",
    "topmargin",
    "oddsidemargin",
    "evensidemargin",
    "columnsep",
    "paperwidth",
    "paperheight",
    "headheight",
    "headsep",
    "footskip",
    "marginparwidth",
];

/// A length of the page set in a package or a class, as a line of
/// [`local_geometry`]: only a length as it is written, or relative to the
/// page, not one worked out from others (`.4\@tempdima`, `-\headsep`).
fn set_page_length(sty: &str, lines: &mut String, command: &str, register: &str, value: &str) {
    // A register of the class's own given a plain length (`\SFB@measure
    // 508pt`) is that length; so is the height of whole lines JHEP's
    // style works out from `\@tempdima`.
    let value = register_value(sty, value).unwrap_or_else(|| value.to_string());
    let value = if value.contains("\\@tempcnta") {
        lines.lines().rev().find_map(|l| l.strip_prefix("% tempdima: ")).map_or(value.clone(), str::to_string)
    } else {
        value
    };
    let plain = value
        .replace("\\baselineskip", "")
        .replace("\\p@", "")
        .replace("\\paperwidth", "")
        .replace("\\paperheight", "");
    let plain = !plain.contains('\\') && !plain.contains('@');
    if register == "@tempdima" && plain {
        lines.push_str(&format!("% tempdima: {value}\n"));
        return;
    }
    let known = LENGTHS.contains(&register) || matches!(register, "hoffset" | "voffset");
    if known && !plain {
        lines.push_str(&format!("% worked out: \\{register}\n"));
    }
    if plain && known {
        lines.push_str(&format!("\\{command}{{\\{register}}}{{{value}}}\n"));
    }
}

/// The plain length a dimension register of `sty` is given, when `value`
/// is that register alone: `\newdimen\SFB@measure \SFB@measure 508pt`.
fn register_value(sty: &str, value: &str) -> Option<String> {
    let name = value.trim().strip_prefix('\\')?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphabetic() || c == '@') {
        return None;
    }
    let declared = sty.contains(&format!("\\newdimen\\{name}")) || sty.contains(&format!("\\newlength{{\\{name}}}"));
    if !declared {
        return None;
    }
    let units = ["pt", "mm", "cm", "in", "pc", "bp"];
    let mut found = None;
    for (at, _) in sty.match_indices(&format!("\\{name}")) {
        let rest = &sty[at + 1 + name.len()..];
        if rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@') {
            continue;
        }
        let rest = rest.trim_start().trim_start_matches('=').trim_start();
        let number: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
        let unit = rest[number.len()..].trim_start();
        if let Some(u) = units.iter().find(|u| unit.starts_with(**u)).filter(|_| number.parse::<f64>().is_ok()) {
            found = Some(format!("{number}{u}"));
        }
    }
    found
}

/// The commands of [`local_geometry`] in a package or a class, outside
/// the definitions of its commands; `options` are those of the class, and
/// `two` whether it sets two columns.
fn page_setup(sty: &str, lines: &mut String, options: &[String], two: &mut bool) {
    let bytes = sty.as_bytes();
    let mut depth = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b'\\' => {
                let name_len = sty[i + 1..].bytes().take_while(|b| b.is_ascii_alphabetic() || *b == b'@').count();
                let name = &sty[i + 1..i + 1 + name_len];
                let after = i + 1 + name_len;
                if depth > 0 || name_len == 0 {
                    i = after.max(i + 2);
                    continue;
                }
                // A condition: the branch the class's options choose, or none.
                if name.starts_with("if") && !options.is_empty() {
                    if let Some((condition_end, otherwise, fi, end)) = if_block(sty, after) {
                        let condition = &sty[i..condition_end];
                        let branch = if condition.contains("twocolumn") {
                            Some(if *two {
                                condition_end..otherwise.unwrap_or(fi)
                            } else {
                                otherwise.map_or(fi..fi, |e| e + 5..fi)
                            })
                        } else if options.iter().any(|o| condition.contains(o.as_str())) {
                            Some(condition_end..otherwise.unwrap_or(fi))
                        } else {
                            None
                        };
                        if let Some(branch) = branch {
                            page_setup(&sty[branch], lines, options, two);
                        }
                        i = end;
                        continue;
                    }
                }
                let mut s = Scanner { text: sty, at: after };
                match name {
                    "@twocolumntrue" => {
                        *two = true;
                        lines.push_str("\\twocolumn\n");
                    }
                    "@twocolumnfalse" => {
                        *two = false;
                        lines.push_str("\\onecolumn\n");
                    }
                    "AtBeginDocument" => {
                        if let Some(body) = s.group() {
                            page_setup(body, lines, options, two);
                            i = s.at;
                            continue;
                        }
                    }
                    "geometry" | "newgeometry" => {
                        if let Some(group) = s.group() {
                            lines.push_str(&format!("\\{name}{{{group}}}\n"));
                            i = s.at;
                            continue;
                        }
                    }
                    "usepackage" | "RequirePackage" => {
                        let options = s.optional();
                        if let Some(group) = s.group() {
                            if group.split(',').any(|p| p.trim() == "geometry") {
                                lines.push_str(&format!("\\usepackage[{}]{{geometry}}\n", options.unwrap_or_default()));
                            }
                            i = s.at;
                            continue;
                        }
                    }
                    "setlength" | "addtolength" => {
                        // `\setlength{\textwidth}{16cm}` or `\setlength\textwidth{16cm}`.
                        let rest = sty[after..].trim_start();
                        let register = match rest.strip_prefix('{') {
                            Some(r) => r.split('}').next().unwrap_or(""),
                            None => {
                                let len = rest.get(1..).map_or(0, |r| {
                                    r.bytes().take_while(|b| b.is_ascii_alphabetic() || *b == b'@').count()
                                });
                                rest.get(..len + 1).unwrap_or("")
                            }
                        };
                        let consumed =
                            sty.len() - rest.len() + register.len() + if rest.starts_with('{') { 2 } else { 0 };
                        let mut s = Scanner { text: sty, at: consumed };
                        if let Some(value) = s.group() {
                            set_page_length(sty, lines, name, register.trim().trim_start_matches('\\'), value);
                            i = s.at;
                            continue;
                        }
                    }
                    // A plain TeX assignment: `\textwidth .84\paperwidth`.
                    register if LENGTHS.contains(&register) || matches!(register, "hoffset" | "voffset") => {
                        let rest = &sty[after..];
                        let line = rest.split('\n').next().unwrap_or("");
                        let value = line.split("\\relax").next().unwrap_or("").trim().trim_start_matches('=').trim();
                        if value.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+')) {
                            set_page_length(sty, lines, "setlength", register, value);
                            i = after + line.len();
                            continue;
                        }
                    }
                    "twocolumn" => {
                        *two = true;
                        lines.push_str("\\twocolumn\n");
                    }
                    _ => {}
                }
                i = after;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
}

/// Reads a LaTeX document whose files (inputs, pictures, bibliography)
/// are in `dir`.
pub fn read_latex(source: &str, dir: &Path) -> Result<LatexImport, String> {
    if !source.contains('\\') {
        return Err("This does not look like LaTeX: no command was found.".into());
    }
    let source = with_inputs(&strip_comments(source), dir, 0);
    let mut reader = Reader::new(dir);
    reader.change_authors = text::change_authors(&source);

    // The layout: the class, the page, the fonts.
    if source.contains("\\documentclass") {
        let geometry = local_geometry(&source, dir);
        let with_geometry = match (geometry.is_empty(), source.find("\\begin{document}")) {
            (false, Some(at)) => format!("{}{geometry}{}", &source[..at], &source[at..]),
            _ => source.clone(),
        };
        match crate::latex_layout::from_latex(&with_geometry) {
            Ok((layout, warnings)) => {
                reader.paper.layout = layout;
                reader.warnings.extend(warnings.into_iter().map(|w| format!("layout: {w}")));
            }
            Err(e) => reader.warn(format!("layout: {e}")),
        }
    }

    // The commands of the formulas become notations; the others are
    // replaced by what they stand for.
    let defined = definitions(&source);
    // Commands that open and close environments first: the formulas are
    // found by their environments.
    let opening: Vec<(String, u8, String)> =
        defined.iter().filter(|(_, _, of)| of.contains("\\begin") || of.contains("\\end")).cloned().collect();
    let source = text::expand(&source, &opening);
    let body_at = source.find("\\begin{document}").unwrap_or(0);
    let symbols = math::symbols(&defined, &source[body_at..]);
    let mut set = NotationSet::default();
    let options = ImportOptions { only: Some(symbols), ..Default::default() };
    let imported = import_latex(&source, &mut set, &options).map(|r| r.imported).unwrap_or_default();
    let has_notations = !set.notations.is_empty() || !set.acronyms.is_empty() || !set.styles.is_empty();
    if has_notations {
        let commands = set.notations.len() + set.styles.len();
        if commands > 0 {
            reader.warn(format!(
                "{commands} command{} of the formulas {} now notation{} (Notations ▸ Manage notations…): {} to write",
                if commands == 1 { "" } else { "s" },
                if commands == 1 { "is" } else { "are" },
                if commands == 1 { "" } else { "s" },
                if commands == 1 { "its description is" } else { "their descriptions are" },
            ));
        }
        reader.acronyms = set.acronym_names();
        reader.formulas = Formulas::new(Some(&set));
        reader.paper.notations = Some(NotationUse::default());
    }
    // The others, but those that set up LaTeX itself (a `\\section` defined
    // again, internals written with `@`).
    let (chars, others): (Vec<_>, Vec<_>) = defined
        .into_iter()
        .filter(|(name, _, of)| !imported.contains(name) && !of.contains('@') && !text::known(name))
        // A command of one argument for text, `\term{…}`: a character
        // style, its text read with the definition's look.
        .partition(|(name, arguments, of)| {
            *arguments == 1
                && of.contains("#1")
                && name.chars().all(|c| c.is_ascii_alphabetic())
                && !of.contains("\\begin")
                && !of.contains("\\par")
        });
    reader.char_styles = chars.into_iter().map(|(name, _, of)| (name, of)).collect();
    let source = text::expand(&source, &others);

    reader.theorems(&source);
    reader.graphics_path(&source);
    reader.language(&source);
    reader.title_block(&source);

    let body = match source.find("\\begin{document}") {
        Some(start) => {
            let from = start + "\\begin{document}".len();
            let to = source[from..].find("\\end{document}").map_or(source.len(), |e| from + e);
            &source[from..to]
        }
        None => source.as_str(),
    };
    reader.chapters = text::occurrences(body, "chapter").next().is_some();
    if reader.chapters {
        crate::latex_layout::with_chapters(&mut reader.paper.layout);
    }
    // A front matter numbered i, ii…: `\pagenumbering{roman}`, or a book's
    // `\frontmatter` before its `\mainmatter`.
    let roman = text::occurrences(body, "pagenumbering")
        .any(|at| matches!(body[at..].trim_start().get(..7), Some("{roman}" | "{Roman}")));
    let front = text::occurrences(body, "frontmatter").next().is_some()
        && text::occurrences(body, "mainmatter").next().is_some();
    reader.paper.layout.roman_front_matter = roman || front;
    let body = text::without(body, title::COMMANDS);
    reader.blocks(&body);
    // The main matter starts a page: no page break is needed before it.
    if let Some(at) = reader.paper.layout.roman_front_matter.then(|| reader.paper.main_matter_start()).flatten() {
        if at > 0 && reader.paper.blocks[at - 1].kind == deck_core::paper::page_break() {
            reader.paper.blocks.remove(at - 1);
        }
    }
    reader.finish(&source);
    reader.paper.tidy_list_starts();
    let defined = deck_core::paper::define_styles(&mut reader.paper);
    if !defined.is_empty() {
        reader.warnings.push(styles_defined(&defined));
    }

    Ok(LatexImport {
        paper: reader.paper,
        notations: has_notations.then_some(set),
        files: reader.files,
        written: reader.written,
        warnings: reader.warnings,
    })
}

/// The text with the files it inputs in their place.
fn with_inputs(text: &str, dir: &Path, depth: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    let mut places: Vec<(usize, usize, &str)> = vec![];
    for name in ["input", "include", "subfile"] {
        for at in text::occurrences(text, name) {
            let mut s = Scanner { text, at };
            if let Some(file) = s.group() {
                places.push((at - name.len() - 1, s.at, file.trim()));
            }
        }
    }
    places.sort_by_key(|p| p.0);
    for (start, end, file) in places {
        if start < from || depth > 8 {
            continue;
        }
        let path = [dir.join(file), dir.join(format!("{file}.tex"))].into_iter().find(|p| p.is_file());
        let Some(bytes) = path.and_then(|p| std::fs::read(p).ok()) else { continue };
        let inner = strip_comments(&String::from_utf8_lossy(&bytes));
        // A file with a document of its own (subfiles) gives its body.
        let inner = match inner.find("\\begin{document}") {
            Some(b) => {
                let b = b + "\\begin{document}".len();
                let e = inner[b..].find("\\end{document}").map_or(inner.len(), |e| b + e);
                inner[b..e].to_string()
            }
            None => inner,
        };
        out.push_str(&text[from..start]);
        out.push_str(&with_inputs(&inner, dir, depth + 1));
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// The environments of display formulas.
const EQUATIONS: [&str; 8] =
    ["equation", "align", "gather", "multline", "eqnarray", "displaymath", "flalign", "alignat"];
/// The environments of a table's cells.
const TABULARS: [&str; 6] = ["tabular", "tabularx", "tabulary", "longtable", "supertabular", "tabular*"];
/// The environments of lists.
const LISTS: [&str; 6] = ["itemize", "enumerate", "description", "compactitem", "compactenum", "inparaenum"];
/// Environments whose content is read as if they were not there, with
/// their number of arguments.
const TRANSPARENT: [(&str, usize); 19] = [
    ("center", 0),
    ("flushleft", 0),
    ("flushright", 0),
    ("minipage", 1),
    ("multicols", 1),
    ("spacing", 1),
    ("adjustwidth", 2),
    ("small", 0),
    ("footnotesize", 0),
    ("sloppypar", 0),
    ("singlespace", 0),
    ("doublespace", 0),
    ("onehalfspace", 0),
    ("frontmatter", 0),
    ("mainmatter", 0),
    ("backmatter", 0),
    ("titlepage", 0),
    ("subequations", 0),
    ("widetext", 0),
];

/// What the report of an import says of the paragraph styles it defined.
pub(crate) fn styles_defined(styles: &[String]) -> String {
    format!(
        "paragraphs in the styles {} keep them: their look is a plain block, to be set in the Typst definitions (the Layout tab)",
        styles.join(", ")
    )
}

/// Packages the export loads or replaces itself: they are not kept from
/// the preamble of a document read.
const MANAGED: [&str; 52] = [
    "geometry",
    "fontenc",
    "inputenc",
    "babel",
    "polyglossia",
    "hyperref",
    "natbib",
    "biblatex",
    "cite",
    "graphicx",
    "graphics",
    "amsmath",
    "amssymb",
    "amsfonts",
    "amsthm",
    "authblk",
    "setspace",
    "titlesec",
    "fancyhdr",
    "parskip",
    "multicol",
    "booktabs",
    "lmodern",
    "times",
    "mathptmx",
    "newtxtext",
    "newtxmath",
    "helvet",
    "palatino",
    "mathpazo",
    "fontspec",
    "unicode-math",
    "microtype",
    "caption",
    "subcaption",
    "float",
    "xcolor",
    "color",
    "nomencl",
    "acro",
    "glossaries",
    "lineno",
    "url",
    "enumitem",
    "indentfirst",
    "textcomp",
    "csquotes",
    "footmisc",
    "abstract",
    "titling",
    "appendix",
    "cleveref",
];

struct Reader<'a> {
    dir: &'a Path,
    /// The authors of tracked changes (`\definechangesauthor`), by id.
    change_authors: HashMap<String, String>,
    paper: Paper,
    formulas: Formulas,
    acronyms: Vec<String>,
    warnings: Vec<String>,
    files: Vec<(String, PathBuf)>,
    written: Vec<(String, String)>,
    /// Where pictures are looked for, beside the document's folder.
    picture_dirs: Vec<String>,
    /// Theorem-like environments and the word they print.
    theorem_names: HashMap<String, String>,
    /// The environments the document defines without arguments: the
    /// paragraph styles of its own.
    styles: Vec<String>,
    /// The commands of one argument read as character styles, with what
    /// they stand for.
    char_styles: Vec<(String, String)>,
    /// The item being read: its level, whether its list is numbered, and
    /// whether its first paragraph is still to come.
    item: Option<(u8, bool, bool)>,
    /// The number of the item being read, when a counter is set before it.
    item_number: Option<u32>,
    /// What the next paragraph starts with (a run-in title).
    lead: Vec<Run>,
    /// Labels that are not kept, and the label that stands for each.
    aliases: Vec<(String, String)>,
    bib_files: Vec<String>,
    bib_style: String,
    /// The entries of a `thebibliography`, as BibTeX.
    bib_items: String,
    /// `\chapter` is the first level.
    chapters: bool,
    /// `\\appendix` was read: the next section starts the appendices.
    appendix: bool,
    abstract_text: String,
}

impl<'a> Reader<'a> {
    fn new(dir: &'a Path) -> Self {
        Self {
            dir,
            change_authors: HashMap::new(),
            paper: Paper::default(),
            formulas: Formulas::new(None),
            acronyms: vec![],
            warnings: vec![],
            files: vec![],
            written: vec![],
            picture_dirs: vec![],
            theorem_names: HashMap::new(),
            styles: vec![],
            char_styles: vec![],
            item: None,
            item_number: None,
            lead: vec![],
            aliases: vec![],
            bib_files: vec![],
            bib_style: String::new(),
            bib_items: String::new(),
            chapters: false,
            appendix: false,
            abstract_text: String::new(),
        }
    }

    fn warn(&mut self, warning: String) {
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    /// `\newtheorem{thm}{Theorem}`: the environments that are theorems.
    fn theorems(&mut self, source: &str) {
        for (name, word) in [
            ("theorem", "Theorem"),
            ("lemma", "Lemma"),
            ("proposition", "Proposition"),
            ("corollary", "Corollary"),
            ("definition", "Definition"),
            ("remark", "Remark"),
            ("example", "Example"),
            ("conjecture", "Conjecture"),
            ("proof", "Proof"),
        ] {
            self.theorem_names.insert(name.into(), word.into());
        }
        // `\newenvironment{note}{…}{…}`, `\NewDocumentEnvironment{note}{}{…}{…}`.
        for command in ["newenvironment", "NewDocumentEnvironment", "ProvideDocumentEnvironment"] {
            for at in text::occurrences(source, command) {
                let mut s = Scanner { text: source, at };
                let Some(name) = s.group().map(str::trim) else { continue };
                let plain = if command == "newenvironment" {
                    s.optional().is_none_or(|n| n.trim() == "0")
                } else {
                    s.group().is_some_and(|spec| spec.trim().is_empty())
                };
                if plain && deck_core::paper::is_style_name(name) && !self.styles.iter().any(|s| s == name) {
                    self.styles.push(name.to_string());
                }
            }
        }
        for at in text::occurrences(source, "newtheorem") {
            let mut s = Scanner { text: source, at };
            let Some(name) = s.group() else { continue };
            let _ = s.optional();
            if let Some(word) = s.group() {
                self.theorem_names.insert(name.trim().to_string(), word.trim().to_string());
            }
        }
    }

    /// `\graphicspath{{figures/}{plots/}}`.
    fn graphics_path(&mut self, source: &str) {
        for at in text::occurrences(source, "graphicspath") {
            let mut s = Scanner { text: source, at };
            let Some(list) = s.group() else { continue };
            let mut inner = Scanner { text: list, at: 0 };
            while let Some(dir) = inner.group() {
                self.picture_dirs.push(dir.trim().to_string());
            }
        }
    }

    /// The language babel or polyglossia is given.
    fn language(&mut self, source: &str) {
        let mut names: Vec<String> = vec![];
        for at in text::occurrences(source, "usepackage") {
            let mut s = Scanner { text: source, at };
            let options = s.optional().unwrap_or("");
            if s.group().is_some_and(|p| p.trim() == "babel") {
                names.extend(options.split(',').map(|o| o.trim().to_string()));
            }
        }
        for at in text::occurrences(source, "setmainlanguage").chain(text::occurrences(source, "setdefaultlanguage")) {
            let mut s = Scanner { text: source, at };
            let _ = s.optional();
            names.extend(s.group().map(|n| n.trim().to_string()));
        }
        let code = match names.last().map(String::as_str) {
            Some("french" | "francais" | "frenchb") => "fr",
            Some("german" | "ngerman" | "austrian") => "de",
            Some("spanish") => "es",
            Some("italian") => "it",
            Some("portuguese" | "brazilian") => "pt",
            Some("dutch") => "nl",
            _ => "",
        };
        self.paper.meta.language = code.to_string();
    }

    // ------------------------------------------------------------ blocks

    /// Ends the paragraph being read.
    fn flush(&mut self, paragraph: &mut String) {
        let source = std::mem::take(paragraph);
        let mut runs = std::mem::take(&mut self.lead);
        if !runs.is_empty() && !source.trim().is_empty() {
            runs.push(Run::plain(" "));
        }
        runs.extend(self.inline(&source));
        let runs = text::tidy(runs);
        if runs.is_empty() {
            return;
        }
        // "Keywords: a, b" written as a paragraph.
        if self.paper.meta.keywords.is_empty() && self.item.is_none() {
            let all: String = runs.iter().map(|r| r.text.as_str()).collect();
            let lower = all.to_lowercase();
            let word =
                ["keywords", "key words", "mots-clés", "mots clés", "schlagwörter", "palabras clave", "parole chiave"]
                    .iter()
                    .find(|w| lower.starts_with(*w));
            if let Some(word) = word.filter(|_| runs[0].bold || runs[0].italic) {
                let list = all[word.len()..].trim_start_matches([' ', '\u{a0}', ':', '.', '—', '–', '-']).to_string();
                self.paper.meta.keywords = list
                    .split(if list.contains(';') { ';' } else { ',' })
                    .map(|k| k.trim().trim_end_matches('.').to_string())
                    .filter(|k| !k.is_empty())
                    .collect();
                return;
            }
        }
        match &mut self.item {
            Some((level, ordered, first)) if *first => {
                *first = false;
                let start = self.item_number.take();
                let kind = BlockKind::ListItem { level: *level, ordered: *ordered, runs, start };
                self.paper.push(kind);
            }
            _ => {
                self.paper.push(BlockKind::Paragraph(Paragraph { runs, ..Default::default() }));
            }
        }
    }

    /// Reads text as blocks, added to the document.
    fn blocks(&mut self, text: &str) {
        let mut paragraph = String::new();
        let mut i = 0;
        while i < text.len() {
            let rest = &text[i..];
            if let Some(after) = rest.strip_prefix("$$") {
                if let Some(end) = after.find("$$") {
                    self.flush(&mut paragraph);
                    self.equation(&after[..end], false);
                    i += end + 4;
                    continue;
                }
            }
            if let Some(line) = rest.strip_prefix('\n') {
                if line.trim_start_matches([' ', '\t', '\r']).starts_with('\n') {
                    self.flush(&mut paragraph);
                } else {
                    paragraph.push(' ');
                }
                i += 1;
                continue;
            }
            if !rest.starts_with('\\') {
                let c = rest.chars().next().unwrap_or(' ');
                paragraph.push(c);
                i += c.len_utf8();
                continue;
            }
            let (name, len) = text::command(rest);
            let mut s = Scanner { text, at: i + len };
            let star = text[s.at..].starts_with('*');
            match name {
                "" => {
                    if rest.starts_with("\\[") {
                        if let Some(end) = rest.find("\\]") {
                            self.flush(&mut paragraph);
                            self.equation(&rest[2..end], false);
                            i += end + 2;
                            continue;
                        }
                    }
                    let n = rest[1..].chars().next().map_or(0, char::len_utf8);
                    paragraph.push_str(&rest[..1 + n]);
                    i += 1 + n;
                }
                "par" | "item" => {
                    self.flush(&mut paragraph);
                    i += len;
                }
                "part" | "chapter" | "section" | "subsection" | "subsubsection" => {
                    s.at += usize::from(star);
                    let _ = s.optional();
                    let Some(title) = s.group() else {
                        i += len;
                        continue;
                    };
                    self.flush(&mut paragraph);
                    let level = match name {
                        "part" | "chapter" => 1,
                        "section" => 1,
                        "subsection" => 2,
                        _ => 3,
                    } + u8::from(self.chapters && !matches!(name, "part" | "chapter"));
                    let runs = text::tidy(self.inline(title));
                    self.paper.push(BlockKind::Heading {
                        level,
                        runs,
                        numbered: !star,
                        label: String::new(),
                        // The first section after `\\appendix` starts the appendices.
                        appendix: level == 1 && std::mem::take(&mut self.appendix),
                    });
                    i = s.at;
                }
                "paragraph" | "subparagraph" => {
                    s.at += usize::from(star);
                    let Some(title) = s.group() else {
                        i += len;
                        continue;
                    };
                    self.flush(&mut paragraph);
                    let mut runs = vec![];
                    self.inline_into(title, true, false, &mut runs);
                    self.lead = text::tidy(runs);
                    i = s.at;
                }
                "label" => {
                    let Some(label) = s.group() else {
                        i += len;
                        continue;
                    };
                    if paragraph.trim().is_empty() {
                        if let Some(BlockKind::Heading { label: of, .. }) =
                            self.paper.blocks.last_mut().map(|b| &mut b.kind)
                        {
                            if of.is_empty() {
                                *of = text::label(label);
                            }
                        }
                    }
                    i = s.at;
                }
                "begin" => {
                    let Some(env) = s.group() else {
                        i += len;
                        continue;
                    };
                    let env = env.trim();
                    let Some((end, after)) = text::env_end(text, s.at, env) else {
                        self.warn(format!("environment {env} is not closed: its text is read as it comes"));
                        i = s.at;
                        continue;
                    };
                    if env == "math" {
                        paragraph.push_str(&format!("${}$", &text[s.at..end]));
                    } else {
                        self.flush(&mut paragraph);
                        self.environment(env, &text[s.at..end], &text[i..after]);
                    }
                    i = after;
                }
                "end" => {
                    let _ = s.group();
                    i = s.at;
                }
                "bibliography" | "addbibresource" => {
                    if let Some(names) = s.group() {
                        self.bib_files.extend(names.split(',').map(|n| n.trim().to_string()));
                    }
                    i = s.at;
                }
                "bibliographystyle" => {
                    self.bib_style = s.group().unwrap_or("").trim().to_string();
                    i = s.at;
                }
                "tableofcontents" | "listoffigures" | "listoftables" => {
                    self.flush(&mut paragraph);
                    let kind = match name {
                        "tableofcontents" => Contents::Sections,
                        "listoffigures" => Contents::Figures,
                        _ => Contents::Tables,
                    };
                    let language = self.paper.meta.language.clone();
                    self.paper.push(kind.block(None, &language));
                    i += len;
                }
                "printindex" => {
                    self.flush(&mut paragraph);
                    self.paper.push(BlockKind::Raw {
                        typst: deck_core::paper::INDEX_TYPST.to_string(),
                        latex: deck_core::paper::INDEX_LATEX.to_string(),
                    });
                    i += len;
                }
                "makeindex" => i += len,
                // The endnotes package's notes, printed here: the layout's.
                "theendnotes" => {
                    self.paper.layout.endnotes = true;
                    i += len;
                }
                "newpage" | "clearpage" | "cleardoublepage" => {
                    self.flush(&mut paragraph);
                    let last = self.paper.blocks.last();
                    let twice = last.is_some_and(
                        |b| matches!(&b.kind, BlockKind::Raw { typst, .. } if deck_core::paper::is_page_break(typst)),
                    );
                    if !twice {
                        self.paper.push(deck_core::paper::page_break());
                    }
                    i += len;
                }
                "appendix" | "appendices" => {
                    self.flush(&mut paragraph);
                    self.appendix = true;
                    i += len;
                }
                "includegraphics" => {
                    s.at += usize::from(star);
                    let options = s.optional().unwrap_or("");
                    let Some(file) = s.group() else {
                        i += len;
                        continue;
                    };
                    self.flush(&mut paragraph);
                    let (src, width, alt) = (self.picture(file), self.width(options), self.alt(options));
                    self.paper.push(BlockKind::Figure {
                        src,
                        caption: vec![],
                        label: String::new(),
                        width,
                        panels: vec![],
                        alt,
                        landscape: false,
                        wide: false,
                        crop: crop(options),
                    });
                    i = s.at;
                }
                "acknowledgments" | "acknowledgements" | "acknowledgment" | "acknowledgement" => {
                    self.flush(&mut paragraph);
                    self.acknowledgements();
                    i += len;
                }
                "abstract" if text[s.at..].trim_start().starts_with('{') => {
                    if let Some(content) = s.group() {
                        self.abstract_text = content.to_string();
                    }
                    i = s.at;
                }
                "input" | "include" | "subfile" => {
                    if let Some(file) = s.group() {
                        self.warn(format!("{}: the file is not found: its text is missing", file.trim()));
                    }
                    i = s.at;
                }
                _ => {
                    paragraph.push_str(&rest[..len]);
                    i += len;
                }
            }
        }
        self.flush(&mut paragraph);
    }

    fn acknowledgements(&mut self) {
        let runs = vec![Run::plain("Acknowledgements")];
        self.paper.push(BlockKind::Heading { level: 1, runs, numbered: false, label: String::new(), appendix: false });
    }

    /// An environment: `content` is what it holds, `whole` the
    /// environment with its `\begin` and `\end`.
    fn environment(&mut self, env: &str, content: &str, whole: &str) {
        let base = env.trim_end_matches('*');
        let star = env.ends_with('*');
        if EQUATIONS.contains(&base) {
            let content = if base == "alignat" { text::after_groups(content, 1) } else { content };
            return self.equation(content, !star && base != "displaymath");
        }
        // The appendix package: what it holds is the appendix.
        if base == "appendices" || base == "subappendices" {
            self.appendix = true;
            return self.blocks(content);
        }
        if let Some((_, arguments)) = TRANSPARENT.iter().find(|(name, _)| *name == base) {
            let mut s = Scanner { text: content, at: 0 };
            if *arguments > 0 {
                while s.optional().is_some() {}
            }
            return self.blocks(text::after_groups(&content[s.at..], *arguments));
        }
        if LISTS.contains(&base) {
            return self.list(content, base);
        }
        if TABULARS.contains(&env) {
            return self.table(whole, whole);
        }
        match base {
            "document" => self.blocks(content),
            "abstract" => self.abstract_text = content.to_string(),
            "keywords" | "keyword" | "IEEEkeywords" => self.keywords(content),
            "comment" => {}
            // The paragraphs of a quotation become quotations.
            "quote" | "quotation" | "displayquote" => {
                let first = self.paper.blocks.len();
                self.blocks(content);
                for block in &mut self.paper.blocks[first..] {
                    if let BlockKind::Paragraph(p) = &mut block.kind {
                        block.kind = BlockKind::Quote { runs: std::mem::take(&mut p.runs) };
                    }
                }
            }
            "figure" | "wrapfigure" | "SCfigure" | "table" => {
                let first = self.paper.blocks.len();
                if base == "table" {
                    self.table(content, whole);
                } else {
                    self.figure(content, whole);
                }
                // `figure*`, `table*`: across the columns.
                if star {
                    for block in &mut self.paper.blocks[first..] {
                        if let BlockKind::Figure { wide, .. } | BlockKind::Table { wide, .. } = &mut block.kind {
                            *wide = true;
                        }
                    }
                }
            }
            // Pages turned sideways (pdflscape's, rotating's floats): their
            // figures and tables are on landscape pages.
            "landscape" | "sidewaystable" | "sidewaysfigure" => {
                let first = self.paper.blocks.len();
                match base {
                    "sidewaystable" => self.table(content, whole),
                    "sidewaysfigure" => self.figure(content, whole),
                    _ => self.blocks(content),
                }
                for block in &mut self.paper.blocks[first..] {
                    if let BlockKind::Figure { landscape, .. } | BlockKind::Table { landscape, .. } = &mut block.kind {
                        *landscape = true;
                    }
                }
            }
            "thebibliography" => self.bibliography_items(content),
            "acknowledgments" | "acknowledgements" | "acknowledgment" | "acknowledgement" | "acks" => {
                self.acknowledgements();
                self.blocks(content);
            }
            "verbatim" | "Verbatim" | "lstlisting" | "minted" => self.listing(base, content, None),
            // minted's float: its code, a caption and a label.
            "listing" => {
                let inner = ["minted", "lstlisting", "Verbatim", "verbatim"].iter().find_map(|name| {
                    let open = format!("\\begin{{{name}}}");
                    let close = format!("\\end{{{name}}}");
                    let start = content.find(&open)? + open.len();
                    let end = start + content[start..].find(&close)?;
                    Some((
                        *name,
                        &content[start..end],
                        content[..start - open.len()].to_string() + &content[end + close.len()..],
                    ))
                });
                match inner {
                    Some((name, code, rest)) => self.listing(name, code, Some(&rest)),
                    None => self.raw(whole, env),
                }
            }
            _ => match self.theorem_names.get(base).cloned() {
                Some(word) => {
                    let mut s = Scanner { text: content, at: 0 };
                    let name = s.optional().map(|n| self.plain(n));
                    let proof = base == "proof";
                    // One paragraph: a theorem-like block, its kind by its word.
                    let (body, labels) = text::take_labels(&content[s.at..]);
                    let one = !body.trim().is_empty()
                        && !body.contains("\\begin{")
                        && !body.contains("\\par")
                        && !body.trim().contains("\n\n")
                        && !body.trim().lines().any(|l| l.trim().is_empty());
                    if one {
                        let lower = word.to_lowercase();
                        let kind = if proof {
                            "proof".to_string()
                        } else {
                            deck_core::paper::THEOREMS
                                .iter()
                                .find(|(k, w)| lower == *k || lower == w.to_lowercase())
                                .map(|(k, _)| k.to_string())
                                .unwrap_or_else(|| lower.chars().filter(|c| c.is_alphanumeric() || *c == '-').collect())
                        };
                        let runs = text::tidy(self.inline(body.trim()));
                        let label = if proof { String::new() } else { labels.into_iter().next().unwrap_or_default() };
                        let name = name.unwrap_or_default();
                        self.paper.push(BlockKind::Theorem { kind, name, runs, label });
                        return;
                    }
                    let title = match name {
                        Some(name) if proof => format!("{name}."),
                        Some(name) => format!("{word} ({name})."),
                        None => format!("{word}."),
                    };
                    self.lead = vec![Run { text: title, bold: !proof, italic: proof, ..Default::default() }];
                    if !proof {
                        self.warn(
                            "theorems are paragraphs that start with their name: their numbers are not kept".into(),
                        );
                    }
                    self.blocks(&content[s.at..]);
                }
                // An environment of the document's own: its paragraphs
                // are in the paragraph style of that name.
                None if self.styles.iter().any(|s| s == env) => {
                    let first = self.paper.blocks.len();
                    self.blocks(content);
                    for block in &mut self.paper.blocks[first..] {
                        if let BlockKind::Paragraph(p) = &mut block.kind {
                            block.kind =
                                BlockKind::Styled { style: env.to_string(), runs: std::mem::take(&mut p.runs) };
                        }
                    }
                }
                None => {
                    self.warn(format!("environment {env}: kept as LaTeX for the export, with a note on the page"));
                    self.raw(whole, env);
                }
            },
        }
    }

    /// LaTeX the document does not describe: kept for the export, with a
    /// note on the page.
    fn raw(&mut self, latex: &str, what: &str) {
        let typst = format!(
            "#block(width: 100%, inset: 8pt, radius: 2pt, stroke: 0.5pt + gray)[#text(fill: gray)[LaTeX: {} (kept for the LaTeX export)]]",
            what.replace(['[', ']', '#', '*', '_', '$', '\\', '@', '<', '`'], " ")
        );
        self.paper.push(BlockKind::Raw { typst, latex: latex.trim().to_string() });
    }

    /// A display formula.
    fn equation(&mut self, content: &str, numbered: bool) {
        let (latex, labels) = text::take_labels(content);
        if latex.trim().is_empty() {
            return;
        }
        let source = self.math(&latex);
        let mut labels = labels.into_iter();
        let label = labels.next().unwrap_or_default();
        self.aliases.extend(labels.map(|other| (other, label.clone())));
        self.paper.push(BlockKind::Equation { source, numbered, label });
    }

    /// The items of a list.
    fn list(&mut self, content: &str, env: &str) {
        let level = self.item.map_or(0, |(level, _, _)| level + 1);
        let ordered = matches!(env, "enumerate" | "compactenum" | "inparaenum");
        let outer = self.item;
        // The items of this list: not those of the lists inside.
        let mut starts: Vec<usize> = vec![];
        let mut depth = 0usize;
        let mut i = 0;
        while let Some(found) = content[i..].find('\\') {
            let at = i + found;
            let (name, len) = text::command(&content[at..]);
            match name {
                "begin" | "end" => {
                    let mut s = Scanner { text: content, at: at + len };
                    if s.group().is_some_and(|e| LISTS.contains(&e.trim())) {
                        depth = if name == "begin" { depth + 1 } else { depth.saturating_sub(1) };
                    }
                }
                "item" if depth == 0 => starts.push(at),
                _ => {}
            }
            i = at + len;
        }
        // The number of the next item: enumitem's `start=4`, or the
        // counter set before it (`\setcounter{enumi}{3}`).
        let mut number = None;
        if ordered {
            let before = &content[..starts.first().copied().unwrap_or(content.len())];
            if before.trim_start().starts_with('[') {
                let mut s = Scanner { text: before.trim_start(), at: 0 };
                let options = s.optional().unwrap_or("");
                number = crate::latex_notations::key_values(options)
                    .into_iter()
                    .find(|(k, _)| k.trim() == "start")
                    .and_then(|(_, v)| v.trim().parse().ok());
            }
            number = counter_set(before).1.or(number);
        }
        for (k, start) in starts.iter().enumerate() {
            let end = starts.get(k + 1).copied().unwrap_or(content.len());
            let mut s = Scanner { text: content, at: start + "\\item".len() };
            let term = s.optional();
            self.item = Some((level, ordered, true));
            self.item_number = number.take();
            // A counter set in this item numbers the next one.
            let (body, next) = if ordered {
                counter_set(&content[s.at.min(end)..end])
            } else {
                (content[s.at.min(end)..end].to_string(), None)
            };
            number = next;
            if let Some(term) = term.filter(|t| !t.trim().is_empty()) {
                let mut runs = vec![];
                self.inline_into(term, true, false, &mut runs);
                self.lead = text::tidy(runs);
            }
            self.blocks(&body);
            self.item_number = None;
        }
        self.item = outer;
    }

    /// A figure environment: one figure per picture.
    /// A listing: the code of a `verbatim`, `lstlisting` or `minted`
    /// environment, its language, caption and label from its options or
    /// from the float around it (`around`).
    fn listing(&mut self, env: &str, content: &str, around: Option<&str>) {
        let mut s = Scanner { text: content, at: 0 };
        let options = if content.starts_with('[') { s.optional().unwrap_or("") } else { "" };
        let mut language = String::new();
        if env == "minted" {
            language = s.group().unwrap_or("").trim().to_string();
        }
        let (mut caption, mut label) = (String::new(), String::new());
        for (key, value) in crate::latex_notations::key_values(options) {
            match key.as_str() {
                "language" => language = value,
                "caption" => caption = value,
                "label" => label = text::label(&value),
                _ => {}
            }
        }
        if let Some(around) = around {
            let mut s = Scanner { text: around, at: 0 };
            if let Some(at) = text::occurrences(around, "caption").next() {
                s.at = at;
                let _ = s.optional();
                caption = s.group().unwrap_or("").to_string();
            }
            if let Some(at) = text::occurrences(around, "label").next() {
                s.at = at;
                label = s.group().map(text::label).unwrap_or_default();
            }
        }
        // `[Sharp]C` is C.
        let language = language.rsplit(']').next().unwrap_or("").trim().to_lowercase();
        let code = content[s.at..].trim_start_matches([' ', '\t']).trim_start_matches(['\r', '\n']);
        let code = code.trim_end_matches(['\n', '\r', ' ', '\t']).to_string();
        let caption = text::take_labels(&caption);
        if label.is_empty() {
            label = caption.1.into_iter().next().unwrap_or_default();
        }
        let caption = text::tidy(self.inline(&caption.0));
        self.paper.push(BlockKind::Code { source: code, language, caption, label });
    }

    fn figure(&mut self, content: &str, whole: &str) {
        let mut pictures: Vec<(usize, &str, &str)> = vec![];
        for at in text::occurrences(content, "includegraphics") {
            let mut s = Scanner { text: content, at };
            if content[s.at..].starts_with('*') {
                s.at += 1;
            }
            let options = s.optional().unwrap_or("");
            if let Some(file) = s.group() {
                pictures.push((at, options, file));
            }
        }
        // A picture measured, then drawn: once.
        let mut seen: Vec<&str> = vec![];
        pictures.retain(|(_, _, file)| {
            let new = !seen.contains(&file.trim());
            seen.push(file.trim());
            new
        });
        if pictures.is_empty() {
            if TABULARS.iter().any(|t| content.contains(&format!("\\begin{{{t}}}"))) {
                return self.table(content, whole);
            }
            self.warn("a figure without a picture file (drawn with LaTeX): kept as LaTeX for the export, with a note on the page".into());
            return self.raw(whole, "figure");
        }
        let mut captions: Vec<(usize, &str)> = vec![];
        for at in text::occurrences(content, "caption") {
            let mut s = Scanner { text: content, at };
            if content[s.at..].starts_with('*') {
                s.at += 1;
            }
            let _ = s.optional();
            if let Some(caption) = s.group() {
                captions.push((at, caption));
            }
        }
        let mut labels: Vec<(usize, String)> = vec![];
        for at in text::occurrences(content, "label") {
            let mut s = Scanner { text: content, at };
            if let Some(label) = s.group() {
                labels.push((at, text::label(label)));
            }
        }
        // Subfigures (subcaption's `subfigure`, `\subfloat`,
        // `\subcaptionbox`, or pictures with captions of their own): a
        // figure of panels.
        let mut before: Vec<(usize, &str)> = vec![];
        for command in ["subfloat", "subcaptionbox"] {
            for at in text::occurrences(content, command) {
                let mut s = Scanner { text: content, at };
                let caption = if command == "subfloat" { s.optional() } else { s.group() };
                before.push((at, caption.unwrap_or("")));
            }
        }
        before.sort_by_key(|b| b.0);
        let subfigures = content.contains("\\begin{subfigure}") || !before.is_empty() || captions.len() > 1;
        if pictures.len() > 1 && subfigures {
            let main_caption = captions.len().checked_sub(1);
            let main_label = labels.len().checked_sub(1).filter(|m| labels[*m].0 > pictures.last().map_or(0, |p| p.0));
            let mut panels = vec![];
            for (k, (at, _, file)) in pictures.iter().enumerate() {
                // Its region: from the picture before it to it when what
                // captions it comes first (`\subfloat[…]{…}`), else from it
                // to the next.
                let (from, to) = if before.is_empty() {
                    (*at, pictures.get(k + 1).map_or(content.len(), |p| p.0))
                } else {
                    (if k == 0 { 0 } else { pictures[k - 1].0 }, *at)
                };
                let inside = |position: usize| position > from && position < to;
                let caption = if before.is_empty() {
                    captions.iter().enumerate().find(|(n, c)| Some(*n) != main_caption && inside(c.0)).map(|(_, c)| c.1)
                } else {
                    before.iter().rev().find(|b| inside(b.0)).map(|b| b.1)
                };
                let label = labels
                    .iter()
                    .enumerate()
                    .find(|(n, l)| Some(*n) != main_label && inside(l.0))
                    .map(|(_, l)| l.1.clone());
                let caption = caption.map(|c| text::take_labels(c).0).unwrap_or_default();
                panels.push(Panel {
                    src: self.picture(file),
                    caption: text::tidy(self.inline(&caption)),
                    label: label.unwrap_or_default(),
                });
            }
            let caption = main_caption
                .filter(|m| captions[*m].0 > pictures.last().map_or(0, |p| p.0))
                .map(|m| text::take_labels(captions[m].1).0)
                .unwrap_or_default();
            let caption = text::tidy(self.inline(&caption));
            let label = main_label.map(|m| labels[m].1.clone()).unwrap_or_default();
            self.paper.push(BlockKind::Figure {
                src: String::new(),
                caption,
                label,
                width: None,
                panels,
                alt: String::new(),
                landscape: false,
                wide: false,
                crop: None,
            });
            return;
        }
        if pictures.len() > 1 {
            self.warn(format!(
                "a figure of {} pictures is now {} figures, the caption under the last one",
                pictures.len(),
                pictures.len()
            ));
        }
        let main_caption = captions.len().checked_sub(1);
        let main_label = labels.len().checked_sub(1);
        for (k, (at, options, file)) in pictures.iter().enumerate() {
            let last = k + 1 == pictures.len();
            let next = pictures.get(k + 1).map_or(content.len(), |p| p.0);
            let own = |position: usize, index: usize, main: Option<usize>| {
                if last {
                    Some(index) == main
                } else {
                    Some(index) != main && position > *at && position < next
                }
            };
            let caption = captions.iter().enumerate().find(|(n, c)| own(c.0, *n, main_caption)).map(|(_, c)| c.1);
            let label = labels.iter().enumerate().find(|(n, l)| own(l.0, *n, main_label)).map(|(_, l)| l.1.clone());
            let caption = caption.map(|c| text::take_labels(c).0).unwrap_or_default();
            let caption = text::tidy(self.inline(&caption));
            let (src, alt) = (self.picture(file), self.alt(options));
            // `\columnwidth` across the columns (`figure*`) is one of them.
            let wide = whole.trim_start().starts_with("\\begin{figure*}");
            let column = self.paper.layout.columns == 2 && wide && options.contains("\\columnwidth");
            let width = self.width(options).map(|w| if column { w * self.column_share() } else { w });
            self.paper.push(BlockKind::Figure {
                src,
                caption,
                label: label.unwrap_or_default(),
                width,
                panels: vec![],
                alt,
                landscape: false,
                wide: false,
                crop: crop(options),
            });
        }
        // Labels of the parts that are not kept stand for the figure.
        if let Some(main) = main_label {
            let kept: Vec<&str> = self
                .paper
                .blocks
                .iter()
                .rev()
                .take(pictures.len())
                .map(|b| b.label())
                .filter(|l| !l.is_empty())
                .collect();
            let main = labels[main].1.clone();
            let lost: Vec<String> =
                labels.iter().map(|l| l.1.clone()).filter(|l| !kept.contains(&l.as_str())).collect();
            self.aliases.extend(lost.into_iter().map(|l| (l, main.clone())));
        }
    }

    /// The width of a column of two, as a share of the text's.
    fn column_share(&self) -> f64 {
        let layout = &self.paper.layout;
        let text = layout.text_width();
        if text <= 0.0 {
            return 0.5;
        }
        ((text - layout.gutter) / 2.0 / text).clamp(0.05, 1.0)
    }

    /// The width `\includegraphics` is given, as a share of the text's.
    /// The alternative text of a picture: `alt={…}` (LaTeX 2023 and later).
    fn alt(&mut self, options: &str) -> String {
        let pairs = key_values(options);
        let Some(alt) = value(&pairs, "alt") else { return String::new() };
        let alt = alt.trim().trim_start_matches('{').trim_end_matches('}').to_string();
        let runs = self.inline(&alt);
        runs.iter().map(|r| r.text.as_str()).collect::<String>().trim().to_string()
    }

    fn width(&self, options: &str) -> Option<f64> {
        let pairs = key_values(options);
        let width = value(&pairs, "width")?.trim();
        for unit in ["\\textwidth", "\\linewidth", "\\columnwidth", "\\hsize"] {
            if let Some(share) = width.strip_suffix(unit) {
                let share = if share.trim().is_empty() { 1.0 } else { share.trim().parse::<f64>().ok()? };
                return Some(share.clamp(0.05, 1.0));
            }
        }
        let points = [("cm", 28.3465), ("mm", 2.83465), ("in", 72.0), ("pt", 1.0)].iter().find_map(|(unit, pt)| {
            width.strip_suffix(unit).and_then(|n| n.trim().parse::<f64>().ok()).map(|n| n * pt)
        })?;
        let text = self.paper.layout.text_width();
        (text > 0.0).then(|| (points / text).clamp(0.05, 1.0))
    }

    /// The picture `\includegraphics` names, copied to the document's
    /// `assets/`: its path in the document's folder.
    fn picture(&mut self, name: &str) -> String {
        let name = name.trim().trim_matches('"');
        let mut found = None;
        let dirs: Vec<String> = [String::new()].into_iter().chain(self.picture_dirs.iter().cloned()).collect();
        'search: for dir in &dirs {
            let base = self.dir.join(dir).join(name);
            if base.is_file() {
                found = Some(base);
                break;
            }
            for extension in ["pdf", "png", "jpg", "jpeg", "svg", "eps", "PDF", "PNG", "JPG"] {
                let path = PathBuf::from(format!("{}.{extension}", base.display()));
                if path.is_file() {
                    found = Some(path);
                    break 'search;
                }
            }
        }
        let Some(path) = found else {
            self.warn(format!("picture {name}: the file is not found: its figure is empty"));
            let file = Path::new(name).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            return format!("assets/{file}");
        };
        if let Some((kept, _)) = self.files.iter().find(|(_, from)| *from == path) {
            return kept.clone();
        }
        let file = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("eps") || x.eq_ignore_ascii_case("ps")) {
            self.warn(format!("picture {file}: an EPS picture is not shown on the page: convert it to PDF"));
        }
        let (stem, extension) = file.rsplit_once('.').unwrap_or((&file, ""));
        let mut kept = format!("assets/{file}");
        let mut n = 2;
        while self.files.iter().any(|(name, _)| *name == kept) {
            kept = format!("assets/{stem}-{n}.{extension}");
            n += 1;
        }
        self.files.push((kept.clone(), path));
        kept
    }

    /// A table: `content` holds its cells' environment, its caption and
    /// its label.
    fn table(&mut self, content: &str, whole: &str) {
        let Some((env, start)) = TABULARS
            .iter()
            .filter_map(|t| content.find(&format!("\\begin{{{t}}}")).map(|at| (*t, at)))
            .min_by_key(|(_, at)| *at)
        else {
            if text::occurrences(content, "includegraphics").next().is_some() {
                return self.figure(content, whole);
            }
            self.warn("a table without cells (tabular): kept as LaTeX for the export, with a note on the page".into());
            return self.raw(whole, "table");
        };
        let open = start + format!("\\begin{{{env}}}").len();
        let Some((end, _)) = text::env_end(content, open, env) else { return self.raw(whole, "table") };
        // The caption and the label are around the cells, or among them (longtable).
        let (mut caption, mut label) = (String::new(), String::new());
        let mut cells = content[open..end].to_string();
        for part in [&content[..start], &content[end..], &content[open..end]] {
            for at in text::occurrences(part, "caption") {
                let mut s = Scanner { text: part, at };
                let _ = s.optional();
                if let Some(text) = s.group() {
                    let (text, labels) = text::take_labels(text);
                    caption = text;
                    label = labels.into_iter().next().unwrap_or(label);
                }
            }
            for at in text::occurrences(part, "label") {
                let mut s = Scanner { text: part, at };
                if let (Some(name), true) = (s.group(), label.is_empty()) {
                    label = text::label(name);
                }
            }
        }
        cells = text::without(&cells, &[("caption", 1), ("label", 1)]);
        // The arguments: a width (tabularx, tabular*), a position, the columns.
        let mut s = Scanner { text: &cells, at: 0 };
        if matches!(env, "tabularx" | "tabulary" | "tabular*") {
            let _ = s.group();
        }
        let _ = s.optional();
        let spec = s.group().unwrap_or("");
        let (align, widths) = (column_alignment(spec), column_widths(spec));
        // Rules between the columns: a table ruled around its cells.
        if spec.contains('|') {
            self.paper.layout.table_grid = true;
        }
        let body = longtable_body(&cells[s.at..]);
        let cells = text::without(
            &body,
            &[
                ("hline", 0),
                ("toprule", 0),
                ("midrule", 0),
                ("bottomrule", 0),
                ("cline", 1),
                ("cmidrule", 1),
                ("addlinespace", 0),
                ("noalign", 1),
                ("endhead", 0),
                ("endfirsthead", 0),
                ("endfoot", 0),
                ("endlastfoot", 0),
                ("centering", 0),
                ("rowcolor", 1),
            ],
        );
        let mut rows: Vec<Vec<Vec<Run>>> = vec![];
        let mut spans: Vec<Span> = vec![];
        for row in text::split_rows(&cells) {
            if row.trim().is_empty() {
                continue;
            }
            let mut out: Vec<Vec<Run>> = vec![];
            for cell in text::split_top(&row, '&') {
                let cell = cell.trim();
                let mut span = 1;
                let mut inner = cell;
                if let Some(rest) = cell.strip_prefix("\\multicolumn") {
                    let mut s = Scanner { text: rest, at: 0 };
                    span = s.group().and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(1).clamp(1, 50);
                    let _ = s.group();
                    inner = s.group().unwrap_or("");
                }
                let inner = inner.trim();
                let mut tall = 1;
                let inner = match inner.strip_prefix("\\multirow") {
                    Some(rest) => {
                        let mut s = Scanner { text: rest, at: 0 };
                        tall = s.group().and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(1).clamp(1, 50);
                        let _ = (s.optional(), s.group());
                        s.group().unwrap_or("")
                    }
                    None => inner,
                };
                if span > 1 || tall > 1 {
                    spans.push(Span { row: rows.len(), column: out.len(), rows: tall, columns: span });
                }
                let runs = text::tidy(self.inline(inner));
                // An empty cell has no text at all.
                out.push(runs);
                out.extend((1..span).map(|_| vec![]));
            }
            rows.push(out);
        }
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        if columns == 0 {
            return self.raw(whole, "table");
        }
        for row in &mut rows {
            row.resize(columns, vec![]);
        }
        let caption = text::tidy(self.inline(&caption));
        let spans = tidy_spans(&spans, rows.len(), columns);
        self.paper.push(BlockKind::Table {
            rows,
            header: true,
            align,
            spans,
            widths,
            caption,
            label,
            landscape: false,
            wide: false,
        });
    }

    /// `\bibitem` entries, kept as the notes of BibTeX entries.
    fn bibliography_items(&mut self, content: &str) {
        let starts: Vec<usize> = text::occurrences(content, "bibitem").collect();
        for (k, at) in starts.iter().enumerate() {
            let end = starts.get(k + 1).map_or(content.len(), |next| next - "\\bibitem".len());
            let mut s = Scanner { text: content, at: *at };
            let _ = s.optional();
            let Some(key) = s.group() else { continue };
            let entry = self.plain(&content[s.at.min(end)..end].replace("\\newblock", " "));
            let entry: String = entry.chars().filter(|c| !matches!(c, '{' | '}' | '\\')).collect();
            self.bib_items.push_str(&format!("@misc{{{},\n  note = {{{}}},\n}}\n\n", key.trim(), entry.trim()));
        }
        if !starts.is_empty() {
            self.warn("the references written in the document (thebibliography) are kept as they are printed, in typst/references.bib: their authors, titles and years are not told apart".into());
        }
    }

    // ------------------------------------------------------------ the end

    /// The bibliography, the title block, the labels that were merged.
    fn finish(&mut self, source: &str) {
        // The bibliography may be named before the document starts.
        for name in ["bibliography", "addbibresource"] {
            for at in text::occurrences(source, name) {
                let mut s = Scanner { text: source, at };
                let _ = s.optional();
                for file in s.group().unwrap_or("").split(',') {
                    if !self.bib_files.iter().any(|f| f == file.trim()) {
                        self.bib_files.push(file.trim().to_string());
                    }
                }
            }
        }
        if self.bib_style.is_empty() {
            if let Some(at) = text::occurrences(source, "bibliographystyle").next() {
                self.bib_style = Scanner { text: source, at }.group().unwrap_or("").trim().to_string();
            }
        }
        let mut found: Vec<PathBuf> = vec![];
        for file in std::mem::take(&mut self.bib_files) {
            if file.is_empty() {
                continue;
            }
            let path = [self.dir.join(&file), self.dir.join(format!("{file}.bib"))].into_iter().find(|p| p.is_file());
            match path {
                Some(path) => found.push(path),
                None => self.warn(format!("bibliography {file}: the file is not found: its citations stay as text")),
            }
        }
        let style = self.style();
        let file = match (found.as_slice(), self.bib_items.is_empty()) {
            ([], true) => None,
            ([one], true) => {
                let name = one.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                self.files.push((format!("typst/{name}"), one.clone()));
                Some(name)
            }
            _ => {
                let mut all = String::new();
                for path in &found {
                    all.push_str(&String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()));
                    all.push_str("\n\n");
                }
                all.push_str(&self.bib_items);
                self.written.push(("typst/references.bib".into(), all));
                Some("references.bib".to_string())
            }
        };
        // What Typst cannot read of it, mended when typesetting.
        #[cfg(feature = "typst")]
        if file.is_some() {
            let text: String = found
                .iter()
                .map(|path| String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned())
                .collect::<Vec<_>>()
                .join("\n\n");
            let changes = deck_typst::readable_bib(&text).1;
            if !changes.is_empty() {
                let shown: Vec<&str> = changes.iter().take(3).map(String::as_str).collect();
                let more = if changes.len() > 3 { format!(" and {} more", changes.len() - 3) } else { String::new() };
                self.warn(format!(
                    "bibliography: {} field(s) or entries Typst cannot read are mended or left out when typesetting ({}{more}); the file is unchanged",
                    changes.len(),
                    shown.join("; ")
                ));
            }
        }
        self.paper.bibliography = file.map(|file| Bibliography { file, style });

        // The class's files, for the export to find them.
        if let Ok(entries) = std::fs::read_dir(self.dir) {
            let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            entries.sort();
            for path in entries {
                let extension = path.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
                if path.is_file() && ["cls", "bst", "clo", "sty", "bbx", "cbx"].contains(&extension.as_str()) {
                    let name = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                    self.files.push((format!("{}/{name}", crate::paper_latex::LATEX_DIR), path));
                }
            }
        }

        self.kept_packages(source);

        self.paper.meta.abstract_text = {
            let source = std::mem::take(&mut self.abstract_text);
            let source = text::take_labels(&source).0;
            self.plain(&source)
        };

        // A label that was not kept is the one that stands for it.
        let aliases = std::mem::take(&mut self.aliases);
        if !aliases.is_empty() {
            let rename = |runs: &mut Vec<Run>| {
                for run in runs {
                    for (from, to) in &aliases {
                        run.text = text::rename_reference(&run.text, from, to);
                    }
                }
            };
            for block in &mut self.paper.blocks {
                match &mut block.kind {
                    BlockKind::Heading { runs, .. }
                    | BlockKind::ListItem { runs, .. }
                    | BlockKind::Theorem { runs, .. }
                    | BlockKind::Quote { runs }
                    | BlockKind::Styled { runs, .. } => rename(runs),
                    BlockKind::Paragraph(p) => rename(&mut p.runs),
                    BlockKind::Figure { caption, .. } | BlockKind::Code { caption, .. } => rename(caption),
                    BlockKind::Table { caption, rows, .. } => {
                        rename(caption);
                        rows.iter_mut().flatten().for_each(rename);
                    }
                    BlockKind::Equation { .. } | BlockKind::Raw { .. } => {}
                }
            }
        }
    }

    /// The packages of the preamble that LaTeX kept as it is may need
    /// (TikZ, listings…): they go to the layout's LaTeX preamble, which
    /// the export writes. A journal's class keeps its whole preamble
    /// already.
    fn kept_packages(&mut self, source: &str) {
        let kept =
            self.paper.blocks.iter().any(|b| matches!(&b.kind, BlockKind::Raw { latex, .. } if !latex.is_empty()));
        if !kept || self.paper.layout.latex_class.is_some() {
            return;
        }
        let preamble = &source[..source.find("\\begin{document}").unwrap_or(0)];
        let mut lines: Vec<(usize, String)> = vec![];
        for at in text::occurrences(preamble, "usepackage") {
            let mut s = Scanner { text: preamble, at };
            let options = s.optional().map(|o| format!("[{o}]")).unwrap_or_default();
            let Some(names) = s.group() else { continue };
            let names: Vec<&str> =
                names.split(',').map(str::trim).filter(|n| !n.is_empty() && !MANAGED.contains(n)).collect();
            if !names.is_empty() {
                lines.push((at, format!("\\usepackage{options}{{{}}}", names.join(","))));
            }
        }
        for name in ["usetikzlibrary", "usepgfplotslibrary", "pgfplotsset", "tikzset", "lstset", "sisetup"] {
            for at in text::occurrences(preamble, name) {
                if let Some(group) = (Scanner { text: preamble, at }).group() {
                    lines.push((at, format!("\\{name}{{{group}}}")));
                }
            }
        }
        if lines.is_empty() {
            return;
        }
        lines.sort();
        let preamble = lines.into_iter().map(|(_, line)| line).collect::<Vec<_>>().join("\n");
        self.paper.layout.latex_class =
            Some(deck_core::paper::LatexClass { name: "article".into(), options: vec![], preamble });
    }

    /// The citation style that looks like the BibTeX style.
    fn style(&self) -> String {
        let name = self.bib_style.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        if has(&["nature"]) {
            "nature"
        } else if has(&["aps", "revtex"]) {
            "american-physics-society"
        } else if has(&["chicago"]) {
            "chicago-author-date"
        } else if has(&["nat", "apa", "harv", "agsm", "jfm", "authoryear", "author-year", "alpha"]) {
            "apa"
        } else {
            "ieee"
        }
        .to_string()
    }
}

/// The alignment of the columns of a tabular's column specification
/// (`l|c|r`, `p{3cm}`, `@{}l*{2}{c}`): left where it is not centred or
/// right, none when all are left.
fn column_alignment(spec: &str) -> Vec<deck_core::model::Align> {
    let mut out: Vec<_> = spec_columns(spec).into_iter().map(|(align, _)| align).collect();
    while out.last() == Some(&deck_core::model::Align::Left) {
        out.pop();
    }
    out
}

/// The widths of the columns of a column specification, as fractions of
/// the text's width: `p{0.3\linewidth}`; 0 for the others.
fn column_widths(spec: &str) -> Vec<f32> {
    let widths: Vec<f32> = spec_columns(spec).into_iter().map(|(_, width)| width).collect();
    deck_core::paper::tidy_widths(&widths, widths.len())
}

/// What `\includegraphics` cuts off its picture: `trim=1cm 2cm 1cm 0cm`
/// (left, bottom, right, top; big points when no unit is given), in
/// points.
fn crop(options: &str) -> Option<[f64; 4]> {
    let pairs = key_values(options);
    let trim = value(&pairs, "trim")?.trim().trim_start_matches('{').trim_end_matches('}');
    let points: Vec<f64> = trim
        .split_whitespace()
        .map(|v| {
            let unit_at = v.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(v.len());
            let number = v[..unit_at].parse::<f64>().ok()?;
            let per = match &v[unit_at..] {
                "" | "bp" => 1.0,
                "pt" => 72.0 / 72.27,
                "mm" => 72.0 / 25.4,
                "cm" => 72.0 / 2.54,
                "in" => 72.0,
                _ => return None,
            };
            Some((number * per * 100.0).round() / 100.0)
        })
        .collect::<Option<_>>()?;
    let crop = <[f64; 4]>::try_from(points).ok()?;
    crop.iter().any(|v| *v != 0.0).then_some(crop)
}

/// A width as a fraction of the text's: `0.3\linewidth`, `\textwidth`.
fn width_fraction(width: &str) -> f32 {
    let width = width.trim();
    for unit in ["\\linewidth", "\\textwidth", "\\columnwidth", "\\hsize"] {
        if let Some(number) = width.strip_suffix(unit) {
            let number = number.trim();
            return if number.is_empty() { 1.0 } else { number.parse().unwrap_or(0.0) };
        }
    }
    0.0
}

/// Each column of a column specification: its alignment and its width.
fn spec_columns(spec: &str) -> Vec<(deck_core::model::Align, f32)> {
    use deck_core::model::Align;
    let mut out = vec![];
    let mut s = Scanner { text: spec, at: 0 };
    // What `>{…}` sets for the next column.
    let mut before: Option<Align> = None;
    while s.at < spec.len() {
        let c = spec[s.at..].chars().next().unwrap_or(' ');
        s.at += c.len_utf8();
        match c {
            'l' | 'p' | 'm' | 'b' | 'X' | 'L' => {
                let width = if matches!(c, 'p' | 'm' | 'b') { width_fraction(s.group().unwrap_or("")) } else { 0.0 };
                out.push((before.take().unwrap_or(Align::Left), width));
            }
            'c' | 'C' => out.push((Align::Center, 0.0)),
            'r' | 'R' | 'S' => out.push((Align::Right, 0.0)),
            '>' => {
                let code = s.group().unwrap_or("");
                before = if code.contains("\\centering") {
                    Some(Align::Center)
                } else if code.contains("\\raggedleft") {
                    Some(Align::Right)
                } else {
                    None
                };
            }
            // `@{…}`, `!{…}`, `<{…}`: no column.
            '@' | '!' | '<' => {
                let _ = s.group();
            }
            '*' => {
                let n = s.group().and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(1).min(50);
                let inner = spec_columns(s.group().unwrap_or(""));
                for _ in 0..n {
                    out.extend(inner.iter().copied());
                }
            }
            _ => {}
        }
    }
    out
}

/// The rows of a longtable without its repeated parts: the head written again
/// for the following pages (between `\\endfirsthead` and `\\endhead`) and the
/// feet (the rows before `\\endfoot` and `\\endlastfoot`).
fn longtable_body(cells: &str) -> String {
    let find =
        |text: &str, name: &str| text::occurrences(text, name).next().map(|after| (after - name.len() - 1, after));
    let mut out = cells.to_string();
    if let (Some((_, first)), Some((head, end))) = (find(&out, "endfirsthead"), find(&out, "endhead")) {
        if first <= head {
            out.replace_range(first..end, "");
        }
    }
    for foot in ["endfoot", "endlastfoot"] {
        if let Some((at, end)) = find(&out, foot) {
            // The foot runs from the last head marker (or the start) to its marker.
            let from = ["endhead", "endfirsthead", "endfoot", "endlastfoot"]
                .iter()
                .filter_map(|m| text::occurrences(&out[..at], m).last())
                .max()
                .unwrap_or(0);
            out.replace_range(from..end, "");
        }
    }
    out
}

/// The text without its `\\setcounter{enumi}{3}` (of any depth), and the
/// number of the next item then: the last value set, plus one.
fn counter_set(text: &str) -> (String, Option<u32>) {
    let mut cuts = vec![];
    let mut number = None;
    // Those of the lists inside are theirs: only after the last of them.
    let from = text::occurrences(text, "end").last().unwrap_or(0);
    for after in text::occurrences(text, "setcounter").filter(|a| *a > from) {
        let mut s = Scanner { text, at: after };
        let (Some(counter), Some(value)) = (s.group(), s.group()) else { continue };
        if !matches!(counter.trim(), "enumi" | "enumii" | "enumiii" | "enumiv") {
            continue;
        }
        number = value.trim().parse::<u32>().ok().map(|n| n + 1);
        cuts.push((after - "\\setcounter".len(), s.at));
    }
    let mut out = text.to_string();
    for (from, to) in cuts.into_iter().rev() {
        out.replace_range(from..to, "");
    }
    (out, number)
}
