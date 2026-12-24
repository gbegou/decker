//! The pass over the blocks: the body, line by line, rewritten as decker reads it.
//!
//! Each line is looked at once, in the order of [`Pass::step`]: code first (nothing in it
//! is Markdown), then what is taken out of the text (notes and links written apart,
//! definitions, comments), then the blocks decker writes otherwise (headings under a
//! line of `=`, divs, tables, definition lists, lists). Lists are in `lists.rs`, tables
//! in `tables.rs`.

use decker_text::markdown::Attrs;

use super::header::is_definition;
use super::lists::{list_marker, Lists};
use super::{Importer, Line, Note};

/// The classes of a div decker reads as the kind of a theorem.
const THEOREMS: [&str; 16] = [
    "theorem",
    "lemma",
    "proposition",
    "corollary",
    "definition",
    "remark",
    "example",
    "proof",
    "conjecture",
    "assumption",
    "hypothesis",
    "claim",
    "exercise",
    "problem",
    "solution",
    "notation",
];

/// The short names authors give the kinds of theorems, with the kind each stands for.
const SHORT_THEOREMS: [(&str, &str); 6] = [
    ("thm", "theorem"),
    ("lem", "lemma"),
    ("prop", "proposition"),
    ("cor", "corollary"),
    ("defn", "definition"),
    ("rem", "remark"),
];

/// The other classes of a div decker reads: placements, tracked changes, the lists the
/// document builds, figures of several pictures.
const DIV_CLASSES: [&str; 13] = [
    "landscape",
    "wide",
    "insertion",
    "deletion",
    "subfigures",
    "contents",
    "figures",
    "tables",
    "listings",
    "index",
    "symbols",
    "acronyms",
    "bibliography",
];

/// The LaTeX environments that are formulas: the pass over the texts converts them.
pub(super) const MATH_ENVIRONMENTS: [&str; 7] =
    ["equation", "align", "gather", "multline", "flalign", "alignat", "eqnarray"];

/// The TeX commands that make a list, which pandoc-crossref knows too, with decker's div for each.
const LISTS: [(&str, &str); 3] =
    [("\\listoffigures", "figures"), ("\\listoftables", "tables"), ("\\listoflistings", "listings")];

/// The TeX commands that end a page, alone on their line: decker's page break.
const PAGE_BREAKS: [&str; 3] = ["\\newpage", "\\pagebreak", "\\clearpage"];

/// The walk over the lines of the body.
pub(super) struct Pass<'p, 'a> {
    /// The importer, for the diagnostics, the notes and the links.
    pub importer: &'p mut Importer<'a>,
    /// The lines of the body.
    pub lines: &'p [&'p str],
    /// The number of the first line of the body in the source.
    pub first: usize,
    /// The lines written so far.
    pub out: Vec<Line>,
    /// The lists open at the line being read.
    pub lists: Lists,
    /// For each div open, whether its fences are kept: those of a div decker does not
    /// know are dropped, and its content kept.
    divs: Vec<bool>,
    /// Whether a theorem has just started: its heading may be written in its text.
    theorem: bool,
}

impl Importer<'_> {
    /// The pass over the blocks of `lines`, the first of which is line `first` of the
    /// source.
    pub(super) fn blocks(&mut self, lines: &[&str], first: usize) -> Vec<Line> {
        let mut pass = Pass {
            importer: self,
            lines,
            first,
            out: Vec::new(),
            lists: Lists::default(),
            divs: Vec::new(),
            theorem: false,
        };
        let mut at = 0;
        while at < lines.len() {
            at = pass.step(at);
        }
        pass.out
    }
}

/// The spaces a line starts with.
pub(super) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// A line without its first `spaces` spaces (or without those it has, when fewer).
pub(super) fn strip_indent(line: &str, spaces: usize) -> &str {
    &line[indent_of(line).min(spaces)..]
}

impl Pass<'_, '_> {
    /// The number in the source of line `at` of the body.
    pub fn number(&self, at: usize) -> usize {
        self.first + at
    }

    /// Writes a line of Markdown.
    pub fn push(&mut self, at: usize, text: String) {
        let number = self.number(at);
        self.out.push(Line { text, number, verbatim: false });
    }

    /// Writes a line that is not Markdown: code, or a fence.
    pub fn push_verbatim(&mut self, at: usize, text: String) {
        let number = self.number(at);
        self.out.push(Line { text, number, verbatim: true });
    }

    /// Whether the line written last is empty, or none is written yet: a block starts.
    pub fn after_blank(&self) -> bool {
        self.out.last().is_none_or(|line| line.text.trim().is_empty())
    }

