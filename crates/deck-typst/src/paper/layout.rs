//! A document's layout as Typst: the set rules that render it
//! ([`setup`]), its export as a Typst template ([`to_template`]) and its
//! import from a template or a document ([`from_template`]).
//!
//! # What the rules expect
//!
//! [`setup`] gives the rules for the start of a document. The running
//! header and footer print the title and the authors Typst knows of:
//! the document sets them with `#set document(title: […], author: (…))`.
//! Equations are numbered by the rules (`set math.equation(numbering: …)`).
//!
//! # The template contract
//!
//! A template file defines a function `template` that wraps the
//! document. [`to_template`] writes such a file, and a file named by
//! `Layout::typst_template` must define the same function:
//!
//! ```typst
//! #import "template.typ": template
//! #show: template.with(
//!   title: [A title],            // content or none
//!   authors: (                   // an array; an author is a string or
//!     (name: "A. Author",        //   a dictionary: its name (a string),
//!      affiliations: (1, 2),     //   indices into `affiliations`, from 1
//!      email: "a@example.org",   //   (optional)
//!      corresponding: true),     //   (optional)
//!   ),
//!   affiliations: ("A university", "An institute"), // strings or content
//!   abstract: [Text.],           // content or none
//!   keywords: ("waves",),        // an array of strings
//!   date: [May 2026],            // content or none
//! )
//! ```
//!
//! Every argument is named and optional; the body is the only positional
//! one. The function sets the document's title and authors, applies the
//! layout, typesets the title block (across both columns of a two-column
//! page), then the body.

use std::collections::HashMap;

use deck_core::paper::layout::Running;
use deck_core::paper::{LatexClass, Layout, Margins};
use typst::syntax::ast::{self, AstNode, BinOp, Expr, UnOp};
use typst::syntax::{SyntaxKind, SyntaxNode};

/// The paper sizes Typst names that documents use, in points.
const PAPERS: [(&str, f64, f64); 10] = [
    ("a3", 841.89, 1190.55),
    ("a4", 595.28, 841.89),
    ("a5", 419.53, 595.28),
    ("a6", 297.64, 419.53),
    ("iso-b5", 498.9, 708.66),
    ("jis-b5", 515.91, 728.5),
    ("us-letter", 612.0, 792.0),
    ("us-legal", 612.0, 1008.0),
    ("us-executive", 522.0, 756.0),
    ("us-tabloid", 792.0, 1224.0),
];

/// The fields of a running header or footer, and the Typst code that
/// prints each.
const FIELDS: [(&str, &str); 5] = [
    ("{title}", "document.title"),
    ("{authors}", "document.author.join(\", \")"),
    ("{section}", "{ let h = query(heading.where(level: 1).before(here())); if h.len() > 0 { h.last().body } }"),
    ("{pages}", "counter(page).final().first()"),
    ("{page}", "counter(page).display()"),
];

/// The Typst rules that set a layout up, for the start of the document.
pub fn setup(l: &Layout) -> String {
    rules(l).iter().map(|r| format!("#{r}\n")).collect()
}

/// The layout as a Typst template file: a `template` function to apply
/// with `#show: template.with(title: …)` (see the module's documentation
/// for its arguments), usable without decker.
pub fn to_template(l: &Layout) -> String {
    let mut out = format!("// Layout: {}\n", l.name.replace('\n', " "));
    if let Some(class) = &l.latex_class {
        let options = if class.options.is_empty() { String::new() } else { format!(" [{}]", class.options.join(", ")) };
        out.push_str(&format!("// LaTeX class: {}{options}\n", class.name));
        for line in class.preamble.lines() {
            out.push_str(&format!("// LaTeX preamble: {line}\n"));
        }
    }
    out.push_str(TEMPLATE_HEAD);
    for rule in rules(l) {
        for line in rule.lines() {
            out.push_str(&format!("  {line}\n"));
        }
    }
    let font = l.heading_font.as_ref().map(|f| format!(", font: {f:?}")).unwrap_or_default();
    let title = format!("{}pt{font}", (l.heading_sizes[0] * 13.0).round() / 10.0);
    let place = if l.columns > 1 {
        "place(top + center, float: true, scope: \"parent\", clearance: 2em, title-block)"
    } else {
        "title-block\n    v(1.5em, weak: true)"
    };
    out.push_str(&TEMPLATE_TAIL.replace("TITLE", &title).replace("PLACE", place));
    out
}

const TEMPLATE_HEAD: &str = r#"//
// A Typst template written by decker. Use it with:
//
//   #import "template.typ": template
//   #show: template.with(
//     title: [A title],
//     authors: ((name: "A. Author", affiliations: (1,), email: "a@example.org"),),
//     affiliations: ("A university",),
//     abstract: [The abstract.],
//     keywords: ("first", "second"),
//     date: [May 2026],
//   )
//
// An author is a string, or a dictionary with a `name` and, if wanted,
// `affiliations` (indices into the affiliations, from 1), `email` and
// `corresponding` (true or false). Every argument may be left out.

