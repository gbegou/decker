//! Editing a written document: what typing, Enter, Backspace, a style
//! button or a block menu do to its blocks. Positions are a block and a
//! character offset in its text (`Block::text`), as the typeset page's
//! geometry gives them.

use serde::{Deserialize, Serialize};

use super::{Block, BlockKind, Paper};
use crate::model::{Paragraph, Revision, RevisionKind, Run};
use crate::text::{self, StyleChange, StyleInfo};

/// A place in the document's text.
/// An occurrence of a searched text: a block and offsets in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub block: u64,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pos {
    pub block: u64,
    pub offset: usize,
}

impl Pos {
    pub fn new(block: u64, offset: usize) -> Self {
        Self { block, offset }
    }
}

/// What a block is turned into by the style menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    Paragraph,
    Heading {
        level: u8,
    },
    ListItem {
        ordered: bool,
    },
    Equation,
    /// A theorem-like block of that kind (`lemma`).
    Theorem {
        kind: String,
    },
    /// A quotation set off from the text.
    Quote,
    /// A paragraph in a style of the document's own.
    Styled {
        style: String,
    },
}

/// The text of a block, to edit: styled runs, or a source string.
enum Body<'a> {
    Runs(&'a mut Vec<Run>),
    Source(&'a mut String),
}

fn body(kind: &mut BlockKind) -> Body<'_> {
    match kind {
        BlockKind::Heading { runs, .. }
        | BlockKind::ListItem { runs, .. }
        | BlockKind::Theorem { runs, .. }
        | BlockKind::Quote { runs }
        | BlockKind::Styled { runs, .. } => Body::Runs(runs),
        BlockKind::Paragraph(p) => Body::Runs(&mut p.runs),
        BlockKind::Figure { caption, .. } | BlockKind::Table { caption, .. } | BlockKind::Code { caption, .. } => {
            Body::Runs(caption)
        }
        BlockKind::Equation { source, .. } => Body::Source(source),
        BlockKind::Raw { typst, .. } => Body::Source(typst),
    }
}

/// The runs of the piece of a block's text that holds `offset` (see
/// [`Block::pieces`]), with the offset in them; none for a source.
fn runs_at(block: &mut Block, offset: usize) -> Option<(&mut Vec<Run>, usize)> {
    let (k, start, len) = block.piece_at(offset);
    let local = offset.saturating_sub(start).min(len);
    if matches!(block.kind, BlockKind::Table { .. }) {
        let BlockKind::Table { rows, caption, .. } = &mut block.kind else { return None };
        return match k {
            0 => Some((caption, local)),
            _ => rows.iter_mut().flatten().nth(k - 1).map(|cell| (cell, local)),
        };
    }
    if matches!(&block.kind, BlockKind::Figure { panels, .. } if !panels.is_empty()) {
        let BlockKind::Figure { panels, caption, .. } = &mut block.kind else { return None };
        return match k {
            0 => Some((caption, local)),
            _ => panels.get_mut(k - 1).map(|p| (&mut p.caption, local)),
        };
    }
    match body(&mut block.kind) {
        Body::Runs(runs) => Some((runs, local)),
        Body::Source(_) => None,
    }
}

/// The runs of piece `k` of a block's text.
fn piece_runs(block: &Block, k: usize) -> Option<&[Run]> {
    match &block.kind {
        BlockKind::Table { rows, .. } if k > 0 => rows.iter().flatten().nth(k - 1).map(Vec::as_slice),
        BlockKind::Figure { panels, .. } if k > 0 => panels.get(k - 1).map(|p| p.caption.as_slice()),
        _ => block.runs(),
    }
}

/// Calls `f` with the part of each piece of a block's styled text that
/// lies between two offsets of its text: the runs and the offsets in them.
fn each_part(block: &mut Block, from: usize, to: usize, mut f: impl FnMut(&mut Vec<Run>, usize, usize)) {
    let pieces = block.pieces();
    let mut part = |runs: &mut Vec<Run>, (start, len): (usize, usize)| {
        let (x, y) = (from.saturating_sub(start).min(len), to.saturating_sub(start).min(len));
        if x < y {
            f(runs, x, y);
        }
    };
    match &mut block.kind {
        BlockKind::Table { rows, caption, .. } => {
            part(caption, pieces[0]);
            for (cell, piece) in rows.iter_mut().flatten().zip(pieces.into_iter().skip(1)) {
                part(cell, piece);
            }
        }
        BlockKind::Figure { caption, panels, .. } => {
            part(caption, pieces[0]);
            for (panel, piece) in panels.iter_mut().zip(pieces.into_iter().skip(1)) {
                part(&mut panel.caption, piece);
            }
        }
        kind => {
            if let Body::Runs(runs) = body(kind) {
                part(runs, pieces[0]);
            }
        }
    }
}

/// Removes the text of a block between two offsets; what stands between
/// two cells of a table stays.
fn cut(block: &mut Block, from: usize, to: usize) {
    if let Body::Source(source) = body(&mut block.kind) {
        let (x, y) = (byte_at(source, from), byte_at(source, to));
        source.replace_range(x..y, "");
        return;
    }
    each_part(block, from, to, |runs, x, y| {
        with_runs(runs, |p| text::delete(p, x, y));
    });
}

/// A copied block as lines of text, for the cells of a table.
fn lines_of(kind: &BlockKind) -> String {
    match kind {
        BlockKind::Table { rows, .. } => {
            let cell = |c: &Vec<Run>| c.iter().map(|r| r.text.as_str()).collect::<String>();
            rows.iter().map(|row| row.iter().map(cell).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n")
        }
        kind => Block { id: 0, kind: kind.clone() }.text(),
    }
}

/// Text that flows from one block into the next: Backspace at its start
/// joins it to the block before.
fn flows(kind: &BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Heading { .. }
            | BlockKind::ListItem { .. }
            | BlockKind::Paragraph(_)
            | BlockKind::Theorem { .. }
            | BlockKind::Quote { .. }
            | BlockKind::Styled { .. }
    )
}

fn byte_at(s: &str, chars: usize) -> usize {
    s.char_indices().nth(chars).map(|(b, _)| b).unwrap_or(s.len())
}

/// Runs as the one paragraph the text functions work on, and back.
fn with_runs<T>(runs: &mut Vec<Run>, f: impl FnOnce(&mut Vec<Paragraph>) -> T) -> T {
    let mut paragraphs = vec![Paragraph { runs: std::mem::take(runs), ..Default::default() }];
    let out = f(&mut paragraphs);
    // A line break typed in a caption or a heading stays in its text.
    let mut all = vec![];
    for (i, p) in paragraphs.into_iter().enumerate() {
        if i > 0 {
            all.push(Run::plain("\n"));
        }
        all.extend(p.runs);
    }
    *runs = all;
    out
}

/// The runs after `offset`, removed from `runs`.
fn split_runs(runs: &mut Vec<Run>, offset: usize) -> Vec<Run> {
    let mut seen = 0;
    for i in 0..runs.len() {
        let n = runs[i].text.chars().count();
        if offset <= seen + n {
            let b = byte_at(&runs[i].text, offset - seen);
            let tail_text = runs[i].text.split_off(b);
            let mut tail = runs.split_off(i + 1);
            if !tail_text.is_empty() {
                tail.insert(0, Run { text: tail_text, ..runs[i].clone() });
            }
            if runs[i].text.is_empty() && runs.len() > 1 {
                runs.remove(i);
            }
            return tail;
        }
        seen += n;
    }
    vec![]
}

fn runs_len(runs: &[Run]) -> usize {
    runs.iter().map(|r| r.text.chars().count()).sum()
}

/// Joins runs, merging the two that meet when they share a style.
fn join_runs(head: &mut Vec<Run>, tail: Vec<Run>) {
    head.retain(|r| !r.text.is_empty());
    for run in tail {
        if run.text.is_empty() {
            continue;
        }
        match head.last_mut() {
            Some(last) if Run { text: String::new(), ..last.clone() } == Run { text: String::new(), ..run.clone() } => {
                last.text.push_str(&run.text)
            }
            _ => head.push(run),
        }
    }
}

impl Paper {
    /// The index of a block.
    pub fn index_of(&self, id: u64) -> Option<usize> {
        self.blocks.iter().position(|b| b.id == id)
    }

    pub fn block(&self, id: u64) -> Option<&Block> {
        self.blocks.iter().find(|b| b.id == id)
    }

    fn new_id(&mut self) -> u64 {
        let id = self.next_id.max(self.blocks.iter().map(|b| b.id + 1).max().unwrap_or(1));
        self.next_id = id + 1;
        id
    }

    /// The length of a block's text, in characters.
    pub fn len_of(&self, id: u64) -> usize {
        self.block(id).map(|b| b.text().chars().count()).unwrap_or(0)
    }

    /// The start of the document's text; a first empty paragraph is added
    /// to a document without blocks.
    pub fn start(&mut self) -> Pos {
        if self.blocks.is_empty() {
            self.push(BlockKind::Paragraph(Paragraph::plain("")));
        }
        Pos::new(self.blocks[0].id, 0)
    }

    fn clamp(&self, at: Pos) -> Option<(usize, usize)> {
        let i = self.index_of(at.block)?;
        Some((i, at.offset.min(self.blocks[i].text().chars().count())))
    }

    /// `a` and `b` in document order.
    pub fn ordered(&self, a: Pos, b: Pos) -> (Pos, Pos) {
        let key = |p: Pos| (self.index_of(p.block).unwrap_or(usize::MAX), p.offset);
        if key(a) <= key(b) {
            (a, b)
        } else {
            (b, a)
        }
    }

    /// Inserts typed or pasted text; a line break ends the block as Enter
    /// does. Returns the place after it.
    pub fn insert_text(&mut self, at: Pos, text: &str) -> Pos {
        if self.block(at.block).is_some_and(|b| b.cell_at(at.offset).is_some()) {
            return self.insert_cells(at, text);
        }
        let mut at = at;
        for (k, line) in text.replace("\r\n", "\n").replace('\r', "\n").split('\n').enumerate() {
            if k > 0 {
                at = self.split_block(at);
            }
            let Some((i, offset)) = self.clamp(at) else { return at };
            if line.is_empty() {
                at.offset = offset;
                continue;
            }
            if let Some((runs, local)) = runs_at(&mut self.blocks[i], offset) {
                with_runs(runs, |p| text::insert(p, local, line));
            } else if let Body::Source(source) = body(&mut self.blocks[i].kind) {
                source.insert_str(byte_at(source, offset), line);
            }
            at.offset = offset + line.chars().count();
        }
        at
    }

