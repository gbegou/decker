//! Tests of the reading of Word's math: hand-written OMML, and formulas written by
//! [`crate::math::omml`] and read back.

use super::*;

/// The Typst of the content of an `m:oMath`.
fn typst(omml: &str) -> String {
    let xml = format!("<m:oMath xmlns:m=\"{MATH}\" xmlns:w=\"{WORD}\">{omml}</m:oMath>");
    let tree = roxmltree::Document::parse(&xml).expect("well formed");
    formula(tree.root_element())
}

/// A run of characters.
fn r(text: &str) -> String {
    format!("<m:r><m:t>{text}</m:t></m:r>")
}

/// Whether Typst's parser takes a formula without an error.
fn valid(source: &str) -> bool {
    typst_syntax::parse_math(source).errors().is_empty()
}

#[test]
fn letters_symbols_and_words() {
    assert_eq!(typst(&r("xy+2.5=α")), "x y + 2.5 = α");
    assert_eq!(typst(&r("a/b_c")), "a \\/ b \\_ c");
    assert_eq!(typst("<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>max flow</m:t></m:r>"), "max \"flow\"");
    assert_eq!(typst("<m:r><m:rPr><m:nor/></m:rPr><m:t>if x</m:t></m:r>"), "\"if x\"");
    // Mathematical italic letters are letters.
    assert_eq!(typst(&r("𝑥𝑦")), "x y");
    assert_eq!(typst("<m:r><m:rPr><m:sty m:val=\"bi\"/></m:rPr><m:t>u</m:t></m:r>"), "bold(u)");
    assert_eq!(typst("<m:r><m:rPr><m:scr m:val=\"double-struck\"/></m:rPr><m:t>R</m:t></m:r>"), "bb(R)");
}

#[test]
fn aligned_lines_and_empty_bases() {
    let cell = |text: &str| format!("<m:e>{}</m:e>", r(text));
    let row = |a: &str, b: &str| format!("<m:mr>{}{}</m:mr>", cell(a), cell(b));
    let lines = format!("<m:m>{}{}</m:m>", row("a", "=b+c"), row("", "=d"));
    assert_eq!(typst(&lines), "a & = b + c \\\n& = d");
    // Not alone, or not relations: a matrix.
    assert!(typst(&format!("{}{lines}", r("x"))).contains("mat(delim: #none"));
    assert!(typst(&format!("<m:m>{}</m:m>", row("a", "b"))).starts_with("mat("));
    let script = format!("<m:sSup><m:e></m:e><m:sup>{}</m:sup></m:sSup>", r("-1"));
    assert_eq!(typst(&script), "\"\"^(-1)");
}

#[test]
fn structures_are_their_functions() {
    let frac = format!("<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>", r("a+b"), r("2"));
    assert_eq!(typst(&frac), "frac(a + b, 2)");
    let sup = format!("<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>", r("x"), r("n+1"));
    assert_eq!(typst(&sup), "x^(n + 1)");
    let both =
        format!("<m:sSubSup><m:e>{}</m:e><m:sub>{}</m:sub><m:sup>{}</m:sup></m:sSubSup>", r("u"), r("i"), r("2"));
    assert_eq!(typst(&both), "u_i^2");
    let root = format!("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{}</m:e></m:rad>", r("gh"));
    assert_eq!(typst(&root), "sqrt(g h)");
    let cube = format!("<m:rad><m:deg>{}</m:deg><m:e>{}</m:e></m:rad>", r("3"), r("x"));
    assert_eq!(typst(&cube), "root(3, x)");
    let sum = format!(
        "<m:nary><m:naryPr><m:chr m:val=\"∑\"/></m:naryPr><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>",
        r("i=1"),
        r("n"),
        r("i")
    );
    assert_eq!(typst(&sum), "sum_(i = 1)^n i");
    let integral = format!("<m:nary><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>", r("0"), r("1"), r("f"));
    assert_eq!(typst(&integral), "integral_0^1 f");
    assert_eq!(typst(&format!("<m:acc><m:e>{}</m:e></m:acc>", r("u"))), "hat(u)");
    let vector = format!("<m:acc><m:accPr><m:chr m:val=\"\u{20D7}\"/></m:accPr><m:e>{}</m:e></m:acc>", r("v"));
    assert_eq!(typst(&vector), "arrow(v)");
    let paren = format!("<m:d><m:e>{}</m:e></m:d>", r("a+b"));
    assert_eq!(typst(&paren), "(a + b)");
    let abs = format!("<m:d><m:dPr><m:begChr m:val=\"|\"/><m:endChr m:val=\"|\"/></m:dPr><m:e>{}</m:e></m:d>", r("x"));
    assert_eq!(typst(&abs), "abs(x)");
    let upright = |text: &str| format!("<m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>{text}</m:t></m:r>");
    let sin = format!("<m:func><m:fName>{}</m:fName><m:e>{}</m:e></m:func>", upright("sin"), r("x"));
    assert_eq!(typst(&sin), "sin x");
    let lim = format!(
        "<m:func><m:fName><m:limLow><m:e>{}</m:e><m:lim>{}</m:lim></m:limLow></m:fName><m:e>{}</m:e></m:func>",
        upright("lim"),
        r("x→0"),
        r("f")
    );
    assert_eq!(typst(&lim), "lim_(x → 0) f");
    assert_eq!(typst(&format!("<m:sSup><m:e>{paren}</m:e><m:sup>{}</m:sup></m:sSup>", r("2"))), "(a + b)^2");
}

