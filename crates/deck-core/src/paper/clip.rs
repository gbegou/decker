//! Copied pieces of a document as the clipboard carries them to other
//! programs: plain text, and HTML that a word processor or a mail
//! program reads with its headings, lists, styles and tables.

use std::fmt::Write as _;

use super::BlockKind;
use crate::model::Run;

fn runs_text(runs: &[Run]) -> String {
    runs.iter().map(|r| if r.math { format!("${}$", r.text) } else { r.text.clone() }).collect()
}

/// The blocks as plain text: one line each, the cells of a table's row
/// separated by tabs (what a spreadsheet reads).
pub fn fragment_text(blocks: &[BlockKind]) -> String {
    let mut lines = vec![];
    for kind in blocks {
        match kind {
            BlockKind::Heading { runs, .. } | BlockKind::ListItem { runs, .. } => lines.push(runs_text(runs)),
            BlockKind::Paragraph(p) => lines.push(runs_text(&p.runs)),
            BlockKind::Theorem { runs, .. } | BlockKind::Quote { runs } | BlockKind::Styled { runs, .. } => {
                lines.push(runs_text(runs))
            }
            BlockKind::Equation { source, .. } => lines.push(source.clone()),
            BlockKind::Figure { caption, panels, .. } => {
                lines.extend(panels.iter().map(|p| runs_text(&p.caption)));
                lines.push(runs_text(caption));
            }
            BlockKind::Table { rows, caption, .. } => {
                for row in rows {
                    lines.push(row.iter().map(|cell| runs_text(cell)).collect::<Vec<_>>().join("\t"));
                }
                if !caption.is_empty() {
                    lines.push(runs_text(caption));
                }
            }
            BlockKind::Code { source, caption, .. } => {
                lines.extend(source.lines().map(String::from));
                if !caption.is_empty() {
                    lines.push(runs_text(caption));
                }
            }
            BlockKind::Raw { typst, .. } => lines.push(typst.clone()),
        }
    }
    lines.join("\n")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn runs_html(runs: &[Run]) -> String {
    let mut out = String::new();
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        let mut text = escape(&run.text).replace('\n', "<br>");
        if run.math {
            text = format!("${text}$");
        }
        let mut style = String::new();
        if let Some(color) = run.color {
            let _ = write!(style, "color:#{};", color.to_hex().trim_start_matches('#'));
        }
        if let Some(size) = run.size {
            let _ = write!(style, "font-size:{size}pt;");
        }
        if let Some(font) = &run.font {
            let _ = write!(style, "font-family:'{}';", escape(font).replace('\'', ""));
        }
        if !style.is_empty() {
            text = format!("<span style=\"{style}\">{text}</span>");
        }
        match run.script {
            crate::model::Script::Super => text = format!("<sup>{text}</sup>"),
            crate::model::Script::Sub => text = format!("<sub>{text}</sub>"),
            crate::model::Script::Normal => {}
        }
        if run.smallcaps {
            text = format!("<span style=\"font-variant:small-caps;\">{text}</span>");
        }
        if run.highlight {
            text = format!("<mark>{text}</mark>");
        }
        if run.strike {
            text = format!("<s>{text}</s>");
        }
        if run.underline {
            text = format!("<u>{text}</u>");
        }
        if run.italic {
            text = format!("<i>{text}</i>");
        }
        if run.bold {
            text = format!("<b>{text}</b>");
        }
        out += &text;
    }
    out
}

/// Closes the lists open deeper than `depth`.
fn close_to(out: &mut String, open: &mut Vec<bool>, depth: usize) {
    while open.len() > depth {
        out.push_str(if open.pop() == Some(true) { "</li></ol>" } else { "</li></ul>" });
    }
}