    /// Text typed or pasted in a cell of a table. Tabs and line breaks,
    /// as a spreadsheet copies them, lead to the cells on the right and
    /// below, where the text is added; rows are added for lines past the
    /// last one, and what is past the last column is left out.
    fn insert_cells(&mut self, at: Pos, text: &str) -> Pos {
        let Some((i, offset)) = self.clamp(at) else { return at };
        let Some((row0, column0)) = self.blocks[i].cell_at(offset) else { return at };
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        // A copied range of cells ends with a line break.
        let lines: Vec<&str> =
            text.strip_suffix('\n').filter(|t| t.contains(['\n', '\t'])).unwrap_or(&text).split('\n').collect();
        let mut end = offset;
        for (k, line) in lines.into_iter().enumerate() {
            let row = row0 + k;
            if let BlockKind::Table { rows, .. } = &mut self.blocks[i].kind {
                if row >= rows.len() {
                    let columns = rows.iter().map(Vec::len).max().unwrap_or(1);
                    rows.push(vec![vec![]; columns]);
                }
            }
            for (j, part) in line.split('\t').enumerate() {
                let target = if k == 0 && j == 0 {
                    Some(offset)
                } else {
                    self.blocks[i].cell_piece(row, column0 + j).map(|(start, len)| start + len)
                };
                let Some(target) = target else { continue };
                if !part.is_empty() {
                    if let Some((runs, local)) = runs_at(&mut self.blocks[i], target) {
                        with_runs(runs, |p| text::insert(p, local, part));
                    }
                }
                end = target + part.chars().count();
            }
        }
        Pos::new(at.block, end)
    }

    /// Enter: ends the block at `at` and starts the next one. A paragraph
    /// or a list item is split; a heading is followed by a paragraph; an
    /// empty list item leaves the list; an equation's source takes a line
    /// break; in a cell of a table the caret goes to the cell below, a row
    /// being added after the last one. Returns where the caret goes.
    pub fn split_block(&mut self, at: Pos) -> Pos {
        let Some((i, offset)) = self.clamp(at) else { return at };
        if let Some((row, column)) = self.blocks[i].cell_at(offset) {
            // In a table: to the cell below, in a new row after the last one.
            if let BlockKind::Table { rows, .. } = &mut self.blocks[i].kind {
                if row + 1 >= rows.len() {
                    let columns = rows.iter().map(Vec::len).max().unwrap_or(1);
                    rows.push(vec![vec![]; columns]);
                }
            }
            let block = &self.blocks[i];
            let below = block.cell_piece(row + 1, column).or_else(|| block.cell_piece(row + 1, 0));
            return below.map(|(start, len)| Pos::new(at.block, start + len)).unwrap_or(at);
        }
        let id = self.new_id();
        let total = self.blocks[i].text().chars().count();
        let (new, before) = match &mut self.blocks[i].kind {
            BlockKind::Paragraph(p) => {
                let tail = split_runs(&mut p.runs, offset);
                (BlockKind::Paragraph(Paragraph { runs: tail, align: p.align, bullet: None }), false)
            }
            BlockKind::ListItem { level, ordered, runs, .. } => {
                if total == 0 {
                    // An empty item ends the list (or steps out one level).
                    if *level > 0 {
                        *level -= 1;
                    } else {
                        self.blocks[i].kind = BlockKind::Paragraph(Paragraph::plain(""));
                    }
                    return Pos::new(at.block, 0);
                }
                let tail = split_runs(runs, offset);
                (BlockKind::ListItem { level: *level, ordered: *ordered, runs: tail, start: None }, false)
            }
            // Enter in a quotation goes on with it; in an empty one, ends it.
            BlockKind::Quote { runs } => {
                if total == 0 {
                    self.blocks[i].kind = BlockKind::Paragraph(Paragraph::plain(""));
                    return Pos::new(at.block, 0);
                }
                let tail = split_runs(runs, offset);
                (BlockKind::Quote { runs: tail }, false)
            }
            // So in a paragraph of a style.
            BlockKind::Styled { style, runs } => {
                if total == 0 {
                    self.blocks[i].kind = BlockKind::Paragraph(Paragraph::plain(""));
                    return Pos::new(at.block, 0);
                }
                let tail = split_runs(runs, offset);
                (BlockKind::Styled { style: style.clone(), runs: tail }, false)
            }
            // Enter ends a theorem: the text after the caret is a paragraph.
            BlockKind::Heading { runs, .. } | BlockKind::Theorem { runs, .. } => {
                if offset == 0 && total > 0 {
                    (BlockKind::Paragraph(Paragraph::plain("")), true)
                } else {
                    let tail = split_runs(runs, offset);
                    (BlockKind::Paragraph(Paragraph { runs: tail, ..Default::default() }), false)
                }
            }
            BlockKind::Equation { source, .. } | BlockKind::Raw { typst: source, .. } => {
                source.insert(byte_at(source, offset), '\n');
                return Pos::new(at.block, offset + 1);
            }
            BlockKind::Figure { .. } | BlockKind::Table { .. } | BlockKind::Code { .. } => {
                (BlockKind::Paragraph(Paragraph::plain("")), false)
            }
        };
        if before {
            self.blocks.insert(i, Block { id, kind: new });
            return Pos::new(at.block, 0);
        }
        self.blocks.insert(i + 1, Block { id, kind: new });
        Pos::new(id, 0)
    }

    /// Tab in a cell of a table: the end of the next cell (the one before
    /// for `back`), in a new row after the last cell. Elsewhere, `at`.
    pub fn next_cell(&mut self, at: Pos, back: bool) -> Pos {
        let Some((i, offset)) = self.clamp(at) else { return at };
        let Some((mut row, mut column)) = self.blocks[i].cell_at(offset) else { return at };
        let BlockKind::Table { rows, spans, .. } = &mut self.blocks[i].kind else { return at };
        // The cells merged into another are passed over.
        loop {
            (row, column) = if back {
                match (row, column) {
                    (0, 0) => return at,
                    (_, 0) => (row - 1, rows[row - 1].len().saturating_sub(1)),
                    _ => (row, column - 1),
                }
            } else if column + 1 < rows[row].len() {
                (row, column + 1)
            } else {
                if row + 1 >= rows.len() {
                    let columns = rows.iter().map(Vec::len).max().unwrap_or(1);
                    rows.push(vec![vec![]; columns]);
                }
                (row + 1, 0)
            };
            if !spans.iter().any(|s| s.covers(row, column)) {
                break;
            }
        }
        self.blocks[i].cell_piece(row, column).map(|(start, len)| Pos::new(at.block, start + len)).unwrap_or(at)
    }

    /// Deletes the text between two places, joining their blocks when
    /// both are running text. Returns where the caret goes.
    pub fn delete_range(&mut self, a: Pos, b: Pos) -> Pos {
        let (from, to) = self.ordered(a, b);
        let (Some((i, start)), Some((j, end))) = (self.clamp(from), self.clamp(to)) else { return from };
        if i == j {
            cut(&mut self.blocks[i], start, end);
            return Pos::new(from.block, start);
        }
        let first_len = self.blocks[i].text().chars().count();
        cut(&mut self.blocks[i], start, first_len);
        cut(&mut self.blocks[j], 0, end);
        self.blocks.drain(i + 1..j);
        // The two ends are now neighbours.
        if flows(&self.blocks[i].kind) && flows(&self.blocks[i + 1].kind) {
            let next = self.blocks.remove(i + 1);
            let tail = next.runs().map(<[Run]>::to_vec).unwrap_or_default();
            if let Body::Runs(runs) = body(&mut self.blocks[i].kind) {
                join_runs(runs, tail);
            }
        } else if start == 0 && first_len > 0 && self.blocks[i].text().is_empty() && flows(&self.blocks[i].kind) {
            // A text block emptied from its start, before a figure or an equation.
            self.blocks.remove(i);
            return Pos::new(self.blocks[i].id, 0);
        }
        Pos::new(from.block, start)
    }

    /// Backspace without a selection.
    pub fn backspace(&mut self, at: Pos) -> Pos {
        let Some((i, offset)) = self.clamp(at) else { return at };
        if offset > 0 {
            // At the start of a cell of a table: nothing to delete.
            if self.blocks[i].piece_at(offset).1 == offset {
                return at;
            }
            return self.delete_range(Pos::new(at.block, offset - 1), Pos::new(at.block, offset));
        }
        // At the start of a block: first undo what makes it special.
        match &mut self.blocks[i].kind {
            BlockKind::ListItem { level, .. } if *level > 0 => {
                *level -= 1;
                return at;
            }
            BlockKind::ListItem { runs, .. } | BlockKind::Heading { runs, .. } => {
                let runs = std::mem::take(runs);
                self.blocks[i].kind = BlockKind::Paragraph(Paragraph { runs, ..Default::default() });
                return at;
            }
            _ => {}
        }
        if i == 0 {
            return at;
        }
        // After a page break: the break goes.
        if matches!(&self.blocks[i - 1].kind, BlockKind::Raw { typst, .. } if super::is_page_break(typst)) {
            self.blocks.remove(i - 1);
            return at;
        }
        let empty = self.blocks[i].text().is_empty();
        let previous = Pos::new(self.blocks[i - 1].id, self.blocks[i - 1].text().chars().count());
        if flows(&self.blocks[i].kind) && flows(&self.blocks[i - 1].kind) {
            let block = self.blocks.remove(i);
            let tail = block.runs().map(<[Run]>::to_vec).unwrap_or_default();
            if let Body::Runs(runs) = body(&mut self.blocks[i - 1].kind) {
                join_runs(runs, tail);
            }
        } else if empty
            && !matches!(
                self.blocks[i].kind,
                BlockKind::Figure { .. } | BlockKind::Table { .. } | BlockKind::Code { .. }
            )
        {
            // An emptied paragraph or equation goes away.
            self.blocks.remove(i);
        }
        previous
    }

    /// Delete (forward) without a selection.
    pub fn delete_forward(&mut self, at: Pos) -> Pos {
        let Some((i, offset)) = self.clamp(at) else { return at };
        if offset < self.blocks[i].text().chars().count() {
            // At the end of a cell of a table: nothing to delete.
            let (_, start, len) = self.blocks[i].piece_at(offset);
            if offset == start + len {
                return at;
            }
            return self.delete_range(Pos::new(at.block, offset), Pos::new(at.block, offset + 1));
        }
        if i + 1 >= self.blocks.len() {
            return at;
        }
        // Before a page break: the break goes.
        if matches!(&self.blocks[i + 1].kind, BlockKind::Raw { typst, .. } if super::is_page_break(typst)) {
            self.blocks.remove(i + 1);
            return at;
        }
        if flows(&self.blocks[i].kind) && flows(&self.blocks[i + 1].kind) {
            let next = self.blocks.remove(i + 1);
            let tail = next.runs().map(<[Run]>::to_vec).unwrap_or_default();
            if let Body::Runs(runs) = body(&mut self.blocks[i].kind) {
                join_runs(runs, tail);
            }
        } else if offset == 0 && flows(&self.blocks[i].kind) {
            self.blocks.remove(i);
            return Pos::new(self.blocks[i].id, 0);
        }
        Pos::new(at.block, offset)
    }

