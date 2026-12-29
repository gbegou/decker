//! Figures, tables and code read from LaTeX.
//!
//! Authors write the same figure in many ways: the label inside the caption or after it, panels as
//! `subfigure` or `minipage`, the picture inside a `\centering{…}`. The functions look for the
//! parts they know wherever they are, instead of expecting one form. A figure drawn in LaTeX
//! itself (TikZ) has no picture to take: its source is kept in a file, and the figure waits for the
//! PDF made of it, so that it keeps its number, its caption and the references to it.

use decker_doc::{Align, BlockKind, Code, Column, Figure, Merge, Picture, Raw, Table};
use decker_layout::FloatPlace;
use decker_tex::{find_all, Command, Environment, Node, NodeKind};
use decker_text::Text;

use super::blocks::{label_of, Inside};
use super::{trimmed, Importer};

/// Whether most figures and tables of a body move to the top of a page, which is LaTeX's way
/// unless `[h]` or `[H]` asks for the place where they are written. One answer for all of them: a
/// document of decker has no other.
pub(super) fn float(body: &[Node]) -> bool {
    let floats = find_all(body, &|node| {
        node.as_environment().is_some_and(|one| matches!(one.name.trim_end_matches('*'), "figure" | "table"))
    });
    let here = |node: &&Node| {
        let places = node.as_environment().and_then(|one| one.arguments.first()).and_then(|one| one.value.as_deref());
        // `figure*` never stands where it is written.
        let whole = node.as_environment().is_some_and(|one| one.name.ends_with('*'));
        !whole && places.is_some_and(|places| trimmed(places).contains(['h', 'H']))
    };
    let kept = floats.iter().filter(|node| here(node)).count();
    kept * 2 < floats.len()
}

/// Where a figure or a table asks to stand, when it leaves LaTeX no choice: `[p]`, `[b]`, `[!t]`. Several letters are
/// what most documents write everywhere, which the layout says once for all.
fn place_of(environment: &Environment) -> Option<FloatPlace> {
    let places = trimmed(environment.arguments.first()?.value.as_deref()?);
    match places.trim_matches('!') {
        "p" => Some(FloatPlace::Page),
        "b" => Some(FloatPlace::Bottom),
        "t" => Some(FloatPlace::Top),
        _ => None,
    }
}

/// A width LaTeX gives as a share of the line, `0.6\linewidth`, `\textwidth` (all of it), `.5\columnwidth`. The
/// whole width is said too: a picture without a width has its own size, which may be smaller.
fn share_of_line(width: &str) -> Option<f64> {
    let units = ["linewidth", "textwidth", "columnwidth", "hsize"];
    let share = width.trim().split('\\').next().unwrap_or_default().trim();
    let share = match (units.iter().any(|unit| width.contains(unit)), share.is_empty()) {
        (true, true) => 1.0,
        (true, false) => share.parse::<f64>().ok()?,
        (false, _) => return None,
    };
    (share > 0.0).then_some(share.min(1.0))
}

/// Whether panels are as decker sets them without being told: of the same width, and filling one line together.
fn are_alike(pictures: &[Picture]) -> bool {
    let widths: Vec<f64> = pictures.iter().filter_map(|picture| picture.width).collect();
    let first = widths.first().copied().unwrap_or_default();
    let total: f64 = widths.iter().sum();
    widths.iter().all(|width| (width - first).abs() < 0.01) && (0.88..=1.01).contains(&total)
}