    /// Reads the line at `at`, and those that go with it; gives the line after them.
    fn step(&mut self, at: usize) -> usize {
        let line = self.lines[at];
        if line.trim().is_empty() {
            self.push(at, String::new());
            return at + 1;
        }
        // Where the line goes when it is inside a list item, which also closes the lists
        // it is not in.
        let indent = if list_marker(line).is_some() { None } else { self.lists.place(line, self.after_blank()) };
        if let Some(next) = self.code_fence(at, indent) {
            return next;
        }
        if let Some(next) = self.taken_out(at) {
            return next;
        }
        if let Some(indent) = indent {
            self.push(at, format!("{}{}", " ".repeat(indent), line.trim_start()));
            return at + 1;
        }
        if let Some(next) = self.block_start(at) {
            return next;
        }
        if list_marker(line).is_some() {
            return self.list_item(at);
        }
        self.text_line(at)
    }

    /// What is taken out of the text: comments, notes and links written apart, TeX
    /// definitions. `None` when the line is none of these.
    fn taken_out(&mut self, at: usize) -> Option<usize> {
        let line = self.lines[at];
        let start = line.trim_start();
        if let Some((_, class)) = LISTS.iter().find(|(command, _)| *command == start.trim_end()) {
            self.list_of(at, class);
            return Some(at + 1);
        }
        if PAGE_BREAKS.contains(&start.trim_end()) {
            self.push_verbatim(at, "\\newpage".to_string());
            return Some(at + 1);
        }
        if start.starts_with("<!--") {
            return Some(self.comment(at));
        }
        if indent_of(line) <= 3 && start.starts_with("[^") {
            if let Some(next) = self.note_definition(at) {
                return Some(next);
            }
        }
        if indent_of(line) <= 3 && start.starts_with('[') && self.link_definition(start) {
            return Some(at + 1);
        }
        if is_definition(start) && self.after_blank() {
            return Some(self.importer.definition(self.lines, at));
        }
        None
    }

    /// The blocks that start after an empty line, outside lists: code indented by four
    /// spaces, headings under a line, rules, divs, tables, definition lists, LaTeX
    /// environments. `None` when the line starts none of them.
    fn block_start(&mut self, at: usize) -> Option<usize> {
        let line = self.lines[at];
        let start = line.trim_start();
        if start.starts_with(":::") {
            return Some(self.div(at));
        }
        if !self.after_blank() {
            return None;
        }
        if indent_of(line) >= 4 {
            return Some(self.indented_code(at));
        }
        if let Some(next) = self.setext_heading(at) {
            return Some(next);
        }
        if is_rule(line) {
            let message = "A horizontal rule was left out: decker does not support it.".to_string();
            self.importer.mention("rule", "pandoc.rule", self.number(at), message);
            return Some(at + 1);
        }
        if let Some(next) = self.latex_environment(at) {
            return Some(next);
        }
        if let Some(next) = self.table(at) {
            return Some(next);
        }
        self.definition_list(at)
    }

    /// Reads a code block between fences of backticks or tildes, at line `at`, written
    /// at `indent` when it is in a list. Gives the line after it, or `None` when the
    /// line opens no code.
    fn code_fence(&mut self, at: usize, indent: Option<usize>) -> Option<usize> {
        let line = self.lines[at];
        let start = line.trim_start();
        let sign = start.chars().next().filter(|sign| *sign == '`' || *sign == '~')?;
        let length = start.chars().take_while(|c| *c == sign).count();
        if length < 3 {
            return None;
        }
        let info = start[length..].trim();
        // A fence of backticks has no backtick after it: it would be code in a line.
        if sign == '`' && info.contains('`') {
            return None;
        }
        let old = indent_of(line);
        let new = indent.unwrap_or(old);
        let closes = |line: &&str| {
            let line = line.trim();
            line.chars().take_while(|c| *c == sign).count() >= length && line.chars().all(|c| c == sign)
        };
        let inside = self.lines[at + 1..].iter().take_while(|line| !closes(line)).count();
        let body: Vec<String> =
            self.lines[at + 1..at + 1 + inside].iter().map(|line| strip_indent(line, old).to_string()).collect();
        self.write_code(at, new, info, &body);
        Some((at + 2 + inside).min(self.lines.len()))
    }

    /// Writes one of decker's lists.
    fn list_of(&mut self, at: usize, class: &str) {
        self.push(at, format!("::: {{.{class}}}"));
        self.push(at, String::from(":::"));
    }