    /// Turns a block into another kind, keeping its text.
    pub fn set_kind(&mut self, id: u64, kind: Kind) {
        let Some(i) = self.index_of(id) else { return };
        let old = &self.blocks[i].kind;
        let runs = || match old {
            BlockKind::Equation { source, .. } => vec![Run::plain(format!("${source}$"))],
            _ => self.blocks[i].runs().map(<[Run]>::to_vec).unwrap_or_default(),
        };
        let new = match (kind, old) {
            (
                _,
                BlockKind::Figure { .. } | BlockKind::Table { .. } | BlockKind::Code { .. } | BlockKind::Raw { .. },
            ) => return,
            (Kind::Paragraph, BlockKind::Paragraph(_)) => return,
            (Kind::Paragraph, _) => BlockKind::Paragraph(Paragraph { runs: runs(), ..Default::default() }),
            (Kind::Heading { level }, BlockKind::Heading { runs, numbered, label, appendix, .. }) => {
                BlockKind::Heading {
                    level: level.clamp(1, 6),
                    runs: runs.clone(),
                    numbered: *numbered,
                    label: label.clone(),
                    // Only a section starts the appendices.
                    appendix: *appendix && level <= 1,
                }
            }
            (Kind::Heading { level }, _) => BlockKind::Heading {
                level: level.clamp(1, 6),
                runs: runs(),
                numbered: true,
                label: String::new(),
                appendix: false,
            },
            (Kind::ListItem { ordered }, BlockKind::ListItem { level, runs, .. }) => {
                BlockKind::ListItem { level: *level, ordered, runs: runs.clone(), start: None }
            }
            (Kind::ListItem { ordered }, _) => BlockKind::ListItem { level: 0, ordered, runs: runs(), start: None },
            (Kind::Theorem { kind }, BlockKind::Theorem { name, runs, label, .. }) => {
                BlockKind::Theorem { kind, name: name.clone(), runs: runs.clone(), label: label.clone() }
            }
            (Kind::Theorem { kind }, _) => {
                BlockKind::Theorem { kind, name: String::new(), runs: runs(), label: String::new() }
            }
            (Kind::Quote, _) => BlockKind::Quote { runs: runs() },
            (Kind::Styled { style }, _) if !super::is_style_name(&style) => return,
            (Kind::Styled { style }, _) => BlockKind::Styled { style, runs: runs() },
            (Kind::Equation, BlockKind::Equation { .. }) => return,
            (Kind::Equation, _) => {
                let text = self.blocks[i].text();
                let source = text.trim().trim_matches('$').trim().to_string();
                BlockKind::Equation { source, numbered: true, label: String::new() }
            }
        };
        self.blocks[i].kind = new;
    }

    /// Indents (`deeper`) or outdents a list item.
    pub fn indent(&mut self, id: u64, deeper: bool) {
        if let Some(Block { kind: BlockKind::ListItem { level, .. }, .. }) = self.blocks.iter_mut().find(|b| b.id == id)
        {
            *level = if deeper { (*level + 1).min(5) } else { level.saturating_sub(1) };
        }
    }

    /// Applies a style to the text between two places.
    pub fn style(&mut self, a: Pos, b: Pos, change: &StyleChange) {
        let (from, to) = self.ordered(a, b);
        let (Some((i, start)), Some((j, end))) = (self.clamp(from), self.clamp(to)) else { return };
        for k in i..=j {
            let total = self.blocks[k].text().chars().count();
            let (x, y) = (if k == i { start } else { 0 }, if k == j { end } else { total });
            each_part(&mut self.blocks[k], x, y, |runs, x, y| {
                with_runs(runs, |p| {
                    text::apply_style(p, x, y, change);
                    text::normalize(p);
                });
            });
        }
    }

    /// The start and the end of the text at a place when it is styled text
    /// (a paragraph, a heading, a caption, a cell), where tracked changes
    /// are made; `None` in a formula, a listing or Typst markup.
    pub fn tracked_piece(&self, at: Pos) -> Option<(usize, usize)> {
        let block = self.block(at.block)?;
        let runs = matches!(
            block.kind,
            BlockKind::Paragraph(_)
                | BlockKind::Heading { .. }
                | BlockKind::ListItem { .. }
                | BlockKind::Theorem { .. }
                | BlockKind::Quote { .. }
                | BlockKind::Styled { .. }
                | BlockKind::Figure { .. }
                | BlockKind::Table { .. }
        );
        let (_, start, len) = block.piece_at(at.offset);
        runs.then_some((start, start + len))
    }

    /// Deletes from `a` to `b` as a tracked change of `author`: text
    /// inserted as a tracked change goes, the rest is marked deleted (the
    /// paragraph breaks stay). Returns the start and the end of what is left.
    pub fn delete_tracked(&mut self, a: Pos, b: Pos, author: &str) -> (Pos, Pos) {
        let (from, to) = self.ordered(a, b);
        let (Some((i, start)), Some((j, end))) = (self.clamp(from), self.clamp(to)) else { return (from, to) };
        let revision = Revision { kind: RevisionKind::Deletion, author: author.to_string(), date: crate::iso_now() };
        let mut gone_last = 0;
        for k in i..=j {
            let total = self.blocks[k].text().chars().count();
            let (x, y) = (if k == i { start } else { 0 }, if k == j { end } else { total });
            let mut gone = 0;
            each_part(&mut self.blocks[k], x, y, |runs, x, y| {
                with_runs(runs, |p| {
                    gone += text::mark_deleted(p, x, y, &revision);
                    text::normalize(p);
                });
            });
            if k == j {
                gone_last = gone;
            }
        }
        let end = Pos { block: to.block, offset: to.offset - gone_last.min(to.offset) };
        (from, end)
    }

    /// Inserts text as a tracked change of `author`. Returns the caret after it.
    pub fn insert_tracked(&mut self, at: Pos, text: &str, author: &str) -> Pos {
        let end = self.insert_text(at, text);
        self.mark_inserted(at, end, author);
        end
    }

    /// Marks the text from `at` to `end` (just put there) as inserted by
    /// a tracked change of `author`.
    pub fn mark_inserted(&mut self, at: Pos, end: Pos, author: &str) {
        let revision = Revision { kind: RevisionKind::Insertion, author: author.to_string(), date: crate::iso_now() };
        let (Some((i, start)), Some((j, stop))) = (self.clamp(at), self.clamp(end)) else { return };
        for k in i..=j {
            let total = self.blocks[k].text().chars().count();
            let (x, y) = (if k == i { start } else { 0 }, if k == j { stop } else { total });
            each_part(&mut self.blocks[k], x, y, |runs, x, y| {
                with_runs(runs, |p| {
                    text::mark_inserted(p, x, y, &revision);
                    text::normalize(p);
                });
            });
        }
    }

    /// Accepts or rejects the tracked changes the text from `a` to `b`
    /// touches (a caret, the change it is in or next to), or all of them.
    /// Returns how many there were.
    pub fn resolve_changes(&mut self, range: Option<(Pos, Pos)>, accept: bool) -> usize {
        if self.blocks.is_empty() {
            return 0;
        }
        let (i, start, j, end) = match range {
            Some((a, b)) => {
                let (from, to) = self.ordered(a, b);
                let (Some((i, start)), Some((j, end))) = (self.clamp(from), self.clamp(to)) else { return 0 };
                (i, start, j, end)
            }
            None => (0, 0, self.blocks.len() - 1, usize::MAX),
        };
        let mut count = 0;
        for k in i..=j {
            let total = self.blocks[k].text().chars().count();
            let (x, y) = (if k == i { start } else { 0 }, if k == j { end.min(total) } else { total });
            // A caret touches the runs on both sides of it.
            let (x, y) = if x == y { (x.saturating_sub(1), y + 1) } else { (x, y) };
            each_part(&mut self.blocks[k], x, y, |runs, x, y| {
                let mut at = 0;
                let mut touched = false;
                runs.retain_mut(|run| {
                    let (rs, re) = (at, at + run.text.chars().count());
                    at = re;
                    let Some(revision) = &run.revision else { return true };
                    if rs >= y || re <= x {
                        return true;
                    }
                    count += 1;
                    touched = true;
                    let keep = (revision.kind == RevisionKind::Insertion) == accept;
                    run.revision = None;
                    keep
                });
                if touched {
                    with_runs(runs, |p| text::normalize(p));
                }
            });
        }
        count
    }

    /// The tracked change after the caret (before it, `back`), from block
    /// to block, wrapping around: its start and end.
    pub fn next_change(&self, at: Pos, back: bool) -> Option<(Pos, Pos)> {
        let changes = self.changes();
        let order = |p: &Pos| (self.blocks.iter().position(|b| b.id == p.block).unwrap_or(0), p.offset);
        let here = order(&at);
        if back {
            changes.iter().rev().find(|(_, e)| order(e) < here).or(changes.last()).copied()
        } else {
            changes.iter().find(|(s, _)| order(s) > here).or(changes.first()).copied()
        }
    }

    /// The tracked changes of the text, in order: their starts and ends.
    /// Changes side by side (a replacement) are one.
    pub fn changes(&self) -> Vec<(Pos, Pos)> {
        let mut changes = vec![];
        for block in &self.blocks {
            let Some(runs) = block.runs() else { continue };
            let mut start = 0;
            for run in runs {
                let end = start + run.text.chars().count();
                if run.revision.is_some() {
                    match changes.last_mut() {
                        // Changes side by side are one (a replacement).
                        Some((_, last)) if *last == (Pos { block: block.id, offset: start }) => {
                            *last = Pos { block: block.id, offset: end }
                        }
                        _ => {
                            changes.push((Pos { block: block.id, offset: start }, Pos { block: block.id, offset: end }))
                        }
                    }
                }
                start = end;
            }
        }
        changes
    }

    /// The index entry the caret is in (or just after): its start and end,
    /// to change or remove it without selecting it.
    pub fn index_entry_at(&self, at: Pos) -> Option<(Pos, Pos)> {
        let runs = self.block(at.block)?.runs()?;
        let mut start = 0;
        let mut found = None;
        for run in runs {
            let end = start + run.text.chars().count();
            if run.index.is_some() && start <= at.offset && at.offset <= end {
                found = Some((start, end));
                if at.offset < end {
                    break;
                }
            }
            start = end;
        }
        let (a, b) = found?;
        Some((Pos { block: at.block, offset: a }, Pos { block: at.block, offset: b }))
    }

    /// The style of the text between two places (of the first block of it).
    pub fn style_info(&self, a: Pos, b: Pos) -> StyleInfo {
        let (from, to) = self.ordered(a, b);
        let Some((i, start)) = self.clamp(from) else { return StyleInfo::default() };
        let end = if to.block == from.block { to.offset } else { usize::MAX };
        // Of the piece the selection starts in: a cell of a table, its caption.
        let (k, first, len) = self.blocks[i].piece_at(start);
        let runs = piece_runs(&self.blocks[i], k).map(<[Run]>::to_vec).unwrap_or_default();
        let (start, end) = (start - first, end.saturating_sub(first).min(len));
        text::style_info(&[Paragraph { runs, ..Default::default() }], start, end.max(start))
    }

    /// The text between two places, blocks on their own lines.
    pub fn text_between(&self, a: Pos, b: Pos) -> String {
        let (from, to) = self.ordered(a, b);
        let (Some((i, start)), Some((j, end))) = (self.clamp(from), self.clamp(to)) else { return String::new() };
        let mut out = String::new();
        for k in i..=j {
            let text = self.blocks[k].text();
            let total = text.chars().count();
            let (x, y) = (if k == i { start } else { 0 }, if k == j { end } else { total });
            if k > i {
                out.push('\n');
            }
            out.extend(text.chars().skip(x).take(y.saturating_sub(x)));
        }
        out
    }