/// The blocks as HTML: headings, paragraphs, nested lists, tables;
/// formulas as their source between dollars.
pub fn fragment_html(blocks: &[BlockKind]) -> String {
    let mut out = String::new();
    // The lists open at each level: true for a numbered one.
    let mut open: Vec<bool> = vec![];
    for kind in blocks {
        if let BlockKind::ListItem { level, ordered, runs, start } = kind {
            let depth = usize::from(*level) + 1;
            close_to(&mut out, &mut open, depth);
            if open.len() == depth && open.last() != Some(ordered) {
                close_to(&mut out, &mut open, depth - 1);
            }
            if open.len() == depth {
                out.push_str("</li>");
            }
            while open.len() < depth {
                // A level skipped is a list in an item without text.
                let tag = if *ordered { "<ol>" } else { "<ul>" };
                out.push_str(tag);
                if open.len() + 1 < depth {
                    out.push_str("<li>");
                }
                open.push(*ordered);
            }
            // An item numbered on its own: HTML's value.
            match start.filter(|_| *ordered) {
                Some(n) => {
                    let _ = write!(out, "<li value=\"{n}\">{}", runs_html(runs));
                }
                None => {
                    let _ = write!(out, "<li>{}", runs_html(runs));
                }
            }
            continue;
        }
        close_to(&mut out, &mut open, 0);
        match kind {
            BlockKind::Heading { level, runs, .. } => {
                let level = (*level).clamp(1, 6);
                let _ = write!(out, "<h{level}>{}</h{level}>", runs_html(runs));
            }
            BlockKind::Paragraph(p) => {
                let _ = write!(out, "<p>{}</p>", runs_html(&p.runs));
            }
            BlockKind::Quote { runs } => {
                let _ = write!(out, "<blockquote><p>{}</p></blockquote>", runs_html(runs));
            }
            BlockKind::Styled { style, runs } => {
                let _ = write!(out, "<p class=\"{style}\">{}</p>", runs_html(runs));
            }
            BlockKind::Theorem { kind, name, runs, .. } => {
                let name = if name.is_empty() { String::new() } else { format!(" ({})", escape(name)) };
                let word = super::theorem_word(kind, "");
                let _ = write!(out, "<p><b>{word}{name}.</b> {}</p>", runs_html(runs));
            }
            BlockKind::Equation { source, .. } => {
                let _ = write!(out, "<p style=\"text-align:center\">$${}$$</p>", escape(source));
            }
            BlockKind::Figure { caption, panels, .. } => {
                for (k, panel) in panels.iter().enumerate() {
                    let letter = (b'a' + (k % 26) as u8) as char;
                    let _ = write!(out, "<p style=\"text-align:center\">({letter}) {}</p>", runs_html(&panel.caption));
                }
                let _ = write!(out, "<p style=\"text-align:center\">{}</p>", runs_html(caption));
            }
            BlockKind::Table { rows, header, caption, .. } => {
                out.push_str("<table>");
                if !caption.is_empty() {
                    let _ = write!(out, "<caption>{}</caption>", runs_html(caption));
                }
                for (i, row) in rows.iter().enumerate() {
                    let cell = if *header && i == 0 { "th" } else { "td" };
                    out.push_str("<tr>");
                    for runs in row {
                        let _ = write!(out, "<{cell}>{}</{cell}>", runs_html(runs));
                    }
                    out.push_str("</tr>");
                }
                out.push_str("</table>");
            }
            BlockKind::Code { source, language, caption, .. } => {
                if !caption.is_empty() {
                    let _ = write!(out, "<p>{}</p>", runs_html(caption));
                }
                let class = if language.is_empty() {
                    String::new()
                } else {
                    format!(" class=\"language-{}\"", escape(language))
                };
                let _ = write!(out, "<pre><code{class}>{}</code></pre>", escape(source));
            }
            BlockKind::Raw { typst, .. } => {
                let _ = write!(out, "<pre>{}</pre>", escape(typst));
            }
            BlockKind::ListItem { .. } => {}
        }
    }
    close_to(&mut out, &mut open, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Color, Paragraph};

    #[test]
    fn character_styles_in_html() {
        use crate::model::Script;
        let runs = vec![
            Run { text: "2".into(), script: Script::Super, underline: true, ..Run::default() },
            Run { text: "x".into(), strike: true, smallcaps: true, ..Run::default() },
        ];
        let html = fragment_html(&[BlockKind::Paragraph(crate::model::Paragraph { runs, ..Default::default() })]);
        assert!(html.contains("<u><sup>2</sup></u><s><span style=\"font-variant:small-caps;\">x</span></s>"), "{html}");
    }

    #[test]
    fn text_and_html_of_copied_blocks() {
        let item = |level: u8, ordered: bool, text: &str| BlockKind::ListItem {
            level,
            ordered,
            runs: vec![Run::plain(text)],
            start: None,
        };
        let cell = |text: &str| vec![Run::plain(text)];
        let blocks = vec![
            BlockKind::Heading {
                level: 2,
                runs: vec![Run::plain("A & B")],
                numbered: true,
                label: String::new(),
                appendix: false,
            },
            BlockKind::Paragraph(Paragraph {
                runs: vec![
                    Run { bold: true, ..Run::plain("bold") },
                    Run { italic: true, color: Some(Color::rgb(0xCC, 0, 0)), ..Run::plain(" <red>") },
                    Run { math: true, ..Run::plain("x < 1") },
                ],
                ..Default::default()
            }),
            item(0, false, "one"),
            item(1, true, "sub"),
            item(0, false, "two"),
            item(0, true, "first"),
            BlockKind::Equation { source: "a = b".into(), numbered: true, label: String::new() },
            BlockKind::Table {
                align: vec![],
                rows: vec![vec![cell("h1"), cell("h2")], vec![cell("1"), cell("2")]],
                header: true,
                caption: vec![Run::plain("Data")],
                label: String::new(),
                spans: vec![],
                widths: vec![],
                landscape: false,
                wide: false,
            },
        ];
        assert_eq!(fragment_text(&blocks), "A & B\nbold <red>$x < 1$\none\nsub\ntwo\nfirst\na = b\nh1\th2\n1\t2\nData");
        let html = fragment_html(&blocks);
        assert_eq!(
            html,
            "<h2>A &amp; B</h2>\
             <p><b>bold</b><i><span style=\"color:#CC0000;\"> &lt;red&gt;</span></i>$x &lt; 1$</p>\
             <ul><li>one<ol><li>sub</li></ol></li><li>two</li></ul><ol><li>first</li></ol>\
             <p style=\"text-align:center\">$$a = b$$</p>\
             <table><caption>Data</caption><tr><th>h1</th><th>h2</th></tr><tr><td>1</td><td>2</td></tr></table>"
        );
    }
}
