//! A document in pandoc's Markdown (`.md`, as the export for pandoc writes
//! it, or as written by hand) read as a written document.
//!
//! The metadata (YAML between `---` lines) gives the title block; the
//! blocks and their text become LaTeX, which the LaTeX import reads: its
//! formulas, notations (`\newcommand`), figures, tables, theorems,
//! listings, citations and cross-references are those of LaTeX already.
//! Labels are pandoc-crossref's (`{#fig:tank}`, `@fig:tank`); citations
//! pandoc's (`[@key]`, `@key`).

use std::collections::HashMap;
use std::path::Path;

use deck_core::paper::{Author, BlockKind, Layout};

use crate::paper_from_latex::{read_latex, LatexImport};

/// Reads the Markdown file `md` into a new document folder `out`.
pub fn import_document(md: &Path, out: &Path) -> Result<LatexImport, String> {
    let bytes = std::fs::read(md).map_err(|e| format!("{}: {e}", md.display()))?;
    let source = String::from_utf8_lossy(&bytes);
    let dir = md.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let import = read_pandoc(&source, dir)?;
    crate::paper_from_latex::save_import(&import, out)?;
    Ok(import)
}

/// Reads pandoc Markdown whose files (pictures, bibliography) are in `dir`.
pub fn read_pandoc(source: &str, dir: &Path) -> Result<LatexImport, String> {
    let source = source.replace("\r\n", "\n").replace('\t', "    ");
    let (meta, body) = split_metadata(&source);
    let mut md = Markdown { warnings: vec![], notes: HashMap::new(), raw: vec![], preamble: String::new() };
    let lines: Vec<&str> = body.lines().collect();
    let lines = md.take_notes(&lines);
    let text = md.blocks(&lines);

    // The title, the abstract and the bibliography through LaTeX: their
    // formulas are converted as the text's are.
    let mut tex = String::from("\\documentclass{article}\n");
    tex += &md.preamble;
    if let Some(title) = meta.get("title").map(Yaml::text).filter(|t| !t.trim().is_empty()) {
        tex += &format!("\\title{{{}}}\n", inline(&md.notes, title.trim(), &mut md.warnings));
    }
    tex += "\\begin{document}\n\\maketitle\n";
    if let Some(text) = meta.get("abstract").map(Yaml::text).filter(|t| !t.trim().is_empty()) {
        let lines: Vec<&str> = text.lines().collect();
        tex += &format!("\\begin{{abstract}}\n{}\\end{{abstract}}\n", md.blocks(&lines));
    }
    tex += &text;
    let bibliography: Vec<String> = meta.get("bibliography").map(Yaml::list).unwrap_or_default();
    if !bibliography.is_empty() {
        let names: Vec<&str> = bibliography.iter().map(|b| b.trim().trim_end_matches(".bib")).collect();
        tex += &format!("\\bibliography{{{}}}\n", names.join(","));
    }
    tex += "\\end{document}\n";

    let mut import = read_latex(&tex, dir)?;
    // The layout is decker's, not that of the LaTeX the text went through.
    import.warnings.retain(|w| !w.starts_with("layout:"));
    let class = meta.get("documentclass").map(|v| v.text().trim().to_string()).unwrap_or_default();
    // The page, the size and the class's options pandoc's template takes:
    // read as the preamble it writes for them.
    let page_keys = ["papersize", "fontsize", "geometry", "classoption", "linestretch", "mainfont", "indent"];
    let mut layout = if page_keys.iter().any(|k| meta.contains_key(*k)) {
        let get = |key: &str| -> Vec<String> {
            let values = match meta.get(key) {
                None => vec![],
                Some(value @ Yaml::List(_)) => value.list(),
                Some(value) => vec![value.text().trim().to_string()],
            };
            if key != "header-includes" {
                return values;
            }
            // Raw LaTeX, in fences or not.
            values
                .iter()
                .flat_map(|v| v.lines().map(|l| l.trim().to_string()).collect::<Vec<_>>())
                .filter(|l| !l.is_empty() && !l.starts_with("```"))
                .collect()
        };
        let mut preamble = crate::latex_layout::pandoc_preamble(&class, &get);
        preamble += "\\begin{document}\n";
        match crate::latex_layout::from_latex(&preamble) {
            Ok((layout, _)) => Layout { name: Layout::default().name, heading_numbers: false, ..layout },
            Err(_) => Layout { heading_numbers: false, ..Layout::default() },
        }
    } else {
        Layout { heading_numbers: false, ..Layout::default() }
    };
    if let Some(v) = meta.get("numbersections") {
        layout.heading_numbers = v.text().trim() == "true";
    }
    if let Some(name) = meta.get("figPrefix").or_else(|| meta.get("figureTitle")) {
        layout.figure_name = first_word(&name.list());
    }
    if let Some(name) = meta.get("tblPrefix").or_else(|| meta.get("tableTitle")) {
        layout.table_name = first_word(&name.list());
    }
    layout.roman_tables = meta.get("tblLabels").is_some_and(|v| v.text().trim() == "Roman");
    if meta.get("chapters").is_some_and(|v| v.text().trim() == "true") {
        layout.equations_by_section = true;
        layout.figures_by_section = true;
    }
    if crate::latex_layout::has_chapters(&class) {
        crate::latex_layout::with_chapters(&mut layout);
    }
    import.paper.layout = layout;
    authors(&meta, &mut import.paper.meta);
    // A CSL file of one's own: the citation style.
    if let Some(csl) = meta.get("csl").map(Yaml::text).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
        let path = dir.join(&csl);
        let name = Path::new(&csl).file_name().unwrap_or_default().to_string_lossy().into_owned();
        match (path.is_file(), import.paper.bibliography.as_mut()) {
            (true, Some(bibliography)) if deck_core::cite::is_csl_file(&name) => {
                import.files.push((format!("typst/{name}"), path));
                bibliography.style = name;
            }
            (true, Some(_)) => import.warnings.push(format!("csl {csl}: not a .csl file: the style is IEEE's")),
            (false, _) => import.warnings.push(format!("csl {csl}: not found: the style is IEEE's")),
            (true, None) => {}
        }
    }
    if let Some(date) = meta.get("date") {
        import.paper.meta.date = date.text().trim().to_string();
    }
    if let Some(keywords) = meta.get("keywords") {
        import.paper.meta.keywords = keywords.list();
    }
    if let Some(lang) = meta.get("lang") {
        import.paper.meta.language = lang.text().trim().to_string();
    }
    // The raw Typst blocks, kept aside from the LaTeX.
    for block in &mut import.paper.blocks {
        let BlockKind::Paragraph(p) = &block.kind else { continue };
        let text: String = p.runs.iter().map(|r| r.text.as_str()).collect();
        let Some(k) = text.trim().strip_prefix(RAW_MARK).and_then(|k| k.parse::<usize>().ok()) else { continue };
        if let Some((typst, latex)) = md.raw.get(k) {
            block.kind = BlockKind::Raw { typst: typst.clone(), latex: latex.clone() };
        }
    }
    import.warnings.splice(0..0, md.warnings);
    Ok(import)
}