    /// Ctrl+Enter: a page break at `at`. In the middle of a paragraph or
    /// a list item, the block is split around it; at the start of one, it
    /// goes before; elsewhere, after the block, followed by an empty
    /// paragraph when no text follows. Returns where the caret goes: the
    /// start of the text after the break.
    pub fn insert_page_break(&mut self, at: Pos) -> Pos {
        let Some((i, offset)) = self.clamp(at) else { return at };
        let block = &self.blocks[i];
        let text = matches!(block.kind, BlockKind::Paragraph(_) | BlockKind::ListItem { .. });
        let heading = matches!(block.kind, BlockKind::Heading { .. });
        let length = block.text().chars().count();
        if (text || heading) && offset == 0 && length > 0 {
            let before = i.checked_sub(1).map(|k| self.blocks[k].id);
            self.insert_block(before, super::page_break());
            return Pos::new(at.block, 0);
        }
        if text && offset < length {
            let next = self.split_block(at);
            self.insert_block(Some(at.block), super::page_break());
            return next;
        }
        let id = self.insert_block(Some(at.block), super::page_break());
        let following = self.index_of(id).and_then(|k| self.blocks.get(k + 1));
        match following {
            Some(b)
                if matches!(
                    b.kind,
                    BlockKind::Paragraph(_) | BlockKind::Heading { .. } | BlockKind::ListItem { .. }
                ) =>
            {
                Pos::new(b.id, 0)
            }
            _ => Pos::new(self.insert_block(Some(id), BlockKind::Paragraph(Paragraph::plain(""))), 0),
        }
    }

    /// Adds a block after another (at the start for `None`); returns its id.
    pub fn insert_block(&mut self, after: Option<u64>, kind: BlockKind) -> u64 {
        let id = self.new_id();
        let at = after.and_then(|a| self.index_of(a)).map(|i| i + 1).unwrap_or(0);
        self.blocks.insert(at, Block { id, kind });
        id
    }

    /// Removes a block; returns where the caret goes.
    pub fn remove_block(&mut self, id: u64) -> Option<Pos> {
        let i = self.index_of(id)?;
        self.blocks.remove(i);
        if self.blocks.is_empty() {
            return Some(self.start());
        }
        let k = i.min(self.blocks.len() - 1);
        Some(Pos::new(self.blocks[k].id, 0))
    }

    /// Moves a block one place up or down.
    pub fn move_block(&mut self, id: u64, up: bool) {
        let Some(i) = self.index_of(id) else { return };
        if up && i > 0 {
            self.blocks.swap(i, i - 1);
        } else if !up && i + 1 < self.blocks.len() {
            self.blocks.swap(i, i + 1);
        }
    }

    /// The blocks of the section heading `id` starts: from it to the next
    /// heading of its level or higher (its subsections are in it).
    pub fn section_range(&self, id: u64) -> Option<std::ops::Range<usize>> {
        let start = self.index_of(id)?;
        let BlockKind::Heading { level, .. } = self.blocks[start].kind else { return None };
        let end = self.blocks[start + 1..]
            .iter()
            .position(|b| matches!(b.kind, BlockKind::Heading { level: l, .. } if l <= level))
            .map_or(self.blocks.len(), |k| start + 1 + k);
        Some(start..end)
    }

    /// Moves the section heading `id` starts, with its subsections, before
    /// block `before` (to the end for `None`). False when it cannot go
    /// there: inside itself, or `id` is no heading.
    pub fn move_section(&mut self, id: u64, before: Option<u64>) -> bool {
        let Some(range) = self.section_range(id) else { return false };
        let target = match before {
            Some(b) => match self.index_of(b) {
                Some(t) => t,
                None => return false,
            },
            None => self.blocks.len(),
        };
        // Into itself, or where it is already.
        if range.contains(&target) || target == range.end {
            return false;
        }
        let moved: Vec<Block> = self.blocks.drain(range.clone()).collect();
        let at = if target > range.start { target - moved.len() } else { target };
        self.blocks.splice(at..at, moved);
        true
    }

    /// Moves a section before the one before it of its level, or after the
    /// one after it (`up` false). False at either end.
    pub fn step_section(&mut self, id: u64, up: bool) -> bool {
        let Some(range) = self.section_range(id) else { return false };
        let BlockKind::Heading { level, .. } = self.blocks[range.start].kind else { return false };
        let sibling = |b: &Block| matches!(b.kind, BlockKind::Heading { level: l, .. } if l == level);
        let parent = |b: &Block| matches!(b.kind, BlockKind::Heading { level: l, .. } if l < level);
        if up {
            // The heading of the section before, if it is a sibling (not a parent).
            let Some(previous) = self.blocks[..range.start].iter().rposition(|b| sibling(b) || parent(b)) else {
                return false;
            };
            if !sibling(&self.blocks[previous]) {
                return false;
            }
            let before = self.blocks[previous].id;
            self.move_section(id, Some(before))
        } else {
            let Some(next) = self.blocks.get(range.end).filter(|b| sibling(b)).map(|b| b.id) else { return false };
            let after = self.section_range(next).map_or(self.blocks.len(), |r| r.end);
            let before = self.blocks.get(after).map(|b| b.id);
            self.move_section(id, before)
        }
    }

    /// Raises (`by` −1) or lowers (+1) the level of the heading `id` and of
    /// the headings of its subsections; false when one would leave 1 to 6.
    pub fn shift_section(&mut self, id: u64, by: i8) -> bool {
        let Some(range) = self.section_range(id) else { return false };
        let levels: Vec<i16> = self.blocks[range.clone()]
            .iter()
            .filter_map(|b| match b.kind {
                BlockKind::Heading { level, .. } => Some(i16::from(level) + i16::from(by)),
                _ => None,
            })
            .collect();
        if levels.iter().any(|l| !(1..=6).contains(l)) {
            return false;
        }
        for block in &mut self.blocks[range] {
            if let BlockKind::Heading { level, .. } = &mut block.kind {
                *level = (i16::from(*level) + i16::from(by)) as u8;
            }
        }
        true
    }

    /// Sets what `@label` refers to a block by; false when another block
    /// has that label already (nothing changes then).
    pub fn set_label(&mut self, id: u64, label: &str) -> bool {
        let label = label.trim();
        if !label.is_empty()
            && self.blocks.iter().any(|b| b.labels().contains(&label) && (b.id != id || b.label() != label))
        {
            return false;
        }
        if let Some(block) = self.blocks.iter_mut().find(|b| b.id == id) {
            match &mut block.kind {
                BlockKind::Heading { label: l, .. }
                | BlockKind::Equation { label: l, .. }
                | BlockKind::Figure { label: l, .. }
                | BlockKind::Table { label: l, .. }
                | BlockKind::Code { label: l, .. }
                | BlockKind::Theorem { label: l, .. } => *l = label.to_string(),
                _ => return false,
            }
        }
        true
    }

    /// Adds a panel showing `src` to a figure: a figure of one picture
    /// makes it its first panel. False for another block.
    pub fn add_panel(&mut self, id: u64, src: &str) -> bool {
        let Some(BlockKind::Figure { src: own, panels, .. }) =
            self.blocks.iter_mut().find(|b| b.id == id).map(|b| &mut b.kind)
        else {
            return false;
        };
        if panels.is_empty() {
            panels.push(super::Panel { src: std::mem::take(own), ..Default::default() });
        }
        panels.push(super::Panel { src: src.to_string(), ..Default::default() });
        true
    }

    /// Removes a figure's panel; a figure left with one is a figure of
    /// one picture again, its caption the figure's if it has none.
    pub fn remove_panel(&mut self, id: u64, index: usize) -> bool {
        let Some(BlockKind::Figure { src, panels, caption, .. }) =
            self.blocks.iter_mut().find(|b| b.id == id).map(|b| &mut b.kind)
        else {
            return false;
        };
        if index >= panels.len() {
            return false;
        }
        panels.remove(index);
        if panels.len() == 1 {
            let last = panels.remove(0);
            *src = last.src;
            if caption.is_empty() {
                *caption = last.caption;
            }
        }
        true
    }

    /// Moves a figure's panel one place to the left or to the right.
    pub fn move_panel(&mut self, id: u64, index: usize, left: bool) {
        if let Some(BlockKind::Figure { panels, .. }) = self.blocks.iter_mut().find(|b| b.id == id).map(|b| &mut b.kind)
        {
            if left && index > 0 && index < panels.len() {
                panels.swap(index, index - 1);
            } else if !left && index + 1 < panels.len() {
                panels.swap(index, index + 1);
            }
        }
    }

    /// Sets the label of a figure's panel; false when another has it.
    pub fn set_panel_label(&mut self, id: u64, index: usize, label: &str) -> bool {
        let label = label.trim();
        let taken = self.blocks.iter().map(|b| b.labels().iter().filter(|l| **l == label).count()).sum::<usize>();
        let mine = self.blocks.iter().any(|b| {
            b.id == id && matches!(&b.kind, BlockKind::Figure { panels, .. } if panels.get(index).is_some_and(|p| p.label == label))
        });
        if !label.is_empty() && taken > usize::from(mine) {
            return false;
        }
        match self.blocks.iter_mut().find(|b| b.id == id).map(|b| &mut b.kind) {
            Some(BlockKind::Figure { panels, .. }) if index < panels.len() => {
                panels[index].label = label.to_string();
                true
            }
            _ => false,
        }
    }

    /// Numbers a heading or an equation, or not.
    pub fn set_numbered(&mut self, id: u64, on: bool) {
        if let Some(block) = self.blocks.iter_mut().find(|b| b.id == id) {
            if let BlockKind::Heading { numbered, .. } | BlockKind::Equation { numbered, .. } = &mut block.kind {
                *numbered = on;
            }
        }
    }

    /// Starts the appendices at the section `id` (the sections from there
    /// on are lettered), or has no appendices. There is one start.
    pub fn set_appendix(&mut self, id: u64, on: bool) {
        let section = |b: &Block| matches!(b.kind, BlockKind::Heading { level: 1, .. });
        if on && !self.blocks.iter().any(|b| b.id == id && section(b)) {
            return;
        }
        for block in &mut self.blocks {
            if let BlockKind::Heading { appendix, .. } = &mut block.kind {
                *appendix = on && block.id == id;
            }
        }
    }

    /// Where `query` occurs in the text of the blocks (formulas, captions,
    /// the cells of tables and raw markup included), in the order of the document. Occurrences
    /// do not overlap.
    pub fn find(&self, query: &str, case: bool) -> Vec<Found> {
        let fold = |c: char| if case { c } else { c.to_lowercase().next().unwrap_or(c) };
        let needle: Vec<char> = query.chars().map(fold).collect();
        let mut out = vec![];
        if needle.is_empty() {
            return out;
        }
        for block in &self.blocks {
            let text: Vec<char> = block.text().chars().map(fold).collect();
            // In a table: in its caption, then in each cell.
            for (start, len) in block.pieces() {
                let mut i = start;
                while i + needle.len() <= start + len {
                    if text[i..i + needle.len()] == needle[..] {
                        out.push(Found { block: block.id, start: i, end: i + needle.len() });
                        i += needle.len();
                    } else {
                        i += 1;
                    }
                }
            }
        }
        out
    }

