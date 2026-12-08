//! The OMML elements that hold other elements: delimiters, fractions, roots, accents,
//! scripts and limits. Each takes the OMML of its parts, already written.

use super::xml;

/// Delimiters around their content, which they grow with (`m:d`). Several parts are
/// parted by `separator`, as the arguments of `f(x, y)`.
pub(super) fn fence(open: &str, content: &[String], close: &str, separator: &str) -> String {
    let mut properties = format!("<m:begChr m:val=\"{}\"/>", xml(open));
    if !separator.is_empty() {
        properties += &format!("<m:sepChr m:val=\"{}\"/>", xml(separator));
    }
    properties += &format!("<m:endChr m:val=\"{}\"/>", xml(close));
    let cells: String = content.iter().map(|cell| format!("<m:e>{cell}</m:e>")).collect();
    // Word wants at least one part, even an empty one.
    let cells = if cells.is_empty() { "<m:e/>".to_string() } else { cells };
    format!("<m:d><m:dPr>{properties}</m:dPr>{cells}</m:d>")
}

/// A fraction (`m:f`); without its bar, it is the inside of a binomial coefficient.
pub(super) fn fraction(numerator: &str, denominator: &str, bar: bool) -> String {
    let properties = if bar { "" } else { "<m:fPr><m:type m:val=\"noBar\"/></m:fPr>" };
    format!("<m:f>{properties}<m:num>{numerator}</m:num><m:den>{denominator}</m:den></m:f>")
}

/// A root (`m:rad`): a square root when there is no index.
pub(super) fn radical(index: Option<&str>, radicand: &str) -> String {
    match index {
        Some(index) => format!("<m:rad><m:deg>{index}</m:deg><m:e>{radicand}</m:e></m:rad>"),
        None => format!("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{radicand}</m:e></m:rad>"),
    }
}

/// A base with an accent above it (`m:acc`), `mark` being a combining character.
pub(super) fn accented(mark: &str, base: &str) -> String {
    format!("<m:acc><m:accPr><m:chr m:val=\"{mark}\"/></m:accPr><m:e>{base}</m:e></m:acc>")
}

/// A base with its subscript and superscript (`m:sSub`, `m:sSup`, `m:sSubSup`).
pub(super) fn scripts(base: &str, bottom: Option<&str>, top: Option<&str>) -> String {
    match (bottom, top) {
        (None, None) => base.to_string(),
        (Some(bottom), None) => format!("<m:sSub><m:e>{base}</m:e><m:sub>{bottom}</m:sub></m:sSub>"),
        (None, Some(top)) => format!("<m:sSup><m:e>{base}</m:e><m:sup>{top}</m:sup></m:sSup>"),
        (Some(bottom), Some(top)) => {
            format!("<m:sSubSup><m:e>{base}</m:e><m:sub>{bottom}</m:sub><m:sup>{top}</m:sup></m:sSubSup>")
        }
    }
}

/// A base with what goes under it (`m:limLow`) and over it (`m:limUpp`), as the limit
/// of `lim_(x -> 0)`.
pub(super) fn limits(base: String, bottom: Option<&str>, top: Option<&str>) -> String {
    let mut out = base;
    if let Some(bottom) = bottom {
        out = format!("<m:limLow><m:e>{out}</m:e><m:lim>{bottom}</m:lim></m:limLow>");
    }
    if let Some(top) = top {
        out = format!("<m:limUpp><m:e>{out}</m:e><m:lim>{top}</m:lim></m:limUpp>");
    }
    out
}

/// A named operator applied to its operand (`m:func`), as `sin x`.
pub(super) fn function(name: &str, operand: &str) -> String {
    format!("<m:func><m:fName>{name}</m:fName><m:e>{operand}</m:e></m:func>")
}

/// A big operator with its limits and its operand (`m:nary`).
///
/// The limits of an integral stand at its side (`subSup`), those of a sum above and
/// below (`undOvr`); a limit not given is hidden, or Word would show an empty box.
pub(super) fn nary(symbol: &str, integral: bool, bottom: Option<&str>, top: Option<&str>, operand: &str) -> String {
    let place = if integral { "subSup" } else { "undOvr" };
    let hide = |part: Option<&str>, name: &str| match part {
        None => format!("<m:{name}Hide m:val=\"1\"/>"),
        Some(_) => String::new(),
    };
    format!(
        "<m:nary><m:naryPr><m:chr m:val=\"{}\"/><m:limLoc m:val=\"{place}\"/>{}{}</m:naryPr>\
         <m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{operand}</m:e></m:nary>",
        xml(symbol),
        hide(bottom, "sub"),
        hide(top, "sup"),
        bottom.unwrap_or_default(),
        top.unwrap_or_default(),
    )
}

/// A brace, bracket, parenthesis or shell over or under a base (`m:groupChr`), with a
/// note beyond it if there is one: `overbrace(a + b, "sum")`.
///
/// `kind` is what follows `over` or `under` in the name of the function: `brace`,
/// `bracket`, `paren` or `shell`.
pub(super) fn grouped(kind: &str, over: bool, body: &str, note: Option<&str>) -> String {
    let character = match (kind, over) {
        ("brace", true) => "⏞",
        ("brace", false) => "⏟",
        ("bracket", true) => "⎴",
        ("bracket", false) => "⎵",
        ("paren", true) => "⏜",
        ("paren", false) => "⏝",
        (_, true) => "⏠",
        (_, false) => "⏡",
    };
    let (position, align) = if over { ("top", "bot") } else { ("bot", "top") };
    let group = format!(
        "<m:groupChr><m:groupChrPr><m:chr m:val=\"{character}\"/><m:pos m:val=\"{position}\"/>\
         <m:vertJc m:val=\"{align}\"/></m:groupChrPr><m:e>{body}</m:e></m:groupChr>"
    );
    match (note, over) {
        (Some(note), true) => limits(group, None, Some(note)),
        (Some(note), false) => limits(group, Some(note), None),
        (None, _) => group,
    }
}

/// A line over or under a base (`m:bar`), for `overline` and `underline`.
pub(super) fn bar(over: bool, body: &str) -> String {
    let position = if over { "top" } else { "bot" };
    format!("<m:bar><m:barPr><m:pos m:val=\"{position}\"/></m:barPr><m:e>{body}</m:e></m:bar>")
}

/// A base struck through from bottom left to top right, for `cancel`: a box
/// (`m:borderBox`) with its four sides hidden and only its diagonal drawn.
pub(super) fn cancelled(body: &str) -> String {
    format!(
        "<m:borderBox><m:borderBoxPr><m:hideTop m:val=\"1\"/><m:hideBot m:val=\"1\"/><m:hideLeft m:val=\"1\"/>\
         <m:hideRight m:val=\"1\"/><m:strikeBLTR m:val=\"1\"/></m:borderBoxPr><m:e>{body}</m:e></m:borderBox>"
    )
}

/// A base with scripts before it (`m:sPre`), from `attach(x, tl: a, bl: b)`.
pub(super) fn prescripts(base: &str, bottom: Option<&str>, top: Option<&str>) -> String {
    format!(
        "<m:sPre><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{base}</m:e></m:sPre>",
        bottom.unwrap_or_default(),
        top.unwrap_or_default()
    )
}