/// What stands in the LaTeX for a raw Typst block: `DECKERRAW` and its index.
const RAW_MARK: &str = "DECKERRAW";

/// The first of the names pandoc-crossref takes ("Fig." of `["Fig.", "Figs."]`).
fn first_word(names: &[String]) -> String {
    names.first().map(|n| n.trim().to_string()).unwrap_or_default()
}

/// The authors and their affiliations: `author: A. Name`, a list of names,
/// or of maps with `name`, `affiliation` (one or a list), `email`,
/// `corresponding`.
fn authors(meta: &HashMap<String, Yaml>, out: &mut deck_core::paper::Meta) {
    let Some(value) = meta.get("author").or_else(|| meta.get("authors")) else { return };
    let entries = match value {
        Yaml::List(items) => items.clone(),
        other => vec![other.clone()],
    };
    out.authors.clear();
    out.affiliations.clear();
    for entry in entries {
        let mut author = Author::default();
        match &entry {
            Yaml::Map(fields) => {
                let get = |k: &str| fields.iter().find(|(key, _)| key == k).map(|(_, v)| v);
                author.name = get("name").map(Yaml::text).unwrap_or_default().trim().to_string();
                author.email = get("email").map(Yaml::text).unwrap_or_default().trim().to_string();
                author.corresponding = get("corresponding").is_some_and(|v| v.text().trim() == "true");
                for affiliation in
                    get("affiliation").or_else(|| get("affiliations")).map(Yaml::list).unwrap_or_default()
                {
                    let index = match out.affiliations.iter().position(|a| *a == affiliation) {
                        Some(i) => i,
                        None => {
                            out.affiliations.push(affiliation);
                            out.affiliations.len() - 1
                        }
                    };
                    author.affiliations.push(index);
                }
            }
            other => author.name = other.text().trim().to_string(),
        }
        if !author.name.is_empty() {
            out.authors.push(author);
        }
    }
}

// ------------------------------------------------------------- metadata

/// A value of the metadata: the part of YAML pandoc's metadata uses.
#[derive(Debug, Clone, PartialEq)]
enum Yaml {
    Str(String),
    List(Vec<Yaml>),
    Map(Vec<(String, Yaml)>),
}

impl Yaml {
    fn text(&self) -> String {
        match self {
            Yaml::Str(s) => s.clone(),
            Yaml::List(items) => items.iter().map(Yaml::text).collect::<Vec<_>>().join(", "),
            Yaml::Map(_) => String::new(),
        }
    }

    /// One or several strings.
    fn list(&self) -> Vec<String> {
        match self {
            Yaml::List(items) => items.iter().map(Yaml::text).filter(|t| !t.trim().is_empty()).collect(),
            Yaml::Str(s) if s.trim().is_empty() => vec![],
            other => vec![other.text()],
        }
    }
}

/// The metadata block at the start (`---` … `---` or `...`), and the rest.
fn split_metadata(source: &str) -> (HashMap<String, Yaml>, String) {
    let mut lines = source.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return (HashMap::new(), source.to_string());
    }
    let mut yaml = vec![];
    let mut closed = false;
    for line in lines.by_ref() {
        if matches!(line.trim_end(), "---" | "...") {
            closed = true;
            break;
        }
        yaml.push(line);
    }
    if !closed {
        return (HashMap::new(), source.to_string());
    }
    let rest: Vec<&str> = lines.collect();
    let mut at = 0;
    let map = match yaml_map(&yaml, &mut at, 0) {
        Yaml::Map(fields) => fields.into_iter().collect(),
        _ => HashMap::new(),
    };
    (map, rest.join("\n"))
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The mapping whose keys are at `indent`, from line `at`.
fn yaml_map(lines: &[&str], at: &mut usize, indent: usize) -> Yaml {
    let mut fields = vec![];
    while *at < lines.len() {
        let line = lines[*at];
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            *at += 1;
            continue;
        }
        if indent_of(line) < indent {
            break;
        }
        let Some((key, value)) = line.trim().split_once(':') else {
            *at += 1;
            continue;
        };
        *at += 1;
        let key = key.trim().trim_matches(['"', '\'']).to_string();
        fields.push((key, yaml_value(value.trim(), lines, at, indent)));
    }
    Yaml::Map(fields)
}

/// The value after `key:` (`rest`), or on the lines after it.
fn yaml_value(rest: &str, lines: &[&str], at: &mut usize, indent: usize) -> Yaml {
    if rest.starts_with('|') || rest.starts_with('>') {
        let fold = rest.starts_with('>');
        let mut text: Vec<&str> = vec![];
        let mut inner = None;
        while *at < lines.len() {
            let line = lines[*at];
            if !line.trim().is_empty() {
                let i = indent_of(line);
                if i <= indent {
                    break;
                }
                inner.get_or_insert(i);
            }
            text.push(line.get(inner.unwrap_or(0).min(indent_of(line))..).unwrap_or(""));
            *at += 1;
        }
        while text.last().is_some_and(|l| l.trim().is_empty()) {
            text.pop();
        }
        let joined = if fold { text.join(" ") } else { text.join("\n") };
        return Yaml::Str(joined);
    }
    if !rest.is_empty() {
        return scalar_or_flow(rest);
    }
    // A nested list or mapping, more indented (a list may stand at the key's indent).
    let next = lines[*at..].iter().find(|l| !l.trim().is_empty());
    match next {
        Some(l) if l.trim_start().starts_with("- ") || l.trim() == "-" => {
            if indent_of(l) >= indent {
                yaml_list(lines, at, indent_of(l))
            } else {
                Yaml::Str(String::new())
            }
        }
        Some(l) if indent_of(l) > indent => yaml_map(lines, at, indent_of(l)),
        _ => Yaml::Str(String::new()),
    }
}