    /// Where the passage of a comment is, or `None` when its words are no
    /// longer in the text.
    pub fn comment_place(&self, comment: &super::Comment) -> Option<Found> {
        if comment.quote.is_empty() {
            return None;
        }
        self.find(&comment.quote, true).get(comment.occurrence).copied()
    }

    /// How a comment names a passage: its text, and which occurrence of
    /// that text it is. `None` for an empty passage.
    pub fn anchor(&self, place: Found) -> Option<(String, usize)> {
        let block = self.block(place.block)?;
        let quote: String =
            block.text().chars().skip(place.start).take(place.end.saturating_sub(place.start)).collect();
        if quote.trim().is_empty() {
            return None;
        }
        let occurrence = self.find(&quote, true).iter().position(|f| *f == place)?;
        Some((quote, occurrence))
    }

    /// Replaces occurrences of `query`: the one at `only`, when it still is
    /// one, or all of them. The new text takes the style of what it
    /// replaces. Returns how many were replaced.
    pub fn replace(&mut self, query: &str, with: &str, case: bool, only: Option<Found>) -> usize {
        let mut found = self.find(query, case);
        if let Some(only) = only {
            found.retain(|f| *f == only);
        }
        let line = with.replace(['\n', '\r'], " ");
        let added = line.chars().count();
        // From the end: the offsets before stay true.
        for f in found.iter().rev() {
            let Some(i) = self.index_of(f.block) else { continue };
            // Typed after the first character replaced, the new text takes its style.
            if let Some((runs, local)) = runs_at(&mut self.blocks[i], f.start + 1) {
                with_runs(runs, |p| text::insert(p, local, &line));
            } else if let Body::Source(source) = body(&mut self.blocks[i].kind) {
                source.insert_str(byte_at(source, f.start + 1), &line);
            }
            self.delete_range(Pos::new(f.block, f.start + 1 + added), Pos::new(f.block, f.end + added));
            self.delete_range(Pos::new(f.block, f.start), Pos::new(f.block, f.start + 1));
        }
        found.len()
    }

    /// The headings, for the outline: block, level, text.
    pub fn outline(&self) -> Vec<(u64, u8, String)> {
        self.blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKind::Heading { level, .. } => Some((b.id, *level, b.text())),
                _ => None,
            })
            .collect()
    }

    /// A label free for a block of a kind: `eq:1`, `fig:2`…
    pub fn free_label(&self, prefix: &str) -> String {
        (1..).map(|n| format!("{prefix}:{n}")).find(|l| !self.labels().contains(&l.as_str())).unwrap_or_default()
    }
}

/// Runs between two offsets, in characters.
fn slice_runs(runs: &[Run], from: usize, to: usize) -> Vec<Run> {
    let mut all = runs.to_vec();
    split_runs(&mut all, to);
    let mut out = split_runs(&mut all, from);
    out.retain(|r| !r.text.is_empty());
    out
}

/// The kind a block's text goes on with when the block is cut in two.
fn continued(kind: &BlockKind, runs: Vec<Run>) -> BlockKind {
    match kind {
        BlockKind::ListItem { level, ordered, .. } => {
            BlockKind::ListItem { level: *level, ordered: *ordered, runs, start: None }
        }
        BlockKind::Paragraph(p) => BlockKind::Paragraph(Paragraph { runs, align: p.align, bullet: None }),
        BlockKind::Styled { style, .. } => BlockKind::Styled { style: style.clone(), runs },
        _ => BlockKind::Paragraph(Paragraph { runs, ..Default::default() }),
    }
}

fn kind_runs(kind: &BlockKind) -> Vec<Run> {
    match kind {
        BlockKind::Heading { runs, .. }
        | BlockKind::ListItem { runs, .. }
        | BlockKind::Theorem { runs, .. }
        | BlockKind::Quote { runs }
        | BlockKind::Styled { runs, .. } => runs.clone(),
        BlockKind::Paragraph(p) => p.runs.clone(),
        _ => vec![],
    }
}

/// The labels of a block: its own, then its panels' for a figure.
fn labels_of(kind: &mut BlockKind) -> Vec<&mut String> {
    match kind {
        BlockKind::Figure { label, panels, .. } => {
            std::iter::once(label).chain(panels.iter_mut().map(|p| &mut p.label)).collect()
        }
        BlockKind::Heading { label, .. }
        | BlockKind::Equation { label, .. }
        | BlockKind::Table { label, .. }
        | BlockKind::Code { label, .. }
        | BlockKind::Theorem { label, .. } => vec![label],
        _ => vec![],
    }
}

/// Copying and pasting pieces of a document with what they are: styles,
/// headings, lists, equations, figures and tables.
impl Paper {
    /// What lies between two places, as blocks: the first and the last cut
    /// at the selection, those between whole. A selection inside one block
    /// is one block of its text.
    pub fn fragment(&self, a: Pos, b: Pos) -> Vec<BlockKind> {
        let (from, to) = self.ordered(a, b);
        let (Some((i, start)), Some((j, end))) = (self.clamp(from), self.clamp(to)) else { return vec![] };
        // The part of a block between two offsets, as running text.
        let part = |k: usize, x: usize, y: usize| -> BlockKind {
            let block = &self.blocks[k];
            let total = block.text().chars().count();
            if !flows(&block.kind) && x == 0 && y >= total && i != j {
                return block.kind.clone();
            }
            if block.pieces().len() > 1 {
                // Of a table: the text of a cell with its styles, or the
                // text of several as a spreadsheet takes it (and so for
                // the captions of a figure's panels).
                let y = y.min(total);
                let (k, start, len) = block.piece_at(x);
                let runs = match piece_runs(block, k) {
                    Some(runs) if y <= start + len => slice_runs(runs, x - start, y - start),
                    _ => vec![Run::plain(block.text().chars().skip(x).take(y.saturating_sub(x)).collect::<String>())],
                };
                return BlockKind::Paragraph(Paragraph { runs, ..Default::default() });
            }
            match block.runs() {
                Some(runs) if flows(&block.kind) => {
                    let mut kind = block.kind.clone();
                    if let Body::Runs(r) = body(&mut kind) {
                        *r = slice_runs(runs, x, y);
                    }
                    kind
                }
                Some(runs) => BlockKind::Paragraph(Paragraph { runs: slice_runs(runs, x, y), ..Default::default() }),
                None => {
                    let text: String = block.text().chars().skip(x).take(y.saturating_sub(x)).collect();
                    BlockKind::Paragraph(Paragraph::plain(&text))
                }
            }
        };
        if i == j {
            return if start == end { vec![] } else { vec![part(i, start, end)] };
        }
        let mut out = vec![part(i, start, usize::MAX)];
        out.extend(self.blocks[i + 1..j].iter().map(|b| b.kind.clone()));
        out.push(part(j, 0, end));
        out
    }