impl Importer<'_> {
    /// A figure: its pictures (each `subfigure` one, with its own caption), and the
    /// caption and the label of the whole.
    pub(super) fn figure(&mut self, environment: &Environment, inside: &mut Inside) {
        let mut figure = Figure::default();
        let mut caption = None;
        let mut label = None;
        for node in &flattened(&environment.body) {
            if let Some(panel) =
                node.as_environment().filter(|inner| matches!(inner.name.as_str(), "subfigure" | "minipage"))
            {
                figure.pictures.extend(self.panel(panel));
            } else if let Some(panel) = node.as_command().filter(|inner| is_panel(&inner.name)) {
                figure.pictures.extend(self.panel_command(panel));
            } else if node.is_command("caption") {
                let text = node.as_command().and_then(|command| command.mandatory(0)).unwrap_or_default();
                caption = Some(self.text(text));
                // A label may be written inside the caption: `\caption{… \label{fig:a}}`.
                label = label.or_else(|| text.iter().find_map(label_of));
            } else if let Some(name) = label_of(node) {
                label = Some(name);
            } else {
                // Pictures put straight in the figure, alone or inside `\centering{…}`
                // and the like.
                let found = find_all(std::slice::from_ref(node), &|inner| inner.is_command("includegraphics"));
                for picture in found.iter().filter_map(|found| found.as_command()) {
                    let (picture, width) = self.picture(picture);
                    figure.width = figure.width.or(width);
                    figure.pictures.push(Picture { width, ..picture });
                }
            }
        }
        if figure.pictures.is_empty() {
            figure.pictures.extend(self.drawn(environment));
        }
        if figure.pictures.is_empty() {
            let message = "A figure without a readable picture was left out.";
            let span = environment.body.first().map_or(decker_tex::Span::new(0, 0), |node| node.span);
            return self.report("latex.figure", span, message.to_string());
        }
        // Panels share the width of the figure: the width of each is not that of all.
        if figure.pictures.len() > 1 {
            figure.width = None;
        }
        if figure.pictures.len() < 2 || are_alike(&figure.pictures) {
            figure.pictures.iter_mut().for_each(|picture| picture.width = None);
        }
        figure.caption = caption.unwrap_or_default();
        self.add(BlockKind::Figure(figure), inside);
        if let Some((attrs, _)) = self.blocks.last_mut() {
            attrs.label = label;
            attrs.wide = environment.name.ends_with('*');
            attrs.place = place_of(environment);
        }
    }

    /// The pictures of one panel of a figure, the first with the caption and the label
    /// of the panel. They have the width of the panel, `\begin{subfigure}{0.4\linewidth}`, or a part of it.
    fn panel(&mut self, panel: &Environment) -> Vec<Picture> {
        let found = find_all(&panel.body, &|node| node.is_command("includegraphics"));
        let mut pictures: Vec<Picture> =
            found.iter().filter_map(|node| node.as_command()).map(|command| self.picture(command).0).collect();
        // The width is the last of what the environment is given: a place and a height may come before it.
        let given = panel.arguments.last().and_then(|argument| argument.value.as_deref());
        let width = given.and_then(|width| share_of_line(&width.iter().map(written).collect::<String>()));
        let part = width.map(|width| width / pictures.len().max(1) as f64);
        pictures.iter_mut().for_each(|picture| picture.width = part);
        let caption = panel.body.iter().find(|node| node.is_command("caption")).and_then(Node::as_command);
        let caption = caption.and_then(|command| command.mandatory(0)).unwrap_or_default();
        if let Some(first) = pictures.first_mut() {
            first.caption = self.text(caption);
            // The label of the panel, beside its caption or inside it.
            first.label = panel.body.iter().find_map(label_of).or_else(|| caption.iter().find_map(label_of));
        }
        pictures
    }

    /// The pictures of a panel written as a command, `\subfloat[Calm.\label{fig:a}]{…}` or
    /// `\subcaptionbox{Calm.}{…}`, the first with the caption and the label.
    fn panel_command(&mut self, panel: &Command) -> Vec<Picture> {
        let words = panel.arguments.split_last().map(|(_, before)| before).unwrap_or_default();
        // The last given: a first one is the caption for the list of figures.
        let given = |argument: &&decker_tex::Argument| argument.value.is_some();
        let caption = match panel.name.as_str() {
            "subcaptionbox" => panel.mandatory(0),
            _ => words.iter().rev().find(given).and_then(|argument| argument.value.as_deref()),
        };
        let caption = caption.unwrap_or_default();
        let holds = panel.arguments.last().and_then(|argument| argument.value.as_deref()).unwrap_or_default();
        let found = find_all(holds, &|node| node.is_command("includegraphics"));
        let mut pictures: Vec<Picture> =
            found.iter().filter_map(|node| node.as_command()).map(|command| self.sized(command)).collect();
        if let Some(first) = pictures.first_mut() {
            first.caption = self.text(caption);
            first.label = caption.iter().chain(holds).find_map(label_of);
        }
        pictures
    }

    /// The picture of a figure drawn in LaTeX itself. Its source goes to a file that LaTeX can
    /// typeset alone, and the figure shows the PDF it gives: missing until it is made, which is
    /// said. `None` when the figure holds no drawing.
    fn drawn(&mut self, environment: &Environment) -> Option<Picture> {
        let found = find_all(&environment.body, &|node| {
            node.as_environment().is_some_and(|inner| super::blocks::is_drawing(&inner.name))
        });
        let node = found.first()?;
        let rank = self.drawings.len() + 1;
        // What the preamble loads and defines is needed to draw.
        let preamble = self.source.split_once("\\begin{document}").map_or("", |(preamble, _)| preamble);
        let preamble = preamble
            .split_once("\\documentclass")
            .map_or(preamble, |(_, rest)| rest.split_once('}').map_or("", |(_, rest)| rest));
        let source = format!(
            "\\documentclass{{standalone}}\n{}\n\\begin{{document}}\n{}\n\\end{{document}}\n",
            preamble.trim(),
            node.span.slice(self.source)
        );
        self.drawings.push((format!("drawings/drawing-{rank}.tex"), source));
        let message = format!(
            "A figure is a LaTeX drawing. To show it, typeset drawings/drawing-{rank}.tex with LaTeX into \
             drawings/drawing-{rank}.pdf."
        );
        self.report("latex.drawing", node.span, message);
        Some(Picture { source: format!("drawings/drawing-{rank}.pdf"), ..Picture::default() })
    }

    /// A drawing in LaTeX's own words outside a figure: kept as it is for the LaTeX export, with
    /// a note on the page in its place.
    pub(super) fn drawing(&mut self, node: &Node, inside: &mut Inside) {
        let typst =
            "#block(width: 100%, inset: 8pt, stroke: 0.5pt + gray)[A drawing in LaTeX, kept for the LaTeX export.]";
        let raw = Raw { typst: typst.to_string(), latex: node.span.slice(self.source).to_string(), ..Raw::default() };
        self.add(BlockKind::Raw(raw), inside);
        let message = "A LaTeX drawing is kept for the LaTeX export: the page shows a note in its place.";
        self.report("latex.drawing", node.span, message.to_string());
    }

    /// A picture that is a panel by itself, with its width.
    fn sized(&mut self, command: &Command) -> Picture {
        let (picture, width) = self.picture(command);
        Picture { width, ..picture }
    }

    /// One `\includegraphics[width=0.6\linewidth]{file}`: the picture, and its width
    /// as a share of the text's when the options give one.
    fn picture(&mut self, command: &Command) -> (Picture, Option<f64>) {
        let named = trimmed(command.mandatory(0).unwrap_or_default());
        // TeX reads the end of a line as a space.
        let named = named.split_whitespace().collect::<Vec<_>>().join(" ");
        let source = self.find_picture(&named).unwrap_or_else(|| named.trim_start_matches("./").to_string());
        let source = self.readable_picture(source, command);
        // The options with their commands (`\linewidth`) written out: the text alone
        // would lose the unit.
        let options: String = command.optional(0).unwrap_or_default().iter().map(written).collect();
        let width = options.split(',').find_map(|option| {
            let (key, value) = option.split_once('=')?;
            if key.trim() != "width" {
                return None;
            }
            share_of_line(value)
        });
        (Picture { source, ..Picture::default() }, width)
    }

    /// The file of a picture the source names: beside the source, or in one of the
    /// folders of `\graphicspath`. `None` when it is in none of them.
    fn find_picture(&self, named: &str) -> Option<String> {
        let beside = (self.beside.picture)(named);
        beside.or_else(|| {
            self.picture_folders.iter().find_map(|folder| (self.beside.picture)(&format!("{folder}{named}")))
        })
    }

    /// The picture a figure shows, from the file the source names, which is noted to be
    /// copied. Typst cannot read an EPS or PostScript picture, and a document that
    /// shows one cannot be typeset at all: the same picture in PDF or PNG beside it is
    /// taken instead when there is one. Otherwise the EPS file is copied, the figure
    /// shows the PDF it is to be converted to (missing until then, which only that
    /// figure suffers from), and it is said.
    fn readable_picture(&mut self, source: String, command: &Command) -> String {
        let Some(stem) = postscript_stem(&source) else {
            self.pictures.push(source.clone());
            return source;
        };
        let converted = (self.beside.picture)(&stem).filter(|found| postscript_stem(found).is_none());
        if let Some(converted) = converted {
            self.pictures.push(converted.clone());
            return converted;
        }
        self.pictures.push(source.clone());
        let pdf = format!("{stem}.pdf");
        let message = format!("The picture {source} is in PostScript, which Typst cannot show. Convert it to {pdf}.");
        // The name of the file is the last argument; the optional ones may be left out.
        let span = command.arguments.last().map_or(decker_tex::Span::new(0, 0), |argument| argument.span);
        self.report("latex.postscript-picture", span, message);
        pdf
    }

    /// A `table` environment: the caption, the label, and the `tabular` inside.
    pub(super) fn table_float(&mut self, environment: &Environment, node: &Node, inside: &mut Inside) {
        let captions = find_all(&environment.body, &|inner| inner.is_command("caption"));
        let caption = captions.first().and_then(|found| found.as_command()).and_then(|command| command.mandatory(0));
        let caption = caption.map(|nodes| self.text(nodes)).unwrap_or_default();
        let tabulars = find_all(&environment.body, &|inner| {
            inner
                .as_environment()
                .is_some_and(|inner| matches!(inner.name.as_str(), "tabular" | "tabular*" | "tabularx" | "longtable"))
        });
        let Some(tabular) = tabulars.first().and_then(|found| found.as_environment()) else {
            let message = "A table without a tabular was left out.";
            return self.report("latex.table", node.span, message.to_string());
        };
        self.tabular(tabular, Some(caption), inside);
        let label =
            find_all(&environment.body, &|inner| label_of(inner).is_some()).first().and_then(|found| label_of(found));
        if let Some((attrs, _)) = self.blocks.last_mut() {
            attrs.label = label;
            attrs.wide = environment.name.ends_with('*');
            attrs.place = place_of(environment);
        }
    }

    /// A `longtable`: a table with its caption, its label and the rows repeated on each page inside.
    /// The rows of the first page (`\endfirsthead`), or else of each (`\endhead`), are the header;
    /// those of the foot say "continued" and are left out.
    pub(super) fn long_table(&mut self, environment: &Environment, inside: &mut Inside) {
        let ends = ["endfirsthead", "endhead", "endfoot", "endlastfoot"];
        let mut parts: Vec<(&str, Vec<Node>)> = Vec::new();
        let mut rows: Vec<Node> = Vec::new();
        // A caption is written as a row: the `\\` after it ends nothing else.
        let (mut caption, mut label, mut captioned) = (None, None, false);
        for node in &environment.body {
            let end = ends.into_iter().find(|name| node.is_command(name));
            if let Some(end) = end {
                parts.push((end, std::mem::take(&mut rows)));
            } else if let Some(command) = node.as_command().filter(|command| command.name == "caption") {
                let text = command.mandatory(0).unwrap_or_default();
                label = label.or_else(|| text.iter().find_map(label_of));
                // The next ones say "Table 1, continued".
                if caption.is_none() {
                    caption = Some(self.text(text));
                }
                captioned = true;
            } else if let Some(name) = label_of(node) {
                label = label.or(Some(name));
            } else if captioned && node.is_command("\\") {
                captioned = false;
            } else {
                rows.push(node.clone());
            }
        }
        let header = parts.iter().find(|(end, _)| *end == "endfirsthead");
        let header = header.or_else(|| parts.iter().find(|(end, _)| *end == "endhead"));
        let mut body = header.map(|(_, rows)| rows.clone()).unwrap_or_default();
        body.extend(rows);
        self.tabular(&Environment { body, ..environment.clone() }, caption, inside);
        if let Some((attrs, _)) = self.blocks.last_mut() {
            attrs.label = label;
        }
    }

    /// A `tabular`: rows cut at `\\`, cells at `&`. The rules (`\hline`, `\toprule`)
    /// are not kept, but the first one inside the table tells where the header ends.
    pub(super) fn tabular(&mut self, tabular: &Environment, caption: Option<Text>, inside: &mut Inside) {
        // The columns are the last argument: `\begin{tabular}{lcr}`, `{tabularx}{w}{lX}`.
        let spec = tabular.arguments.iter().rev().find_map(|argument| argument.value.as_deref()).map(trimmed);
        let mut columns = columns(&spec.unwrap_or_default());
        let mut table = Table { caption: caption.unwrap_or_default(), ..Table::default() };
        let mut header = None;
        for row in tabular.body.split(|node| node.is_command("\\")) {
            // A rule before the cells of a row, once rows are read, ends the header.
            let ruled = row.iter().any(is_rule);
            if ruled && !table.rows.is_empty() && header.is_none() {
                header = Some(table.rows.len());
            }
            let cells: Vec<&[Node]> = row.split(|node| matches!(node.kind, NodeKind::AlignmentTab)).collect();
            let blank = cells.iter().all(|cell| cell.iter().all(|node| is_rule(node) || node.text().trim().is_empty()));
            if !blank {
                let row = self.row(&cells, table.rows.len(), &mut table.merges);
                table.rows.push(row);
            }
        }
        // Every row as long as the longest, and a column for each cell.
        let width = Table::width(table.rows.len(), table.rows.iter().map(Vec::len).max().unwrap_or(0));
        for row in &mut table.rows {
            row.resize(width, Text::new());
        }
        columns.resize(width, Column::default());
        table.columns = columns;
        table.header_rows = header.filter(|rows| *rows < table.rows.len()).unwrap_or(0);
        self.add(BlockKind::Table(table.settled()), inside);
    }

    /// The cells of one row. `\multicolumn{2}{c}{…}` takes two columns: the cell, an
    /// empty one beside it, and a merge that says so.
    fn row(&mut self, cells: &[&[Node]], rank: usize, merges: &mut Vec<Merge>) -> Vec<Text> {
        let mut row = Vec::new();
        for cell in cells {
            let kept: Vec<Node> = cell.iter().filter(|node| !is_rule(node)).cloned().collect();
            let multicolumn = kept.iter().find(|node| node.is_command("multicolumn")).and_then(Node::as_command);
            let Some(multicolumn) = multicolumn else {
                if let Some(rows) = kept.iter().find_map(multirow) {
                    merges.push(Merge { row: rank, column: row.len(), rows, columns: 1 });
                }
                row.push(self.text(&kept));
                continue;
            };
            let span = multicolumn.mandatory_text(0).and_then(|count| count.trim().parse::<usize>().ok()).unwrap_or(1);
            let span = Table::width(1, span);
            if span > 1 {
                merges.push(Merge { row: rank, column: row.len(), rows: 1, columns: span });
            }
            row.push(self.text(multicolumn.mandatory(2).unwrap_or_default()));
            row.resize(row.len() + span - 1, Text::new());
        }
        row
    }

    /// A listing of code: what an environment such as `lstlisting` or `verbatim`
    /// holds, as it is written.
    pub(super) fn code(&mut self, environment: &Environment, inside: &mut Inside) {
        let source: String = environment
            .body
            .iter()
            .map(|node| match &node.kind {
                NodeKind::Verbatim(text) => text.clone(),
                _ => node.text(),
            })
            .collect();
        // `[language=Python, caption={…}]`, or `{python}` for `minted`.
        let options = key_values(environment.optional(0).unwrap_or_default());
        let option = |name: &str| options.iter().find(|(key, _)| key == name).map(|(_, value)| value.clone());
        let language = match environment.name.as_str() {
            "minted" => environment.arguments.iter().rev().find_map(|argument| argument.value.as_deref()).map(trimmed),
            _ => option("language"),
        };
        // `[Sharp]C`, `[ANSI]C`: the dialect of a language, in the way of the package.
        let language = language.map(|name| match name.split_once(']') {
            Some(("[Sharp", "C")) => "csharp".to_string(),
            Some((_, plain)) => plain.to_string(),
            None => name,
        });
        self.verbatim(&source, &language.unwrap_or_default().to_lowercase(), inside);
        if let Some((attrs, BlockKind::Code(code))) = self.blocks.last_mut() {
            code.caption = option("caption").map(|caption| Text::plain(&caption)).unwrap_or_default();
            attrs.label = option("label").map(|label| label.trim().to_string());
        }
    }

    /// Text kept as it is written, as a listing of code.
    pub(super) fn verbatim(&mut self, source: &str, language: &str, inside: &mut Inside) {
        let source = source.trim_matches('\n').to_string();
        self.add(BlockKind::Code(Code { source, language: language.to_string(), caption: Text::new() }), inside);
    }
}

