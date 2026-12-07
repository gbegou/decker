//! Editing the text of a box by a flat character index: paragraphs are
//! joined by `\n`, runs are concatenated, a formula run counts as its
//! source characters. Edits keep the runs' styles.

use crate::model::{Align, Color, Paragraph, Run, Script};
use serde::{Deserialize, Serialize};

/// The flat text of paragraphs, `\n` between paragraphs.
pub fn flat_text(paragraphs: &[Paragraph]) -> String {
    paragraphs.iter().map(Paragraph::text).collect::<Vec<_>>().join("\n")
}

/// A `$` that stays a dollar sign: the delimiters of a formula shown as
/// its source while the caret is in it. One character, like `$`, so flat
/// indices do not move.
pub const RAW_DOLLAR: char = '\u{E024}';

/// Shows the formula typed as `$...$` around flat index `caret` as its
/// source, by turning its two dollars into [`RAW_DOLLAR`]. The caret is in
/// it when after its first dollar and up to before its last. Returns whether
/// there was one.
pub fn raw_formula(paragraphs: &mut [Paragraph], caret: usize) -> bool {
    let mut base = 0;
    for p in paragraphs.iter_mut() {
        for r in p.runs.iter_mut() {
            let chars: Vec<char> = r.text.chars().collect();
            if r.math {
                base += chars.len();
                continue;
            }
            let mut i = 0;
            while i < chars.len() {
                if chars[i] == '$' && (i == 0 || chars[i - 1] != '\\') {
                    if let Some(len) = chars[i + 1..].iter().position(|&c| c == '$').filter(|&l| l > 0) {
                        let end = i + len + 1;
                        if base + i < caret && caret <= base + end {
                            let mut out = chars.clone();
                            out[i] = RAW_DOLLAR;
                            out[end] = RAW_DOLLAR;
                            r.text = out.into_iter().collect();
                            return true;
                        }
                        i = end + 1;
                        continue;
                    }
                }
                i += 1;
            }
            base += chars.len();
        }
        base += 1; // the paragraph break
    }
    false
}

/// `paragraphs` with `prefix` before the first one's text, in the style
/// of its first run (a placeholder's prefix as drawn).
pub fn with_prefix(paragraphs: &[Paragraph], prefix: &str) -> Vec<Paragraph> {
    let mut out = paragraphs.to_vec();
    if prefix.is_empty() {
        return out;
    }
    if out.is_empty() {
        out.push(Paragraph::default());
    }
    let first = &mut out[0];
    let style = first.runs.first().cloned().unwrap_or_default();
    first.runs.insert(0, Run { text: prefix.to_string(), math: false, ..style });
    out
}

/// The number of characters, paragraph breaks included.
pub fn len(paragraphs: &[Paragraph]) -> usize {
    flat_text(paragraphs).chars().count()
}

/// Where a flat index falls: paragraph, run and character offset in it.
/// An index on a paragraph break maps to the end of that paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    pub paragraph: usize,
    pub run: usize,
    pub offset: usize,
}

/// Locates `at` (clamped to the end). At a boundary between two runs the
/// previous run wins, so that typing there continues its style. An empty
/// paragraph gives run 0, offset 0, whether or not the run exists.
pub fn locate(paragraphs: &[Paragraph], at: usize) -> Pos {
    let mut remaining = at;
    for (pi, p) in paragraphs.iter().enumerate() {
        let plen: usize = p.runs.iter().map(|r| r.text.chars().count()).sum();
        if remaining <= plen {
            let mut off = remaining;
            for (ri, r) in p.runs.iter().enumerate() {
                let rlen = r.text.chars().count();
                if off <= rlen {
                    return Pos { paragraph: pi, run: ri, offset: off };
                }
                off -= rlen;
            }
            return Pos { paragraph: pi, run: 0, offset: 0 };
        }
        remaining -= plen + 1;
    }
    let last = paragraphs.len().saturating_sub(1);
    let run = paragraphs.get(last).map(|p| p.runs.len().saturating_sub(1)).unwrap_or(0);
    let offset = paragraphs.get(last).and_then(|p| p.runs.last()).map(|r| r.text.chars().count()).unwrap_or(0);
    Pos { paragraph: last, run, offset }
}

