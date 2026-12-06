//! Comments on passages, as Word comments: ranges in the text, the
//! comments' part, and the part that threads the replies and marks the
//! resolved ones.

use std::fmt::Write as _;

use deck_core::paper::Comment;
use deck_core::Run;

use crate::typst_omml::xml;

/// A comment as Word numbers it: the comment and each reply has an id.
pub struct Numbered<'a> {
    pub comment: &'a Comment,
    /// The id of the comment, then those of its replies.
    pub ids: Vec<usize>,
}

/// Where a passage can start or end in a text: never inside a `$…$`
/// formula, a `^[…]` footnote or an `@name` reference, nor inside a math
/// run. One entry per character boundary.
pub fn safe_points(runs: &[Run]) -> Vec<bool> {
    let mut safe = vec![true];
    for run in runs {
        let chars: Vec<char> = run.text.chars().collect();
        if run.math {
            safe.extend(std::iter::repeat_n(false, chars.len().saturating_sub(1)));
            if !chars.is_empty() {
                safe.push(true);
            }
            continue;
        }
        let (mut math, mut note, mut name) = (false, 0usize, false);
        for (i, &c) in chars.iter().enumerate() {
            let escaped = i > 0 && chars[i - 1] == '\\';
            if name && !(c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.')) {
                name = false;
            }
            if c == '$' && !escaped {
                math = !math;
            } else if (!math && c == '^' && chars.get(i + 1) == Some(&'['))
                || (note > 0 && c == '[' && i > 0 && chars[i - 1] != '^')
            {
                note += 1;
            } else if note > 0 && c == ']' && !escaped {
                note -= 1;
                safe.push(note == 0 && !math);
                continue;
            } else if !math && note == 0 && c == '@' {
                name = true;
            }
            // The boundary after this character.
            let word = |k: usize| chars.get(k).is_some_and(|n| n.is_alphanumeric() || *n == '_');
            let joint = |k: usize| chars.get(k).is_some_and(|n| matches!(n, '-' | ':' | '.')) && word(k + 1);
            let next_is_name = name && (word(i + 1) || joint(i + 1));
            safe.push(!math && note == 0 && !next_is_name && !(c == '^' && chars.get(i + 1) == Some(&'[')));
        }
    }
    safe
}

/// Moves a passage outwards until both its ends are safe.
pub fn widen(safe: &[bool], start: usize, end: usize) -> (usize, usize) {
    let last = safe.len().saturating_sub(1);
    let mut start = start.min(last);
    while start > 0 && !safe[start] {
        start -= 1;
    }
    let mut end = end.clamp(start, last);
    while end < last && !safe[end] {
        end += 1;
    }
    (start, end)
}

/// The runs between two character offsets of their text.
pub fn slice(runs: &[Run], from: usize, to: usize) -> Vec<Run> {
    let mut out = vec![];
    let mut at = 0;
    for run in runs {
        let len = run.text.chars().count();
        let (a, b) = (from.max(at), to.min(at + len));
        if a < b {
            let text = run.text.chars().skip(a - at).take(b - a).collect();
            out.push(Run { text, ..run.clone() });
        }
        at += len;
    }
    out
}

/// Where a comment starts in the document.
pub fn range_start(ids: &[usize]) -> String {
    ids.iter().map(|id| format!("<w:commentRangeStart w:id=\"{id}\"/>")).collect()
}

/// Where a comment ends, and the mark that shows it.
pub fn range_end(ids: &[usize]) -> String {
    ids.iter()
        .map(|id| {
            format!(
                "<w:commentRangeEnd w:id=\"{id}\"/><w:r><w:rPr><w:rStyle w:val=\"CommentReference\"/></w:rPr><w:commentReference w:id=\"{id}\"/></w:r>"
            )
        })
        .collect()
}

/// The id of a comment's (last) paragraph, which threads the replies.
fn para_id(id: usize) -> String {
    format!("{:08X}", 0x1000_0000 + id)
}

fn initials(author: &str) -> String {
    author.split_whitespace().filter_map(|w| w.chars().next()).flat_map(char::to_uppercase).collect()
}