/// The items `- …` at `indent`.
fn yaml_list(lines: &[&str], at: &mut usize, indent: usize) -> Yaml {
    let mut items = vec![];
    while *at < lines.len() {
        let line = lines[*at];
        if line.trim().is_empty() {
            *at += 1;
            continue;
        }
        if indent_of(line) != indent || !(line.trim_start().starts_with("- ") || line.trim() == "-") {
            break;
        }
        let item = line.trim_start()[1..].trim_start();
        *at += 1;
        let inner = indent + 2;
        if item.starts_with('|') || item.starts_with('>') {
            // A block of text: `- |` and the lines under it.
            items.push(yaml_value(item, lines, at, indent));
        } else if let Some((key, value)) = item.split_once(':').filter(|(k, _)| !k.contains(['"', '\'', '[', '{'])) {
            // A mapping, its first key on the dash's line.
            let mut fields = vec![(key.trim().to_string(), yaml_value(value.trim(), lines, at, inner))];
            if let Yaml::Map(more) = yaml_map(lines, at, inner) {
                fields.extend(more);
            }
            items.push(Yaml::Map(fields));
        } else {
            items.push(scalar_or_flow(item));
        }
    }
    Yaml::List(items)
}

/// `"text"`, `'text'`, `text` or `[a, "b"]`.
fn scalar_or_flow(text: &str) -> Yaml {
    let text = text.trim();
    if let Some(inner) = text.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
        let mut items = vec![];
        let mut current = String::new();
        let mut quote: Option<char> = None;
        for c in inner.chars() {
            match (quote, c) {
                (None, '"' | '\'') => {
                    quote = Some(c);
                    current.push(c);
                }
                (Some(q), _) if c == q => {
                    quote = None;
                    current.push(c);
                }
                (None, ',') => items.push(Yaml::Str(unquote(std::mem::take(&mut current).trim()))),
                _ => current.push(c),
            }
        }
        if !current.trim().is_empty() {
            items.push(Yaml::Str(unquote(current.trim())));
        }
        return Yaml::List(items);
    }
    Yaml::Str(unquote(text))
}

fn unquote(text: &str) -> String {
    if let Some(inner) = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                // YAML's escapes; another backslash is LaTeX's, kept (`\\alpha`).
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(c @ ('"' | '\\' | '/')) => out.push(c),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => {}
                }
            } else {
                out.push(c);
            }
        }
        out
    } else if let Some(inner) = text.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
        inner.replace("''", "'")
    } else {
        // A comment ends a plain value.
        text.split(" #").next().unwrap_or("").trim().to_string()
    }
}

// --------------------------------------------------------------- blocks

struct Markdown {
    warnings: Vec<String>,
    /// The footnotes written apart (`[^1]: …`), by name.
    notes: HashMap<String, String>,
    /// The raw blocks of Typst, with the LaTeX written before them.
    raw: Vec<(String, String)>,
    /// The definitions of commands (`\newcommand`) found in the text.
    preamble: String,
}

/// The attributes `{#id .class key=value -}`.
#[derive(Default, Debug)]
struct Attrs {
    id: String,
    classes: Vec<String>,
    pairs: Vec<(String, String)>,
}

impl Attrs {
    fn parse(text: &str) -> Attrs {
        let mut attrs = Attrs::default();
        let mut tokens = vec![];
        let mut current = String::new();
        let mut quoted = false;
        for c in text.chars() {
            match c {
                '"' => quoted = !quoted,
                ' ' if !quoted => tokens.push(std::mem::take(&mut current)),
                _ => current.push(c),
            }
        }
        tokens.push(current);
        for token in tokens.into_iter().filter(|t| !t.is_empty()) {
            if let Some(id) = token.strip_prefix('#') {
                attrs.id = id.to_string();
            } else if let Some(class) = token.strip_prefix('.') {
                attrs.classes.push(class.to_string());
            } else if token == "-" {
                attrs.classes.push("unnumbered".into());
            } else if token.starts_with('=') {
                // A raw block's format: `=latex`.
                attrs.classes.push(token);
            } else if let Some((k, v)) = token.split_once('=') {
                attrs.pairs.push((k.to_string(), v.to_string()));
            } else {
                attrs.classes.push(token);
            }
        }
        attrs
    }

    fn has(&self, class: &str) -> bool {
        self.classes.iter().any(|c| c == class)
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// A line's text and its trailing `{…}` attributes.
fn trailing_attrs(line: &str) -> (&str, Option<Attrs>) {
    let trimmed = line.trim_end();
    if trimmed.ends_with('}') {
        if let Some(open) = trimmed.rfind('{') {
            let inner = &trimmed[open + 1..trimmed.len() - 1];
            let looks = inner.trim_start().starts_with(['#', '.', '-']) || inner.contains('=');
            if looks && !trimmed[..open].ends_with(']') {
                return (trimmed[..open].trim_end(), Some(Attrs::parse(inner)));
            }
        }
    }
    (trimmed, None)
}

/// The kinds of theorem-like blocks decker knows.
const THEOREMS: [&str; 9] =
    ["theorem", "lemma", "proposition", "corollary", "definition", "remark", "example", "conjecture", "proof"];

fn is_fence(line: &str) -> Option<(char, usize)> {
    let t = line.trim_start();
    let c = t.chars().next()?;
    if c != '`' && c != '~' {
        return None;
    }
    let n = t.chars().take_while(|x| *x == c).count();
    (n >= 3).then_some((c, n))
}

fn list_item(line: &str) -> Option<(usize, bool, &str)> {
    let indent = indent_of(line);
    let t = line.trim_start();
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = t.strip_prefix(bullet) {
            return Some((indent, false, rest));
        }
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && digits < 10 {
        let rest = &t[digits..];
        if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some((indent, true, rest));
        }
    }
    None
}

/// The number of a numbered list item's line (`4. Four`).
fn item_number(line: &str) -> Option<u32> {
    let t = line.trim_start();
    t[..t.chars().take_while(char::is_ascii_digit).count()].parse().ok()
}

fn is_table_line(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

fn is_separator(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.contains('-') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '+'))
}

fn table_caption(line: &str) -> Option<&str> {
    let t = line.trim_start();
    t.strip_prefix("Table:").or_else(|| t.strip_prefix(": ")).or_else(|| (t == ":").then_some(""))
}