#let template(
  title: none,
  authors: (),
  affiliations: (),
  abstract: none,
  keywords: (),
  date: none,
  body,
) = {
  set document(title: title, author: authors.map(a => if type(a) == str { a } else { a.name }))

"#;

const TEMPLATE_TAIL: &str = r#"
  // The title block.
  let title-block = {
    set align(center)
    set par(justify: false, first-line-indent: 0pt)
    if title != none {
      block(below: 1.2em, text(size: TITLE, weight: "bold", title))
    }
    if authors.len() > 0 {
      block(below: 0.8em, authors.map(a => {
        if type(a) == str { a } else {
          a.name
          let marks = a.at("affiliations", default: ()).map(str)
          if a.at("corresponding", default: false) { marks.push("*") }
          if marks.len() > 0 { super(marks.join(",")) }
        }
      }).join(", ", last: " and "))
    }
    if affiliations.len() > 0 {
      set text(size: 0.9em)
      for (i, a) in affiliations.enumerate() {
        block(spacing: 0.5em, emph[#super(str(i + 1))#a])
      }
    }
    let mails = authors.filter(a => type(a) != str and a.at("email", default: "") != "")
    if mails.len() > 0 {
      block(spacing: 0.8em, text(size: 0.9em, mails.map(a => link("mailto:" + a.email, a.email)).join(", ")))
    }
    if date != none {
      block(above: 0.8em, date)
    }
    if abstract != none {
      block(above: 1.6em, width: 88%, align(left, {
        set par(justify: true)
        [*Abstract.* #abstract]
      }))
    }
    if keywords.len() > 0 {
      block(width: 88%, align(left)[*Keywords:* #keywords.join(", ")])
    }
  }
  if title != none or authors.len() > 0 or abstract != none {
    PLACE
  }

  body
}
"#;

/// A number as Typst reads it back unchanged.
fn num(v: f64) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "0".into()
    }
}

/// The layout's rules, without the `#` that starts them in markup.
fn rules(l: &Layout) -> Vec<String> {
    let mut out = Vec::new();

    let mut page = Vec::new();
    match PAPERS.iter().find(|(_, w, h)| (l.width - w).abs() < 0.005 && (l.height - h).abs() < 0.005) {
        Some((name, ..)) => page.push(format!("paper: {name:?}")),
        None => {
            page.push(format!("width: {}pt", num(l.width)));
            page.push(format!("height: {}pt", num(l.height)));
        }
    }
    let m = &l.margins;
    let pt = |v: f64| format!("{}pt", num(v));
    page.push(format!(
        "margin: {}",
        if l.two_sided {
            // The left margin is the inner one, at the binding.
            format!("(top: {}, bottom: {}, inside: {}, outside: {})", pt(m.top), pt(m.bottom), pt(m.left), pt(m.right))
        } else if m.left == m.right && m.top == m.bottom && m.left == m.top {
            pt(m.top)
        } else if m.left == m.right && m.top == m.bottom {
            format!("(x: {}, y: {})", pt(m.left), pt(m.top))
        } else if m.left == m.right {
            format!("(top: {}, bottom: {}, x: {})", pt(m.top), pt(m.bottom), pt(m.left))
        } else {
            format!("(top: {}, bottom: {}, left: {}, right: {})", pt(m.top), pt(m.bottom), pt(m.left), pt(m.right))
        }
    ));
    page.push(format!("columns: {}", l.columns.max(1)));
    page.push(format!("numbering: {}", page_numbering(l, l.roman_front_matter)));
    if !l.header.is_empty() {
        // Not on the first page, which has the title.
        page.push(format!(
            "header: context {{\n    if counter(page).get().first() > 1 {{\n      {}\n    }}\n  }}",
            sided(l, &l.header)
        ));
    }
    if !l.footer.is_empty() {
        page.push(format!("footer: context {}", sided(l, &l.footer)));
    }
    if !l.watermark.trim().is_empty() {
        page.push(format!("background: {}", watermark(&l.watermark)));
    }
    out.push(format!("set page(\n  {},\n)", page.join(",\n  ")));
    out.push(format!("set columns(gutter: {})", pt(l.gutter)));

    let fonts: Vec<String> = l.font.iter().chain(&l.font_fallback).map(|f| format!("{f:?}")).collect();
    let font = match (&l.font, fonts.len()) {
        (None, _) => String::new(),
        (_, 1) => format!("font: {}, ", fonts[0]),
        _ => format!("font: ({}), ", fonts.join(", ")),
    };
    out.push(format!("set text({font}size: {})", pt(l.size)));
    // The leading is the gap between two lines and the spacing the gap
    // between two paragraphs, both relative to the text size.
    out.push(format!(
        "set par(justify: {}, leading: {}em, spacing: {}em, first-line-indent: {})",
        l.justify,
        num(l.leading),
        num(l.paragraph_spacing()),
        pt(l.indent)
    ));
    if !l.hyphenate {
        out.push("set text(hyphenate: false)".into());
    }
    if l.line_numbers {
        out.push("set par.line(numbering: \"1\")".into());
    }

    out.push(if l.heading_numbers {
        format!("set heading(numbering: {:?})", l.heading_numbering)
    } else {
        "set heading(numbering: none)".into()
    });
    let mut style = Vec::new();
    if let Some(f) = &l.heading_font {
        style.push(format!("font: {f:?}"));
    }
    if !l.heading_bold {
        style.push("weight: \"regular\"".into());
    }
    if !style.is_empty() {
        out.push(format!("show heading: set text({})", style.join(", ")));
    }
    out.push(format!("show heading: set block(above: {}, below: {})", pt(l.heading_above), pt(l.heading_below)));
    for (k, size) in l.heading_sizes.iter().enumerate() {
        out.push(format!("show heading.where(level: {}): set text(size: {})", k + 1, pt(*size)));
    }

    if l.chapters {
        out.extend(chapter_rules(l));
    }

    if l.equations_by_section {
        out.push("set math.equation(numbering: n => numbering(\"(1.1)\", counter(heading).get().first(), n))".into());
    } else {
        out.push("set math.equation(numbering: \"(1)\")".into());
    }
    if l.equation_numbers_left {
        out.push("set math.equation(number-align: left)".into());
    }
    if l.list_numbering.trim() != "1." && !l.list_numbering.trim().is_empty() {
        out.push(format!("set enum(numbering: {})", typst_string(l.list_numbering.trim())));
    }
    if !matches!(l.footnote_numbering.trim(), "1" | "") {
        out.push(format!("set footnote(numbering: {})", typst_string(l.footnote_numbering.trim())));
    }
    // The counters numbered within sections start again at each.
    let mut reset = vec![];
    if l.equations_by_section {
        reset.push("counter(math.equation).update(0)");
    }
    if l.figures_by_section {
        reset.push("counter(figure.where(kind: image)).update(0)");
        reset.push("counter(figure.where(kind: table)).update(0)");
    }
    if !reset.is_empty() {
        out.push(format!("show heading.where(level: 1): it => {{ {}; it }}", reset.join("; ")));
    }
    // Equations and figures keep their distance from the text when
    // paragraphs are close to one another.
    out.push("show math.equation.where(block: true): set block(spacing: 1.2em)".into());
    out.push("show figure: set block(spacing: 1.4em)".into());
    if l.table_caption_above {
        out.push("show figure.where(kind: table): set figure.caption(position: top)".into());
    }
    // What captions and references call figures and tables, how tables are numbered.
    let mut figure = vec![];
    if !l.figure_name.trim().is_empty() {
        figure.push(format!("supplement: {}", typst_string(l.figure_name.trim())));
    }
    if l.figures_by_section {
        figure.push(by_section("1.1", "1"));
    }
    if !figure.is_empty() {
        out.push(format!("show figure.where(kind: image): set figure({})", figure.join(", ")));
    }
    let mut table = vec![];
    if !l.table_name.trim().is_empty() {
        table.push(format!("supplement: {}", typst_string(l.table_name.trim())));
    }
    match (l.roman_tables, l.figures_by_section) {
        (true, false) => table.push("numbering: \"I\"".into()),
        (true, true) => table.push(by_section("1.I", "1")),
        (false, true) => table.push(by_section("1.1", "1")),
        (false, false) => {}
    }
    if !table.is_empty() {
        out.push(format!("show figure.where(kind: table): set figure({})", table.join(", ")));
    }
    out
}

/// A numbering by level 1 section: `pattern` numbers the section and the
/// thing, `first` how the section is counted (`A` in the appendices).
/// The word for a chapter in the text's language.
const CHAPTER_WORD: &str = "let decker-chapter = context (\"fr\": \"Chapitre\", \"de\": \"Kapitel\", \"es\": \"Capítulo\", \"it\": \"Capitolo\", \"pt\": \"Capítulo\", \"nl\": \"Hoofdstuk\").at(text.lang, default: \"Chapter\")";

/// Level 1 headings as chapters: each starts a page, its number on a line
/// of its own above its title ("Chapter 2"), and references to it say
/// "Chapter 2".
fn chapter_rules(l: &Layout) -> Vec<String> {
    let weight = if l.heading_bold { "bold" } else { "regular" };
    // Two-sided: a chapter starts on an odd page, at the right.
    let to = if l.two_sided { ", to: \"odd\"" } else { "" };
    vec![
        CHAPTER_WORD.to_string(),
        "show heading.where(level: 1): set heading(supplement: decker-chapter)".to_string(),
        format!(
            "show heading.where(level: 1): it => {{\n  pagebreak(weak: true{to})\n  v(2.5em)\n  if it.numbering != none {{\n    block(below: 1em, text(size: 0.7em, weight: \"regular\", [#decker-chapter #counter(heading).display(\"1\")]))\n  }}\n  block(below: 2em, text(weight: \"{weight}\", it.body))\n}}"
        ),
    ]
}

fn by_section(pattern: &str, first: &str) -> String {
    let pattern = pattern.replacen('1', first, 1);
    format!("numbering: n => numbering({pattern:?}, counter(heading).get().first(), n)")
}

/// A running header or footer as a three-cell grid.
/// A running head, its left and right texts swapped on even pages when
/// the layout is two-sided (the first is the one read back).
fn sided(l: &Layout, r: &Running) -> String {
    if !l.two_sided || r.left == r.right {
        return running(r);
    }
    let mirrored = Running { left: r.right.clone(), center: r.center.clone(), right: r.left.clone() };
    format!("if calc.odd(here().page()) {{ {} }} else {{ {} }}", running(r), running(&mirrored))
}

fn running(r: &Running) -> String {
    format!(
        "grid(columns: (1fr, auto, 1fr), align: (left, center, right), [{}], [{}], [{}])",
        running_markup(&r.left),
        running_markup(&r.center),
        running_markup(&r.right)
    )
}

/// A word across the page, faint, at 45 degrees.
pub fn watermark(text: &str) -> String {
    format!("rotate(-45deg, text(72pt, fill: luma(88%), weight: \"bold\", {}))", typst_string(text.trim()))
}

/// The text of a running header as Typst markup: its fields as code,
/// the rest escaped.
fn running_markup(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    'text: while !rest.is_empty() {
        for (field, code) in FIELDS {
            if let Some(after) = rest.strip_prefix(field) {
                out.push_str(&format!("#{code};"));
                rest = after;
                continue 'text;
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        if "\\#*_`$<>@[]~/=-+.'\":;".contains(c) {
            out.push('\\');
        }
        out.push(if c == '\n' { ' ' } else { c });
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// Reads a layout from a Typst template or document: its `set page`,
/// `set text`, `set par`, `set heading`, `show heading: set …` rules,
/// its columns and its header and footer, at the top of the file and in
/// the body of its template function. What the source does not set is as
/// Typst has it by default. Returns the layout and notes on what was not
/// understood or has no place in a layout.
pub fn from_template(source: &str) -> (Layout, Vec<String>) {
    let root = typst::syntax::parse(source);
    let mut reader = Reader::new();
    reader.read(&root);
    (reader.l, reader.notes)
}

/// What an expression of a template is worth, as far as a layout goes.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    None,
    Auto,
    Bool(bool),
    Num(f64),
    /// A length: points plus a multiple of the text size.
    Length {
        pt: f64,
        em: f64,
    },
    /// A fraction of the page.
    Ratio(f64),
    Str(String),
    Array(Vec<Value>),
    Dict(Vec<(String, Value)>),
    Unknown,
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Dict(items) => items.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

fn round(v: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (v * k).round() / k
}

/// A string as a Typst string literal.
fn typst_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " "))
}

/// The word of a watermark: a background that turns a string.
fn watermark_text(e: Expr) -> Option<String> {
    if !src(e).contains("rotate") {
        return None;
    }
    // The last string: the text's body, after its named arguments.
    fn find(node: &typst::syntax::SyntaxNode) -> Option<String> {
        if let Some(Expr::Str(s)) = node.cast::<Expr>() {
            return Some(s.get().to_string());
        }
        node.children().rev().find_map(find)
    }
    find(e.to_untyped()).filter(|t| !t.trim().is_empty())
}

/// The source text of an expression.
fn src(e: Expr) -> String {
    e.to_untyped().clone().into_text().to_string()
}

/// The source text without its spaces, to compare.
fn squeezed(e: Expr) -> String {
    src(e).chars().filter(|c| !c.is_whitespace()).collect()
}

/// The positional and the named arguments of a call.
fn split_args<'a>(args: ast::Args<'a>) -> (Vec<Expr<'a>>, Vec<(String, Expr<'a>)>) {
    let mut pos = Vec::new();
    let mut named = Vec::new();
    for arg in args.items() {
        match arg {
            ast::Arg::Pos(e) => pos.push(e),
            ast::Arg::Named(n) => named.push((n.name().as_str().to_string(), n.expr())),
            ast::Arg::Spread(_) => {}
        }
    }
    (pos, named)
}

/// The statements of a block: of a function's body, of the file.
fn body_exprs<'a>(body: Expr<'a>) -> Vec<Expr<'a>> {
    match body {
        Expr::CodeBlock(b) => b.body().exprs().collect(),
        Expr::ContentBlock(b) => b.body().exprs().collect(),
        other => vec![other],
    }
}

