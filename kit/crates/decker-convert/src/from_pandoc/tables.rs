//! Tables, and the definition lists that look like their captions.
//!
//! decker reads pipe tables with a `|` at both ends of each row, and their caption after
//! them as `: Caption {#tab:x}`. Pandoc also takes the outer `|` as optional, and the
//! caption before or after the table, as `Table: Caption` or `: Caption`: these are
//! written as decker has them. Pandoc's other tables (grid tables, simple and multiline
//! tables) are kept as code, as they are written, and reported: they are to be redone as
//! pipe tables.
//!
//! A line starting with `:` after a term is a definition, not a caption: the term is
//! written in bold, and the definition as a paragraph after it.

use super::blocks::{indent_of, Pass};

impl Pass<'_, '_> {
    /// The table that starts at line `at`, with its caption written before it if there
    /// is one. Gives the line after the table and its caption, or `None` when no table
    /// starts there.
    pub(super) fn table(&mut self, at: usize) -> Option<usize> {
        let mut start = at;
        let caption = caption_of(self.lines[at]);
        if caption.is_some() {
            // A caption right after code, or after a table, is theirs: it is not written
            // before the table that may follow.
            let last = self.out.iter().rev().find(|line| !line.text.trim().is_empty());
            if last.is_some_and(|line| line.verbatim || line.text.trim_start().starts_with('|')) {
                return None;
            }
            start = at + 1 + self.lines[at + 1..].iter().take_while(|line| line.trim().is_empty()).count();
            if start >= self.lines.len() {
                return None;
            }
        }
        if self.is_pipe_table(start) {
            return Some(self.pipe_table(start, caption));
        }
        let kept = self.other_table(start)?;
        let message = "A grid or simple table is kept as code: decker reads only pipe tables.".to_string();
        self.importer.remark("pandoc.table", self.number(start), message);
        if let Some(caption) = caption {
            self.push(at, String::new());
            self.push(at, caption);
        }
        Some(kept)
    }

    /// Whether a pipe table starts at line `at`: a row, then a line of dashes with `|`.
    fn is_pipe_table(&self, at: usize) -> bool {
        let separator = self.lines.get(at + 1).map_or("", |line| line.trim());
        self.lines[at].contains('|')
            && separator.contains('|')
            && separator.contains('-')
            && separator.chars().all(|c| "|-: ".contains(c))
    }

    /// Writes the pipe table that starts at line `at`, each row between two `|`, then
    /// its caption: the one written before it, or the one after it.
    fn pipe_table(&mut self, at: usize, before: Option<String>) -> usize {
        let count = self.lines[at..].iter().take_while(|line| !line.trim().is_empty() && line.contains('|')).count();
        for index in at..at + count {
            let row = self.lines[index].trim();
            let opening = if row.starts_with('|') { "" } else { "| " };
            let closing = if row.ends_with('|') && !row.ends_with("\\|") { "" } else { " |" };
            self.push(index, format!("{opening}{row}{closing}"));
        }
        let mut next = at + count;
        let after = next + self.lines[next..].iter().take_while(|line| line.trim().is_empty()).count();
        let caption = match before {
            Some(caption) => Some(caption),
            None => match self.lines.get(after).and_then(|line| caption_of(line)) {
                Some(caption) => {
                    next = after + 1;
                    Some(caption)
                }
                None => None,
            },
        };
        if let Some(caption) = caption {
            self.push(at, String::new());
            self.push(at, caption);
        }
        next
    }