impl Markdown {
    /// Takes the footnotes written apart out of the lines.
    fn take_notes<'a>(&mut self, lines: &[&'a str]) -> Vec<&'a str> {
        let mut out = vec![];
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            if let Some(rest) = line.strip_prefix("[^") {
                if let Some((name, text)) = rest.split_once("]:") {
                    let mut note = text.trim().to_string();
                    i += 1;
                    while i < lines.len() && (lines[i].starts_with("    ") || lines[i].trim().is_empty()) {
                        if lines[i].trim().is_empty() && !lines.get(i + 1).is_some_and(|l| l.starts_with("    ")) {
                            break;
                        }
                        note.push(' ');
                        note.push_str(lines[i].trim());
                        i += 1;
                    }
                    self.notes.insert(name.to_string(), note.trim().to_string());
                    continue;
                }
            }
            out.push(line);
            i += 1;
        }
        out
    }

    fn inline(&mut self, text: &str) -> String {
        // The character styles of spans (`[x]{custom-style="term"}`):
        // commands of the document's own.
        for (at, _) in text.match_indices("custom-style=") {
            let value = text[at + "custom-style=".len()..].trim_start_matches('"');
            let end = value.find(['"', ' ', '}']).unwrap_or(value.len());
            let style = deck_core::paper::style_name(&value[..end]);
            if char_style(&style) {
                let definition = format!("\\providecommand{{\\{style}}}[1]{{#1}}\n");
                if !self.preamble.contains(&definition) {
                    self.preamble += &definition;
                }
            }
        }
        inline(&self.notes, text, &mut self.warnings)
    }

    /// The blocks of `lines` as LaTeX.
    fn blocks(&mut self, lines: &[&str]) -> String {
        let mut out = String::new();
        let mut i = 0;
        while i < lines.len() {
            let line = lines[i];
            let t = line.trim();
            if t.is_empty() {
                i += 1;
                continue;
            }
            // A comment.
            if t.starts_with("<!--") {
                while i < lines.len() && !lines[i].contains("-->") {
                    i += 1;
                }
                i += 1;
                continue;
            }
            // A heading.
            if t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') {
                let level = t.chars().take_while(|c| *c == '#').count();
                let text = t[level..].trim().trim_end_matches(" #").trim_end_matches('#').trim();
                out += &self.heading(level, text);
                i += 1;
                continue;
            }
            if let Some(next) = lines.get(i + 1).map(|l| l.trim()) {
                let underline = |c: char| next.len() >= 2 && next.chars().all(|x| x == c);
                if !is_table_line(line) && list_item(line).is_none() && (underline('=') || underline('-')) {
                    out += &self.heading(if underline('=') { 1 } else { 2 }, t);
                    i += 2;
                    continue;
                }
            }
            // A rule.
            if t.len() >= 3 && (t.chars().all(|c| c == '-' || c == ' ') || t.chars().all(|c| c == '*' || c == ' ')) {
                i += 1;
                continue;
            }
            // A display formula.
            if let Some(first) = t.strip_prefix("$$") {
                let mut source = String::new();
                let mut rest = first;
                let mut after = "";
                loop {
                    if let Some(end) = rest.find("$$") {
                        source += &rest[..end];
                        after = &rest[end + 2..];
                        break;
                    }
                    source += rest;
                    source.push('\n');
                    i += 1;
                    match lines.get(i) {
                        Some(l) => rest = l,
                        None => break,
                    }
                }
                i += 1;
                let attrs = trailing_attrs(after).1.unwrap_or_default();
                let source = source.trim();
                if attrs.id.is_empty() {
                    out += &format!("\\[\n{source}\n\\]\n\n");
                } else {
                    out += &format!("\\begin{{equation}}\n{source}\n\\label{{{}}}\n\\end{{equation}}\n\n", attrs.id);
                }
                continue;
            }
            // A fenced block: code, or raw markup.
            if let Some((c, n)) = is_fence(line) {
                let info = t.trim_start_matches(c).trim();
                let mut code = vec![];
                i += 1;
                while i < lines.len() {
                    if is_fence(lines[i]).is_some_and(|(c2, n2)| c2 == c && n2 >= n)
                        && lines[i].trim().trim_start_matches(c).is_empty()
                    {
                        break;
                    }
                    code.push(lines[i]);
                    i += 1;
                }
                i += 1;
                out += &self.fenced(info, &code.join("\n"));
                continue;
            }
            // A fenced div.
            if t.starts_with(":::") {
                let open = t.trim_start_matches(':').trim();
                let attrs = Attrs::parse(open.trim_start_matches('{').trim_end_matches('}'));
                let mut depth = 1;
                let mut inner = vec![];
                i += 1;
                while i < lines.len() {
                    let l = lines[i].trim();
                    if l.starts_with(":::") {
                        if l.trim_start_matches(':').trim().is_empty() {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        } else {
                            depth += 1;
                        }
                    }
                    inner.push(lines[i]);
                    i += 1;
                }
                i += 1;
                out += &self.div(&attrs, &inner);
                continue;
            }
            // A table, its caption before or after it.
            if is_table_line(line) && lines.get(i + 1).is_some_and(|l| is_separator(l)) {
                let mut rows = vec![];
                while i < lines.len() && is_table_line(lines[i]) {
                    rows.push(lines[i]);
                    i += 1;
                }
                let mut caption = String::new();
                if let Some(c) = lines.get(i).and_then(|l| table_caption(l)) {
                    caption = c.to_string();
                    i += 1;
                } else if lines.get(i).is_some_and(|l| l.trim().is_empty()) {
                    if let Some(c) = lines.get(i + 1).and_then(|l| table_caption(l)) {
                        caption = c.to_string();
                        i += 2;
                    }
                }
                out += &self.table(&rows, &caption);
                continue;
            }
            if table_caption(line).is_some() && t.starts_with("Table:") || t.starts_with(": ") {
                // A caption before its table.
                let mut j = i + 1;
                while j < lines.len() && lines[j].trim().is_empty() {
                    j += 1;
                }
                if lines.get(j).is_some_and(|l| is_table_line(l)) && lines.get(j + 1).is_some_and(|l| is_separator(l)) {
                    let caption = table_caption(line).unwrap_or("").to_string();
                    let mut rows = vec![];
                    i = j;
                    while i < lines.len() && is_table_line(lines[i]) {
                        rows.push(lines[i]);
                        i += 1;
                    }
                    out += &self.table(&rows, &caption);
                    continue;
                }
            }
            // A list.
            if list_item(line).is_some() {
                let mut items: Vec<(usize, bool, String)> = vec![];
                while i < lines.len() {
                    let l = lines[i];
                    if let Some((indent, ordered, text)) = list_item(l) {
                        // The number of the first item of a list is its start.
                        let number = if ordered { item_number(l) } else { None };
                        items.push((
                            indent,
                            ordered,
                            number.map_or(String::new(), |n| format!("\u{0}{n}\u{0}")) + text,
                        ));
                    } else if l.trim().is_empty() {
                        // The list goes on after a blank line when an item or an indented line follows.
                        let next = lines.get(i + 1);
                        if !next.is_some_and(|n| list_item(n).is_some() || (indent_of(n) >= 2 && !n.trim().is_empty()))
                        {
                            break;
                        }
                    } else if indent_of(l) >= 2 || !items.is_empty() && !l.trim().is_empty() && indent_of(l) > 0 {
                        if let Some(last) = items.last_mut() {
                            last.2.push(' ');
                            last.2.push_str(l.trim());
                        }
                    } else if let Some(last) = items.last_mut() {
                        // A lazy continuation line.
                        last.2.push(' ');
                        last.2.push_str(l.trim());
                    }
                    i += 1;
                }
                out += &self.list(&items);
                continue;
            }
            // A quotation.
            if t.starts_with('>') {
                let mut inner = vec![];
                while i < lines.len() && lines[i].trim_start().starts_with('>') {
                    let l = lines[i].trim_start()[1..].strip_prefix(' ').unwrap_or(&lines[i].trim_start()[1..]);
                    inner.push(l);
                    i += 1;
                }
                let body = self.blocks(&inner);
                out += &format!("\\begin{{quote}}\n{body}\\end{{quote}}\n\n");
                continue;
            }
            // A paragraph.
            let mut para = vec![];
            while i < lines.len() {
                let l = lines[i];
                let lt = l.trim();
                let starts_block = lt.is_empty()
                    || (!para.is_empty()
                        && (lt.starts_with("$$")
                            || lt.starts_with(":::")
                            || is_fence(l).is_some()
                            || lt.starts_with('#') && lt.trim_start_matches('#').starts_with(' ')
                            || (list_item(l).is_some() && indent_of(l) < 4)));
                if starts_block {
                    break;
                }
                para.push(lt);
                i += 1;
            }
            out += &self.paragraph(&para.join("\n"));
        }
        out
    }

    fn heading(&mut self, level: usize, text: &str) -> String {
        let (text, attrs) = trailing_attrs(text);
        let attrs = attrs.unwrap_or_default();
        let command = match level {
            1 => "section",
            2 => "subsection",
            3 => "subsubsection",
            4 => "paragraph",
            _ => "subparagraph",
        };
        let star = if attrs.has("unnumbered") { "*" } else { "" };
        let label = if attrs.id.is_empty() { String::new() } else { format!("\\label{{{}}}", attrs.id) };
        format!("\\{command}{star}{{{}}}{label}\n\n", self.inline(text))
    }

    fn paragraph(&mut self, text: &str) -> String {
        let t = text.trim();
        // Raw LaTeX: commands written as they are.
        if t.starts_with('\\') && t[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            if t.lines().all(|l| {
                let l = l.trim();
                l.is_empty()
                    || ["\\newcommand", "\\renewcommand", "\\providecommand", "\\def", "\\DeclareMathOperator"]
                        .iter()
                        .any(|c| l.starts_with(c))
            }) {
                self.preamble += t;
                self.preamble.push('\n');
                return String::new();
            }
            return format!("{t}\n\n");
        }
        // A figure: a picture alone in its paragraph.
        if let Some(figure) = self.figure(t, None) {
            return figure;
        }
        format!("{}\n\n", self.inline(t))
    }

    /// `![caption](file){#fig:label width=60%}` as a figure (`panel`: as
    /// a subfigure of that width).
    fn figure(&mut self, text: &str, panel: Option<f64>) -> Option<String> {
        let rest = text.strip_prefix("![")?;
        let close = matching(rest, 0, '[', ']')?;
        let caption = &rest[..close];
        let after = rest[close + 1..].strip_prefix('(')?;
        let end = after.find(')')?;
        let target = after[..end].trim();
        let src = target.split_once(" \"").map_or(target, |(s, _)| s).trim_matches(['<', '>']);
        let tail = after[end + 1..].trim();
        let attrs = if tail.is_empty() {
            Attrs::default()
        } else if tail.starts_with('{') && tail.ends_with('}') {
            Attrs::parse(&tail[1..tail.len() - 1])
        } else {
            return None;
        };
        let width = attrs.get("width").and_then(|w| w.trim_end_matches('%').parse::<f64>().ok()).map(|w| w / 100.0);
        let alt = attrs.get("fig-alt").map(|a| self.inline(a)).filter(|a| !a.trim().is_empty());
        let mut options: Vec<String> = width.map(|w| format!("width={w}\\linewidth")).into_iter().collect();
        options.extend(alt.map(|a| format!("alt={{{a}}}")));
        let options = if options.is_empty() { String::new() } else { format!("[{}]", options.join(",")) };
        let caption = self.inline(caption);
        let label = if attrs.id.is_empty() { String::new() } else { format!("\\label{{{}}}", attrs.id) };
        Some(match panel {
            Some(share) => format!(
                "\\begin{{subfigure}}{{{share}\\linewidth}}\n\\includegraphics[width=\\linewidth]{{{src}}}\n\\caption{{{caption}}}{label}\n\\end{{subfigure}}\n"
            ),
            None => format!(
                "\\begin{{figure}}\n\\centering\n\\includegraphics{options}{{{src}}}\n\\caption{{{caption}}}{label}\n\\end{{figure}}\n\n"
            ),
        })
    }

    fn fenced(&mut self, info: &str, code: &str) -> String {
        let attrs = if info.starts_with('{') {
            Attrs::parse(info.trim_start_matches('{').trim_end_matches('}'))
        } else {
            Attrs { classes: info.split_whitespace().take(1).map(str::to_string).collect(), ..Attrs::default() }
        };
        if attrs.has("=latex") || attrs.has("=tex") {
            return format!("{}\n\n", code.trim());
        }
        if attrs.has("=typst") {
            // After raw LaTeX, the same block for both.
            self.raw.push((code.trim().to_string(), String::new()));
            return format!("{RAW_MARK}{}\n\n", self.raw.len() - 1);
        }
        if attrs.classes.iter().any(|c| c.starts_with('=')) {
            self.warnings.push(format!("a raw block of {} is left out", attrs.classes[0].trim_start_matches('=')));
            return String::new();
        }
        let language = attrs.classes.first().map(String::as_str).unwrap_or("");
        let mut options = vec![];
        if !language.is_empty() && language != "text" {
            options.push(format!("language={language}"));
        }
        if let Some(caption) = attrs.get("caption") {
            options.push(format!("caption={{{}}}", self.inline(caption)));
        }
        if !attrs.id.is_empty() {
            options.push(format!("label={}", attrs.id));
        }
        let options = if options.is_empty() { String::new() } else { format!("[{}]", options.join(",")) };
        format!("\\begin{{lstlisting}}{options}\n{code}\n\\end{{lstlisting}}\n\n")
    }

    fn div(&mut self, attrs: &Attrs, inner: &[&str]) -> String {
        // A paragraph style (pandoc's for Word): an environment of the
        // document's own, which the LaTeX import reads as the style.
        if let Some(style) = attrs.get("custom-style").map(deck_core::paper::style_name).filter(|s| !s.is_empty()) {
            let definition = format!("\\newenvironment{{{style}}}{{\\par}}{{\\par}}\n");
            if !self.preamble.contains(&definition) {
                self.preamble += &definition;
            }
            let lines: Vec<&str> = inner.to_vec();
            return format!("\\begin{{{style}}}\n{}\\end{{{style}}}\n\n", self.blocks(&lines));
        }
        if attrs.has("subfigures") {
            let panels: Vec<&str> = inner.iter().copied().filter(|l| l.trim().starts_with("![")).collect();
            let caption: Vec<&str> =
                inner.iter().copied().filter(|l| !l.trim().starts_with("![") && !l.trim().is_empty()).collect();
            let share = ((0.95 / panels.len().max(1) as f64) * 100.0).floor() / 100.0;
            let mut out = String::from("\\begin{figure}\n\\centering\n");
            for panel in &panels {
                if let Some(p) = self.figure(panel.trim(), Some(share)) {
                    out += &p;
                    out += "\\hfill\n";
                }
            }
            let label = if attrs.id.is_empty() { String::new() } else { format!("\\label{{{}}}", attrs.id) };
            let caption = self.inline(&caption.join(" "));
            out += &format!("\\caption{{{caption}}}{label}\n\\end{{figure}}\n\n");
            return out;
        }
        if let Some(kind) = THEOREMS.iter().find(|k| attrs.has(k)) {
            let mut lines: Vec<String> = inner.iter().map(|l| l.to_string()).collect();
            let mut name = attrs.get("name").map(|n| n.to_string()).unwrap_or_default();
            // The head pandoc prints: "**Theorem 1 (Stokes).**", "*Proof.*".
            if let Some(first) = lines.iter_mut().find(|l| !l.trim().is_empty()) {
                let t = first.trim_start();
                for mark in ["**", "*", "__", "_"] {
                    if let Some(rest) = t.strip_prefix(mark) {
                        if let Some(end) = rest.find(mark) {
                            let head = &rest[..end];
                            if head.trim_end().ends_with('.') && head.len() < 80 {
                                if let (Some(open), Some(close)) = (head.find('('), head.rfind(')')) {
                                    if name.is_empty() && open < close {
                                        name = head[open + 1..close].to_string();
                                    }
                                }
                                *first = rest[end + mark.len()..].trim_start().to_string();
                            }
                        }
                        break;
                    }
                }
            }
            if let Some(last) = lines.iter_mut().rev().find(|l| !l.trim().is_empty()) {
                *last = last.trim_end().trim_end_matches(['∎', '□', '■']).trim_end().to_string();
            }
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            let body = self.blocks(&refs);
            let name = if name.is_empty() { String::new() } else { format!("[{}]", self.inline(&name)) };
            let label = if attrs.id.is_empty() || *kind == "proof" {
                String::new()
            } else {
                format!("\\label{{{}}}", attrs.id)
            };
            return format!("\\begin{{{kind}}}{name}{label}\n{}\\end{{{kind}}}\n\n", body);
        }
        // Another div: its blocks.
        self.blocks(inner)
    }

    fn table(&mut self, rows: &[&str], caption: &str) -> String {
        let cells = |line: &str| -> Vec<String> {
            let t = line.trim();
            let t = t.strip_prefix('|').unwrap_or(t);
            let t = t.strip_suffix('|').unwrap_or(t);
            // Cells are parted by pipes not escaped.
            let mut out = vec![];
            let mut current = String::new();
            let mut chars = t.chars().peekable();
            let mut math = false;
            while let Some(c) = chars.next() {
                match c {
                    '\\' if chars.peek() == Some(&'|') => {
                        current.push('|');
                        chars.next();
                    }
                    '$' => {
                        math = !math;
                        current.push(c);
                    }
                    '|' if !math => out.push(std::mem::take(&mut current).trim().to_string()),
                    _ => current.push(c),
                }
            }
            out.push(current.trim().to_string());
            out
        };
        let separator = rows.iter().position(|r| is_separator(r)).unwrap_or(1);
        let spec: String = cells(rows[separator])
            .iter()
            .map(|c| match (c.starts_with(':'), c.ends_with(':')) {
                (true, true) => 'c',
                (false, true) => 'r',
                _ => 'l',
            })
            .collect();
        let mut out = String::from("\\begin{table}\n\\centering\n");
        let (caption, attrs) = trailing_attrs(caption.trim());
        if !caption.is_empty() {
            out += &format!("\\caption{{{}}}", self.inline(caption));
        }
        if let Some(id) = attrs.as_ref().map(|a| a.id.as_str()).filter(|id| !id.is_empty()) {
            out += &format!("\\label{{{id}}}");
        }
        out += &format!("\n\\begin{{tabular}}{{{spec}}}\n\\toprule\n");
        for (k, row) in rows.iter().enumerate() {
            if k == separator {
                out += "\\midrule\n";
                continue;
            }
            let row: Vec<String> = cells(row).iter().map(|c| self.inline(c)).collect();
            out += &format!("{} \\\\\n", row.join(" & "));
        }
        out += "\\bottomrule\n\\end{tabular}\n\\end{table}\n\n";
        out
    }

    fn list(&mut self, items: &[(usize, bool, String)]) -> String {
        let mut out = String::new();
        // The open lists: their indent and whether they are numbered.
        let mut open: Vec<(usize, bool)> = vec![];
        for (indent, ordered, text) in items {
            // Deeper lists end, and one of the other kind at this level.
            while open.last().is_some_and(|(i, o)| *i > *indent || *i == *indent && o != ordered) {
                let (_, o) = open.pop().unwrap_or_default();
                out += if o { "\\end{enumerate}\n" } else { "\\end{itemize}\n" };
            }
            // The number of a numbered item, ahead of its text.
            let (number, text) = match text.strip_prefix('\u{0}').and_then(|t| t.split_once('\u{0}')) {
                Some((n, rest)) => (n.parse::<u32>().ok(), rest),
                None => (None, text.as_str()),
            };
            if open.last().is_none_or(|(i, _)| *i < *indent) {
                open.push((*indent, *ordered));
                out += &match (ordered, number) {
                    (true, Some(n)) if n != 1 => format!("\\begin{{enumerate}}[start={n}]\n"),
                    (true, _) => "\\begin{enumerate}\n".to_string(),
                    (false, _) => "\\begin{itemize}\n".to_string(),
                };
            }
            out += &format!("\\item {}\n", self.inline(text));
        }
        while let Some((_, o)) = open.pop() {
            out += if o { "\\end{enumerate}\n" } else { "\\end{itemize}\n" };
        }
        out + "\n"
    }
}