#[test]
fn matrices_cases_and_lines() {
    let cell = |text: &str| format!("<m:e>{}</m:e>", r(text));
    let matrix = format!(
        "<m:d><m:dPr><m:begChr m:val=\"[\"/><m:endChr m:val=\"]\"/></m:dPr><m:e><m:m><m:mr>{}{}</m:mr>\
         <m:mr>{}{}</m:mr></m:m></m:e></m:d>",
        cell("a"),
        cell("b"),
        cell("c"),
        cell("d")
    );
    assert_eq!(typst(&matrix), "mat(delim: \"[\", a, b; c, d)");
    let cases = format!(
        "<m:d><m:dPr><m:begChr m:val=\"{{\"/><m:endChr m:val=\"\"/></m:dPr><m:e><m:eqArr>{}{}</m:eqArr></m:e></m:d>",
        cell("1&amp;x>0"),
        cell("0&amp;x≤0")
    );
    assert_eq!(typst(&cases), "cases(1 & x > 0, 0 & x ≤ 0)");
    let lines = format!("<m:eqArr>{}{}</m:eqArr>", cell("a&amp;=b"), cell("&amp;=c"));
    assert_eq!(typst(&lines), "a & = b \\\n& = c");
}

#[test]
fn what_is_read_is_valid_typst() {
    for source in [
        "x y + 2.5 = α",
        "a \\/ b \\_ c",
        "max \"flow\"",
        "(a + b)^2",
        "sum_(i = 1)^n i",
        "lim_(x → 0) f",
        "mat(delim: \"[\", a, b; c, d)",
        "cases(1 & x > 0, 0 & x ≤ 0)",
        "attach(a + b, t: 2)",
        "abs(x)",
        "integral_0^1 f",
        "limits(x)_(n)",
        "\"\"^(-1)",
    ] {
        assert!(valid(source), "{source}");
    }
}

/// A formula written as Word's math by the exporter, and read back.
fn back(source: &str) -> String {
    let none = |_: &str| None;
    let omml = crate::math::omml::to_omml(source, &none).expect("written");
    typst(&omml)
}

#[test]
fn formulas_written_for_word_come_back() {
    for (source, expected) in [
        ("x^2", "x^2"),
        ("E = m c^2", "E = m c^2"),
        ("frac(a, b)", "frac(a, b)"),
        ("a/b", "frac(a, b)"),
        ("sqrt(x) + root(3, y)", "sqrt(x) + root(3, y)"),
        ("sum_(i = 1)^n i", "sum_(i = 1)^n i"),
        ("integral_0^1 f", "integral_0^1 f"),
        ("sin x", "sin x"),
        ("hat(u) + arrow(v)", "hat(u) + arrow(v)"),
        ("abs(x)", "abs(x)"),
        ("bold(u)", "bold(u)"),
        ("mat(a, b; c, d)", "mat(a, b; c, d)"),
        ("cases(1 & x > 0, 0 & x <= 0)", "cases(1 & x > 0, 0 & x ≤ 0)"),
        ("u_i^2", "u_i^2"),
        ("alpha + beta", "α + β"),
        // Symbols that Unicode calls the same as a letter, and that are not.
        ("ell + RR", "ℓ + ℝ"),
        ("epsilon + epsilon.alt + phi.alt", "ε + ϵ + ϕ"),
    ] {
        let read = back(source);
        assert_eq!(read, expected, "{source}");
        assert!(valid(&read), "{read}");
    }
}
