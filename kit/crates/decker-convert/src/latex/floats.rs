//! Figures, tables and listings of code as LaTeX: what has a caption and a number.
//!
//! Pictures side by side, tables with merged cells and code need packages (`subcaption`,
//! `multirow`, `listings`…). Each function adds the ones it uses to `Writer::packages`, and the
//! preamble loads those only. The class of a journal may clash with one: its record says so.

use decker_doc::{Align, Block, Code, Diagnostic, Figure, Picture, Place, Table};
use decker_layout::{Counted, FloatPlace};

use super::blocks::label;
use super::letters::literate;
use super::Writer;

impl Writer<'_> {
    /// A figure: one picture, or several side by side with a caption each.
    pub(super) fn figure(&mut self, block: &Block, figure: &Figure) -> String {
        self.packages.insert("graphicx");
        // With a star the figure spans both columns of a page that has two.
        let environment = if block.attrs.wide { "figure*" } else { "figure" };
        let mut out = format!("\\begin{{{environment}}}[{}]\n  \\centering\n", self.places(block));
        let caption = self.caption(block, &figure.caption);
        let above = self.layout.caption(Counted::Figure.key()).above;
        if above {
            out.push_str(&caption);
        }
        let width = figure.width.unwrap_or(1.0);
        if let [picture] = figure.pictures.as_slice() {
            // A picture alone with no width keeps its own size, up to that of the text.
            let size = match figure.width {
                Some(share) => format!("width={}\\linewidth", number(share)),
                None => {
                    // `max width` is a key the `adjustbox` package adds.
                    self.packages.insert("adjustbox");
                    String::from("max width=\\linewidth")
                }
            };
            out.push_str(&format!("  {}\n", self.picture(block, picture, &size)));
            out.push_str(&self.credit(block, picture));
        } else {
            let shares = shares(figure, width);
            let clashes = self.layout.latex_class.journal().latex.not_loaded.iter().any(|name| name == "subcaption");
            if clashes {
                return self.lettered_panels(
                    block,
                    figure,
                    &shares,
                    (environment, if above { "" } else { &caption }),
                    out,
                );
            }
            self.packages.insert("subcaption");
            for (picture, (share, after)) in figure.pictures.iter().zip(&shares) {
                out.push_str(&format!("  \\begin{{subfigure}}{{{share}\\linewidth}}\n    \\centering\n"));
                out.push_str(&format!("    {}\n", self.picture(block, picture, "width=\\linewidth")));
                out.push_str(&self.credit(block, picture));
                let caption = self.text(&picture.caption, block.id);
                if !caption.is_empty() || picture.label.is_some() {
                    out.push_str(&format!("    \\caption{{{caption}}}"));
                    if let Some(label) = &picture.label {
                        out.push_str(&format!("\\label{{{label}}}"));
                    }
                    out.push('\n');
                }
                out.push_str(&format!("  \\end{{subfigure}}{after}\n"));
            }
        }
        if !above {
            out.push_str(&caption);
        }
        out.push_str(&format!("\\end{{{environment}}}"));
        self.turned(block, out)
    }

    /// Pictures side by side for a class that `subcaption` clashes with: each in a box, its
    /// letter and its caption written under it. `caption` is that of the figure when it is under them. The labels of the panels come after the
    /// caption, which gives the figure its number, and say it with the letter (`2b`).
    fn lettered_panels(
        &mut self,
        block: &Block,
        figure: &Figure,
        shares: &[(String, &str)],
        (environment, caption): (&str, &str),
        mut out: String,
    ) -> String {
        let mut labels = String::new();
        for ((picture, letter), (share, after)) in figure.pictures.iter().zip(('a'..='z').cycle()).zip(shares) {
            out.push_str(&format!("  \\begin{{minipage}}{{{share}\\linewidth}}\n    \\centering\n"));
            out.push_str(&format!("    {}\\\\\n", self.picture(block, picture, "width=\\linewidth")));
            out.push_str(&self.credit(block, picture));
            let caption = self.text(&picture.caption, block.id);
            out.push_str(&format!("    ({letter}) {caption}\n  \\end{{minipage}}{after}\n"));
            if let Some(label) = &picture.label {
                // `\@currentlabel` is what LaTeX keeps for the next `\label`.
                let number = format!("\\makeatletter\\edef\\@currentlabel{{\\thefigure {letter}}}\\makeatother");
                labels.push_str(&format!("  {{{number}\\label{{{label}}}}}\n"));
            }
        }
        out.push_str(caption);
        out.push_str(&labels);
        out.push_str(&format!("\\end{{{environment}}}"));
        self.turned(block, out)
    }

    /// The command that includes one picture, at a size.
    fn picture(&mut self, block: &Block, picture: &Picture, size: &str) -> String {
        if picture.source.to_lowercase().ends_with(".svg") {
            let message = format!("LaTeX does not support SVG pictures: {}. Convert it to PDF.", picture.source);
            let hint = "Convert the picture to PDF (with Inkscape, for example), then change the name in the \
             exported file.";
            self.diagnostics.push(Diagnostic::warning("latex.svg", Place::Block(block.id), message).with_hint(hint));
        }
        let mut options = vec![size.to_string()];
        if let Some(crop) = picture.crop {
            // `trim` cuts from the left, the bottom, the right and the top; `bp` is the
            // point of PDF, which is the point decker counts in.
            let sides = [crop.left, crop.bottom, crop.right, crop.top].map(|side| format!("{}bp", number(side)));
            options.push(format!("trim={}", sides.join(" ")));
            options.push(String::from("clip"));
        }
        format!("\\includegraphics[{}]{{{}}}", options.join(", "), picture.source)
    }

    /// The credit printed under a picture, on a line of its own, small; empty for none.
    fn credit(&mut self, block: &Block, picture: &Picture) -> String {
        let Some(credit) = crate::credits::shown(&self.document.meta, picture) else { return String::new() };
        format!("  \\par{{\\footnotesize {}\\par}}\n", self.text(&credit, block.id))
    }

    /// The caption and the label of a block that has a number; empty without either.
    fn caption(&mut self, block: &Block, caption: &decker_text::Text) -> String {
        let text = self.text(caption, block.id);
        if text.is_empty() && block.attrs.label.is_none() {
            return String::new();
        }
        format!("  \\caption{{{text}}}{}\n", label(&block.attrs))
    }

    /// Where LaTeX may put a figure or a table: what it says itself, or else what the layout says. In the layout, a
    /// place is a wish that leaves LaTeX the others, or a figure with no room there would wait for the end.
    fn places(&self, block: &Block) -> &'static str {
        match (block.attrs.place, self.layout.floats) {
            (Some(FloatPlace::Top), _) => "t",
            (Some(FloatPlace::Bottom), _) => "b",
            (Some(FloatPlace::Nearest), _) => "tb",
            (Some(FloatPlace::Page), _) => "p",
            (None, FloatPlace::Bottom) => "btp",
            (None, FloatPlace::Top | FloatPlace::Nearest | FloatPlace::Page) => "tbp",
            (Some(FloatPlace::Here), _) | (None, FloatPlace::Here) => "htbp",
        }
    }

    /// A block that the document turns on its side is put on a page of its own, turned.
    fn turned(&mut self, block: &Block, written: String) -> String {
        if !block.attrs.landscape {
            return written;
        }
        self.packages.insert("pdflscape");
        format!("\\begin{{landscape}}\n{written}\n\\end{{landscape}}")
    }

    /// A table, ruled as `booktabs` does: a line above, one under the header, one below.
    pub(super) fn table(&mut self, block: &Block, table: &Table) -> String {
        self.packages.insert("booktabs");
        if decker_typeset::is_long(table, block.attrs.wide, &self.layout) {
            if self.layout.page.columns == 1 {
                return self.long_table(block, table);
            }
            let message = "A table may be too long for a page: LaTeX does not continue it on the next one.";
            let hint = "Read its last rows in the PDF. If some are missing, make two tables of it.";
            let place = Place::Block(block.id);
            self.diagnostics.push(Diagnostic::warning("latex.long-table", place, message).with_hint(hint));
        }
        let environment = if block.attrs.wide { "table*" } else { "table" };
        let caption = self.caption(block, &table.caption);
        let above = self.layout.caption(Counted::Table.key()).above;
        let mut out = format!("\\begin{{{environment}}}[{}]\n  \\centering\n", self.places(block));
        if above {
            out.push_str(&caption);
        }
        let columns: Vec<String> = table.columns.iter().map(|column| self.column(column)).collect();
        out.push_str(&format!("  \\begin{{tabular}}{{{}}}\n    \\toprule\n", columns.concat()));
        for row in 0..table.rows.len() {
            out.push_str(&format!("    {} \\\\\n", self.row(block, table, row)));
            if row + 1 == table.header_rows && row + 1 < table.rows.len() {
                out.push_str("    \\midrule\n");
            }
        }
        out.push_str("    \\bottomrule\n  \\end{tabular}\n");
        if !above {
            out.push_str(&caption);
        }
        out.push_str(&format!("\\end{{{environment}}}"));
        self.turned(block, out)
    }

    /// A table that goes on the next page, under its header: a float (`table`) does not. The package
    /// works in one column only.
    fn long_table(&mut self, block: &Block, table: &Table) -> String {
        self.packages.insert("longtable");
        let caption = self.caption(block, &table.caption);
        // In this environment, a caption is a row.
        let caption = if caption.is_empty() { caption } else { format!("  {} \\\\\n", caption.trim()) };
        let above = self.layout.caption(Counted::Table.key()).above;
        let columns: Vec<String> = table.columns.iter().map(|column| self.column(column)).collect();
        let rows: Vec<String> =
            (0..table.rows.len()).map(|row| format!("  {} \\\\\n", self.row(block, table, row))).collect();
        let (header, rest) = rows.split_at(table.header_rows.min(rows.len()));
        let header = match header {
            [] => String::from("  \\toprule\n"),
            header => format!("  \\toprule\n{}  \\midrule\n", header.concat()),
        };
        let mut out = format!("\\begin{{longtable}}{{{}}}\n", columns.concat());
        if above && !caption.is_empty() {
            // The caption is over the first page of the table only.
            out.push_str(&format!("{caption}{header}  \\endfirsthead\n"));
        }
        out.push_str(&format!("{header}  \\endhead\n  \\bottomrule\n  \\endfoot\n{}", rest.concat()));
        if !above && !caption.is_empty() {
            // Under the last page only, below its rule.
            out = out.replacen("  \\endfoot\n", &format!("  \\endfoot\n  \\bottomrule\n{caption}  \\endlastfoot\n"), 1);
        }
        out.push_str("\\end{longtable}");
        self.turned(block, out)
    }

    /// What `tabular` is told of a column: `l`, `c`, `r`, or a paragraph of a width.
    fn column(&mut self, column: &decker_doc::Column) -> String {
        let Some(width) = column.width else {
            return String::from(letter(column.align));
        };
        // `p{…}` is a column of paragraphs; the `array` package lets it be told how
        // their lines are set.
        self.packages.insert("array");
        let set = match column.align {
            Align::Left => "\\raggedright",
            Align::Center => "\\centering",
            Align::Right => "\\raggedleft",
        };
        format!(">{{{set}\\arraybackslash}}p{{{}\\linewidth}}", number(width))
    }

    /// One row of a table: its cells joined by `&`. A cell that spans columns is a
    /// `\multicolumn`, one that spans rows a `\multirow`; the cells they cover are left
    /// empty or left out.
    fn row(&mut self, block: &Block, table: &Table, row: usize) -> String {
        let mut cells = Vec::new();
        let mut column = 0;
        while column < table.columns.len() {
            let merge = table.merge_at(row, column).copied();
            let (columns, rows) = merge.map_or((1, 1), |merge| (merge.columns.max(1), merge.rows.max(1)));
            // Only the first cell of a merge has its text; the rows below it are empty.
            let first = merge.is_none_or(|merge| merge.row == row);
            let mut cell = match (first, table.cell(row, column)) {
                (true, Some(text)) => self.text(text, block.id),
                _ => String::new(),
            };
            if first && rows > 1 {
                self.packages.insert("multirow");
                cell = format!("\\multirow{{{rows}}}{{*}}{{{cell}}}");
            }
            if columns > 1 {
                let align = table.columns.get(column).map_or('l', |column| letter(column.align));
                cell = format!("\\multicolumn{{{columns}}}{{{align}}}{{{cell}}}");
            }
            cells.push(cell);
            column += columns;
        }
        cells.join(" & ")
    }

    /// A listing of code, for the `listings` package.
    pub(super) fn code(&mut self, block: &Block, code: &Code) -> String {
        self.packages.insert("listings");
        let mut options = Vec::new();
        if let Some(language) = listings_language(&code.language) {
            options.push(format!("language={language}"));
        }
        let caption = self.text(&code.caption, block.id);
        if !caption.is_empty() {
            // The braces keep a comma or a bracket of the caption out of the options.
            options.push(format!("caption={{{caption}}}"));
        }
        if let Some(label) = &block.attrs.label {
            options.push(format!("label={{{label}}}"));
        }
        let (letters, beyond) = literate(&code.source, self.engine);
        self.beyond.extend(beyond);
        if !letters.is_empty() {
            options.push(letters);
        }
        let options = if options.is_empty() { String::new() } else { format!("[{}]", options.join(", ")) };
        format!("\\begin{{lstlisting}}{options}\n{}\n\\end{{lstlisting}}", code.source.trim_end_matches('\n'))
    }
}