/// Whether a command is a panel of a figure, of `subfig`, `subfigure` or `subcaption`.
fn is_panel(name: &str) -> bool {
    matches!(name, "subfloat" | "subfigure" | "subcaptionbox")
}

/// The folders `\graphicspath{{images/}{plots/}}` names in the preamble, each ending
/// with `/` and without a `./` before it.
pub(super) fn picture_folders(preamble: &[Node]) -> Vec<String> {
    let mut folders = Vec::new();
    for found in find_all(preamble, &|node| node.is_command("graphicspath")) {
        let argument = found.as_command().and_then(|command| command.mandatory(0)).unwrap_or_default();
        for folder in argument.iter().filter(|node| matches!(node.kind, NodeKind::Group(_))) {
            let name = trimmed(std::slice::from_ref(folder));
            let name = name.trim_start_matches("./").trim_end_matches('/');
            if !name.is_empty() {
                folders.push(format!("{name}/"));
            }
        }
    }
    folders
}

/// The environments that only place or size what a figure holds.
const PLACING: [&str; 7] = ["center", "flushleft", "flushright", "small", "footnotesize", "scriptsize", "tiny"];

/// The nodes of a figure, with what only places them gone through: the caption and the
/// label of `\begin{center}…\caption{…}\label{…}\end{center}` are the figure's.
fn flattened(nodes: &[Node]) -> Vec<Node> {
    let mut out = Vec::new();
    for node in nodes {
        match &node.kind {
            NodeKind::Group(inner) => out.extend(flattened(inner)),
            NodeKind::Environment(inner) if PLACING.contains(&inner.name.as_str()) => {
                out.extend(flattened(&inner.body))
            }
            _ => out.push(node.clone()),
        }
    }
    out
}