fn one(out: &mut String, id: usize, text: &str, author: &str, date: &str) {
    let author = if author.trim().is_empty() { "decker" } else { author.trim() };
    let _ =
        write!(out, "<w:comment w:id=\"{id}\" w:author=\"{}\" w:initials=\"{}\"", xml(author), xml(&initials(author)));
    if !date.is_empty() {
        let _ = write!(out, " w:date=\"{}\"", xml(date));
    }
    out.push('>');
    let lines: Vec<&str> = text.lines().collect();
    let lines = if lines.is_empty() { vec![""] } else { lines };
    for (i, line) in lines.iter().enumerate() {
        // Only the last paragraph carries the id that threads the replies.
        let para = if i + 1 == lines.len() { format!(" w14:paraId=\"{}\"", para_id(id)) } else { String::new() };
        let _ = write!(out, "<w:p{para}><w:pPr><w:pStyle w:val=\"CommentText\"/></w:pPr>");
        if i == 0 {
            *out += "<w:r><w:rPr><w:rStyle w:val=\"CommentReference\"/></w:rPr><w:annotationRef/></w:r>";
        }
        if !line.is_empty() {
            let _ = write!(out, "<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>", xml(line));
        }
        *out += "</w:p>";
    }
    *out += "</w:comment>";
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// `word/comments.xml`: each comment, then its replies.
pub fn part(comments: &[Numbered]) -> String {
    let mut out = format!(
        "{HEAD}<w:comments xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\">"
    );
    for numbered in comments {
        let c = numbered.comment;
        one(&mut out, numbered.ids[0], &c.text, &c.author, &c.date);
        for (reply, id) in c.replies.iter().zip(&numbered.ids[1..]) {
            one(&mut out, *id, &reply.text, &reply.author, &reply.date);
        }
    }
    out += "</w:comments>";
    out
}

/// `word/commentsExtended.xml`: the replies under their comment, and
/// which threads are done with.
pub fn extended(comments: &[Numbered]) -> String {
    let mut out = format!(
        "{HEAD}<w15:commentsEx xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\" xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" mc:Ignorable=\"w15\">"
    );
    for numbered in comments {
        let done = if numbered.comment.resolved { "1" } else { "0" };
        let first = para_id(numbered.ids[0]);
        let _ = write!(out, "<w15:commentEx w15:paraId=\"{first}\" w15:done=\"{done}\"/>");
        for id in &numbered.ids[1..] {
            let _ = write!(
                out,
                "<w15:commentEx w15:paraId=\"{}\" w15:paraIdParent=\"{first}\" w15:done=\"{done}\"/>",
                para_id(*id)
            );
        }
    }
    out += "</w15:commentsEx>";
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(text: &str) -> Vec<Run> {
        vec![Run { text: text.into(), ..Run::default() }]
    }

    #[test]
    fn passages_do_not_cut_formulas_notes_or_references() {
        let text = "a $x+y$ b^[note] see @fig:one end";
        let safe = safe_points(&runs(text));
        assert_eq!(safe.len(), text.chars().count() + 1);
        // Inside the formula: widened to it.
        assert_eq!(widen(&safe, 4, 5), (2, 7));
        // Inside the note.
        let note = text.find("note").unwrap();
        let (s, e) = widen(&safe, note, note + 2);
        assert_eq!(&text[s..e], "^[note]");
        // Inside the reference.
        let r = text.find("fig").unwrap();
        let (s, e) = widen(&safe, r, r + 1);
        assert_eq!(&text[s..e], "@fig:one");
        // Plain words are kept as they are.
        assert_eq!(widen(&safe, 0, 1), (0, 1));
        let end = text.find("end").unwrap();
        assert_eq!(widen(&safe, end, end + 3), (end, end + 3));
    }

    #[test]
    fn runs_are_sliced_with_their_style() {
        let runs = vec![
            Run { text: "bold ".into(), bold: true, ..Run::default() },
            Run { text: "plain".into(), ..Run::default() },
        ];
        let middle = slice(&runs, 2, 7);
        assert_eq!(middle.len(), 2);
        assert_eq!((middle[0].text.as_str(), middle[0].bold), ("ld ", true));
        assert_eq!((middle[1].text.as_str(), middle[1].bold), ("pl", false));
    }
}