    /// Keeps as code a grid table, or a simple or multiline table, that starts at line
    /// `at`. Gives the line after it, or `None` when no such table starts there.
    fn other_table(&mut self, at: usize) -> Option<usize> {
        let line = self.lines[at].trim();
        let next = self.lines.get(at + 1).map_or("", |line| line.trim());
        let grid = line.starts_with("+-") || line.starts_with("+=");
        let simple = (is_dashes(next) && next.split_whitespace().count() > 1 && !line.is_empty())
            || (is_dashes(line) && !next.is_empty());
        if grid && line.chars().all(|c| "+-=: |".contains(c)) {
            let count = self.lines[at..].iter().take_while(|line| !line.trim().is_empty()).count();
            return Some(self.keep_code(at, at + count));
        }
        if !simple {
            return None;
        }
        // A multiline table, which starts with dashes, has empty lines between its rows:
        // it ends at dashes followed by an empty line.
        let end = if is_dashes(line) {
            let ends = |index: usize| {
                is_dashes(self.lines[index].trim())
                    && self.lines.get(index + 1).is_none_or(|line| line.trim().is_empty())
            };
            (at + 1..self.lines.len()).find(|index| ends(*index)).map_or(self.lines.len(), |index| index + 1)
        } else {
            at + self.lines[at..].iter().take_while(|line| !line.trim().is_empty()).count()
        };
        Some(self.keep_code(at, end))
    }

    /// Writes lines `from` to `to` as code, as they are; gives `to`.
    fn keep_code(&mut self, from: usize, to: usize) -> usize {
        let body: Vec<String> = self.lines[from..to].iter().map(|line| line.to_string()).collect();
        self.push_verbatim(from, "```".to_string());
        for (offset, line) in body.into_iter().enumerate() {
            self.push_verbatim(from + offset, line);
        }
        self.push_verbatim(to.saturating_sub(1), "```".to_string());
        to
    }

    /// A definition list at line `at`: a term, then lines starting with `:` or `~`. The
    /// term is written in bold, each definition as a paragraph. Gives the line after it,
    /// or `None` when the line is not a term.
    pub(super) fn definition_list(&mut self, at: usize) -> Option<usize> {
        let term = self.lines[at].trim();
        let blank = self.lines.get(at + 1).is_some_and(|line| line.trim().is_empty());
        let first = if blank { at + 2 } else { at + 1 };
        if term.starts_with(['|', '!', '#', '>', ':', '[', '$', '\\', '`'])
            || !self.lines.get(first).is_some_and(|line| definition_of(line).is_some())
        {
            return None;
        }
        let message = "Definition lists were converted to paragraphs with the term in bold.".to_string();
        self.importer.mention("definitions", "pandoc.definition-list", self.number(at), message);
        self.push(at, format!("**{term}**"));
        let mut next = first;
        while next < self.lines.len() {
            let line = self.lines[next];
            if let Some(definition) = definition_of(line) {
                self.push(next, String::new());
                self.push(next, definition.to_string());
            } else if line.trim().is_empty() {
                let goes_on =
                    self.lines.get(next + 1).is_some_and(|line| indent_of(line) >= 2 || definition_of(line).is_some());
                if !goes_on {
                    break;
                }
                self.push(next, String::new());
            } else if indent_of(line) >= 1 || !self.lines[next - 1].trim().is_empty() {
                self.push(next, line.trim().to_string());
            } else {
                break;
            }
            next += 1;
        }
        Some(next)
    }
}

/// The caption a line gives a table, `Table: Caption` or `: Caption`, as decker writes
/// it: `: Caption`.
fn caption_of(line: &str) -> Option<String> {
    let line = line.trim();
    let rest = line.strip_prefix("Table:").or_else(|| line.strip_prefix(':').filter(|rest| !rest.starts_with(':')))?;
    Some(format!(": {}", rest.trim()))
}

/// The definition a line gives, after `:` or `~` and spaces, indented by two spaces at
/// most.
fn definition_of(line: &str) -> Option<&str> {
    if indent_of(line) > 2 {
        return None;
    }
    let rest = line.trim_start().strip_prefix([':', '~'])?;
    rest.starts_with([' ', '\t']).then(|| rest.trim())
}

/// Whether a line is made of dashes, with spaces between groups of them.
fn is_dashes(line: &str) -> bool {
    line.contains("---") && line.chars().all(|c| c == '-' || c == ' ')
}