// --------------------------------------------------------------- inlines

/// The index in `text` (from `from`) of the bracket closing one opened
/// just before it.
fn matching(text: &str, from: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0;
    let mut escaped = false;
    for (i, c) in text[from..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
        } else if c == open {
            depth += 1;
        } else if c == close {
            if depth == 0 {
                return Some(from + i);
            }
            depth -= 1;
        }
    }
    None
}

/// The prefixes of pandoc-crossref's labels: `@fig:tank` is a reference.
fn is_label(key: &str) -> bool {
    key.split_once(':').is_some_and(|(prefix, rest)| {
        !rest.is_empty()
            && matches!(
                prefix,
                "fig" | "tab" | "tbl" | "eq" | "sec" | "lst" | "thm" | "lem" | "prop" | "cor" | "def" | "rem" | "app"
            )
    })
}

fn escape_char(c: char) -> String {
    match c {
        '#' | '$' | '%' | '&' | '_' | '{' | '}' => format!("\\{c}"),
        '~' => "\\textasciitilde{}".into(),
        '^' => "\\textasciicircum{}".into(),
        '\\' => "\\textbackslash{}".into(),
        c => c.to_string(),
    }
}

/// The citation keys of `[see @a, p. 3; @b]`.
fn citation_keys(text: &str) -> Vec<String> {
    let mut keys = vec![];
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        let key: String =
            rest[at + 1..].chars().take_while(|c| c.is_alphanumeric() || "_:.#$%&-+?<>~/".contains(*c)).collect();
        let key = key.trim_end_matches(['.', ':', ',']).to_string();
        rest = &rest[at + 1..];
        if !key.is_empty() {
            keys.push(key);
        }
    }
    keys
}