    /// Writes code between backticks, more than any line of it starts with, then its
    /// caption and its label when the info string gives them.
    fn write_code(&mut self, at: usize, indent: usize, info: &str, body: &[String]) {
        let pad = " ".repeat(indent);
        let (language, caption) = self.code_info(at, info);
        if let ("{=latex}", [command]) = (language.as_str(), body) {
            if let Some((_, class)) = LISTS.iter().find(|(known, _)| *known == command.trim()) {
                return self.list_of(at, class);
            }
        }
        let longest = body.iter().map(|line| line.trim_start().chars().take_while(|c| *c == '`').count()).max();
        let ticks = "`".repeat(longest.unwrap_or(0).max(2) + 1);
        self.push_verbatim(at, format!("{pad}{ticks}{language}"));
        for line in body {
            let text = if line.is_empty() { String::new() } else { format!("{pad}{line}") };
            self.push_verbatim(at, text);
        }
        self.push_verbatim(at, format!("{pad}{ticks}"));
        if let Some(caption) = caption {
            self.push(at, String::new());
            self.push(at, format!("{pad}{caption}"));
        }
    }

    /// The language decker writes after the backticks, and the caption line, from what
    /// follows the fence: `python`, `{.python #lst:x caption="…"}`, `{=latex}`.
    fn code_info(&mut self, at: usize, info: &str) -> (String, Option<String>) {
        if let Some(format) = info.strip_prefix("{=").and_then(|rest| rest.strip_suffix('}')) {
            if matches!(format, "latex" | "tex" | "typst") {
                let format = if format == "tex" { "latex" } else { format };
                return (format!("{{={format}}}"), None);
            }
            let message = format!("Raw {format} is kept as a block of code.");
            self.importer.report_once(&format!("raw {format}"), "pandoc.raw", self.number(at), message);
            return (format.to_string(), None);
        }
        let (word, braces) = match info.find('{') {
            Some(open) => (info[..open].trim(), info[open..].trim()),
            None => (info, ""),
        };
        let attrs = Attrs::parse(braces.trim_start_matches('{').trim_end_matches('}'));
        let language =
            if word.is_empty() { attrs.classes.first().cloned().unwrap_or_default() } else { word.to_string() };
        let caption = attrs.get("caption").unwrap_or_default().to_string();
        let label = Attrs { id: attrs.id.clone(), ..Attrs::default() };
        let line = match (caption.is_empty(), label.is_empty()) {
            (true, true) => None,
            (false, true) => Some(format!(": {caption}")),
            _ => Some(format!(": {caption} {}", label.write())),
        };
        (language, line)
    }

    /// Reads code indented by four spaces, at the start of a block, and gives the line
    /// after it.
    fn indented_code(&mut self, at: usize) -> usize {
        let mut end = at;
        for (index, line) in self.lines.iter().enumerate().skip(at) {
            if !line.trim().is_empty() && indent_of(line) < 4 {
                break;
            }
            if !line.trim().is_empty() {
                end = index + 1;
            }
        }
        let body: Vec<String> = self.lines[at..end].iter().map(|line| strip_indent(line, 4).to_string()).collect();
        self.write_code(at, 0, "", &body);
        end
    }

    /// Leaves out an HTML comment, which may go over several lines; gives the line after
    /// it.
    fn comment(&mut self, at: usize) -> usize {
        let count =
            self.lines[at..].iter().position(|line| line.contains("-->")).map_or(self.lines.len() - at, |n| n + 1);
        let message = "HTML comments were left out.".to_string();
        self.importer.mention("comment", "pandoc.comment", self.number(at), message);
        // What follows the end of the comment on its line is kept.
        let last = self.lines[at + count - 1];
        let after = last.split_once("-->").map_or("", |(_, after)| after).trim();
        if !after.is_empty() {
            self.push(at + count - 1, after.to_string());
        }
        at + count
    }

