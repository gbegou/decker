//! The LaTeX being written, and the small tests on a piece of LaTeX that the converter
//! needs: is it one command, one symbol, a delimiter, a big operator?

use typst_syntax::{ast, SyntaxKind, SyntaxNode};

use super::tables::DELIMITERS;

/// A piece of LaTeX being written.
#[derive(Default)]
pub(super) struct Out {
    /// The LaTeX so far.
    pub(super) tex: String,
    /// Whether the piece is taller than a line: delimiters around it scale.
    pub(super) tall: bool,
    /// Whether the piece holds a `\middle`, which needs scaled delimiters.
    pub(super) mid: bool,
    /// Whether a line of the formula ends inside the piece.
    pub(super) lines: bool,
    /// Whether the piece holds a point where lines are aligned (`&`).
    pub(super) aligns: bool,
}

impl Out {
    /// Adds LaTeX, separated from a command it would otherwise extend (`\alpha` then
    /// `x` must not become `\alphax`).
    pub(super) fn push(&mut self, tex: &str) {
        if tex.starts_with(|c: char| c.is_ascii_alphabetic()) && ends_with_command(&self.tex) {
            self.tex.push(' ');
        }
        self.tex.push_str(tex);
    }

    /// Adds the space of the source, once.
    pub(super) fn space(&mut self) {
        if !self.tex.is_empty() && !self.tex.ends_with([' ', '\n']) {
            self.tex.push(' ');
        }
    }

    /// Adds another piece, with what is known of it.
    pub(super) fn append(&mut self, other: Out) {
        self.push(&other.tex);
        self.tall |= other.tall;
        self.mid |= other.mid;
        self.lines |= other.lines;
        self.aligns |= other.aligns;
    }

    /// The piece without the spaces at its ends, which a group does not keep.
    pub(super) fn trimmed(mut self) -> Out {
        self.tex = self.tex.trim().to_string();
        self
    }
}

/// Whether the text ends with a command made of letters (`\alpha`), and not with a line
/// break (`\\`) followed by letters.
fn ends_with_command(tex: &str) -> bool {
    let letters = tex.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    letters.len() < tex.len() && letters.ends_with('\\') && !letters.ends_with("\\\\")
}

/// Whether the text is one command made of letters (`\alpha`).
pub(super) fn is_command(tex: &str) -> bool {
    tex.len() > 1 && tex.starts_with('\\') && tex[1..].chars().all(|c| c.is_ascii_alphabetic())
}

/// Whether the text is one symbol, styled or not (`x`, `\alpha`, `\bm{u}`): an accent
/// on it need not be wide.
pub(super) fn is_single(tex: &str) -> bool {
    let mut tex = tex;
    // Peels the styles one by one: `\bm{\mathrm{A}}` is `A` inside two commands.
    while let Some(open) = tex.find('{') {
        if !tex.ends_with('}') || !is_command(&tex[..open]) {
            return false;
        }
        tex = &tex[open + 1..tex.len() - 1];
    }
    tex.chars().count() == 1 || is_command(tex)
}

/// Whether LaTeX can scale this with `\left` and `\right`.
pub(super) fn is_delimiter(tex: &str) -> bool {
    DELIMITERS.contains(&tex)
}

/// Whether this is an operator LaTeX draws taller than a line.
pub(super) fn is_big(tex: &str) -> bool {
    tex.starts_with("\\big")
        || matches!(tex, "\\sum" | "\\prod" | "\\coprod" | "\\int" | "\\iint" | "\\iiint" | "\\iiiint" | "\\oint")
}

/// Whether this is an operator whose attachments go below and above in a displayed
/// formula, which makes it taller than a line.
pub(super) fn has_limits(tex: &str) -> bool {
    /// The operators of LaTeX that take limits by default.
    const LIMITS: &[&str] =
        &["\\lim", "\\liminf", "\\limsup", "\\max", "\\min", "\\sup", "\\inf", "\\det", "\\gcd", "\\Pr"];
    LIMITS.contains(&tex) || tex.starts_with("\\operatorname*") || tex.ends_with("\\limits")
}

/// Whether LaTeX lets `\limits` and `\nolimits` follow this: after anything but an operator, an
/// arrow for one, it stops with an error.
pub(super) fn takes_limits(tex: &str) -> bool {
    is_big(tex) || has_limits(tex)
}

/// Whether this is one of LaTeX's operators with a name (`\max`, `\sin`): each is several tokens, so
/// that one alone as a script needs braces.
pub(super) fn is_operator_name(tex: &str) -> bool {
    /// Those that take no limits; `has_limits` knows the others.
    const NAMES: &str =
        "arccos arcsin arctan arg cos cosh cot coth csc deg dim exp hom ker lg ln log sec sin sinh tan tanh";
    has_limits(tex) || tex.strip_prefix('\\').is_some_and(|name| NAMES.split(' ').any(|known| known == name))
}

/// Whether this is an operator written in upright letters (`\sin`,
/// `\operatorname{tr}`): Typst spaces it as a letter.
pub(super) fn is_operator(tex: &str) -> bool {
    tex.starts_with("\\operatorname") || (is_command(tex) && !matches!(tex, "\\quad" | "\\qquad" | "\\bmod"))
}

/// A text made safe for `\text{…}` and its kin, where LaTeX's special characters would
/// otherwise act.
pub(super) fn escape_text(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' | '}' | '$' | '&' | '#' | '_' | '%' => {
                out.push('\\');
                out.push(c);
            }
            '^' => out.push_str("\\^{}"),
            '~' => out.push_str("\\~{}"),
            '\u{a0}' => out.push('~'),
            _ => out.push(c),
        }
    }
    out
}

/// A string of the formula as a `\text{…}`, with the spaces of the source that Typst
/// would keep before and after it.
pub(super) fn text_command(node: &SyntaxNode, before: bool, after: bool) -> String {
    let text = node.cast::<ast::Str>().map(|text| text.get().to_string()).unwrap_or_default();
    // A number with a decimal comma: in braces, LaTeX does not take the comma for the one of a list.
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if let Some((whole, part)) = text.split_once(',').filter(|(whole, part)| is_number(whole) && is_number(part)) {
        return format!("{whole}{{,}}{part}");
    }
    let before = if before && !text.starts_with(' ') { " " } else { "" };
    let after = if after && !text.ends_with(' ') { " " } else { "" };
    format!("\\text{{{before}{}{after}}}", escape_text(&text))
}

/// The LaTeX command of a notation: its name in one word, the prefix joined
/// (`\blqthickness` for `blq.thickness`), since a LaTeX command has no dots.
pub(super) fn notation_command(name: &str) -> String {
    format!("\\{}", name.replace('.', ""))
}

/// The only content of a group, through the parentheses Typst drops (`(x)` is `x`).
pub(super) fn sole(node: &SyntaxNode) -> &SyntaxNode {
    let mut node = node;
    while node.kind() == SyntaxKind::Math {
        let mut content = node.children().filter(|child| {
            !matches!(child.kind(), SyntaxKind::Space | SyntaxKind::LeftParen | SyntaxKind::RightParen)
        });
        match (content.next(), content.next()) {
            (Some(only), None) => node = only,
            _ => break,
        }
    }
    node
}