/// A run of text, its marks of emphasis and its references, as LaTeX.
/// Whether a character style can be a LaTeX command: letters only.
fn char_style(style: &str) -> bool {
    !style.is_empty() && style.chars().all(|c| c.is_ascii_alphabetic())
}

fn inline(notes: &HashMap<String, String>, text: &str, warnings: &mut Vec<String>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let s: String = chars.iter().collect();
    let mut out = String::new();
    let mut i = 0;
    // The byte offset of character `k`.
    let byte = |k: usize| s.char_indices().nth(k).map_or(s.len(), |(b, _)| b);
    // Where the delimiter `d` closes, from character `from`.
    let closing = |from: usize, d: &str| -> Option<usize> {
        let dc: Vec<char> = d.chars().collect();
        let mut k = from;
        while k + dc.len() <= chars.len() {
            if chars[k] == '\\' {
                k += 2;
                continue;
            }
            if chars[k] == '$' {
                // Skip formulas.
                if let Some(end) = chars[k + 1..].iter().position(|c| *c == '$') {
                    k += end + 2;
                    continue;
                }
            }
            if chars[k..k + dc.len()] == dc[..]
                && k > from
                && !chars[k - 1].is_whitespace()
                && (dc.len() > 1 || chars.get(k + 1) != Some(&dc[0]))
            {
                return Some(k);
            }
            k += 1;
        }
        None
    };
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '\\' => match next {
                Some(n) if n.is_ascii_alphabetic() => {
                    // Raw LaTeX: a command, as pandoc reads it.
                    let name: String = chars[i + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).collect();
                    out.push('\\');
                    out += &name;
                    i += 1 + name.chars().count();
                }
                Some('\n') => {
                    out.push(' ');
                    i += 2;
                }
                Some(n) => {
                    out += &escape_char(n);
                    i += 2;
                }
                None => i += 1,
            },
            '$' => {
                // A formula, as it is (`$$` inside a paragraph too).
                let double = next == Some('$');
                let start = i + if double { 2 } else { 1 };
                let end = (start..chars.len())
                    .find(|k| chars[*k] == '$' && chars[*k - 1] != '\\' && (!double || chars.get(k + 1) == Some(&'$')));
                match end {
                    Some(end) if end > start => {
                        let formula: String = chars[start..end].iter().collect();
                        if double {
                            out += &format!("\\[{formula}\\]");
                            i = end + 2;
                        } else {
                            out += &format!("${formula}$");
                            i = end + 1;
                        }
                    }
                    _ => {
                        out += "\\$";
                        i += 1;
                    }
                }
            }
            '`' => {
                let ticks = chars[i..].iter().take_while(|c| **c == '`').count();
                let fence: String = "`".repeat(ticks);
                let rest = &s[byte(i + ticks)..];
                match rest.find(&fence) {
                    Some(end) => {
                        let code = rest[..end].trim();
                        let escaped: String = code.chars().map(escape_char).collect();
                        out += &format!("\\texttt{{{escaped}}}");
                        i += ticks + rest[..end].chars().count() + ticks;
                    }
                    None => {
                        out += &fence;
                        i += ticks;
                    }
                }
            }
            '*' | '_' => {
                let strong = next == Some(c);
                let d = if strong {
                    if c == '*' {
                        "**"
                    } else {
                        "__"
                    }
                } else if c == '*' {
                    "*"
                } else {
                    "_"
                };
                let len = d.len();
                // An underscore inside a word is a letter.
                let in_word = c == '_' && i > 0 && chars[i - 1].is_alphanumeric();
                let opens = chars.get(i + len).is_some_and(|c| !c.is_whitespace());
                match (in_word, opens, closing(i + len, d)) {
                    (false, true, Some(end)) => {
                        let inner: String = chars[i + len..end].iter().collect();
                        let inner = inline(notes, &inner, warnings);
                        out += &if strong { format!("\\textbf{{{inner}}}") } else { format!("\\emph{{{inner}}}") };
                        i = end + len;
                    }
                    _ => {
                        out += &escape_char(c);
                        i += 1;
                    }
                }
            }
            '~' if next == Some('~') => match closing(i + 2, "~~") {
                Some(end) => {
                    let inner: String = chars[i + 2..end].iter().collect();
                    out += &format!("\\sout{{{}}}", inline(notes, &inner, warnings));
                    i = end + 2;
                }
                None => {
                    out += &escape_char('~');
                    i += 1;
                }
            },
            '~' | '^' if next != Some('[') => {
                // Sub- and superscripts: no space inside.
                let end = chars[i + 1..].iter().position(|x| *x == c || x.is_whitespace()).map(|p| i + 1 + p);
                match end {
                    Some(end) if end > i + 1 && chars[end] == c => {
                        let inner: String = chars[i + 1..end].iter().collect();
                        let command = if c == '~' { "textsubscript" } else { "textsuperscript" };
                        out += &format!("\\{command}{{{}}}", inline(notes, &inner, warnings));
                        i = end + 1;
                    }
                    _ => {
                        out += &escape_char(c);
                        i += 1;
                    }
                }
            }
            '^' => {
                // `^[a note]`
                let from = byte(i + 2);
                match matching(&s, from, '[', ']') {
                    Some(end) => {
                        let inner = &s[from..end];
                        out += &format!("\\footnote{{{}}}", inline(notes, inner, warnings));
                        i += 2 + inner.chars().count() + 1;
                    }
                    None => {
                        out += &escape_char('^');
                        i += 1;
                    }
                }
            }
            '!' if next == Some('[') => {
                // A picture in a line of text: its description only.
                let from = byte(i + 2);
                if let Some(end) = matching(&s, from, '[', ']') {
                    let alt = &s[from..end];
                    let mut k = i + 2 + alt.chars().count() + 1;
                    if chars.get(k) == Some(&'(') {
                        if let Some(p) = chars[k..].iter().position(|x| *x == ')') {
                            k += p + 1;
                        }
                    }
                    warnings.push(format!(
                        "a picture inside a line of text ({}) is left out: decker's pictures are figures",
                        alt.trim()
                    ));
                    i = k;
                } else {
                    out.push('!');
                    i += 1;
                }
            }
            '[' => {
                let from = byte(i + 1);
                let Some(end) = matching(&s, from, '[', ']') else {
                    out.push('[');
                    i += 1;
                    continue;
                };
                let inner = &s[from..end];
                let after = &s[end + 1..];
                let used = inner.chars().count() + 2;
                if let Some(name) = inner.strip_prefix('^') {
                    // A footnote written apart.
                    match notes.get(name) {
                        Some(note) => out += &format!("\\footnote{{{}}}", inline(notes, note, warnings)),
                        None => warnings.push(format!("the footnote [^{name}] is not written: left out")),
                    }
                    i += used;
                } else if let Some(rest) = after.strip_prefix('(') {
                    // A link.
                    let close = rest.find(')').unwrap_or(rest.len());
                    let url = rest[..close].split_whitespace().next().unwrap_or("").trim_matches(['<', '>']);
                    let url: String =
                        url.chars().flat_map(|c| if c == '%' || c == '#' { vec!['\\', c] } else { vec![c] }).collect();
                    out += &format!("\\href{{{url}}}{{{}}}", inline(notes, inner, warnings));
                    i += used + rest[..close.min(rest.len())].chars().count() + 2;
                } else if let Some(rest) = after.strip_prefix('{') {
                    // A span: underline and small capitals are styles.
                    let close = rest.find('}').unwrap_or(rest.len());
                    let attrs = Attrs::parse(&rest[..close]);
                    let text = inline(notes, inner, warnings);
                    let style = attrs.get("custom-style").map(deck_core::paper::style_name).filter(|s| char_style(s));
                    out += &if let Some(style) = style {
                        format!("\\{style}{{{text}}}")
                    } else if attrs.has("underline") || attrs.has("ul") {
                        format!("\\underline{{{text}}}")
                    } else if attrs.has("smallcaps") {
                        format!("\\textsc{{{text}}}")
                    } else if attrs.has("mark") {
                        format!("\\hl{{{text}}}")
                    } else if attrs.has("insertion") || attrs.has("deletion") {
                        // A tracked change (pandoc's, from Word): the changes
                        // package's, its author as its id.
                        let command = if attrs.has("insertion") { "added" } else { "deleted" };
                        let author = attrs.get("author").unwrap_or("").replace([',', '=', '{', '}', ']'], " ");
                        let id = if author.trim().is_empty() {
                            String::new()
                        } else {
                            format!("[id={{{}}}]", author.trim())
                        };
                        format!("\\{command}{id}{{{text}}}")
                    } else {
                        text
                    };
                    i += used + rest[..close].chars().count() + 2;
                } else if inner.contains('@') && !citation_keys(inner).is_empty() {
                    // `[@a, p. 3; @b]`: citations (with their locators), or
                    // references to labels (`[-@fig:a]`: the number alone).
                    let mut parts = vec![];
                    let mut plain: Vec<String> = vec![];
                    for item in inner.split(';') {
                        let Some(key) = citation_keys(item).into_iter().next() else { continue };
                        let at = item.find(&format!("@{key}")).unwrap_or(0);
                        let bare = item[..at].trim_end().ends_with('-');
                        let locator = item[at + 1 + key.len()..].trim().trim_start_matches(',').trim();
                        if is_label(&key) {
                            parts.push(if bare { format!("@{key}[]") } else { format!("\\ref{{{key}}}") });
                        } else if locator.is_empty() {
                            plain.push(key);
                        } else {
                            parts.push(format!("\\cite[{}]{{{key}}}", locator.replace(['[', ']'], "")));
                        }
                    }
                    if !plain.is_empty() {
                        parts.insert(0, format!("\\cite{{{}}}", plain.join(",")));
                    }
                    out += &parts.join(" ");
                    i += used;
                } else {
                    out += &format!("[{}]", inline(notes, inner, warnings));
                    i += used;
                }
            }
            '<' if s[byte(i)..].starts_with("<http") || s[byte(i)..].starts_with("<mailto:") => {
                let rest = &s[byte(i + 1)..];
                match rest.find('>') {
                    Some(end) => {
                        out += &format!("\\url{{{}}}", &rest[..end]);
                        i += rest[..end].chars().count() + 2;
                    }
                    None => {
                        out.push('<');
                        i += 1;
                    }
                }
            }
            '@' if i == 0 || !chars[i - 1].is_alphanumeric() => {
                let key: String = chars[i + 1..]
                    .iter()
                    .take_while(|c| c.is_alphanumeric() || "_:.#$%&-+?<>~/".contains(**c))
                    .collect();
                let key = key.trim_end_matches(['.', ':', ',']).to_string();
                if key.is_empty() {
                    out.push('@');
                    i += 1;
                } else {
                    out += &if is_label(&key) { format!("\\ref{{{key}}}") } else { format!("\\cite{{{key}}}") };
                    i += 1 + key.chars().count();
                }
            }
            '\n' => {
                out.push('\n');
                i += 1;
            }
            c => {
                out += &escape_char(c);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
