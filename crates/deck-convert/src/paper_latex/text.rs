//! Text for LaTeX: special characters, the formulas typed in a text, the
//! lines of a display formula, names LaTeX accepts.

/// Plain text as LaTeX text: its special characters escaped, and
/// characters pdfLaTeX's fonts lack written with commands.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' | '}' | '%' | '&' | '_' | '#' | '$' => {
                out.push('\\');
                out.push(c);
            }
            deck_core::text::RAW_DOLLAR => out.push_str("\\$"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            // Not in every font encoding (OT1 prints other signs).
            '<' => out.push_str("\\textless{}"),
            '>' => out.push_str("\\textgreater{}"),
            '|' => out.push_str("\\textbar{}"),
            '\u{00A0}' | '\u{202F}' => out.push('~'),
            '\u{2009}' => out.push_str("\\,"),
            '\u{2212}' => out.push_str("$-$"),
            '°' => out.push_str("\\textdegree{}"),
            'µ' | 'μ' => out.push_str("\\textmu{}"),
            '×' => out.push_str("$\\times$"),
            '±' => out.push_str("$\\pm$"),
            '≤' => out.push_str("$\\leq$"),
            '≥' => out.push_str("$\\geq$"),
            '≠' => out.push_str("$\\neq$"),
            '≈' => out.push_str("$\\approx$"),
            '∞' => out.push_str("$\\infty$"),
            '→' => out.push_str("$\\rightarrow$"),
            '←' => out.push_str("$\\leftarrow$"),
            '⇒' => out.push_str("$\\Rightarrow$"),
            '·' => out.push_str("\\textperiodcentered{}"),
            _ => match greek(c) {
                Some(name) => {
                    out.push_str("$\\");
                    out.push_str(name);
                    out.push('$');
                }
                None => out.push(c),
            },
        }
    }
    out
}

/// The LaTeX name of a Greek letter typed in a text.
fn greek(c: char) -> Option<&'static str> {
    Some(match c {
        'α' => "alpha",
        'β' => "beta",
        'γ' => "gamma",
        'δ' => "delta",
        'ε' => "varepsilon",
        'ζ' => "zeta",
        'η' => "eta",
        'θ' => "theta",
        'κ' => "kappa",
        'λ' => "lambda",
        'ν' => "nu",
        'ξ' => "xi",
        'π' => "pi",
        'ρ' => "rho",
        'σ' => "sigma",
        'τ' => "tau",
        'φ' => "varphi",
        'χ' => "chi",
        'ψ' => "psi",
        'ω' => "omega",
        'Γ' => "Gamma",
        'Δ' => "Delta",
        'Θ' => "Theta",
        'Λ' => "Lambda",
        'Π' => "Pi",
        'Σ' => "Sigma",
        'Φ' => "Phi",
        'Ψ' => "Psi",
        'Ω' => "Omega",
        _ => return None,
    })
}

/// Splits text into plain parts and inline formulas typed as `$...$`
/// (`(true, formula)` without its dollars), as the Typst side does: a `$`
/// without a closing one, an empty `$$` and an escaped `\$` stay text.
pub fn inline_math(text: &str) -> Vec<(bool, &str)> {
    let mut parts = vec![];
    let bytes = text.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        if bytes[i] == b'$' && (i == 0 || bytes[i - 1] != b'\\') {
            if let Some(len) = text[i + 1..].find('$').filter(|&len| len > 0) {
                if start < i {
                    parts.push((false, &text[start..i]));
                }
                parts.push((true, &text[i + 1..i + 1 + len]));
                i += len + 2;
                start = i;
                continue;
            }
        }
        i += 1;
    }
    if start < text.len() {
        parts.push((false, &text[start..]));
    }
    parts
}

/// A formula typed in a text with LaTeX's names (`\alpha`) in Typst's
/// (`alpha`), as the Typst side reads it.
pub fn typst_names(formula: &str) -> String {
    let mut out = String::with_capacity(formula.len());
    let mut chars = formula.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(|n| n.is_ascii_alphabetic()) {
            if out.chars().last().is_some_and(|l| l.is_alphanumeric()) {
                out.push(' ');
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// The lines of a display formula in Typst syntax, each cut into the
/// cells its alignment points `&` separate: a `\` before a space or the
/// end of a line breaks the line. Breaks and `&` inside brackets (the rows
/// of `cases(…)`, of a matrix) or a string belong to their cell.
pub fn equation_rows(source: &str) -> Vec<Vec<String>> {
    let chars: Vec<char> = source.chars().collect();
    let mut rows: Vec<Vec<String>> = vec![vec![String::new()]];
    let (mut depth, mut string) = (0usize, false);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let row = rows.len() - 1;
        let cell = rows[row].len() - 1;
        if c == '\\' {
            let next = chars.get(i + 1).copied();
            if !string && depth == 0 && next.is_none_or(char::is_whitespace) {
                rows.push(vec![String::new()]);
            } else {
                rows[row][cell].push(c);
                if let Some(n) = next.filter(|n| !n.is_whitespace()) {
                    rows[row][cell].push(n);
                    i += 1;
                }
            }
        } else if c == '"' {
            string = !string;
            rows[row][cell].push(c);
        } else if !string && c == '&' && depth == 0 {
            rows[row].push(String::new());
        } else {
            if !string {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
            rows[row][cell].push(c);
        }
        i += 1;
    }
    for row in &mut rows {
        for cell in row.iter_mut() {
            *cell = cell.split_whitespace().collect::<Vec<_>>().join(" ");
        }
    }
    rows.retain(|row| row.iter().any(|cell| !cell.is_empty()));
    rows
}

/// A label LaTeX accepts in `\label` and `\ref`: its special characters
/// replaced.
pub fn label_name(label: &str) -> String {
    label.chars().map(|c| if "\\{}%#&$~^, ".contains(c) { '-' } else { c }).collect()
}

/// A file name that is safe in `\includegraphics`, `\bibliography` and
/// `\input`: ASCII letters, digits, `-` and `_`.
pub fn file_stem(name: &str) -> String {
    let stem: String =
        name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' }).collect();
    if stem.is_empty() {
        "file".into()
    } else {
        stem
    }
}

/// An address as the argument of `\url` or `\href`: `%` and `#` escaped,
/// braces and spaces percent-encoded.
pub fn url_escape(url: &str) -> String {
    let mut out = String::new();
    for c in url.chars() {
        match c {
            '%' => out.push_str("\\%"),
            '#' => out.push_str("\\#"),
            '{' => out.push_str("\\%7B"),
            '}' => out.push_str("\\%7D"),
            ' ' => out.push_str("\\%20"),
            '\\' => out.push_str("\\%5C"),
            c => out.push(c),
        }
    }
    out
}