/// The field a piece of code in a header prints, if it is one.
fn field_of(code: &str) -> Option<&'static str> {
    let t: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if t.contains("query(") && t.contains("heading") {
        Some("{section}")
    } else if t.contains("counter(page).final") {
        Some("{pages}")
    } else if t.contains("counter(page)") || t.contains("here().page()") {
        Some("{page}")
    } else if t.contains("document.title") || t == "title" {
        Some("{title}")
    } else if t.contains("document.author") || t == "authors" || t.starts_with("authors.") {
        Some("{authors}")
    } else {
        None
    }
}

struct Reader<'a> {
    l: Layout,
    notes: Vec<String>,
    /// The variables of the template: the file's `let`s, the template
    /// function's named parameters (their defaults) and its `let`s.
    env: HashMap<String, Expr<'a>>,
    heading_sizes: [Option<f64>; 3],
    heading_spacing: bool,
    /// The spacing of paragraphs as written, if it is.
    spacing: Option<f64>,
    /// A gutter given as a fraction of the text width.
    gutter_ratio: Option<f64>,
}

impl<'a> Reader<'a> {
    /// Starts from what Typst does when nothing is set.
    fn new() -> Self {
        let l = Layout {
            name: "Imported".into(),
            justify: false,
            heading_numbers: false,
            page_numbers: false,
            table_caption_above: false,
            ..Layout::default()
        };
        Self {
            l,
            notes: Vec::new(),
            env: HashMap::new(),
            heading_sizes: [None; 3],
            heading_spacing: false,
            spacing: None,
            gutter_ratio: Some(0.04),
        }
    }