/// The letter of an alignment for `tabular`.
fn letter(align: Align) -> char {
    match align {
        Align::Left => 'l',
        Align::Center => 'c',
        Align::Right => 'r',
    }
}

/// The width of each panel of a figure of this width, as a share of the text's, and what comes after it.
fn shares(figure: &Figure, width: f64) -> Vec<(String, &'static str)> {
    let Some(rows) = figure.panel_rows() else {
        // They share the width of the figure, with a little air between them.
        let share = number(width * 0.98 / figure.pictures.len().max(1) as f64);
        return figure.pictures.iter().map(|_| (share.clone(), "\\hfill")).collect();
    };
    let row = |row: Vec<f64>| {
        let last = row.len() - 1;
        let panel = move |(rank, share): (usize, f64)| {
            // The air between two panels is taken from them, as on decker's pages.
            let share = number(width * (share * (1.0 + PANEL_GAP) - PANEL_GAP));
            (share, if rank == last { "\\par\\medskip" } else { "\\hspace{0.02\\linewidth}" })
        };
        row.into_iter().enumerate().map(panel).collect::<Vec<_>>()
    };
    let mut shares: Vec<_> = rows.into_iter().flat_map(row).collect();
    // The caption comes after the last: it has its own space.
    if let Some((_, after)) = shares.last_mut() {
        *after = "";
    }
    shares
}

/// What is left between two panels, as a share of the figure's width: a little more than the space printed, or
/// LaTeX, which rounds, would put the last panel of a full row under the others.
const PANEL_GAP: f64 = 0.022;

/// A number without the zeros a computer adds: `0.5`, `12`, `0.327`.
pub(super) fn number(value: f64) -> String {
    let rounded = format!("{value:.3}");
    rounded.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The name `listings` knows a language by; `None` for one it does not know, which is
/// then printed without colors.
fn listings_language(language: &str) -> Option<&'static str> {
    let known = match language.to_lowercase().as_str() {
        "python" | "py" => "Python",
        "c" => "C",
        "cpp" | "c++" => "C++",
        "java" => "Java",
        "fortran" | "f90" => "Fortran",
        "matlab" => "Matlab",
        "octave" => "Octave",
        "bash" | "sh" | "shell" => "bash",
        "r" => "R",
        "sql" => "SQL",
        "html" => "HTML",
        "xml" => "XML",
        "tex" | "latex" => "TeX",
        "haskell" => "Haskell",
        "lua" => "Lua",
        "perl" => "Perl",
        "ruby" => "Ruby",
        "make" | "makefile" => "make",
        _ => return None,
    };
    Some(known)
}