    /// Inserts copied blocks at a place. One block of text goes into the
    /// line; several split the block they are pasted in: the first joins
    /// what is before the caret, the last what is after it, the others
    /// (and equations, figures, tables) are blocks between. Labels already
    /// taken are renamed. Returns where the caret goes.
    pub fn insert_fragment(&mut self, at: Pos, mut blocks: Vec<BlockKind>) -> Pos {
        let Some((i, offset)) = self.clamp(at) else { return at };
        if blocks.is_empty() {
            return Pos::new(at.block, offset);
        }
        if self.blocks[i].cell_at(offset).is_some() {
            // In a cell of a table: one line of text with its styles, or
            // the text of what was copied, over the cells.
            let pasted = kind_runs(&blocks[0]);
            if blocks.len() == 1 && flows(&blocks[0]) && !pasted.iter().any(|r| r.text.contains(['\n', '\t'])) {
                let n = runs_len(&pasted);
                if let Some((runs, local)) = runs_at(&mut self.blocks[i], offset) {
                    let tail = split_runs(runs, local);
                    join_runs(runs, pasted);
                    join_runs(runs, tail);
                }
                return Pos::new(at.block, offset + n);
            }
            let text = blocks.iter().map(lines_of).collect::<Vec<_>>().join("\n");
            return self.insert_cells(Pos::new(at.block, offset), &text);
        }
        // Labels stay unique: a pasted copy takes a free one of its family.
        let mut taken: Vec<String> = self.labels().into_iter().map(str::to_string).collect();
        for kind in &mut blocks {
            for label in labels_of(kind) {
                if !label.is_empty() && taken.contains(label) {
                    let prefix = label.split(':').next().unwrap_or("ref").to_string();
                    *label = (1..).map(|n| format!("{prefix}:{n}")).find(|l| !taken.contains(l)).unwrap_or_default();
                }
                if !label.is_empty() {
                    taken.push(label.clone());
                }
            }
        }
        let target_flows = flows(&self.blocks[i].kind);
        // One block of text: into the line.
        if blocks.len() == 1 && flows(&blocks[0]) {
            let pasted = kind_runs(&blocks[0]);
            let n = runs_len(&pasted);
            if target_flows && self.blocks[i].text().is_empty() {
                // An empty block takes what is pasted as it is: a heading stays a heading.
                self.blocks[i].kind = blocks.remove(0);
                return Pos::new(at.block, n);
            }
            match body(&mut self.blocks[i].kind) {
                Body::Runs(runs) => {
                    let tail = split_runs(runs, offset);
                    join_runs(runs, pasted);
                    join_runs(runs, tail);
                }
                Body::Source(source) => {
                    let text: String = pasted.iter().map(|r| r.text.as_str()).collect();
                    source.insert_str(byte_at(source, offset), &text);
                }
            }
            return Pos::new(at.block, offset + n);
        }
        // Next to a block that is not running text: whole blocks after it.
        if !target_flows {
            let mut last = Pos::new(at.block, offset);
            for (k, kind) in (i + 1..).zip(blocks) {
                let id = self.new_id();
                let block = Block { id, kind };
                last = Pos::new(id, if flows(&block.kind) { block.text().chars().count() } else { 0 });
                self.blocks.insert(k, block);
            }
            return last;
        }
        let original = self.blocks[i].kind.clone();
        let tail = match body(&mut self.blocks[i].kind) {
            Body::Runs(runs) => split_runs(runs, offset),
            Body::Source(_) => vec![],
        };
        let head_empty = self.blocks[i].text().is_empty();
        let last = blocks.pop().expect("several blocks");
        let mut rest = blocks.into_iter();
        let mut k = i + 1;
        let mut drop_head = false;
        match rest.next() {
            Some(first) if flows(&first) => {
                if head_empty {
                    self.blocks[i].kind = first;
                } else if let Body::Runs(runs) = body(&mut self.blocks[i].kind) {
                    join_runs(runs, kind_runs(&first));
                }
            }
            Some(first) => {
                drop_head = head_empty;
                let id = self.new_id();
                self.blocks.insert(k, Block { id, kind: first });
                k += 1;
            }
            None => drop_head = head_empty && !flows(&last),
        }
        for kind in rest {
            let id = self.new_id();
            self.blocks.insert(k, Block { id, kind });
            k += 1;
        }
        let caret = if flows(&last) {
            // The last block goes on with what was after the caret.
            let mut kind = last;
            let n = runs_len(&kind_runs(&kind));
            if let Body::Runs(runs) = body(&mut kind) {
                join_runs(runs, tail);
            }
            let id = self.new_id();
            self.blocks.insert(k, Block { id, kind });
            Pos::new(id, n)
        } else {
            let id = self.new_id();
            self.blocks.insert(k, Block { id, kind: last });
            k += 1;
            if !tail.is_empty() || k >= self.blocks.len() || !flows(&self.blocks[k].kind) {
                let id = self.new_id();
                self.blocks.insert(k, Block { id, kind: continued(&original, tail) });
                Pos::new(id, 0)
            } else {
                Pos::new(self.blocks[k].id, 0)
            }
        };
        if drop_head {
            self.blocks.remove(i);
        }
        caret
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(p: &Paper) -> Vec<String> {
        p.blocks.iter().map(Block::text).collect()
    }

    #[test]
    fn page_breaks_split_or_go_around_the_block() {
        let mut p = Paper::default();
        let a = p.paragraph("First second");
        let h = p.heading(1, "Results");
        let breaks = |p: &Paper| {
            p.blocks
                .iter()
                .filter(|b| matches!(&b.kind, BlockKind::Raw { typst, .. } if super::super::is_page_break(typst)))
                .count()
        };
        // In the middle: split, the caret after the break.
        let caret = p.insert_page_break(Pos::new(a, 5));
        assert_eq!(texts(&p)[0], "First");
        assert_eq!(p.blocks[1].kind, super::super::page_break());
        assert_eq!((texts(&p)[2].as_str(), caret.offset), (" second", 0));
        // At the start of a heading: before it.
        let caret = p.insert_page_break(Pos::new(h, 0));
        assert_eq!((caret, breaks(&p)), (Pos::new(h, 0), 2));
        assert_eq!(p.blocks[p.index_of(h).unwrap() - 1].kind, super::super::page_break());
        // At the end of the last block: an empty paragraph after the break.
        let caret = p.insert_page_break(Pos::new(h, 7));
        assert_eq!(p.blocks.last().map(|b| b.id), Some(caret.block));
        assert!(texts(&p).last().unwrap().is_empty());
        let text = crate::paper::markdown::to_markdown(&p);
        assert_eq!(crate::paper::markdown::from_markdown(&text).unwrap().blocks.len(), p.blocks.len());
        assert!(super::super::is_page_break(" #pagebreak( weak: true )"));
        // Backspace after a break, or Delete before one, takes it away.
        let second = p.blocks[2].id;
        assert_eq!(p.backspace(Pos::new(second, 0)), Pos::new(second, 0));
        assert_eq!(texts(&p)[..2], ["First".to_string(), " second".to_string()]);
        let before = p.blocks[p.index_of(h).unwrap() - 1].id;
        p.delete_forward(Pos::new(before, 7));
        assert_eq!(breaks(&p), 1);
    }

    #[test]
    fn the_appendices_start_at_one_section() {
        let mut p = Paper::default();
        let a = p.heading(1, "Method");
        let sub = p.heading(2, "Details");
        let b = p.heading(1, "Proofs");
        let c = p.heading(1, "Data");
        assert_eq!(p.appendix_start(), None);
        p.set_appendix(sub, true);
        assert_eq!(p.appendix_start(), None, "a subsection does not start them");
        p.set_appendix(c, true);
        p.set_appendix(b, true);
        assert_eq!(p.appendix_start(), Some(2));
        let marked = p.blocks.iter().filter(|b| matches!(b.kind, BlockKind::Heading { appendix: true, .. })).count();
        assert_eq!(marked, 1, "one start");
        let text = crate::paper::markdown::to_markdown(&p);
        assert!(text.contains("# Proofs {.appendix}"), "{text}");
        assert_eq!(crate::paper::markdown::from_markdown(&text).unwrap().appendix_start(), Some(2));
        // Made a subsection, the section does not start them any more.
        p.set_kind(b, Kind::Heading { level: 2 });
        assert_eq!(p.appendix_start(), None);
        p.set_appendix(a, true);
        p.set_appendix(a, false);
        assert_eq!(p.appendix_start(), None);
        assert_eq!((crate::paper::appendix_letter(1), crate::paper::appendix_letter(27)), ("A".into(), "AA".into()));
    }

    fn paper() -> (Paper, u64, u64, u64) {
        let mut p = Paper::default();
        let h = p.heading(1, "Title");
        let a = p.paragraph("First paragraph.");
        let b = p.paragraph("Second one.");
        (p, h, a, b)
    }

    /// A table of two columns and two rows, with a caption.
    fn table(p: &mut Paper) -> u64 {
        let cell = |t: &str| if t.is_empty() { vec![] } else { vec![Run::plain(t)] };
        p.push(BlockKind::Table {
            align: vec![],
            rows: vec![vec![cell("Depth"), cell("Speed")], vec![cell("2"), cell("")]],
            header: true,
            caption: vec![Run::plain("Speeds.")],
            label: String::new(),
            spans: vec![],
            widths: vec![],
            landscape: false,
            wide: false,
        })
    }

    #[test]
    fn the_cells_of_a_table_are_text() {
        let (mut p, _, a, _) = paper();
        let t = table(&mut p);
        let text = |p: &Paper| p.block(t).unwrap().text();
        assert_eq!(text(&p), "Speeds.\nDepth\tSpeed\n2\t");
        let block = p.block(t).unwrap();
        assert_eq!(block.pieces(), vec![(0, 7), (8, 5), (14, 5), (20, 1), (22, 0)]);
        assert_eq!(
            (block.cell_at(7), block.cell_at(8), block.cell_at(13), block.cell_at(22)),
            (None, Some((0, 0)), Some((0, 0)), Some((1, 1)))
        );
        assert_eq!(block.cell_piece(1, 0), Some((20, 1)));
        assert_eq!(block.cell_piece(2, 0), None);
        // Typing in a cell, in an empty one, in the caption.
        assert_eq!(p.insert_text(Pos::new(t, 13), "s"), Pos::new(t, 14));
        assert_eq!(p.insert_text(Pos::new(t, 23), "0.44"), Pos::new(t, 27));
        assert_eq!(p.insert_text(Pos::new(t, 0), "The "), Pos::new(t, 4));
        assert_eq!(text(&p), "The Speeds.\nDepths\tSpeed\n2\t0.44");
        // Backspace and Delete stay in the cell.
        assert_eq!(p.backspace(Pos::new(t, 12)), Pos::new(t, 12));
        assert_eq!(p.delete_forward(Pos::new(t, 18)), Pos::new(t, 18));
        assert_eq!(p.backspace(Pos::new(t, 18)), Pos::new(t, 17));
        assert_eq!(text(&p), "The Speeds.\nDepth\tSpeed\n2\t0.44");
        // A selection over several cells empties them; the cells stay.
        let mut q = p.clone();
        assert_eq!(q.delete_range(Pos::new(t, 15), Pos::new(t, 28)), Pos::new(t, 15));
        assert_eq!(q.block(t).unwrap().text(), "The Speeds.\nDep\t\n\t44");
        // And from the text before the table into it.
        let mut q = p.clone();
        q.delete_range(Pos::new(a, 5), Pos::new(t, 14));
        assert_eq!(
            (q.block(a).unwrap().text().as_str(), q.block(t).unwrap().text().as_str()),
            ("First", "\npth\tSpeed\n2\t0.44")
        );
        // Styles apply in each cell.
        p.style(Pos::new(t, 12), Pos::new(t, 23), &StyleChange { bold: Some(true), ..Default::default() });
        let BlockKind::Table { rows, caption, .. } = &p.block(t).unwrap().kind else { panic!() };
        assert!(rows[0][0][0].bold && rows[0][1][0].bold && !caption[0].bold, "{rows:?}");
        assert!(p.style_info(Pos::new(t, 13), Pos::new(t, 15)).bold);
        assert!(!p.style_info(Pos::new(t, 1), Pos::new(t, 3)).bold);
        // Enter goes to the cell below, and makes a row after the last one.
        assert_eq!(p.split_block(Pos::new(t, 13)), Pos::new(t, 25));
        assert_eq!(p.split_block(Pos::new(t, 25)), Pos::new(t, 31));
        assert_eq!(text(&p), "The Speeds.\nDepth\tSpeed\n2\t0.44\n\t");
        // Tab goes through the cells, and makes a row after the last one.
        assert_eq!(p.next_cell(Pos::new(t, 13), false), Pos::new(t, 23));
        assert_eq!(p.next_cell(Pos::new(t, 23), true), Pos::new(t, 17));
        assert_eq!(p.next_cell(Pos::new(t, 12), true), Pos::new(t, 12));
        assert_eq!(p.next_cell(Pos::new(t, 3), false), Pos::new(t, 3));
        let mut q = p.clone();
        assert_eq!(q.next_cell(Pos::new(t, 32), false), Pos::new(t, 33));
        assert_eq!(q.block(t).unwrap().text(), "The Speeds.\nDepth\tSpeed\n2\t0.44\n\t\n\t");
        // In the caption it still ends the table's block.
        let count = p.blocks.len();
        let after = p.split_block(Pos::new(t, 3));
        assert!(after.block != t && p.blocks.len() == count + 1);
        // What a spreadsheet copies goes over the cells, in new rows when needed.
        assert_eq!(p.insert_text(Pos::new(t, 31), "10\t0.99\n20\t1.4\tmore\n"), Pos::new(t, 45));
        assert_eq!(text(&p), "The Speeds.\nDepth\tSpeed\n2\t0.44\n10\t0.99\n20\t1.4");
        // Searching finds in cells, never across two; replacing stays in the cell.
        assert_eq!(p.find("0.", true).iter().filter(|f| f.block == t).count(), 2);
        assert!(p.find("Depth\tSpeed", true).is_empty());
        assert_eq!(p.replace("0.44", "0.5", true, None), 1);
        assert_eq!(text(&p), "The Speeds.\nDepth\tSpeed\n2\t0.5\n10\t0.99\n20\t1.4");
        // Copying: one cell's text with its style, several as lines and tabs.
        let one = p.fragment(Pos::new(t, 12), Pos::new(t, 15));
        assert!(matches!(&one[0], BlockKind::Paragraph(q) if q.text() == "Dep" && q.runs[0].bold), "{one:?}");
        let several = p.fragment(Pos::new(t, 12), Pos::new(t, 25));
        assert!(matches!(&several[0], BlockKind::Paragraph(q) if q.text() == "Depth\tSpeed\n2"), "{several:?}");
        // Pasting in a cell: styled text in the line, cells over the cells.
        let at = p.insert_fragment(Pos::new(t, 24), one);
        assert_eq!(
            (at, text(&p).as_str()),
            (Pos::new(t, 27), "The Speeds.\nDepth\tSpeed\nDep2\t0.5\n10\t0.99\n20\t1.4")
        );
        let BlockKind::Table { rows, .. } = &p.block(t).unwrap().kind else { panic!() };
        assert!(rows[1][0][0].bold && rows[1][0][0].text == "Dep", "{rows:?}");
        let n = p.blocks.len();
        p.insert_fragment(Pos::new(t, 17), several);
        assert_eq!(text(&p), "The Speeds.\nDepthDepth\tSpeedSpeed\nDep22\t0.5\n10\t0.99\n20\t1.4");
        assert_eq!(p.blocks.len(), n);
    }

    #[test]
    fn a_fragment_is_cut_at_the_selection() {
        let (mut p, h, a, b) = paper();
        p.style(Pos::new(a, 0), Pos::new(a, 5), &StyleChange { bold: Some(true), ..Default::default() });
        let e = p.equation("x = 1", "eq:x");
        // Inside one block: its text, with its styles.
        let one = p.fragment(Pos::new(a, 3), Pos::new(a, 9));
        assert_eq!(one.len(), 1);
        let BlockKind::Paragraph(q) = &one[0] else { panic!() };
        assert_eq!(
            q.runs.iter().map(|r| (r.text.as_str(), r.bold)).collect::<Vec<_>>(),
            [("st", true), (" par", false)]
        );
        assert!(p.fragment(Pos::new(a, 3), Pos::new(a, 3)).is_empty());
        // Across blocks: the ends are cut, the kinds kept.
        let many = p.fragment(Pos::new(h, 2), Pos::new(b, 6));
        assert_eq!(many.len(), 3);
        assert!(
            matches!(&many[0], BlockKind::Heading { level: 1, runs, .. } if runs.len() == 1 && runs[0].text == "tle")
        );
        assert!(matches!(&many[2], BlockKind::Paragraph(q) if q.text() == "Second"));
        // An equation between is whole; one at the end, wholly selected, too.
        let with = p.fragment(Pos::new(b, 7), Pos::new(e, 5));
        assert!(matches!(&with[1], BlockKind::Equation { source, label, .. } if source == "x = 1" && label == "eq:x"));
        // Part of an equation's source is text.
        let part = p.fragment(Pos::new(e, 0), Pos::new(e, 1));
        assert!(matches!(&part[0], BlockKind::Paragraph(q) if q.text() == "x"));
    }

    #[test]
    fn pasting_a_fragment() {
        let (mut p, h, a, b) = paper();
        p.style(Pos::new(a, 0), Pos::new(a, 5), &StyleChange { bold: Some(true), ..Default::default() });
        // One block of text goes into the line, with its style.
        let word = p.fragment(Pos::new(a, 0), Pos::new(a, 5));
        let at = p.insert_fragment(Pos::new(b, 7), word);
        assert_eq!(at, Pos::new(b, 12));
        assert_eq!(p.block(b).unwrap().text(), "Second Firstone.");
        assert!(p.block(b).unwrap().runs().unwrap().iter().any(|r| r.bold && r.text == "First"));
        // Several blocks split the one they are pasted in.
        let two = p.fragment(Pos::new(h, 0), Pos::new(a, 5));
        let at = p.insert_fragment(Pos::new(b, 6), two);
        assert_eq!(texts(&p), ["Title", "First paragraph.", "SecondTitle", "First Firstone."]);
        assert_eq!(at, Pos::new(p.blocks[3].id, 5));
        assert!(matches!(p.blocks[2].kind, BlockKind::Paragraph(_)), "the block pasted in keeps its kind");
        // In an empty block, the first pasted block keeps its kind.
        let end = Pos::new(p.blocks[3].id, 15);
        let empty = p.split_block(end);
        let heading = p.fragment(Pos::new(h, 0), Pos::new(a, 0));
        assert_eq!(heading.len(), 2);
        let at = p.insert_fragment(empty, heading);
        assert!(matches!(p.block(empty.block).unwrap().kind, BlockKind::Heading { .. }));
        assert_eq!(p.block(at.block).unwrap().text(), "");
        assert_eq!(at.offset, 0);
    }

    #[test]
    fn pasted_blocks_keep_their_kind_and_free_labels() {
        let (mut p, _, a, b) = paper();
        let e = p.equation("x = 1", "eq:x");
        let copy = vec![p.block(e).unwrap().kind.clone()];
        // An equation pasted in a paragraph splits it; its label is renamed.
        let at = p.insert_fragment(Pos::new(a, 5), copy.clone());
        assert_eq!(texts(&p), ["Title", "First", "x = 1", " paragraph.", "Second one.", "x = 1"]);
        assert_eq!(at, Pos::new(p.blocks[3].id, 0));
        assert_eq!(p.labels(), ["eq:1", "eq:x"]);
        // At the end of a paragraph followed by text, no empty block is left.
        let at = p.insert_fragment(Pos::new(p.blocks[3].id, 11), copy.clone());
        assert_eq!(texts(&p), ["Title", "First", "x = 1", " paragraph.", "x = 1", "Second one.", "x = 1"]);
        assert_eq!(at, Pos::new(b, 0));
        // At the start of a block, it comes before it.
        p.insert_fragment(Pos::new(b, 0), copy.clone());
        assert_eq!(texts(&p)[4..], ["x = 1", "x = 1", "Second one.", "x = 1"]);
        // Next to another equation, after it; at the very end a paragraph follows.
        let last = p.blocks.last().unwrap().id;
        let at = p.insert_fragment(Pos::new(last, 0), copy);
        assert_eq!(p.blocks.len(), 9);
        assert_eq!(at.block, p.blocks[8].id);
        assert_eq!(p.labels().len(), 5);
        let mut labels = p.labels();
        labels.dedup();
        assert_eq!(labels.len(), 5);
    }

    #[test]
    fn typing_and_enter() {
        let (mut p, h, a, _) = paper();
        let at = p.insert_text(Pos::new(a, 5), " short");
        assert_eq!((p.block(a).unwrap().text().as_str(), at), ("First short paragraph.", Pos::new(a, 11)));
        // Enter in a paragraph splits it; at the end of a heading, a paragraph follows.
        let next = p.split_block(Pos::new(a, 11));
        assert_eq!(texts(&p), ["Title", "First short", " paragraph.", "Second one."]);
        assert_eq!(next.offset, 0);
        let after = p.split_block(Pos::new(h, 5));
        assert!(matches!(p.block(after.block).unwrap().kind, BlockKind::Paragraph(_)));
        assert_eq!(p.index_of(after.block), Some(1));
        // Enter at the start of a heading pushes it down; the caret stays on it.
        assert_eq!(p.split_block(Pos::new(h, 0)), Pos::new(h, 0));
        assert_eq!(p.index_of(h), Some(1));
        // Pasted lines become blocks.
        let end = p.insert_text(Pos::new(a, 0), "one\ntwo\n");
        assert_eq!(p.block(end.block).unwrap().text(), "First short");
        assert!(texts(&p).windows(2).any(|w| w == ["one", "two"]));
    }

    #[test]
    fn deleting_within_and_across_blocks() {
        let (mut p, h, a, b) = paper();
        assert_eq!(p.backspace(Pos::new(a, 5)), Pos::new(a, 4));
        assert_eq!(p.block(a).unwrap().text(), "Firs paragraph.");
        // Backspace at the start joins the paragraph to the one before.
        let at = p.backspace(Pos::new(b, 0));
        assert_eq!(
            (at, texts(&p)),
            (Pos::new(a, 15), vec!["Title".to_string(), "Firs paragraph.Second one.".to_string()])
        );
        // A selection over two blocks leaves one.
        let at = p.delete_range(Pos::new(a, 4), Pos::new(h, 2));
        assert_eq!((at, texts(&p)), (Pos::new(h, 2), vec!["Ti paragraph.Second one.".to_string()]));
        assert!(matches!(p.blocks[0].kind, BlockKind::Heading { .. }), "the first block's kind stays");
        // Backspace at the start of a heading makes it a paragraph; of the first block, nothing more.
        p.backspace(Pos::new(h, 0));
        assert!(matches!(p.blocks[0].kind, BlockKind::Paragraph(_)));
        assert_eq!(p.backspace(Pos::new(h, 0)), Pos::new(h, 0));
        // Delete at the end joins the next block.
        let c = p.paragraph("tail");
        p.delete_forward(Pos::new(h, 24));
        assert_eq!(texts(&p), ["Ti paragraph.Second one.tail"]);
        assert_eq!(p.index_of(c), None);
    }

    #[test]
    fn styles_survive_splits_and_joins() {
        let mut p = Paper::default();
        let a = p.paragraph("plain bold plain");
        p.style(Pos::new(a, 6), Pos::new(a, 10), &StyleChange { bold: Some(true), ..Default::default() });
        assert!(p.style_info(Pos::new(a, 7), Pos::new(a, 9)).bold);
        let next = p.split_block(Pos::new(a, 8));
        let runs =
            |id| p.block(id).unwrap().runs().unwrap().iter().map(|r| (r.text.clone(), r.bold)).collect::<Vec<_>>();
        assert_eq!(runs(a), [("plain ".to_string(), false), ("bo".to_string(), true)]);
        assert_eq!(runs(next.block), [("ld".to_string(), true), (" plain".to_string(), false)]);
        p.backspace(next);
        let runs = p.block(a).unwrap().runs().unwrap().iter().map(|r| (r.text.clone(), r.bold)).collect::<Vec<_>>();
        assert_eq!(runs, [("plain ".to_string(), false), ("bold".to_string(), true), (" plain".to_string(), false)]);
    }

    #[test]
    fn lists_headings_and_equations() {
        let mut p = Paper::default();
        let a = p.paragraph("item");
        p.set_kind(a, Kind::ListItem { ordered: true });
        let next = p.split_block(Pos::new(a, 4));
        assert!(matches!(p.block(next.block).unwrap().kind, BlockKind::ListItem { ordered: true, level: 0, .. }));
        // Enter on the empty item leaves the list.
        assert_eq!(p.split_block(next), next);
        assert!(matches!(p.block(next.block).unwrap().kind, BlockKind::Paragraph(_)));
        p.indent(a, true);
        assert!(matches!(p.block(a).unwrap().kind, BlockKind::ListItem { level: 1, .. }));
        p.backspace(Pos::new(a, 0));
        p.backspace(Pos::new(a, 0));
        assert!(matches!(p.block(a).unwrap().kind, BlockKind::Paragraph(_)), "outdented, then out of the list");
        // A paragraph holding a formula becomes an equation, and back.
        let e = p.paragraph("$a = b$");
        p.set_kind(e, Kind::Equation);
        assert_eq!(p.block(e).unwrap().text(), "a = b");
        assert_eq!(p.split_block(Pos::new(e, 5)), Pos::new(e, 6), "Enter breaks the equation's line");
        p.set_kind(e, Kind::Heading { level: 2 });
        assert_eq!(p.outline(), [(e, 2, "$a = b\n$".to_string())]);
        // An emptied equation goes away with Backspace.
        let q = p.equation("", "");
        let at = p.backspace(Pos::new(q, 0));
        assert_eq!((p.index_of(q), at.block), (None, e));
    }

    #[test]
    fn find_and_replace() {
        let (mut p, h, a, b) = paper();
        let eq = p.equation("First = x", "");
        let hits = p.find("first", false);
        assert_eq!(hits, [Found { block: a, start: 0, end: 5 }, Found { block: eq, start: 0, end: 5 }]);
        assert_eq!(p.find("first", true), []);
        assert_eq!(p.find("", false), []);
        assert_eq!(p.find("aa", false).len(), 0);
        // One occurrence, then the rest; a stale one replaces nothing.
        assert_eq!(p.replace("first", "Last", false, Some(hits[1])), 1);
        assert_eq!(p.block(eq).unwrap().text(), "Last = x");
        assert_eq!(p.replace("first", "Last", false, Some(hits[1])), 0);
        p.style(Pos::new(a, 0), Pos::new(a, 5), &StyleChange { bold: Some(true), ..Default::default() });
        assert_eq!(p.replace("FIRST", "The 1st", false, None), 1);
        let text = p.block(a).unwrap().text();
        assert!(text.starts_with("The 1st"), "{text}");
        assert!(p.style_info(Pos::new(a, 0), Pos::new(a, 7)).bold, "the style of what was replaced");
        // A replacement that holds the query does not loop.
        let n = p.find("t", false).len();
        assert_eq!(p.replace("t", "tt", false, None), n);
        assert_eq!(p.find("tt", false).len(), n);
        let _ = (h, b);
    }

    #[test]
    fn blocks_and_labels() {
        let (mut p, h, a, b) = paper();
        let eq =
            p.insert_block(Some(a), BlockKind::Equation { source: "x".into(), numbered: true, label: String::new() });
        assert_eq!(p.blocks.iter().map(|b| b.id).collect::<Vec<_>>(), [h, a, eq, b]);
        assert_eq!(p.free_label("eq"), "eq:1");
        assert!(p.set_label(eq, "eq:1") && p.set_label(h, "sec:t"));
        assert!(!p.set_label(h, "eq:1"), "a label names one block");
        assert_eq!(p.free_label("eq"), "eq:2");
        p.move_block(eq, true);
        assert_eq!(p.index_of(eq), Some(1));
        assert_eq!(p.text_between(Pos::new(h, 2), Pos::new(a, 5)), "tle\nx\nFirst");
        // Backspace after an equation goes to its end without joining.
        assert_eq!(p.backspace(Pos::new(a, 0)), Pos::new(eq, 1));
        assert_eq!(p.blocks.len(), 4);
        assert_eq!(p.remove_block(eq), Some(Pos::new(a, 0)));
    }
}

#[cfg(test)]
mod section_tests {
    use super::*;