fn byte_at(s: &str, chars: usize) -> usize {
    s.char_indices().nth(chars).map(|(b, _)| b).unwrap_or(s.len())
}

/// Inserts `text` at `at`; a `\n` starts a new paragraph with the same
/// alignment and bullet. Returns the index after the inserted text.
pub fn insert(paragraphs: &mut Vec<Paragraph>, at: usize, text: &str) -> usize {
    if paragraphs.is_empty() {
        paragraphs.push(Paragraph::default());
    }
    let mut at = at.min(len(paragraphs));
    for c in text.chars() {
        let pos = locate(paragraphs, at);
        let p = &mut paragraphs[pos.paragraph];
        if p.runs.is_empty() {
            // Inherit the style of the previous paragraph's last run.
            let style = paragraphs[..pos.paragraph].iter().rev().find_map(|q| q.runs.last().cloned());
            paragraphs[pos.paragraph].runs.push(Run { text: String::new(), ..style.unwrap_or_default() });
        }
        if c == '\n' {
            let p = &mut paragraphs[pos.paragraph];
            let run = &mut p.runs[pos.run];
            let b = byte_at(&run.text, pos.offset);
            let tail_text = run.text.split_off(b);
            let mut tail = p.runs.split_off(pos.run + 1);
            let mut first = p.runs[pos.run].clone();
            first.text = tail_text;
            tail.insert(0, first);
            let new = Paragraph { runs: tail, align: p.align, bullet: p.bullet };
            paragraphs.insert(pos.paragraph + 1, new);
        } else {
            let runs = &mut paragraphs[pos.paragraph].runs;
            let run = &mut runs[pos.run];
            if run.index.is_some() && pos.offset > 0 && pos.offset == run.text.chars().count() {
                // Text typed after an index entry is not part of it.
                let after = Run { text: c.to_string(), index: None, ..run.clone() };
                runs.insert(pos.run + 1, after);
            } else {
                let b = byte_at(&run.text, pos.offset);
                run.text.insert(b, c);
            }
        }
        at += 1;
    }
    at
}

/// Deletes the characters in `from..to`; a deleted paragraph break merges
/// the two paragraphs. Returns `from`.
pub fn delete(paragraphs: &mut Vec<Paragraph>, from: usize, to: usize) -> usize {
    let total = len(paragraphs);
    let (from, to) = (from.min(total), to.min(total));
    if from >= to {
        return from;
    }
    for _ in from..to {
        let pos = locate(paragraphs, from);
        let p = &paragraphs[pos.paragraph];
        let at_end = p.runs.get(pos.run).map(|r| pos.offset >= r.text.chars().count()).unwrap_or(true)
            && pos.run + 1 >= p.runs.len();
        if at_end {
            // The character after the caret is the paragraph break.
            if pos.paragraph + 1 < paragraphs.len() {
                let next = paragraphs.remove(pos.paragraph + 1);
                paragraphs[pos.paragraph].runs.extend(next.runs);
            }
        } else {
            // Inside a run, or at the boundary to the next run.
            let p = &mut paragraphs[pos.paragraph];
            let (ri, off) = if pos.offset >= p.runs[pos.run].text.chars().count() {
                (pos.run + 1, 0)
            } else {
                (pos.run, pos.offset)
            };
            let run = &mut p.runs[ri];
            let b = byte_at(&run.text, off);
            if b < run.text.len() {
                run.text.remove(b);
            }
            if run.text.is_empty() && p.runs.len() > 1 {
                p.runs.remove(ri);
            }
        }
    }
    from
}