/// The options `key=value, key={a, b}` of an environment, in order. A value in braces
/// is one value, commas included, and a name keeps its `_` (`label=lst:a_b`).
pub(super) fn key_values(nodes: &[Node]) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let (mut key, mut value, mut in_value) = (String::new(), String::new(), false);
    for node in nodes {
        let NodeKind::Text(text) = &node.kind else {
            let written = trimmed(std::slice::from_ref(node));
            if in_value {
                value.push_str(&written)
            } else {
                key.push_str(&written)
            }
            continue;
        };
        for character in text.chars() {
            match character {
                ',' => {
                    pairs.push((key.trim().to_string(), value.trim().to_string()));
                    (key, value, in_value) = (String::new(), String::new(), false);
                }
                '=' if !in_value => in_value = true,
                _ if in_value => value.push(character),
                _ => key.push(character),
            }
        }
    }
    pairs.push((key.trim().to_string(), value.trim().to_string()));
    pairs.retain(|(key, _)| !key.is_empty());
    pairs
}

/// The name of a PostScript picture (`plot.eps`, `plot.ps`) without its extension;
/// `None` for a picture of another kind.
fn postscript_stem(file: &str) -> Option<String> {
    let (stem, extension) = file.rsplit_once('.')?;
    let postscript = extension.eq_ignore_ascii_case("eps") || extension.eq_ignore_ascii_case("ps");
    postscript.then(|| stem.to_string())
}