    /// Takes out a note written apart, `[^id]: Its text`, with the lines that continue
    /// it. Gives the line after it, or `None` when the line is not one.
    fn note_definition(&mut self, at: usize) -> Option<usize> {
        let start = self.lines[at].trim_start();
        let close = start.find("]:")?;
        let id = start[2..close].to_string();
        let mut paragraphs = vec![vec![start[close + 2..].trim().to_string()]];
        let mut next = at + 1;
        while next < self.lines.len() {
            let line = self.lines[next];
            let blank = line.trim().is_empty();
            // A line not indented continues the note when it follows text directly.
            let lazy = !blank && indent_of(line) < 4 && !self.lines[next - 1].trim().is_empty();
            if blank {
                let continues = self.lines.get(next + 1).is_some_and(|line| indent_of(line) >= 4);
                if !continues {
                    break;
                }
                paragraphs.push(Vec::new());
            } else if indent_of(line) >= 4 || (lazy && !line.trim_start().starts_with("[^")) {
                if let Some(lines) = paragraphs.last_mut() {
                    lines.push(line.trim().to_string());
                }
            } else {
                break;
            }
            next += 1;
        }
        if paragraphs.len() > 1 {
            let message = format!("The footnote [^{id}] has several paragraphs: they were joined into one.");
            self.importer.report("pandoc.note-paragraphs", self.number(at), message);
        }
        let text = paragraphs.iter().map(|lines| lines.join(" ")).collect::<Vec<_>>().join(" ");
        self.importer.notes.insert(id, Note { text, number: self.number(at) });
        Some(next)
    }

    /// Takes out the target of a link written apart, `[id]: https://… "title"`.
    /// Whether the line was one.
    fn link_definition(&mut self, start: &str) -> bool {
        let Some(close) = start.find("]:") else { return false };
        let id = &start[1..close];
        let target = start[close + 2..].split_whitespace().next().unwrap_or_default();
        if id.is_empty() || target.is_empty() || id.contains('[') {
            return false;
        }
        let target = target.trim_start_matches('<').trim_end_matches('>');
        self.importer.links.insert(id.to_lowercase(), target.to_string());
        true
    }

    /// A heading written over a line of `=` (level 1) or `-` (level 2), as `#` or `##`.
    /// Gives the line after it, or `None` when the line is not one.
    fn setext_heading(&mut self, at: usize) -> Option<usize> {
        let underline = self.lines.get(at + 1)?.trim();
        let line = self.lines[at];
        let level = match underline.chars().next() {
            Some('=') if underline.chars().all(|c| c == '=') => 1,
            Some('-') if underline.chars().all(|c| c == '-') => 2,
            _ => return None,
        };
        let start = line.trim_start();
        if start.starts_with(['#', '|', '>', '!', ':', '$', '\\', '<']) || list_marker(line).is_some() {
            return None;
        }
        self.push(at, format!("{} {}", "#".repeat(level), start.trim_end()));
        Some(at + 2)
    }

    /// A LaTeX environment at the start of a block: a formula is left to the pass over
    /// the texts; any other is kept as raw LaTeX, up to its `\end`. Gives the line after
    /// it, or `None` when the line opens none.
    fn latex_environment(&mut self, at: usize) -> Option<usize> {
        let start = self.lines[at].trim_start();
        let name = start.strip_prefix("\\begin{")?.split('}').next()?;
        if MATH_ENVIRONMENTS.contains(&name.trim_end_matches('*')) {
            return None;
        }
        let end = format!("\\end{{{name}}}");
        let count =
            self.lines[at..].iter().position(|line| line.contains(&end)).map_or(self.lines.len() - at, |n| n + 1);
        let body: Vec<String> = self.lines[at..at + count].iter().map(|line| line.to_string()).collect();
        self.write_code(at, 0, "{=latex}", &body);
        let message = format!("The LaTeX environment {name} is kept as raw LaTeX: only the LaTeX export shows it.");
        self.importer.report_once(&format!("environment {name}"), "pandoc.raw-latex", self.number(at), message);
        Some(at + count)
    }

    /// A div, `::: {attributes}` or `::: class`, or the `:::` that closes one. A div of
    /// a class decker does not know loses its fences, and keeps its content.
    fn div(&mut self, at: usize) -> usize {
        let start = self.lines[at].trim();
        let inside = start.trim_matches(':').trim();
        if inside.is_empty() {
            if self.divs.pop().unwrap_or(true) {
                self.push(at, ":::".to_string());
            }
            return at + 1;
        }
        let mut attrs = if inside.starts_with('{') {
            Attrs::parse(inside.trim_start_matches('{').trim_end_matches('}'))
        } else {
            // `::: proof` is pandoc's short form of `::: {.proof}`.
            Attrs { classes: inside.split_whitespace().map(str::to_string).collect(), ..Attrs::default() }
        };
        let dropped = self.known_classes(&mut attrs);
        if !dropped.is_empty() {
            let message = format!("The div class {} is not supported: its content was kept.", dropped.join(", ."));
            self.importer.report_once(&format!("div {}", dropped.join(" ")), "pandoc.div", self.number(at), message);
        }
        let kept = !attrs.is_empty();
        self.divs.push(kept);
        self.theorem = attrs.classes.iter().any(|class| THEOREMS.contains(&class.as_str()));
        if kept {
            self.push(at, format!("::: {}", attrs.write()));
        }
        at + 1
    }