/// A change of run style over a range. Unset fields keep the run's value;
/// `size` 0, `color` "" and `font` "" reset to the default.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StyleChange {
    #[serde(default)]
    pub bold: Option<bool>,
    #[serde(default)]
    pub italic: Option<bool>,
    /// Toggle bold: on unless every run of the range is bold already.
    #[serde(default)]
    pub toggle_bold: bool,
    #[serde(default)]
    pub toggle_italic: bool,
    #[serde(default)]
    pub toggle_underline: bool,
    #[serde(default)]
    pub toggle_strike: bool,
    #[serde(default)]
    pub toggle_smallcaps: bool,
    #[serde(default)]
    pub toggle_highlight: bool,
    /// Makes the text an entry of the index (`""`: under its own words,
    /// else under the term given), or no longer one (`None` inside).
    #[serde(default, deserialize_with = "present")]
    pub index: Option<Option<String>>,
    /// Gives the text a character style of the document's own, or takes
    /// it off (`None` inside).
    #[serde(default, deserialize_with = "present")]
    pub style: Option<Option<String>>,
    /// Raises or lowers the text, unless all of it is already: then it
    /// goes back on the line.
    #[serde(default)]
    pub toggle_script: Option<Script>,
    #[serde(default)]
    pub size: Option<f64>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub font: Option<String>,
}

/// A change of paragraph style over a range. `bullet` -1 removes the
/// bullet, 0 and above sets the level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ParagraphChange {
    #[serde(default)]
    pub align: Option<Align>,
    #[serde(default)]
    pub bullet: Option<i32>,
}

/// Marks the text from `from` to `to` as inserted by a tracked change.
pub fn mark_inserted(paragraphs: &mut [Paragraph], from: usize, to: usize, revision: &crate::model::Revision) {
    if from >= to {
        return;
    }
    for (pi, ri) in runs_in(paragraphs, from, to) {
        paragraphs[pi].runs[ri].revision = Some(revision.clone());
    }
}

/// Deletes the text from `from` to `to` as a tracked change: what was
/// inserted (a tracked insertion) goes, the rest stays, marked deleted.
/// Returns how many characters went.
pub fn mark_deleted(paragraphs: &mut [Paragraph], from: usize, to: usize, revision: &crate::model::Revision) -> usize {
    if from >= to {
        return 0;
    }
    let mut gone = 0;
    for (pi, ri) in runs_in(paragraphs, from, to).into_iter().rev() {
        let run = &mut paragraphs[pi].runs[ri];
        match run.revision.as_ref().map(|r| r.kind) {
            Some(crate::model::RevisionKind::Insertion) => {
                gone += run.text.chars().count();
                paragraphs[pi].runs.remove(ri);
            }
            Some(crate::model::RevisionKind::Deletion) => {}
            None => run.revision = Some(revision.clone()),
        }
    }
    gone
}

/// A field given, `null` included (which clears it): `Some(None)`.
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// The style found over a range, for a toolbar: `bold` and `italic` are
/// true when every run has them; the others come from the first run.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct StyleInfo {
    pub bold: bool,
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub strike: bool,
    #[serde(default)]
    pub smallcaps: bool,
    #[serde(default)]
    pub highlight: bool,
    /// The index term of the first run, when it is an entry.
    #[serde(default)]
    pub index: Option<String>,
    /// The character style of the first run (or the run at the caret).
    #[serde(default)]
    pub style: Option<String>,
    /// The place of the text when it is all the same, else normal.
    #[serde(default)]
    pub script: Script,
    pub size: Option<f64>,
    pub color: Option<Color>,
    pub font: Option<String>,
    pub align: Align,
    pub bullet: Option<u8>,
}

/// Makes a run boundary at flat index `at`, splitting the run it falls in.
fn split_at(paragraphs: &mut [Paragraph], at: usize) {
    let pos = locate(paragraphs, at);
    let Some(p) = paragraphs.get_mut(pos.paragraph) else { return };
    let Some(run) = p.runs.get_mut(pos.run) else { return };
    let len = run.text.chars().count();
    if pos.offset == 0 || pos.offset >= len {
        return;
    }
    let b = byte_at(&run.text, pos.offset);
    let tail = run.text.split_off(b);
    let mut second = run.clone();
    second.text = tail;
    p.runs.insert(pos.run + 1, second);
}