/// The rows a `\multirow{2}{*}{…}` node takes, when it takes more than one.
fn multirow(node: &Node) -> Option<usize> {
    let command = node.as_command().filter(|command| command.name == "multirow")?;
    command.mandatory_text(0)?.trim().parse::<usize>().ok().filter(|rows| *rows > 1)
}

/// A node of an option as it is written in the source: its text, or its command.
fn written(node: &Node) -> String {
    match node.as_command() {
        Some(command) => format!("\\{}", command.name),
        None => node.text(),
    }
}

/// Whether a node draws a rule of a table (`\hline`, `\toprule`, `\cline{1-2}`).
fn is_rule(node: &Node) -> bool {
    let rules = ["hline", "toprule", "midrule", "bottomrule", "cline", "cmidrule", "hhline"];
    node.as_command().is_some_and(|command| rules.contains(&command.name.as_str()))
}

/// The columns a `tabular` declares: `l`, `c`, `r`, and the columns of paragraphs
/// (`p{3cm}`, `X`), which are set to the left. What is between the columns (`|`,
/// `@{…}`) is not kept.
fn columns(spec: &str) -> Vec<Column> {
    let mut columns = Vec::new();
    // How deep inside braces the reading is: the letters of `p{3cm}` are not columns.
    let mut depth = 0;
    for character in spec.chars() {
        match character {
            '{' => depth += 1,
            '}' => depth -= 1,
            'l' | 'p' | 'm' | 'b' | 'X' | 'L' if depth == 0 => columns.push(Column { align: Align::Left, width: None }),
            'c' | 'C' if depth == 0 => columns.push(Column { align: Align::Center, width: None }),
            'r' | 'R' | 'S' if depth == 0 => columns.push(Column { align: Align::Right, width: None }),
            _ => {}
        }
    }
    columns
}