    /// Keeps of the classes of a div those decker knows, a short name of a theorem made
    /// whole; gives the others. A div labeled as a figure, `{#fig:x}`, holds the
    /// pictures of one, as pandoc-crossref has it.
    fn known_classes(&self, attrs: &mut Attrs) -> Vec<String> {
        let mut dropped = Vec::new();
        let mut kept = Vec::new();
        for class in std::mem::take(&mut attrs.classes) {
            let short = SHORT_THEOREMS.iter().find(|(short, _)| *short == class).map(|(_, kind)| kind.to_string());
            match short {
                Some(kind) => kept.push(kind),
                None if THEOREMS.contains(&class.as_str()) || DIV_CLASSES.contains(&class.as_str()) => kept.push(class),
                None => dropped.push(class),
            }
        }
        attrs.classes = kept;
        let names = ["custom-style", "name", "author", "date", "width", "lang"];
        attrs.pairs.retain(|(name, _)| names.contains(&name.as_str()));
        let figure = attrs.id.as_deref().is_some_and(|id| id.starts_with("fig:"));
        if figure && attrs.classes.is_empty() {
            attrs.class("subfigures");
        }
        dropped
    }

    /// A line of text, outside lists: a heading has the `#` it may end with taken off, a
    /// line block (`| line`) becomes lines ended by a break.
    fn text_line(&mut self, at: usize) -> usize {
        let mut line = self.lines[at];
        if std::mem::take(&mut self.theorem) {
            line = without_heading(line);
        }
        let start = line.trim_start();
        if start.starts_with('#') {
            let text = line.trim_end();
            let signs = text.chars().take_while(|c| *c == '#').count();
            // `## Title ##`: the closing signs are not part of the title.
            let title = &text[signs..];
            let stripped = title.trim_end_matches('#');
            let title = if stripped.ends_with(' ') || stripped.is_empty() { stripped.trim_end() } else { title };
            self.push(at, format!("{}{title}", "#".repeat(signs)));
            return at + 1;
        }
        if let Some(next) = self.line_block(at) {
            return next;
        }
        self.push(at, line.to_string());
        at + 1
    }

    /// A line block: lines that start with `| `, each ending with a line break. Gives the
    /// line after it, or `None` when the line is not one.
    fn line_block(&mut self, at: usize) -> Option<usize> {
        let is_block_line = |line: &str| line.starts_with("| ") || line.trim_end() == "|";
        if !is_block_line(self.lines[at]) || !self.after_blank() {
            return None;
        }
        let count = self.lines[at..].iter().take_while(|line| is_block_line(line)).count();
        for index in at..at + count {
            let text = self.lines[index][1..].trim().to_string();
            let end = if index + 1 < at + count { "\\" } else { "" };
            self.push(index, format!("{text}{end}"));
        }
        Some(at + count)
    }
}

/// The first line of a theorem without the heading written in it, `**Theorem 1 (Stokes).**` or `*Proof.*`, which
/// decker prints by itself.
fn without_heading(line: &str) -> &str {
    let start = line.trim_start();
    let sign = if start.starts_with("**") { "**" } else { "*" };
    let Some((heading, rest)) = start.strip_prefix(sign).and_then(|inside| inside.split_once(sign)) else {
        return line;
    };
    let Some(heading) = heading.strip_suffix('.') else { return line };
    let numbered = heading.split_once(" (").map_or(heading, |(numbered, _)| numbered);
    let words: Vec<&str> = numbered.split_whitespace().collect();
    // Its word, then its number, unless it has none: a sentence in bold is not a heading.
    let is_heading = match words.as_slice() {
        [word] => word.chars().all(char::is_alphabetic),
        [.., number] if words.len() <= 3 => number.chars().any(|c| c.is_ascii_digit()),
        _ => false,
    };
    if is_heading {
        // The export ends the line there when the text starts in the same style.
        rest.trim_start().trim_start_matches('\\')
    } else {
        line
    }
}

/// Whether a line is a horizontal rule: three or more `*`, `-` or `_`, alone with spaces.
fn is_rule(line: &str) -> bool {
    let signs: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    signs.len() >= 3 && ["*", "-", "_"].iter().any(|sign| signs.chars().all(|c| c.to_string() == *sign))
}
