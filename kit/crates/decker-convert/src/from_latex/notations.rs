//! The author's macros of formulas, kept as notations.
//!
//! `\newcommand{\velocity}{\vec{u}}` is what decker calls a notation: a name for a symbol. A
//! formula of the source that says `\velocity` becomes one that says `velocity`, and the
//! symbol goes to the document's `notations.toml`, where changing it changes every formula.
//! Expanding the macro, as is done with all the others, would print the same page and lose
//! what the author had put in order.
//!
//! Only some macros are symbols. A macro is kept when all of this holds:
//!
//! - it is defined in the preamble (or a style of the author's own), and not again in the body;
//! - its name can be a notation's (two letters or more, no digit) and means nothing yet, in
//!   Typst ([`TAKEN`]) or in LaTeX;
//! - its body, with the macros it uses expanded, is a whole formula: no `\begin`, no script
//!   without a base, no `\left` alone, nothing that marks the place it is used at;
//! - some formula uses it.
//!
//! Others are expanded, as before: nothing is lost, and nothing has to be said.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use decker_science::notations::{valid_name, Entry, Notation, NotationSource, Rendered, Translated};
use decker_tex::{find_all, Document, Kept, MacroTable, Reader, TokenKind};

use super::macros::{self, read_acronyms};

/// Names that mean something in the Typst a document is written in: a notation of the name
/// would hide the function, or, for a keyword, could not be written at all. The names of
/// symbols (`alpha`, `arrow`) are asked to Typst's own table.
const TAKEN: &str = "\
    as auto and break context continue else false for if import in include let none not or return set show true while \
    accent attach bb binom bold cal cancel cases class display equation flatten frac frak hat inline italic limits lr \
    mat mid mono op overbrace overbracket overline overparen overshell primes root sans scr script scripts serif sqrt \
    sscript stretch underbrace underbracket underline underparen undershell upright vec dif Dif thin med thick quad \
    wide grave acute tilde macron dash breve caron circle \
    align arguments array asset assert bibliography block box bytes calc center circle cite cmyk colbreak color \
    columns content counter csv cbor curve datetime decimal dictionary divider document duration ellipse emoji emph \
    end enum eval figure float footnote function gradient grid heading here hide highlight html image int json label \
    layout left length line linebreak link list locate location lorem lower luma math measure metadata module move \
    numbering oklab oklch outline page pagebreak panic par parbreak path pattern pdf place plugin polygon query quote \
    ratio raw read rect ref regex relative repeat repr rgb right rotate scale selector skew smallcaps smartquote \
    square stack start state std str strike strong stroke sub super sym symbol sys table target terms text tiling \
    title toml top bottom horizon ltr rtl ttb btt type upper version xml yaml \
    black gray silver white navy blue aqua teal eastern purple fuchsia maroon red orange yellow olive green lime";

/// Commands the reader knows from packages of physics, which authors as often define themselves. The
/// export does not load those packages.
pub(super) const OF_PACKAGES: [&str; 11] =
    ["abs", "norm", "ket", "bra", "braket", "ketbra", "expval", "ev", "comm", "acomm", "nicefrac"];

/// The symbols a source defines by macros of its formulas, by the name of each.
#[derive(Debug, Clone, Default)]
pub(super) struct Symbols {
    /// The LaTeX and the Typst of each, and how many arguments it takes.
    found: BTreeMap<String, (Rendered, u8)>,
    /// Their names, shared with the conversion of formulas.
    names: Rc<BTreeSet<String>>,
}

impl Symbols {
    /// The macros of `tree` that can be notations. `body` is the place of the source where its
    /// body starts; `reader` the reader that read it.
    pub(super) fn of(tree: &Document, reader: &Reader, source: &str) -> (Symbols, Kept) {
        let body = source.find("\\begin{document}").unwrap_or(0);
        let acronyms: BTreeSet<String> = read_acronyms(source).into_iter().map(|one| one.name).collect();
        let (mut symbols, mut kept) = (Symbols::default(), Kept::new());
        for definition in tree.macros.macros() {
            let name = &definition.name;
            // A macro given again in the body has several meanings: a notation has one.
            let usable = definition.span.start <= body && can_be_named(name, reader) && !acronyms.contains(name);
            let Some((form, anywhere)) = usable.then(|| symbol(definition, &tree.macros)).flatten() else { continue };
            let arguments = u8::try_from(definition.parameters).unwrap_or(9);
            symbols.found.insert(name.clone(), (form, arguments));
            kept.insert(name.clone(), anywhere && arguments == 0);
        }
        symbols.names = Rc::new(symbols.found.keys().cloned().collect());
        (symbols, kept)
    }

    /// The names, for the conversion of formulas.
    pub(super) fn names(&self) -> &Rc<BTreeSet<String>> {
        &self.names
    }