    fn headings(p: &Paper) -> Vec<String> {
        p.blocks
            .iter()
            .map(|b| match &b.kind {
                BlockKind::Heading { level, runs, .. } => {
                    format!(
                        "{}{}",
                        "#".repeat(*level as usize),
                        runs.iter().map(|r| r.text.as_str()).collect::<String>()
                    )
                }
                _ => b.text(),
            })
            .collect()
    }

    #[test]
    fn sections_move_whole_and_change_level() {
        let mut p = Paper::default();
        let a = p.heading(1, "A");
        p.paragraph("a");
        let b = p.heading(1, "B");
        let b1 = p.heading(2, "B1");
        p.paragraph("b1");
        let b2 = p.heading(2, "B2");
        let c = p.heading(1, "C");
        p.paragraph("c");
        assert_eq!(p.section_range(b), Some(2..6));
        assert_eq!(p.section_range(b1), Some(3..5));
        // B, with its subsections, before A; then back to the end.
        assert!(p.move_section(b, Some(a)));
        assert_eq!(headings(&p), ["#B", "##B1", "b1", "##B2", "#A", "a", "#C", "c"]);
        assert!(p.move_section(b, None));
        assert_eq!(headings(&p), ["#A", "a", "#C", "c", "#B", "##B1", "b1", "##B2"]);
        // Not into itself, nor where it is.
        assert!(!p.move_section(b, Some(b1)) && !p.move_section(c, Some(b)));
        // A step: past its sibling, never out of its parent.
        assert!(p.step_section(b, true));
        assert_eq!(headings(&p), ["#A", "a", "#B", "##B1", "b1", "##B2", "#C", "c"]);
        assert!(p.step_section(b2, true) && !p.step_section(b2, true));
        assert_eq!(headings(&p), ["#A", "a", "#B", "##B2", "##B1", "b1", "#C", "c"]);
        assert!(p.step_section(b2, false) && !p.step_section(b2, false));
        assert!(p.step_section(a, false));
        assert_eq!(headings(&p), ["#B", "##B1", "b1", "##B2", "#A", "a", "#C", "c"]);
        // Levels: the subsections follow; none goes above 1.
        assert!(p.shift_section(b, 1));
        assert_eq!(headings(&p)[..4], ["##B", "###B1", "b1", "###B2"]);
        assert!(!p.shift_section(a, -1) && p.shift_section(b, -1));
        assert!(!p.move_section(p.blocks[2].id, None), "a paragraph is no section");
    }
}

#[cfg(test)]
mod panel_tests {
    use super::*;