/// The (paragraph, run) pairs whose text lies within `from..to`, after
/// splitting at both ends. An empty range selects the run at `from`.
fn runs_in(paragraphs: &mut [Paragraph], from: usize, to: usize) -> Vec<(usize, usize)> {
    let (from, to) = (from.min(to), from.max(to));
    split_at(paragraphs, from);
    split_at(paragraphs, to);
    let mut out = vec![];
    let mut index = 0usize;
    for (pi, p) in paragraphs.iter().enumerate() {
        for (ri, r) in p.runs.iter().enumerate() {
            let len = r.text.chars().count();
            let (start, end) = (index, index + len);
            let inside = if from == to {
                start <= from && from <= end && (len > 0 || p.runs.len() == 1)
            } else {
                start < to && end > from
            };
            if inside && (from != to || out.is_empty()) {
                out.push((pi, ri));
            }
            index = end;
        }
        index += 1;
    }
    out
}

/// Merges adjacent runs of equal style and drops empty runs (a paragraph
/// keeps one run when it would have none left).
pub fn normalize(paragraphs: &mut [Paragraph]) {
    for p in paragraphs.iter_mut() {
        let mut merged: Vec<Run> = vec![];
        for r in p.runs.drain(..) {
            match merged.last_mut() {
                Some(last) if same_style(last, &r) => last.text.push_str(&r.text),
                _ => merged.push(r),
            }
        }
        let keep_one = merged.first().cloned();
        merged.retain(|r| !r.text.is_empty());
        if merged.is_empty() {
            if let Some(mut r) = keep_one {
                r.text.clear();
                merged.push(r);
            }
        }
        p.runs = merged;
    }
}

fn same_style(a: &Run, b: &Run) -> bool {
    a.bold == b.bold
        && a.italic == b.italic
        && a.size == b.size
        && a.color == b.color
        && a.font == b.font
        && a.math == b.math
        && a.underline == b.underline
        && a.strike == b.strike
        && a.script == b.script
        && a.smallcaps == b.smallcaps
        && a.highlight == b.highlight
        && a.index == b.index
        && a.style == b.style
        // One change goes on from second to second: its first date stays.
        && a.revision.as_ref().map(|r| (r.kind, &r.author)) == b.revision.as_ref().map(|r| (r.kind, &r.author))
}

/// Applies `change` to the runs in `from..to` (the whole paragraph set
/// when `from == to == usize::MAX`), creating run boundaries as needed.
pub fn apply_style(paragraphs: &mut [Paragraph], from: usize, to: usize, change: &StyleChange) {
    let targets = if from == usize::MAX {
        paragraphs.iter().enumerate().flat_map(|(pi, p)| (0..p.runs.len()).map(move |ri| (pi, ri))).collect()
    } else {
        runs_in(paragraphs, from, to)
    };
    let all_bold = targets.iter().all(|&(pi, ri)| paragraphs[pi].runs[ri].bold);
    let all_italic = targets.iter().all(|&(pi, ri)| paragraphs[pi].runs[ri].italic);
    let all = |f: &dyn Fn(&Run) -> bool| targets.iter().all(|&(pi, ri)| f(&paragraphs[pi].runs[ri]));
    let all_underline = all(&|r| r.underline);
    let all_strike = all(&|r| r.strike);
    let all_smallcaps = all(&|r| r.smallcaps);
    let all_highlight = all(&|r| r.highlight);
    let script = change.toggle_script.map(|s| if all(&|r| r.script == s) { Script::Normal } else { s });
    for (pi, ri) in targets {
        let r = &mut paragraphs[pi].runs[ri];
        if let Some(b) = change.bold {
            r.bold = b;
        }
        if change.toggle_bold {
            r.bold = !all_bold;
        }
        if let Some(i) = change.italic {
            r.italic = i;
        }
        if change.toggle_italic {
            r.italic = !all_italic;
        }
        if change.toggle_underline {
            r.underline = !all_underline;
        }
        if change.toggle_strike {
            r.strike = !all_strike;
        }
        if change.toggle_smallcaps {
            r.smallcaps = !all_smallcaps;
        }
        if change.toggle_highlight {
            r.highlight = !all_highlight;
        }
        if let Some(style) = &change.style {
            r.style = style.as_ref().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        }
        if let Some(index) = &change.index {
            r.index = index.as_ref().map(|t| t.trim().to_string());
        }
        if let Some(script) = script {
            r.script = script;
        }
        if let Some(size) = change.size {
            r.size = if size > 0.0 { Some(size) } else { None };
        }
        if let Some(c) = &change.color {
            r.color = if c.is_empty() { None } else { Color::from_hex(c).ok() };
        }
        if let Some(f) = &change.font {
            r.font = if f.is_empty() { None } else { Some(f.clone()) };
        }
    }
    normalize(paragraphs);
}