    /// Adds to a notation file the symbols some formula of `tree` uses.
    pub(super) fn write(&self, tree: &Document, file: &mut NotationSource) {
        let mut used = BTreeSet::new();
        for nodes in [&tree.preamble, &tree.body] {
            // In formulas only: elsewhere such a command is one the source uses before defining it.
            let formulas = find_all(nodes, &|node| node.as_math().is_some() || node.is_command("ensuremath"));
            for command in formulas.into_iter().flat_map(|node| find_all(std::slice::from_ref(node), &|_| true)) {
                used.extend(command.as_command().map(|one| &one.name).filter(|name| self.names.contains(*name)));
            }
        }
        for name in used {
            let Some((form, arguments)) = self.found.get(name) else { continue };
            let symbol = Translated::single("en", form.clone());
            let notation = Notation { name: name.clone(), arguments: *arguments, symbol, ..Notation::default() };
            // Its name was checked, and no other entry has it: this is not refused.
            if let Err(error) = file.put(None, Entry::Notation(notation)) {
                log::warn!("the notation {name} was refused: {error}");
            }
        }
    }
}

/// Whether a notation may have the name of a macro: see the top of this file.
fn can_be_named(name: &str, reader: &Reader) -> bool {
    /// Commands of `adjustbox`, which the export loads: it could not define them again.
    const OF_EXPORT: [&str; 4] = ["splitbox", "phantombox", "minipagebox", "adjustbox"];
    valid_name(name)
        && !OF_EXPORT.contains(&name)
        && !TAKEN.split_whitespace().any(|taken| taken == name)
        && crate::math::symbols::resolve(name).is_none()
        && !crate::math::from_latex::is_known(name)
        // A command of LaTeX's own: the export would define it twice.
        && (reader.signatures.command(name).is_none() || OF_PACKAGES.contains(&name))
}

/// The symbol a macro stands for, in both formats, and whether it is a formula wherever it is
/// used (`\ensuremath`). `None` when it is not the symbol of a formula.
fn symbol(definition: &decker_tex::Macro, table: &MacroTable) -> Option<(Rendered, bool)> {
    if definition.default.is_some() || !definition.delimiters.is_empty() || !definition.rescan {
        return None;
    }
    let body = macros::expanded(&definition.body, table)?;
    // What marks the place a macro is used at, or is a part of a formula only.
    let partial = |kind: &TokenKind| match kind {
        TokenKind::MathShift | TokenKind::DisplayMathShift | TokenKind::AlignmentTab | TokenKind::ParagraphBreak => {
            true
        }
        TokenKind::Command(name) => {
            name.contains('@')
                || ["begin", "end", "\\", "label", "tag", "nonumber", "notag", "limits", "nolimits", "middle", "over"]
                    .contains(&name.as_str())
        }
        _ => false,
    };
    if body.iter().any(|token| partial(&token.kind)) {
        return None;
    }
    let count = |wanted: &str| {
        body.iter().filter(|token| matches!(&token.kind, TokenKind::Command(name) if name == wanted)).count()
    };
    let shown = |token: &&decker_tex::Token| token.kind != TokenKind::Space;
    let is_script = |token: Option<&decker_tex::Token>| {
        token.is_some_and(|token| matches!(token.kind, TokenKind::Superscript | TokenKind::Subscript))
    };
    let ends = is_script(body.iter().find(shown)) || is_script(body.iter().rfind(shown));
    if ends || count("left") != count("right") {
        return None;
    }
    let (body, anywhere) = without_ensuremath(&body);
    let latex = macros::latex_of(body);
    let typst = macros::typst_of(&latex, definition.parameters).ok()?;
    // A backslash is an unpaired bracket or a break of lines; without a letter or a sign there
    // is no symbol, only a space or nothing (`\newcommand{\nn}{\,}`).
    let space = ["", "thin", "med", "thick", "quad", "wide", "space"].contains(&typst.trim());
    // `\newcommand{\rev}[1]{#1}`, a mark for the author: it shows its argument, and names nothing.
    let nothing = typst.trim() == "#1";
    if typst.contains('\\') || space || nothing || typst.starts_with("h(") {
        return None;
    }
    Some((Rendered { latex, typst }, anywhere))
}

/// The inside of `\ensuremath{…}` when that is all the body is, with an `\xspace` after it or not,
/// and whether it was: a notation is in a formula already.
fn without_ensuremath(body: &[decker_tex::Token]) -> (&[decker_tex::Token], bool) {
    let is = |token: Option<&decker_tex::Token>, wanted: &str| matches!(token.map(|token| &token.kind), Some(TokenKind::Command(name)) if name == wanted);
    let body = if is(body.last(), "xspace") { &body[..body.len() - 1] } else { body };
    if !is(body.first(), "ensuremath") || body.get(1).map(|token| &token.kind) != Some(&TokenKind::BeginGroup) {
        return (body, false);
    }
    // The group closes at the very end, not before (`\ensuremath{a}b`).
    let mut depth = 0_usize;
    for (at, token) in body.iter().enumerate().skip(1) {
        match token.kind {
            TokenKind::BeginGroup => depth += 1,
            TokenKind::EndGroup => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 {
            return if at + 1 == body.len() { (&body[2..at], true) } else { (body, false) };
        }
    }
    (body, false)
}