    fn runs_text(runs: &[Run]) -> String {
        runs.iter().map(|r| r.text.as_str()).collect()
    }

    #[test]
    fn panels_are_added_typed_in_labelled_and_removed() {
        let mut p = Paper::default();
        p.paragraph("See @fig:b.");
        let f = p.push(BlockKind::Figure {
            src: "assets/a.png".into(),
            caption: vec![Run::plain("Both.")],
            label: "fig:ab".into(),
            width: None,
            panels: vec![],
            alt: String::new(),
            landscape: false,
            wide: false,
            crop: None,
        });
        assert!(p.add_panel(f, "assets/b.png"));
        let block = p.block(f).unwrap();
        assert_eq!(block.text(), "Both.\n\n");
        assert_eq!(block.pieces(), vec![(0, 5), (6, 0), (7, 0)]);
        // Typing in the second panel's caption.
        let at = p.insert_text(Pos::new(f, 7), "Storm.");
        assert_eq!(at, Pos::new(f, 13));
        p.insert_text(Pos::new(f, 6), "Calm.");
        let BlockKind::Figure { src, panels, .. } = &p.block(f).unwrap().kind else { panic!() };
        assert!(src.is_empty());
        assert_eq!(panels[0].src, "assets/a.png");
        assert_eq!(runs_text(&panels[0].caption), "Calm.");
        assert_eq!(runs_text(&panels[1].caption), "Storm.");
        assert_eq!(p.block(f).unwrap().panel_at(13), Some(1));
        // Backspace at the start of a caption deletes nothing.
        p.backspace(Pos::new(f, 6));
        assert_eq!(p.block(f).unwrap().text(), "Both.\nCalm.\nStorm.");
        // Labels are unique, the figure's and its panels' together.
        assert!(!p.set_panel_label(f, 1, "fig:ab"));
        assert!(p.set_panel_label(f, 1, "fig:b"));
        assert!(p.set_panel_label(f, 1, "fig:b"));
        assert!(!p.set_label(f, "fig:b"));
        assert_eq!(p.labels(), ["fig:ab", "fig:b"]);
        assert_eq!(p.free_label("fig"), "fig:1");
        p.move_panel(f, 1, true);
        let BlockKind::Figure { panels, .. } = &p.block(f).unwrap().kind else { panic!() };
        assert_eq!(panels[0].label, "fig:b");
        // One left: a figure of one picture again.
        assert!(p.remove_panel(f, 0));
        let BlockKind::Figure { src, panels, caption, .. } = &p.block(f).unwrap().kind else { panic!() };
        assert_eq!((src.as_str(), panels.len(), runs_text(caption).as_str()), ("assets/a.png", 0, "Both."));
    }
}

#[cfg(test)]
mod change_tests {
    use super::*;

    fn changed() -> (Paper, u64, u64) {
        let mut p = Paper::default();
        let revision = |kind| Some(Revision { kind, author: "Ana".into(), date: String::new() });
        let runs = vec![
            Run::plain("Deep "),
            Run { text: "cold ".into(), revision: revision(RevisionKind::Insertion), ..Run::default() },
            Run { text: "warm ".into(), revision: revision(RevisionKind::Deletion), ..Run::default() },
            Run::plain("water."),
        ];
        let a = p.push(BlockKind::Paragraph(Paragraph { runs: runs.clone(), ..Default::default() }));
        let b = p.push(BlockKind::Paragraph(Paragraph { runs, ..Default::default() }));
        (p, a, b)
    }

    #[test]
    fn changes_are_accepted_or_rejected() {
        let (mut p, a, b) = changed();
        // The caret in "cold": that change alone.
        assert_eq!(p.resolve_changes(Some((Pos { block: a, offset: 7 }, Pos { block: a, offset: 7 })), false), 1);
        assert_eq!(p.block(a).unwrap().text(), "Deep warm water.");
        assert_eq!(p.resolve_changes(None, true), 3);
        assert_eq!(p.block(a).unwrap().text(), "Deep water.");
        assert_eq!(p.block(b).unwrap().text(), "Deep cold water.");
        assert_eq!(p.block(b).unwrap().runs().unwrap().len(), 1);
        assert_eq!(p.resolve_changes(None, true), 0);
    }

    #[test]
    fn tracked_edits_mark_the_text() {
        let mut p = Paper::default();
        let a = p.paragraph("Deep warm water.");
        let at = |offset| Pos { block: a, offset };
        // "warm" deleted, "cold" typed after it.
        let (_, end) = p.delete_tracked(at(5), at(9), "Ana");
        assert_eq!(end, at(9));
        let caret = p.insert_tracked(end, "cold", "Ana");
        assert_eq!(caret, at(13));
        let md = crate::paper::markdown::to_markdown(&p);
        assert!(md.contains("Deep [warm]{deletion author=Ana date="), "{md}");
        assert!(md.contains("[cold]{insertion author=Ana date="), "{md}");
        // Deleting tracked text: what was inserted goes, the deleted stays.
        let (_, end) = p.delete_tracked(at(5), at(13), "Ana");
        assert_eq!(end, at(9));
        assert_eq!(p.block(a).unwrap().text(), "Deep warm water.");
        // The words that count are those that read.
        assert_eq!(p.count().text.words, 2);
        assert_eq!(p.resolve_changes(None, false), 1);
        assert_eq!(p.block(a).unwrap().runs().unwrap().len(), 1);
    }

    #[test]
    fn the_next_change_wraps_around() {
        let (p, a, b) = changed();
        let at = |block, offset| Pos { block, offset };
        // Side by side, an insertion and a deletion are one change.
        assert_eq!(p.next_change(at(a, 0), false), Some((at(a, 5), at(a, 15))));
        assert_eq!(p.next_change(at(a, 15), false), Some((at(b, 5), at(b, 15))));
        assert_eq!(p.next_change(at(b, 15), false), Some((at(a, 5), at(a, 15))));
        assert_eq!(p.next_change(at(b, 5), true), Some((at(a, 5), at(a, 15))));
    }
}