/// Applies `change` to the paragraphs touched by `from..to` (all of them
/// when `from == usize::MAX`).
pub fn apply_paragraph(paragraphs: &mut [Paragraph], from: usize, to: usize, change: &ParagraphChange) {
    let (from, to) = (from.min(to), from.max(to));
    let mut index = 0usize;
    for p in paragraphs.iter_mut() {
        let len: usize = p.runs.iter().map(|r| r.text.chars().count()).sum();
        let (start, end) = (index, index + len);
        let touched = from == usize::MAX || (start <= to && end >= from);
        if touched {
            if let Some(a) = change.align {
                p.align = a;
            }
            if let Some(b) = change.bullet {
                p.bullet = if b < 0 { None } else { Some(b.min(8) as u8) };
            }
        }
        index = end + 1;
    }
}

/// The style over `from..to` (the first run's for the single values).
pub fn style_info(paragraphs: &[Paragraph], from: usize, to: usize) -> StyleInfo {
    let mut copy: Vec<Paragraph> = paragraphs.to_vec();
    let targets = if from == usize::MAX {
        copy.iter().enumerate().flat_map(|(pi, p)| (0..p.runs.len()).map(move |ri| (pi, ri))).collect::<Vec<_>>()
    } else {
        runs_in(&mut copy, from, to)
    };
    let first = targets.first().map(|&(pi, ri)| copy[pi].runs[ri].clone());
    let pos = locate(&copy, if from == usize::MAX { 0 } else { from.min(to) });
    let para = copy.get(pos.paragraph);
    StyleInfo {
        bold: !targets.is_empty() && targets.iter().all(|&(pi, ri)| copy[pi].runs[ri].bold),
        italic: !targets.is_empty() && targets.iter().all(|&(pi, ri)| copy[pi].runs[ri].italic),
        underline: !targets.is_empty() && targets.iter().all(|&(pi, ri)| copy[pi].runs[ri].underline),
        strike: !targets.is_empty() && targets.iter().all(|&(pi, ri)| copy[pi].runs[ri].strike),
        smallcaps: !targets.is_empty() && targets.iter().all(|&(pi, ri)| copy[pi].runs[ri].smallcaps),
        highlight: !targets.is_empty() && targets.iter().all(|&(pi, ri)| copy[pi].runs[ri].highlight),
        // At a caret, the entry it is in.
        index: match &first {
            Some(r) => r.index.clone(),
            None => para.and_then(|p| p.runs.get(pos.run)).and_then(|r| r.index.clone()),
        },
        style: match &first {
            Some(r) => r.style.clone(),
            None => para.and_then(|p| p.runs.get(pos.run)).and_then(|r| r.style.clone()),
        },
        script: match first.as_ref().map(|r| r.script) {
            Some(s) if targets.iter().all(|&(pi, ri)| copy[pi].runs[ri].script == s) => s,
            _ => Script::Normal,
        },
        size: first.as_ref().and_then(|r| r.size),
        color: first.as_ref().and_then(|r| r.color),
        font: first.as_ref().and_then(|r| r.font.clone()),
        align: para.map(|p| p.align).unwrap_or_default(),
        bullet: para.and_then(|p| p.bullet),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn typing_after_an_index_entry_leaves_it() {
        let mut ps = vec![Paragraph {
            runs: vec![Run { text: "waves".into(), index: Some(String::new()), ..Run::default() }],
            ..Paragraph::default()
        }];
        insert(&mut ps, 5, " rise");
        insert(&mut ps, 2, "a");
        normalize(&mut ps);
        let texts: Vec<(&str, bool)> = ps[0].runs.iter().map(|r| (r.text.as_str(), r.index.is_some())).collect();
        assert_eq!(texts, [("waaves", true), (" rise", false)]);
    }

    #[test]
    fn raw_formula_around_the_caret() {
        let mut ps =
            vec![Paragraph { runs: vec![Run::plain("ab"), Run::plain("x $\\alpha$ y")], ..Default::default() }];
        assert!(!raw_formula(&mut ps, 4)); // before the first dollar
        assert!(raw_formula(&mut ps, 5));
        assert_eq!(ps[0].runs[1].text, format!("x {RAW_DOLLAR}\\alpha{RAW_DOLLAR} y"));
        let mut ps = vec![Paragraph { runs: vec![Run::plain("$x$")], ..Default::default() }];
        assert!(raw_formula(&mut ps, 2)); // before the closing dollar
        assert!(!raw_formula(&mut [Paragraph { runs: vec![Run::plain("$x$")], ..Default::default() }], 3));
        assert!(!raw_formula(&mut [Paragraph { runs: vec![Run::plain("$x$ ")], ..Default::default() }], 4));
    }

    use super::*;

    fn bold(t: &str) -> Run {
        Run { text: t.into(), bold: true, ..Default::default() }
    }

    fn sample() -> Vec<Paragraph> {
        vec![
            Paragraph { runs: vec![Run::plain("Hello "), bold("world")], ..Default::default() },
            Paragraph { runs: vec![Run::plain("second")], bullet: Some(0), ..Default::default() },
        ]
    }

    #[test]
    fn flat_and_locate() {
        let p = sample();
        assert_eq!(flat_text(&p), "Hello world\nsecond");
        assert_eq!(len(&p), 18);
        assert_eq!(locate(&p, 0), Pos { paragraph: 0, run: 0, offset: 0 });
        assert_eq!(locate(&p, 6), Pos { paragraph: 0, run: 0, offset: 6 }, "end of first run, start of bold");
        assert_eq!(locate(&p, 7), Pos { paragraph: 0, run: 1, offset: 1 });
        assert_eq!(locate(&p, 11), Pos { paragraph: 0, run: 1, offset: 5 }, "on the paragraph break");
        assert_eq!(locate(&p, 12), Pos { paragraph: 1, run: 0, offset: 0 });
        assert_eq!(locate(&p, 99), Pos { paragraph: 1, run: 0, offset: 6 });
    }

    #[test]
    fn insert_keeps_styles_and_splits_paragraphs() {
        let mut p = sample();
        assert_eq!(insert(&mut p, 8, "XY"), 10);
        assert_eq!(p[0].runs[1].text, "woXYrld", "typed inside the bold run stays bold");
        insert(&mut p, 5, "\n");
        assert_eq!(p.len(), 3);
        assert_eq!(p[0].runs[0].text, "Hello");
        assert_eq!(p[1].runs[0].text, " ");
        assert!(p[1].runs[1].bold);
        assert_eq!(flat_text(&p), "Hello\n world\nsecond".replace("world", "woXYrld"));
        let mut empty = vec![];
        insert(&mut empty, 0, "a\nb");
        assert_eq!(flat_text(&empty), "a\nb");
    }

    #[test]
    fn character_styles_toggle() {
        use crate::model::Script;
        let mut p = sample(); // "Hello world\nsecond"
        let sup = StyleChange { toggle_script: Some(Script::Super), ..Default::default() };
        apply_style(&mut p, 0, 5, &sup);
        assert_eq!((p[0].runs[0].text.as_str(), p[0].runs[0].script), ("Hello", Script::Super));
        assert_eq!(style_info(&p, 0, 5).script, Script::Super);
        assert_eq!(style_info(&p, 0, 8).script, Script::Normal, "not all raised");
        let sub = StyleChange { toggle_script: Some(Script::Sub), ..Default::default() };
        apply_style(&mut p, 0, 5, &sub);
        assert_eq!(p[0].runs[0].script, Script::Sub, "from raised to lowered");
        apply_style(&mut p, 0, 5, &sub);
        assert_eq!(p[0].runs[0].script, Script::Normal, "and back");
        let underline = StyleChange {
            toggle_underline: true,
            toggle_strike: true,
            toggle_smallcaps: true,
            toggle_highlight: true,
            ..Default::default()
        };
        apply_style(&mut p, 0, 2, &underline);
        let info = style_info(&p, 0, 2);
        assert!(info.underline && info.strike && info.smallcaps && info.highlight);
        apply_style(&mut p, 0, 2, &underline);
        assert_eq!(p[0].runs[0].text, "Hello ", "the same style again: one run");
    }

    #[test]
    fn styles_split_and_merge_runs() {
        let mut p = sample(); // "Hello world\nsecond", "world" bold
        apply_style(&mut p, 2, 4, &StyleChange { italic: Some(true), ..Default::default() });
        let texts: Vec<(String, bool, bool)> = p[0].runs.iter().map(|r| (r.text.clone(), r.bold, r.italic)).collect();
        assert_eq!(
            texts,
            [
                ("He".into(), false, false),
                ("ll".into(), false, true),
                ("o ".into(), false, false),
                ("world".into(), true, false)
            ]
        );
        // Removing italic again merges the three plain runs back into one.
        apply_style(&mut p, 2, 4, &StyleChange { italic: Some(false), ..Default::default() });
        assert_eq!(p[0].runs.len(), 2);
        // Toggle bold over a mixed range makes everything bold, then over an all-bold range removes it.
        apply_style(&mut p, 0, 11, &StyleChange { toggle_bold: true, ..Default::default() });
        assert!(p[0].runs.iter().all(|r| r.bold) && p[0].runs.len() == 1);
        apply_style(&mut p, 0, 11, &StyleChange { toggle_bold: true, ..Default::default() });
        assert!(p[0].runs.iter().all(|r| !r.bold));
        // Whole element: size and color on every run, reset with 0 and "".
        apply_style(
            &mut p,
            usize::MAX,
            usize::MAX,
            &StyleChange { size: Some(24.0), color: Some("#FF0000".into()), ..Default::default() },
        );
        assert!(p.iter().flat_map(|q| &q.runs).all(|r| r.size == Some(24.0) && r.color == Some(Color::rgb(255, 0, 0))));
        apply_style(
            &mut p,
            usize::MAX,
            usize::MAX,
            &StyleChange { size: Some(0.0), color: Some(String::new()), ..Default::default() },
        );
        assert!(p.iter().flat_map(|q| &q.runs).all(|r| r.size.is_none() && r.color.is_none()));
        // Paragraph changes touch the paragraphs of the range only.
        apply_paragraph(&mut p, 13, 13, &ParagraphChange { align: Some(Align::Center), bullet: Some(2) });
        assert_eq!((p[0].align, p[1].align, p[1].bullet), (Align::Left, Align::Center, Some(2)));
        apply_paragraph(&mut p, usize::MAX, usize::MAX, &ParagraphChange { bullet: Some(-1), ..Default::default() });
        assert!(p.iter().all(|q| q.bullet.is_none()));
        let info = style_info(&sample(), 7, 9);
        assert!(info.bold && !info.italic);
        assert!(!style_info(&sample(), 0, 11).bold, "mixed range is not all bold");
        assert_eq!(style_info(&sample(), 12, 12).bullet, Some(0));
    }

    #[test]
    fn delete_merges_paragraphs_and_drops_empty_runs() {
        let mut p = sample();
        delete(&mut p, 11, 12);
        assert_eq!(p.len(), 1);
        assert_eq!(flat_text(&p), "Hello worldsecond");
        let mut p = sample();
        delete(&mut p, 6, 11);
        assert_eq!(p[0].runs.len(), 1, "the emptied bold run is removed");
        assert_eq!(flat_text(&p), "Hello \nsecond");
        let mut p = sample();
        delete(&mut p, 0, 99);
        assert_eq!(flat_text(&p), "");
        assert_eq!(p.len(), 1);
    }
}