    fn note(&mut self, note: String) {
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    fn read(&mut self, root: &'a SyntaxNode) {
        self.comments(root);
        if let Some(error) = root.errors().first() {
            self.note(format!("The source is not correct Typst ({}): what could be read was.", error.message));
        }
        let Some(markup) = root.cast::<ast::Markup>() else { return };
        let top: Vec<Expr<'a>> = markup.exprs().collect();

        // The functions of the file, and the arguments a `#show:
        // f.with(…)` gives one.
        let mut functions: Vec<(String, ast::Closure<'a>)> = Vec::new();
        let mut given: Vec<(String, Vec<(String, Expr<'a>)>)> = Vec::new();
        for e in &top {
            match e {
                Expr::LetBinding(b) => {
                    if let (ast::LetBindingKind::Closure(name), Some(Expr::Closure(c))) = (b.kind(), b.init()) {
                        functions.push((name.as_str().to_string(), c));
                    }
                }
                Expr::ShowRule(s) if s.selector().is_none() => {
                    if let Expr::FuncCall(f) = s.transform() {
                        if let Expr::FieldAccess(a) = f.callee() {
                            if a.field().as_str() == "with" {
                                given.push((src(a.target()), split_args(f.args()).1));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        // The template functions: those that set the page up; failing
        // that, one named `template` or one that sets rules around a
        // body.
        let sets = |c: &ast::Closure<'a>, page: bool| {
            body_exprs(c.body()).iter().any(|e| match e {
                Expr::SetRule(s) => !page || src(s.target()) == "page",
                Expr::ShowRule(_) => !page,
                _ => false,
            })
        };
        let wraps = |c: &ast::Closure<'a>| {
            let mut last = c.params().children().filter_map(|p| match p {
                ast::Param::Pos(ast::Pattern::Normal(Expr::Ident(i))) => Some(i.as_str()),
                _ => None,
            });
            last.next_back().is_some_and(|n| ["body", "doc", "content", "document", "it", "rest"].contains(&n))
        };
        let mut chosen: Vec<&str> = functions.iter().filter(|(_, c)| sets(c, true)).map(|(n, _)| n.as_str()).collect();
        if chosen.is_empty() {
            chosen = functions
                .iter()
                .filter(|(n, c)| sets(c, false) && (n == "template" || wraps(c)))
                .map(|(n, _)| n.as_str())
                .collect();
        }
        if let Some(name) = chosen.first().filter(|n| **n != "template") {
            if self.l.name == "Imported" {
                self.l.name = name.to_string();
            }
        }

        let mut statements = Vec::new();
        for e in &top {
            match e {
                Expr::LetBinding(b) => match (b.kind(), b.init()) {
                    (ast::LetBindingKind::Closure(name), Some(Expr::Closure(c))) => {
                        if !chosen.contains(&name.as_str()) {
                            continue;
                        }
                        for p in c.params().children() {
                            if let ast::Param::Named(n) = p {
                                self.env.insert(n.name().as_str().to_string(), n.expr());
                            }
                        }
                        for (_, args) in given.iter().filter(|(f, _)| f == name.as_str()) {
                            for (k, v) in args {
                                self.env.insert(k.clone(), *v);
                            }
                        }
                        for inner in body_exprs(c.body()) {
                            match inner {
                                Expr::LetBinding(b) => self.bind(b),
                                Expr::SetRule(_) | Expr::ShowRule(_) | Expr::FuncCall(_) => statements.push(inner),
                                _ => {}
                            }
                        }
                    }
                    _ => self.bind(*b),
                },
                Expr::SetRule(_) | Expr::ShowRule(_) | Expr::FuncCall(_) => statements.push(*e),
                _ => {}
            }
        }
        if !statements.iter().any(|e| matches!(e, Expr::SetRule(_) | Expr::ShowRule(_))) {
            self.note("No set or show rule was found: the layout is Typst's default.".into());
        }

        // The text size first: other lengths are relative to it.
        for e in &statements {
            if let Expr::SetRule(s) = e {
                if src(s.target()) == "text" && s.condition().is_none() {
                    let (pos, named) = split_args(s.args());
                    let sizes = pos.into_iter().chain(named.into_iter().filter(|(k, _)| k == "size").map(|(_, e)| e));
                    for e in sizes {
                        if let Value::Length { pt, em } = self.eval(e, 0) {
                            self.l.size = round(pt + em * 11.0, 4);
                        }
                    }
                }
            }
        }
        for e in statements {
            match e {
                Expr::SetRule(s) => self.set_rule(s),
                Expr::ShowRule(s) => self.show_rule(s),
                Expr::FuncCall(f) if src(f.callee()) == "columns" => self.columns(f.args()),
                _ => {}
            }
        }
        self.finish();
    }

    /// What the comments decker writes at the head of a template say.
    fn comments(&mut self, root: &'a SyntaxNode) {
        let mut preamble: Vec<&str> = Vec::new();
        for child in root.children().filter(|c| c.kind() == SyntaxKind::LineComment) {
            let text = child.text().as_str().trim_start_matches('/');
            let text = text.strip_prefix(' ').unwrap_or(text);
            if let Some(name) = text.strip_prefix("Layout: ") {
                self.l.name = name.trim().to_string();
            } else if let Some(class) = text.strip_prefix("LaTeX class: ") {
                let (name, options) = match class.split_once(" [") {
                    Some((name, options)) => (name, options.trim_end().trim_end_matches(']')),
                    None => (class, ""),
                };
                let options = options.split(',').map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect();
                self.l.latex_class =
                    Some(LatexClass { name: name.trim().to_string(), options, preamble: String::new() });
            } else if let Some(line) = text.strip_prefix("LaTeX preamble:") {
                preamble.push(line.strip_prefix(' ').unwrap_or(line));
            }
        }
        if let Some(class) = &mut self.l.latex_class {
            class.preamble = preamble.join("\n");
        }
    }

    /// Remembers the variable of a `let x = …`.
    fn bind(&mut self, b: ast::LetBinding<'a>) {
        if let (ast::LetBindingKind::Normal(ast::Pattern::Normal(Expr::Ident(name))), Some(init)) = (b.kind(), b.init())
        {
            self.env.insert(name.as_str().to_string(), init);
        }
    }

    fn eval(&self, e: Expr<'a>, depth: u8) -> Value {
        if depth > 24 {
            return Value::Unknown;
        }
        let d = depth + 1;
        match e {
            Expr::None(_) => Value::None,
            Expr::Auto(_) => Value::Auto,
            Expr::Bool(b) => Value::Bool(b.get()),
            Expr::Int(i) => Value::Num(i.get() as f64),
            Expr::Float(f) => Value::Num(f.get()),
            Expr::Str(s) => Value::Str(s.get().to_string()),
            Expr::Numeric(n) => {
                let (v, unit) = n.get();
                match unit {
                    ast::Unit::Pt => Value::Length { pt: v, em: 0.0 },
                    ast::Unit::Mm => Value::Length { pt: round(v * 72.0 / 25.4, 2), em: 0.0 },
                    ast::Unit::Cm => Value::Length { pt: round(v * 720.0 / 25.4, 2), em: 0.0 },
                    ast::Unit::In => Value::Length { pt: round(v * 72.0, 2), em: 0.0 },
                    ast::Unit::Em => Value::Length { pt: 0.0, em: v },
                    ast::Unit::Percent => Value::Ratio(v / 100.0),
                    _ => Value::Unknown,
                }
            }
            Expr::Parenthesized(p) => self.eval(p.expr(), d),
            Expr::Array(a) => Value::Array(
                a.items()
                    .map(|item| match item {
                        ast::ArrayItem::Pos(e) => self.eval(e, d),
                        ast::ArrayItem::Spread(_) => Value::Unknown,
                    })
                    .collect(),
            ),
            Expr::Dict(dict) => Value::Dict(
                dict.items()
                    .filter_map(|item| match item {
                        ast::DictItem::Named(n) => Some((n.name().as_str().to_string(), self.eval(n.expr(), d))),
                        ast::DictItem::Keyed(k) => match self.eval(k.key(), d) {
                            Value::Str(key) => Some((key, self.eval(k.expr(), d))),
                            _ => None,
                        },
                        ast::DictItem::Spread(_) => None,
                    })
                    .collect(),
            ),
            Expr::Ident(i) => match self.env.get(i.as_str()) {
                Some(e) => self.eval(*e, d),
                None => Value::Unknown,
            },
            Expr::Unary(u) => match (u.op(), self.eval(u.expr(), d)) {
                (UnOp::Pos, v) => v,
                (UnOp::Neg, Value::Num(v)) => Value::Num(-v),
                (UnOp::Neg, Value::Length { pt, em }) => Value::Length { pt: -pt, em: -em },
                (UnOp::Not, Value::Bool(b)) => Value::Bool(!b),
                _ => Value::Unknown,
            },
            Expr::Binary(b) => arithmetic(b.op(), self.eval(b.lhs(), d), self.eval(b.rhs(), d)),
            Expr::CodeBlock(b) => {
                let mut exprs = b.body().exprs();
                match (exprs.next(), exprs.next()) {
                    (Some(only), None) => self.eval(only, d),
                    _ => Value::Unknown,
                }
            }
            Expr::Conditional(c) => match (self.eval(c.condition(), d), c.else_body()) {
                (Value::Bool(true), _) => self.eval(c.if_body(), d),
                (Value::Bool(false), Some(other)) => self.eval(other, d),
                (Value::Bool(false), None) => Value::None,
                _ => Value::Unknown,
            },
            _ => Value::Unknown,
        }
    }

    /// A length in points, its `em` part taken of the text size.
    fn pt(&self, v: &Value) -> Option<f64> {
        match *v {
            Value::Length { pt, em } => Some(if em == 0.0 { pt } else { round(pt + em * self.l.size, 2) }),
            _ => None,
        }
    }

    /// A length as a multiple of the text size.
    fn em(&self, v: &Value) -> Option<f64> {
        match *v {
            Value::Length { pt, em } if self.l.size > 0.0 => {
                Some(if pt == 0.0 { em } else { round(em + pt / self.l.size, 4) })
            }
            _ => None,
        }
    }

    fn set_rule(&mut self, s: ast::SetRule<'a>) {
        let target = squeezed(s.target());
        if s.condition().is_some() {
            return self.note(format!("`set {target}(…) if …`: a rule under a condition is not read."));
        }
        let (pos, named) = split_args(s.args());
        match target.as_str() {
            "page" => self.page(pos, named),
            "text" => self.text(named, "set text", None),
            "par" => {
                for (key, e) in named {
                    let v = self.eval(e, 0);
                    match (key.as_str(), &v) {
                        ("justify", Value::Bool(b)) => self.l.justify = *b,
                        ("leading", v) if self.em(v).is_some() => self.l.leading = self.em(v).unwrap_or_default(),
                        ("spacing", v) if self.em(v).is_some() => self.spacing = self.em(v),
                        ("first-line-indent", Value::Dict(_)) => match v.get("amount").and_then(|a| self.pt(a)) {
                            Some(amount) => self.l.indent = amount,
                            None => self.unread("set par", &key, e),
                        },
                        ("first-line-indent", v) if self.pt(v).is_some() => {
                            self.l.indent = self.pt(v).unwrap_or_default()
                        }
                        ("justify" | "leading" | "spacing" | "first-line-indent", _) => self.unread("set par", &key, e),
                        _ => self.foreign("set par", &key),
                    }
                }
            }
            "block" => self.par_block(named, "set block"),
            "par.line" => {
                for (key, e) in named {
                    match (key.as_str(), self.eval(e, 0)) {
                        ("numbering", Value::None) => self.l.line_numbers = false,
                        ("numbering", _) => self.l.line_numbers = true,
                        _ => self.foreign("set par.line", &key),
                    }
                }
            }
            "heading" => {
                for (key, e) in named {
                    match (key.as_str(), self.eval(e, 0)) {
                        ("numbering", Value::None) => self.l.heading_numbers = false,
                        ("numbering", Value::Str(pattern)) => {
                            self.l.heading_numbers = true;
                            self.l.heading_numbering = pattern;
                        }
                        ("numbering", _) => {
                            self.l.heading_numbers = true;
                            self.unread("set heading", &key, e);
                        }
                        _ => self.foreign("set heading", &key),
                    }
                }
            }
            "columns" => self.columns(s.args()),
            "enum" => {
                for (key, e) in named {
                    match (key.as_str(), self.eval(e, 0)) {
                        ("numbering", Value::Str(pattern)) => self.l.list_numbering = pattern.to_string(),
                        _ => self.foreign("set enum", &key),
                    }
                }
            }
            "footnote" => {
                for (key, e) in named {
                    match (key.as_str(), self.eval(e, 0)) {
                        ("numbering", Value::Str(symbol)) => self.l.footnote_numbering = symbol.to_string(),
                        _ => self.foreign("set footnote", &key),
                    }
                }
            }
            "math.equation" => {
                for (key, e) in named {
                    match key.as_str() {
                        "numbering" => self.l.equations_by_section = squeezed(e).contains("counter(heading)"),
                        "number-align" => {
                            let align = squeezed(e);
                            self.l.equation_numbers_left = align.contains("left") || align.contains("start");
                        }
                        _ => self.foreign("set math.equation", &key),
                    }
                }
            }
            // The title and the authors are the document's, not the
            // layout's.
            "document" => {}
            _ => self.note(format!("`set {target}(…)` is not part of a layout.")),
        }
    }

    /// A known argument whose value could not be worked out.
    fn unread(&mut self, rule: &str, key: &str, e: Expr<'a>) {
        let mut value: String = src(e).split_whitespace().collect::<Vec<_>>().join(" ");
        if value.chars().count() > 60 {
            value = value.chars().take(57).collect::<String>() + "…";
        }
        self.note(format!("`{rule}`: `{key}: {value}` was not understood."));
    }

    /// An argument a layout has no place for.
    fn foreign(&mut self, rule: &str, key: &str) {
        self.note(format!("`{rule}`: `{key}` is not part of a layout."));
    }

    fn page(&mut self, pos: Vec<Expr<'a>>, named: Vec<(String, Expr<'a>)>) {
        // The size before the margins, which may depend on it.
        let mut paper = pos.first().map(|e| ("paper".to_string(), *e));
        let mut flipped = false;
        for (key, e) in &named {
            let v = self.eval(*e, 0);
            match (key.as_str(), &v) {
                ("paper", _) => paper = Some((key.clone(), *e)),
                ("width", v) if self.pt(v).is_some() => self.l.width = self.pt(v).unwrap_or_default(),
                ("height", v) if self.pt(v).is_some() => self.l.height = self.pt(v).unwrap_or_default(),
                ("flipped", Value::Bool(b)) => flipped = *b,
                ("width" | "height" | "flipped", _) => self.unread("set page", key, *e),
                _ => {}
            }
        }
        if let Some((key, e)) = paper {
            let found = match self.eval(e, 0) {
                Value::Str(name) => PAPERS.iter().find(|(n, ..)| *n == name.to_lowercase()),
                _ => None,
            };
            match found {
                Some((_, w, h)) => (self.l.width, self.l.height) = (*w, *h),
                None => self.unread("set page", &key, e),
            }
        }
        if flipped && self.l.width < self.l.height {
            std::mem::swap(&mut self.l.width, &mut self.l.height);
        }
        for (key, e) in named {
            let v = self.eval(e, 0);
            match (key.as_str(), &v) {
                ("paper" | "width" | "height" | "flipped" | "number-align", _) => {}
                ("margin", v) => {
                    if !self.margins(v) {
                        self.unread("set page", &key, e);
                    }
                }
                ("columns", Value::Num(n)) => self.set_columns(*n),
                ("numbering", Value::None) => self.l.page_numbers = false,
                // Roman numerals first: a front matter so numbered.
                ("numbering", Value::Str(n)) if n == "i" || n == "I" => {
                    self.l.page_numbers = true;
                    self.l.roman_front_matter = true;
                }
                ("numbering", _) => self.l.page_numbers = true,
                ("background", _) => match watermark_text(e) {
                    Some(text) => self.l.watermark = text,
                    None => self.foreign("set page", &key),
                },
                ("header", _) => self.l.header = self.running(e, "header"),
                ("footer", _) => self.l.footer = self.running(e, "footer"),
                ("columns", _) => self.unread("set page", &key, e),
                _ => self.foreign("set page", &key),
            }
        }
    }

    fn set_columns(&mut self, n: f64) {
        if n > 2.0 {
            self.note(format!("{n} columns: a layout has one or two."));
        }
        self.l.columns = n.clamp(1.0, 2.0) as u8;
    }

    /// The margins in any of their forms; false when not understood.
    fn margins(&mut self, v: &Value) -> bool {
        let (w, h) = (self.l.width, self.l.height);
        // Typst's margin when none is given.
        let auto = round(2.5 / 21.0 * w.min(h), 2);
        let side = |v: &Value, of: f64| match v {
            Value::Auto => Some(auto),
            Value::Ratio(r) => Some(round(r * of, 2)),
            v => self.pt(v),
        };
        let mut m = Margins::all(auto);
        match v {
            Value::Dict(items) => {
                let mut understood = true;
                // Inside and outside margins: a two-sided layout.
                let mut two_sided = false;
                // The general keys first, whatever their order.
                for keys in [&["rest"][..], &["x", "y"], &["top", "bottom", "left", "right", "inside", "outside"]] {
                    for (key, v) in items.iter().filter(|(k, _)| keys.contains(&k.as_str())) {
                        let horizontal = !matches!(key.as_str(), "y" | "top" | "bottom");
                        let Some(x) = side(v, if horizontal { w } else { h }) else {
                            understood = false;
                            continue;
                        };
                        match key.as_str() {
                            "rest" => m = Margins::all(side(v, h).unwrap_or(x)),
                            "x" => (m.left, m.right) = (x, x),
                            "y" => (m.top, m.bottom) = (x, x),
                            "top" => m.top = x,
                            "bottom" => m.bottom = x,
                            // The binding is at the left of a first page.
                            "left" => m.left = x,
                            "inside" => {
                                m.left = x;
                                two_sided = true;
                            }
                            "outside" => {
                                m.right = x;
                                two_sided = true;
                            }
                            _ => m.right = x,
                        }
                    }
                }
                if let Some(v) = v.get("rest") {
                    // A relative `rest` is of the width at the sides.
                    if let (Value::Ratio(_), Some(x)) = (v, side(v, w)) {
                        if v.get("x").is_none() && items.iter().all(|(k, _)| k != "x" && k != "left" && k != "inside") {
                            m.left = x;
                        }
                        if items.iter().all(|(k, _)| k != "x" && k != "right" && k != "outside") {
                            m.right = x;
                        }
                    }
                }
                self.l.margins = m;
                self.l.two_sided = two_sided;
                understood
            }
            v => match (side(v, w), side(v, h)) {
                (Some(x), Some(y)) => {
                    self.l.margins = Margins { top: y, bottom: y, left: x, right: x };
                    true
                }
                _ => false,
            },
        }
    }

    /// The arguments of a `set text`, for the text (`level` is `None`
    /// and `rule` is `set text`) or for the headings of a level (0: all).
    fn text(&mut self, named: Vec<(String, Expr<'a>)>, rule: &str, level: Option<usize>) {
        for (key, e) in named {
            let v = self.eval(e, 0);
            match (key.as_str(), &v) {
                ("font", v) => {
                    let name = |v: &Value| match v {
                        Value::Str(s) => Some(s.clone()),
                        v => match v.get("name") {
                            Some(Value::Str(s)) => Some(s.clone()),
                            _ => None,
                        },
                    };
                    let fonts: Vec<String> = match v {
                        Value::Array(items) => items.iter().filter_map(name).collect(),
                        v => name(v).into_iter().collect(),
                    };
                    match (fonts.split_first(), level) {
                        (None, _) => self.unread(rule, &key, e),
                        (Some((first, rest)), None) => {
                            self.l.font = Some(first.clone());
                            self.l.font_fallback = rest.to_vec();
                        }
                        (Some((first, _)), Some(_)) => self.l.heading_font = Some(first.clone()),
                    }
                }
                ("hyphenate", Value::Bool(b)) if level.is_none() => self.l.hyphenate = *b,
                // Read before the rest.
                ("size", _) if level.is_none() => {}
                ("size", Value::Length { pt, em }) => {
                    let levels = match level {
                        Some(0) | None => 0..3,
                        Some(k) => k - 1..k.min(3),
                    };
                    for k in levels {
                        // A relative size is of the size Typst gives the level.
                        let usual = [1.4, 1.2, 1.0][k] * self.l.size;
                        self.heading_sizes[k] = Some(if *em == 0.0 { *pt } else { round(pt + em * usual, 2) });
                    }
                }
                ("weight", Value::Str(w)) if level.is_some() => {
                    self.l.heading_bold = ["semibold", "bold", "extrabold", "black"].contains(&w.as_str())
                }
                ("weight", Value::Num(w)) if level.is_some() => self.l.heading_bold = *w >= 600.0,
                ("size" | "weight", _) if level.is_some() => self.unread(rule, &key, e),
                // The language is the document's.
                ("lang" | "region", _) => {}
                _ => self.foreign(rule, &key),
            }
        }
    }

    /// The spacing of paragraphs set on their blocks, as templates did
    /// before `par(spacing: …)`.
    fn par_block(&mut self, named: Vec<(String, Expr<'a>)>, rule: &str) {
        for (key, e) in named {
            let v = self.eval(e, 0);
            match (key.as_str(), self.em(&v)) {
                ("spacing", Some(x)) => self.spacing = Some(x),
                ("spacing", None) => self.unread(rule, &key, e),
                _ => self.foreign(rule, &key),
            }
        }
    }

    /// `columns(2, gutter: …)`, as a call, a `set` or a `show:`.
    fn columns(&mut self, args: ast::Args<'a>) {
        let (pos, named) = split_args(args);
        if let Some(Value::Num(n)) = pos.first().map(|e| self.eval(*e, 0)) {
            self.set_columns(n);
        }
        for (key, e) in named {
            let v = self.eval(e, 0);
            match (key.as_str(), &v) {
                ("gutter", Value::Ratio(r)) => self.gutter_ratio = Some(*r),
                ("gutter", v) if self.pt(v).is_some() => {
                    self.l.gutter = self.pt(v).unwrap_or_default();
                    self.gutter_ratio = None;
                }
                ("gutter", _) => self.unread("columns", &key, e),
                _ => {}
            }
        }
    }

    fn show_rule(&mut self, s: ast::ShowRule<'a>) {
        let transform = s.transform();
        let Some(selector) = s.selector() else {
            // `show: columns.with(2)`; another is a template applied.
            if let Expr::FuncCall(f) = transform {
                if squeezed(f.callee()) == "columns.with" {
                    self.columns(f.args());
                }
            }
            return;
        };
        let on = squeezed(selector);
        let set = match transform {
            Expr::SetRule(set) if set.condition().is_none() => Some((squeezed(set.target()), split_args(set.args()).1)),
            _ => None,
        };
        let level = match selector {
            Expr::Ident(i) if i.as_str() == "heading" => Some(0),
            Expr::FuncCall(f) if squeezed(f.callee()) == "heading.where" => {
                let level = split_args(f.args()).1.into_iter().find(|(k, _)| k == "level");
                match level.map(|(_, e)| self.eval(e, 0)) {
                    Some(Value::Num(n)) if n >= 1.0 => Some(n as usize),
                    Some(_) => None,
                    None => Some(0),
                }
            }
            _ => None,
        };
        match (level, set) {
            (Some(level), Some((target, named))) if target == "text" => {
                // Levels below the third have no size of their own.
                if level <= 3 {
                    self.text(named, "show heading: set text", Some(level));
                }
            }
            (Some(level), Some((target, named))) if target == "block" => {
                for (key, e) in named {
                    let v = self.eval(e, 0);
                    let Some(x) = self.pt(&v) else {
                        self.unread("show heading: set block", &key, e);
                        continue;
                    };
                    if level > 1 {
                        continue;
                    }
                    match key.as_str() {
                        "above" => self.l.heading_above = x,
                        "below" => self.l.heading_below = x,
                        "spacing" => (self.l.heading_above, self.l.heading_below) = (x, x),
                        _ => {
                            self.foreign("show heading: set block", &key);
                            continue;
                        }
                    }
                    self.heading_spacing = true;
                }
            }
            // Equations numbered again from each section.
            (Some(_), None)
                if squeezed(transform).contains("counter(math.equation).update(0)")
                    || squeezed(transform).contains("counter(figure.where(kind:image)).update(0)") => {}
            // Level 1 headings that start a page: chapters (decker's own
            // rule, and those of thesis and book templates).
            (Some(1), None) if squeezed(transform).contains("pagebreak(") => self.l.chapters = true,
            (Some(1), Some((target, _))) if target == "heading" => {}
            (Some(_), None) => self.note(format!(
                "`show {on}`: the headings are styled by a function, which is not read; only `set` rules are."
            )),
            (None, Some((target, named))) if on == "par" && target == "block" => {
                self.par_block(named, "show par: set block")
            }
            (None, Some((target, named))) if on == "figure.where(kind:table)" && target == "figure.caption" => {
                for (key, e) in named {
                    match key.as_str() {
                        "position" => self.l.table_caption_above = squeezed(e) == "top",
                        _ => self.foreign("set figure.caption", &key),
                    }
                }
            }
            (None, Some((target, named)))
                if target == "figure" && (on == "figure.where(kind:image)" || on == "figure.where(kind:table)") =>
            {
                let table = on.ends_with("table)");
                for (key, e) in named {
                    match key.as_str() {
                        "supplement" => {
                            let name = self.cell(e, "supplement");
                            if table {
                                self.l.table_name = name;
                            } else {
                                self.l.figure_name = name;
                            }
                        }
                        "numbering" => {
                            let numbering = squeezed(e);
                            if numbering.contains("counter(heading)") {
                                self.l.figures_by_section = true;
                            }
                            if table {
                                self.l.roman_tables = numbering == "\"I\"" || numbering.contains("\"1.I\"");
                            }
                        }
                        _ => self.foreign("set figure", &key),
                    }
                }
            }
            // The space around equations and figures, and whether tables
            // break across pages, are not a layout's.
            (None, Some((target, _)))
                if target == "block" && (on.starts_with("figure") || on.starts_with("math.equation")) => {}
            _ => {
                let mut on: String = src(selector).split_whitespace().collect::<Vec<_>>().join(" ");
                if on.chars().count() > 40 {
                    on = on.chars().take(37).collect::<String>() + "…";
                }
                self.note(format!("`show {on}: …` is not part of a layout."))
            }
        }
    }

    /// A header or a footer: a grid of three cells as [`setup`] writes
    /// it, content with `#h(1fr)` between its parts, or aligned content.
    fn running(&mut self, e: Expr<'a>, what: &str) -> Running {
        let mut e = e;
        for _ in 0..16 {
            e = match e {
                Expr::Contextual(c) => c.body(),
                Expr::Parenthesized(p) => p.expr(),
                // On some pages only: as on all.
                Expr::Conditional(c) => c.if_body(),
                Expr::CodeBlock(b) => {
                    let rules = |e: &Expr| matches!(e, Expr::SetRule(_) | Expr::ShowRule(_) | Expr::LetBinding(_));
                    let mut inner = b.body().exprs().filter(|e| !rules(e));
                    match (inner.next(), inner.next()) {
                        (Some(only), None) => only,
                        _ => break,
                    }
                }
                Expr::Ident(i) if field_of(i.as_str()).is_none() => match self.env.get(i.as_str()) {
                    Some(value) => *value,
                    None => break,
                },
                _ => break,
            };
        }
        let mut r = Running::default();
        let parts = match e {
            Expr::None(_) | Expr::Auto(_) => Vec::new(),
            Expr::ContentBlock(b) => self.markup_parts(b.body(), what),
            Expr::FuncCall(f) => {
                let (pos, _) = split_args(f.args());
                match squeezed(f.callee()).as_str() {
                    "grid" | "table" => pos.into_iter().map(|cell| self.cell(cell, what)).collect(),
                    "align" if pos.len() == 2 => {
                        let text = self.cell(pos[1], what);
                        let side = squeezed(pos[0]);
                        if side.contains("right") || side.contains("end") {
                            r.right = text;
                        } else if side.contains("center") {
                            r.center = text;
                        } else {
                            r.left = text;
                        }
                        return r;
                    }
                    _ => vec![self.cell(e, what)],
                }
            }
            other => vec![self.cell(other, what)],
        };
        match parts.len() {
            0 => {}
            1 => r.left = parts[0].clone(),
            2 => (r.left, r.right) = (parts[0].clone(), parts[1].clone()),
            3 => (r.left, r.center, r.right) = (parts[0].clone(), parts[1].clone(), parts[2].clone()),
            _ => {
                self.note(format!("The {what} has more than three parts: they are put together at the left."));
                r.left = parts.join(" ");
            }
        }
        r
    }

    /// The text of one part of a header, its fields as `{title}`…
    fn cell(&mut self, e: Expr<'a>, what: &str) -> String {
        const WRAPPERS: [&str; 10] =
            ["text", "emph", "strong", "smallcaps", "upper", "lower", "box", "block", "align", "underline"];
        match e {
            Expr::ContentBlock(b) => self.markup_parts(b.body(), what).join(" ").trim().to_string(),
            Expr::Str(s) => s.get().to_string(),
            Expr::Parenthesized(p) => self.cell(p.expr(), what),
            Expr::FuncCall(f) if WRAPPERS.contains(&squeezed(f.callee()).as_str()) => {
                match split_args(f.args()).0.last() {
                    Some(inner) => self.cell(*inner, what),
                    None => String::new(),
                }
            }
            other => match field_of(&src(other)) {
                Some(field) => field.to_string(),
                None => {
                    self.unread("set page", what, other);
                    String::new()
                }
            },
        }
    }

    /// The parts of a header written as content: `#h(1fr)` parts them.
    fn markup_parts(&mut self, markup: ast::Markup<'a>, what: &str) -> Vec<String> {
        let mut parts = vec![String::new()];
        for e in markup.exprs() {
            let Some(cur) = parts.last_mut() else { break };
            match e {
                Expr::Text(t) => cur.push_str(t.get()),
                Expr::Space(_) | Expr::Linebreak(_) | Expr::Parbreak(_) => cur.push(' '),
                Expr::Escape(c) => cur.push(c.get()),
                Expr::Shorthand(c) => cur.push(c.get()),
                Expr::SmartQuote(q) => cur.push(if q.double() { '"' } else { '\'' }),
                Expr::Link(link) => cur.push_str(link.get()),
                Expr::Strong(s) => {
                    let inner = self.markup_parts(s.body(), what).join(" ");
                    parts.last_mut().map(|cur| cur.push_str(&inner)).unwrap_or_default();
                }
                Expr::Emph(s) => {
                    let inner = self.markup_parts(s.body(), what).join(" ");
                    parts.last_mut().map(|cur| cur.push_str(&inner)).unwrap_or_default();
                }
                Expr::FuncCall(f) if squeezed(f.callee()) == "h" && squeezed(e).contains("1fr") => {
                    parts.push(String::new())
                }
                // Spacing, lines and style are not text.
                Expr::FuncCall(f) if ["h", "v", "line"].contains(&squeezed(f.callee()).as_str()) => {}
                Expr::SetRule(_) | Expr::ShowRule(_) | Expr::LetBinding(_) => {}
                other => {
                    let inner = self.cell(other, what);
                    parts.last_mut().map(|cur| cur.push_str(&inner)).unwrap_or_default();
                }
            }
        }
        let parts: Vec<String> = parts.iter().map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
        if parts.iter().all(String::is_empty) {
            Vec::new()
        } else {
            parts
        }
    }

    /// What depends on the whole: defaults relative to the text size.
    fn finish(&mut self) {
        let size = self.l.size;
        for (k, usual) in [1.4, 1.2, 1.0].into_iter().enumerate() {
            self.l.heading_sizes[k] = self.heading_sizes[k].unwrap_or(round(usual * size, 2));
        }
        if !self.heading_spacing {
            // About what Typst puts around a section's heading.
            self.l.heading_above = round(18.0 / 11.0 * size, 2);
            self.l.heading_below = round(9.0 / 11.0 * size, 2);
        }
        if let Some(r) = self.gutter_ratio {
            self.l.gutter = round(r * self.l.text_width(), 2);
        }
        // Typst spaces paragraphs by 1.2em unless told otherwise.
        let spacing = self.spacing.unwrap_or(1.2);
        self.l.par_spacing = None;
        if (spacing - self.l.paragraph_spacing()).abs() > 1e-9 {
            self.l.par_spacing = Some(spacing);
        }
    }
}

fn arithmetic(op: BinOp, a: Value, b: Value) -> Value {
    use Value::{Bool, Length, Num, Ratio, Unknown};
    match (op, a, b) {
        (BinOp::Add, Num(a), Num(b)) => Num(a + b),
        (BinOp::Sub, Num(a), Num(b)) => Num(a - b),
        (BinOp::Mul, Num(a), Num(b)) => Num(a * b),
        (BinOp::Div, Num(a), Num(b)) if b != 0.0 => Num(a / b),
        (BinOp::Add, Length { pt: a, em: c }, Length { pt: b, em: d }) => Length { pt: a + b, em: c + d },
        (BinOp::Sub, Length { pt: a, em: c }, Length { pt: b, em: d }) => Length { pt: a - b, em: c - d },
        (BinOp::Mul, Length { pt, em }, Num(k)) | (BinOp::Mul, Num(k), Length { pt, em }) => {
            Length { pt: pt * k, em: em * k }
        }
        (BinOp::Div, Length { pt, em }, Num(k)) if k != 0.0 => Length { pt: pt / k, em: em / k },
        (BinOp::Div, Length { pt: a, em: c }, Length { pt: b, em: d }) if c == 0.0 && d == 0.0 && b != 0.0 => {
            Num(a / b)
        }
        (BinOp::Mul, Ratio(r), Num(k)) | (BinOp::Mul, Num(k), Ratio(r)) => Ratio(r * k),
        (BinOp::Div, Ratio(r), Num(k)) if k != 0.0 => Ratio(r / k),
        (BinOp::And, Bool(a), Bool(b)) => Bool(a && b),
        (BinOp::Or, Bool(a), Bool(b)) => Bool(a || b),
        (BinOp::Eq | BinOp::Neq, Unknown, _) | (BinOp::Eq | BinOp::Neq, _, Unknown) => Unknown,
        (BinOp::Eq, a, b) => Bool(a == b),
        (BinOp::Neq, a, b) => Bool(a != b),
        (BinOp::Gt, Num(a), Num(b)) => Bool(a > b),
        (BinOp::Lt, Num(a), Num(b)) => Bool(a < b),
        (BinOp::Geq, Num(a), Num(b)) => Bool(a >= b),
        (BinOp::Leq, Num(a), Num(b)) => Bool(a <= b),
        _ => Unknown,
    }
}

/// The rules that start the appendices: the sections are counted again
/// and lettered (`A.1` for `1.1`), a reference calls them appendices,
/// and equations numbered by section take the letter.
/// How the pages are numbered: `"i"` in a front matter numbered in roman
/// numerals (when the pages show a number, or a footer that may show it).
fn page_numbering(l: &Layout, front: bool) -> &'static str {
    match (l.page_numbers || !l.footer.is_empty(), front) {
        (true, true) => "\"i\"",
        _ if l.page_numbers => "\"1\"",
        _ => "none",
    }
}

/// Where the main matter starts after a front matter numbered i, ii…: on a
/// page of its own, numbered 1.
pub(crate) fn main_matter_rules(l: &Layout) -> String {
    format!("#set page(numbering: {})\n#counter(page).update(1)\n", page_numbering(l, false))
}

pub(crate) fn appendix_rules(l: &Layout, language: &str) -> String {
    if !l.heading_numbers {
        return String::new();
    }
    // The first counting symbol of the pattern becomes a capital letter.
    let mut lettered = false;
    let pattern: String = l
        .heading_numbering
        .chars()
        .map(|c| {
            if !lettered && matches!(c, '1' | 'a' | 'A' | 'i' | 'I') {
                lettered = true;
                'A'
            } else {
                c
            }
        })
        .collect();
    let word = deck_core::paper::appendix_word(language);
    let mut out = format!("#counter(heading).update(0)\n#set heading(numbering: {pattern:?}, supplement: [{word}])\n");
    if l.equations_by_section {
        out.push_str("#set math.equation(numbering: n => numbering(\"(A.1)\", counter(heading).get().first(), n))\n");
    }
    if l.figures_by_section {
        out.push_str(&format!("#show figure.where(kind: image): set figure({})\n", by_section("1.1", "A")));
        let table = if l.roman_tables { "1.I" } else { "1.1" };
        out.push_str(&format!("#show figure.where(kind: table): set figure({})\n", by_section(table, "A")));
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use deck_core::paper::layout::presets;

    use super::*;

    /// Compiles `doc.typ` among the files; the number of pages.
    fn compile(test: &str, files: &[(&str, &str)]) -> Result<usize, String> {
        let dir = std::env::temp_dir().join(format!("decker-paper-layout-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        let pages = crate::Engine::new().compile_folder(&dir, "doc.typ");
        std::fs::remove_dir_all(&dir).ok();
        pages.map_err(|e| e.to_string())
    }

    /// A document long enough for a second page, with what the rules
    /// style: headings, a numbered equation, a table with a caption.
    const BODY: &str = r#"
= First section
#lorem(60)

== A subsection
#lorem(40)
$ a^2 + b^2 = c^2 $ <eq:p>
See @eq:p and @tab:t.

#figure(table(columns: 2, [a], [b]), caption: [A table.]) <tab:t>

=== A detail
#lorem(30)

#pagebreak()
= Second section
$ e = m c^2 $
#lorem(900)
"#;

    /// Layouts that differ from the presets on every field.
    fn varied() -> Vec<Layout> {
        let mut all = presets();
        all.push(Layout {
            name: "Varied: every field".into(),
            width: 500.0,
            height: 700.5,
            margins: Margins { top: 40.0, bottom: 50.5, left: 60.0, right: 45.25 },
            columns: 2,
            gutter: 14.5,
            font: Some("Libertinus Serif".into()),
            font_fallback: vec!["New Computer Modern".into(), "DejaVu Sans".into()],
            size: 9.5,
            leading: 0.7,
            justify: false,
            indent: 14.0,
            par_spacing: Some(0.9),
            heading_numbers: true,
            heading_numbering: "I.A.1".into(),
            heading_font: Some("DejaVu Sans".into()),
            heading_sizes: [13.0, 11.5, 10.0],
            heading_bold: false,
            heading_above: 20.0,
            heading_below: 6.5,
            page_numbers: false,
            line_numbers: true,
            two_sided: true,
            watermark: "DRAFT \"v2\"".into(),
            header: Running {
                left: "Report 12/3 [draft] — {authors}".into(),
                center: "{section}".into(),
                right: "a_b *c* #1 \"q\" it's… x--y".into(),
            },
            footer: Running { left: "{title}".into(), center: String::new(), right: "{page} of {pages}".into() },
            table_caption_above: false,
            figure_name: "Fig.".into(),
            table_name: "Tab.".into(),
            roman_tables: true,
            equations_by_section: true,
            figures_by_section: true,
            latex_class: Some(LatexClass {
                name: "elsarticle".into(),
                options: vec!["twocolumn".into(), "10pt".into()],
                preamble: "\\usepackage{amsmath}\n\\journal{A journal}".into(),
            }),
            typst_template: None,
            chapters: true,
            roman_front_matter: false,
            pdf_standard: String::new(),
            endnotes: false,
            title_page: false,
            table_grid: false,
            equation_numbers_left: true,
            list_numbering: "(1)(a)(i)".into(),
            footnote_numbering: "*".into(),
            hyphenate: false,
        });
        all.push(Layout {
            name: "Varied: plain".into(),
            margins: Margins { top: 60.0, bottom: 80.0, left: 70.0, right: 70.0 },
            heading_numbers: false,
            footer: Running { left: String::new(), center: "– {page} –".into(), right: String::new() },
            par_spacing: Some(0.5),
            ..Layout::default()
        });
        all.push(Layout {
            name: "Varied: landscape".into(),
            width: 841.89,
            height: 595.28,
            margins: Margins { top: 50.0, bottom: 50.0, left: 80.0, right: 80.0 },
            indent: 11.0,
            ..Layout::default()
        });
        all
    }

    #[test]
    fn the_default_layout_compiles() {
        let source = format!("{}= A title\nSome text.\n", setup(&Layout::default()));
        assert_eq!(compile("default", &[("doc.typ", &source)]), Ok(1));
    }

    #[test]
    fn the_setup_of_every_layout_compiles() {
        for l in varied() {
            let source =
                format!("#set document(title: [A title], author: (\"A. Author\", \"B. Author\"))\n{}{BODY}", setup(&l));
            let pages = compile("setup", &[("doc.typ", &source)]);
            assert!(matches!(pages, Ok(n) if n >= 2), "{}: {pages:?}\n{source}", l.name);
        }
    }

    #[test]
    fn the_template_of_every_layout_compiles() {
        let full = r#"#import "template.typ": template
#show: template.with(
  title: [A title],
  authors: (
    (name: "A. Author", affiliations: (1, 2), email: "a@example.org", corresponding: true),
    (name: "B. Author", affiliations: (2,)),
    "C. Author",
  ),
  affiliations: ("A university", [An _institute_]),
  abstract: [#lorem(50)],
  keywords: ("waves", "tanks"),
  date: [May 2026],
)
"#;
        let bare = "#import \"template.typ\": template\n#show: template\n";
        for l in varied() {
            let template = to_template(&l);
            for head in [full, bare] {
                let pages = compile("template", &[("template.typ", &template), ("doc.typ", &format!("{head}{BODY}"))]);
                assert!(matches!(pages, Ok(n) if n >= 2), "{}: {pages:?}\n{template}", l.name);
            }
        }
    }

    #[test]
    fn a_template_reads_back_as_the_layout() {
        for l in varied() {
            let template = to_template(&l);
            let (back, notes) = from_template(&template);
            assert_eq!(back, l, "{template}");
            assert_eq!(notes, Vec::<String>::new(), "{}", l.name);
        }
    }

    #[test]
    fn the_setup_reads_back_as_the_layout() {
        for l in varied() {
            // The rules carry neither the name nor the LaTeX class.
            let expected = Layout { name: "Imported".into(), latex_class: None, ..l.clone() };
            let (back, notes) = from_template(&format!("{}\n= A title\nText.\n", setup(&l)));
            assert_eq!(back, expected);
            assert_eq!(notes, Vec::<String>::new(), "{}", l.name);
        }
    }

    #[test]
    fn the_header_is_not_on_the_first_page() {
        let l = presets().into_iter().find(|l| l.name == "Technical report").unwrap();
        let rules = setup(&l);
        assert!(rules.contains("if counter(page).get().first() > 1"), "{rules}");
        assert!(rules.contains("[#document.title;], [], [#{ let h = query("), "{rules}");
        assert!(rules.contains("[#counter(page).display(); \\/ #counter(page).final().first();]"), "{rules}");
    }

    /// In the manner of the IEEE templates of Typst Universe.
    const IEEE: &str = r#"
// A two-column conference paper.
#let ieee(
  title: [Paper Title],
  authors: (),
  abstract: none,
  index-terms: (),
  paper-size: "us-letter",
  bibliography: none,
  figure-supplement: [Fig.],
  body
) = {
  set document(title: title, author: authors.map(author => author.name))
  set text(font: "TeX Gyre Termes", size: 10pt, spacing: .35em)
  set enum(numbering: "1)a)i)")

  show figure: set block(spacing: 15.5pt)
  show figure: set place(clearance: 15.5pt)
  show figure.where(kind: table): set figure.caption(position: top, separator: [\ ])
  show figure.where(kind: table): set text(size: 8pt)
  show raw: set text(font: "TeX Gyre Cursor", ligatures: false, size: 1em / 0.8)

  set columns(gutter: 12pt)
  set page(
    columns: 2,
    paper: paper-size,
    // The margins depend on the paper size.
    margin: if paper-size == "a4" {
      (x: 41.5pt, top: 80.51pt, bottom: 89.51pt)
    } else {
      (
        x: (50pt / 216mm) * 100%,
        top: (55pt / 279mm) * 100%,
        bottom: (64pt / 279mm) * 100%,
      )
    }
  )

  set math.equation(numbering: "(1)")
  show math.equation: set block(spacing: 0.65em)

  set heading(numbering: "I.A.a)")
  show heading: it => {
    let levels = counter(heading).get()
    set text(size: 10pt, weight: 400)
    if it.level == 1 {
      set align(center)
      show: block.with(above: 15pt, below: 13.75pt, sticky: true)
      show: smallcaps
      it.body
    } else {
      emph(it.body)
    }
  }

  set par(spacing: 0.45em, justify: true, first-line-indent: 1em, leading: 0.45em)

  place(top, float: true, scope: "parent", clearance: 30pt, {
    v(3pt, weak: true)
    align(center, par(leading: 0.5em, text(size: 24pt, title)))
    set par(leading: 0.6em)
    set text(size: 11pt)
  })

  body
}
"#;

    #[test]
    fn an_ieee_like_template_is_imported() {
        let (l, notes) = from_template(IEEE);
        assert_eq!(l.name, "ieee");
        assert_eq!((l.width, l.height), (612.0, 792.0));
        assert_eq!((l.columns, l.gutter), (2, 12.0));
        // 50pt, 55pt and 64pt, written as fractions of the page.
        let m = l.margins;
        assert!((m.left - 50.0).abs() < 0.1 && (m.right - 50.0).abs() < 0.1, "{m:?}");
        assert!((m.top - 55.0).abs() < 0.2 && (m.bottom - 64.0).abs() < 0.2, "{m:?}");
        assert_eq!(l.font.as_deref(), Some("TeX Gyre Termes"));
        assert!(l.font_fallback.is_empty());
        assert_eq!(l.size, 10.0);
        assert_eq!((l.justify, l.leading, l.indent), (true, 0.45, 10.0));
        // The spacing is the leading: the usual one with an indent.
        assert_eq!(l.par_spacing, None);
        assert_eq!(l.paragraph_spacing(), 0.45);
        assert!(l.heading_numbers);
        assert_eq!(l.heading_numbering, "I.A.a)");
        assert!(l.table_caption_above);
        assert!(!l.equations_by_section);
        assert!(!l.page_numbers);
        assert!(l.header.is_empty() && l.footer.is_empty());
        // Sizes nested in the title block are not the text's.
        assert_eq!(l.heading_sizes, [14.0, 12.0, 10.0]);

        let has = |part: &str| notes.iter().any(|n| n.contains(part));
        assert!(has("show heading") && has("function"), "{notes:?}");
        assert_eq!(l.list_numbering, "1)a)i)");
        assert!(has("`set text`: `spacing`"), "{notes:?}");
        assert!(has("show raw"), "{notes:?}");
        assert!(has("show figure.where(kind: table)"), "{notes:?}");

        // A document that applies it to A4 paper.
        let (l, _) = from_template(&format!("{IEEE}\n#show: ieee.with(title: [T], paper-size: \"a4\")\nText.\n"));
        assert_eq!((l.width, l.height), (595.28, 841.89));
        assert_eq!(l.margins, Margins { top: 80.51, bottom: 89.51, left: 41.5, right: 41.5 });
    }

    /// In the manner of the technical-report templates of Typst Universe.
    const REPORT: &str = r##"
#let accent = rgb("#00457c")
#let body-font = ("Source Sans 3", "Arial")

#let author-line(author) = {
  set text(size: 9pt)
  author.name
}

#let report(
  title: "",
  subtitle: none,
  authors: (),
  date: none,
  logo: none,
  font: body-font,
  fontsize: 11pt,
  body,
) = {
  set document(title: title)
  set page(
    paper: "a4",
    margin: (top: 3cm, bottom: 2.5cm, inside: 3cm, outside: 2cm),
    numbering: "1",
    number-align: right,
    header: context {
      if counter(page).get().first() > 1 [
        #set text(size: 9pt, fill: gray)
        #emph(title) #h(1fr) #counter(page).display()
        #line(length: 100%, stroke: 0.5pt)
      ]
    },
    footer: align(center, text(size: 9pt)[ACME Research · Internal]),
    background: none,
  )
  set text(font: font, size: fontsize, lang: "en")
  set par(justify: true, leading: 0.7em, linebreaks: "optimized")

  set heading(numbering: "1.1")
  show heading: set text(font: "Source Sans 3", weight: "regular", fill: accent)
  show heading: set block(above: 2em, below: 1em)
  show heading.where(level: 1): set text(size: 18pt)
  show heading.where(level: 2): set text(size: 14pt)
  show heading.where(level: 1): it => {
    pagebreak(weak: true)
    it
  }
  show link: set text(fill: accent)
  show outline.entry.where(level: 1): strong

  // The cover.
  page(numbering: none, header: none)[
    #set text(size: 28pt)
    #title
  ]

  body
}
"##;

    #[test]
    fn a_report_template_with_headers_is_imported() {
        let (l, notes) = from_template(REPORT);
        assert_eq!(l.name, "report");
        assert_eq!((l.width, l.height, l.columns), (595.28, 841.89, 1));
        assert_eq!(l.margins, Margins { top: 85.04, bottom: 70.87, left: 85.04, right: 56.69 });
        assert!(l.page_numbers);
        assert_eq!(l.header, Running { left: "{title}".into(), center: String::new(), right: "{page}".into() });
        assert_eq!(
            l.footer,
            Running { left: String::new(), center: "ACME Research · Internal".into(), right: String::new() }
        );
        assert_eq!(l.font.as_deref(), Some("Source Sans 3"));
        assert_eq!(l.font_fallback, ["Arial"]);
        assert_eq!(l.size, 11.0);
        assert_eq!((l.justify, l.leading, l.indent, l.par_spacing), (true, 0.7, 0.0, None));
        assert_eq!((l.heading_numbers, l.heading_numbering.as_str()), (true, "1.1"));
        assert_eq!(l.heading_font.as_deref(), Some("Source Sans 3"));
        assert!(!l.heading_bold);
        assert_eq!(l.heading_sizes, [18.0, 14.0, 11.0]);
        assert_eq!((l.heading_above, l.heading_below), (22.0, 11.0));

        let has = |part: &str| notes.iter().any(|n| n.contains(part));
        assert!(has("`set page`: `background`"), "{notes:?}");
        assert!(has("`set par`: `linebreaks`"), "{notes:?}");
        assert!(has("`show heading: set text`: `fill`"), "{notes:?}");
        // Its chapters start a page: read as chapters.
        assert!(l.chapters);
        assert!(!has("show heading.where(level:1)"), "{notes:?}");
        assert!(has("show link"), "{notes:?}");
        // What was read leaves no note.
        assert!(!has("header") && !has("footer") && !has("margin"), "{notes:?}");

        // What is imported is a layout like another.
        let source = format!("#set document(title: [A title])\n{}{BODY}", setup(&l));
        assert!(compile("imported", &[("doc.typ", &source)]).is_ok());
    }

    /// A document with its rules at the top, in older idioms.
    const PLAIN: &str = r#"
#set page("a5", flipped: true, margin: (rest: 2cm, top: 1in), numbering: none,
  footer: [Draft #h(1fr) #context counter(page).display("1 / 1", both: true)])
#set text(12pt, font: ("New Computer Modern", (name: "Noto Serif CJK SC", covers: "latin-in-cjk")), lang: "fr")
#set par(first-line-indent: (amount: 1.5em, all: true), justify: false)
#show par: set block(spacing: 1em)
#show: columns.with(2, gutter: 1cm)
#set heading(numbering: (..n) => numbering("1.a", ..n))
#show heading.where(level: 3): set text(size: 1em, style: "italic")
#let wide = 3
#set table(stroke: 0.5pt)

= Introduction
Some text with a #text(size: 30pt)[big] word.
"#;

    #[test]
    fn a_plain_document_is_imported() {
        let (l, notes) = from_template(PLAIN);
        assert_eq!(l.name, "Imported");
        assert_eq!((l.width, l.height), (595.28, 419.53));
        assert_eq!(l.margins, Margins { top: 72.0, bottom: 56.69, left: 56.69, right: 56.69 });
        assert!(!l.page_numbers);
        assert_eq!(l.footer, Running { left: "Draft".into(), center: String::new(), right: "{page}".into() });
        assert_eq!(l.size, 12.0);
        assert_eq!(l.font.as_deref(), Some("New Computer Modern"));
        assert_eq!(l.font_fallback, ["Noto Serif CJK SC"]);
        assert_eq!((l.justify, l.indent, l.par_spacing), (false, 18.0, Some(1.0)));
        assert_eq!((l.columns, l.gutter), (2, 28.35));
        // Numbered by a function: numbered, in the usual way.
        assert_eq!((l.heading_numbers, l.heading_numbering.as_str()), (true, "1.1"));
        assert_eq!(l.heading_sizes, [16.8, 14.4, 12.0]);
        let has = |part: &str| notes.iter().any(|n| n.contains(part));
        assert!(has("`set heading`: `numbering:"), "{notes:?}");
        assert!(has("`style` is not part"), "{notes:?}");
        assert!(has("`set table(…)`"), "{notes:?}");
    }

    #[test]
    fn margins_and_lengths_in_all_their_forms() {
        let margins = |source: &str| from_template(source).0.margins;
        assert_eq!(margins("#set page(margin: 1in)"), Margins::all(72.0));
        assert_eq!(margins("#set page(margin: 20mm)"), Margins::all(56.69));
        assert_eq!(
            margins("#set page(margin: (x: 2cm, y: 30pt))"),
            Margins { top: 30.0, bottom: 30.0, left: 56.69, right: 56.69 }
        );
        assert_eq!(
            margins("#set page(margin: (left: 1cm, right: 2cm, top: 3cm, bottom: 4cm))"),
            Margins { top: 85.04, bottom: 113.39, left: 28.35, right: 56.69 }
        );
        assert_eq!(
            margins("#set page(margin: (bottom: 10pt, rest: 1cm + 5mm))"),
            Margins { top: 42.52, bottom: 10.0, left: 42.52, right: 42.52 }
        );
        // Relative to the text size, and Typst's own margin for the rest.
        assert_eq!(
            margins("#set text(size: 10pt)\n#set page(paper: \"us-letter\", margin: (x: 5em))"),
            Margins { top: 72.86, bottom: 72.86, left: 50.0, right: 50.0 }
        );
        assert_eq!(margins("#set page(margin: 10%)"), Margins { top: 84.19, bottom: 84.19, left: 59.53, right: 59.53 });

        let (l, notes) = from_template("#set page(width: 6in, height: 9in, margin: (x: 4fr))\n#set par(leading: 6pt)");
        assert_eq!((l.width, l.height), (432.0, 648.0));
        assert_eq!(l.leading, 0.5455);
        assert_eq!(notes, ["`set page`: `margin: (x: 4fr)` was not understood."]);

        // Nothing to read is not a failure.
        let (l, notes) = from_template("Just some text, and $x^2$.");
        assert_eq!((l.width, l.size, l.columns), (595.28, 11.0, 1));
        assert_eq!(notes.len(), 1);
        let (_, notes) = from_template("#set page(margin: (x: 2cm\n#let f(x = {");
        assert!(!notes.is_empty());
    }
}
