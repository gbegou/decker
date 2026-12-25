//! The tests of the conversion: formulas and the LaTeX expected of them, the notations,
//! the errors, and the tables checked against Typst's own list of symbols.

use typst_syntax::ast;

use super::output::is_delimiter;
use super::symbols::{resolve, symbols, SYMBOLS};
use super::tables::{accent_commands, builtin};
use super::{convert, to_latex, to_latex_with};

/// Formulas without notations: Typst, then the LaTeX expected.
const CASES: &[(&str, &str)] = &[
        // Letters, numbers and symbols.
        ("x", "x"),
        ("2 a + 3.14", "2 a + 3.14"),
        ("alpha + beta x", "\\alpha + \\beta x"),
        ("alpha x", "\\alpha x"),
        ("epsilon epsilon.alt phi phi.alt theta.alt", "\\varepsilon \\epsilon \\varphi \\phi \\vartheta"),
        ("Gamma Delta Omega", "\\Gamma \\Delta \\Omega"),
        ("ell planck.reduce oo infinity", "\\ell \\hbar \\infty \\infty"),
        ("x dot y dot.op z dot.c w times v", "x \\cdot y \\cdot z \\cdot w \\times v"),
        ("a plus.minus b minus.plus c", "a \\pm b \\mp c"),
        ("partial nabla", "\\partial \\nabla"),
        ("a <= b >= c != d", "a \\leq b \\geq c \\neq d"),
        ("a lt.eq b gt.eq c eq.not d", "a \\leq b \\geq c \\neq d"),
        ("a approx b tilde.op c ~ d", "a \\approx b \\sim c \\sim d"),
        ("a -> b => c <=> d |-> e", "a \\rightarrow b \\Rightarrow c \\Leftrightarrow d \\mapsto e"),
        ("a arrow.r b arrow.l c arrow.r.long d", "a \\rightarrow b \\leftarrow c \\longrightarrow d"),
        ("a arrow.long.r b", "a \\longrightarrow b"),
        ("x in RR, A subset B", "x \\in \\mathbb{R}, A \\subset B"),
        ("forall x exists y", "\\forall x \\exists y"),
        ("a dots b dots.c c dots.v d ... e", "a \\ldots b \\cdots c \\vdots d \\ldots e"),
        ("45 degree", "45 {}^{\\circ}"),
        ("x^prime", "x^\\prime"),
        ("α + β ≤ γ → ∞ × ∂ ℝ", "\\alpha + \\beta \\leq \\gamma \\rightarrow \\infty \\times \\partial \\mathbb{R}"),
        ("a - b * c", "a - b * c"),
        ("\\{ a \\} \\# \\$ \\,", "\\{ a \\} \\# \\$ ,"),
        ("n! + 50%", "n! + 50\\%"),
        // Attachments and primes.
        ("x_i^2", "x_i^2"),
        ("x_(i j)", "x_{i j}"),
        ("x_(i+1)^(2n)", "x_{i+1}^{2n}"),
        ("x^alpha + x_(alpha)", "x^\\alpha + x_\\alpha"),
        ("e^(-x^2)", "e^{-x^2}"),
        ("a_b_c", "a_{b_c}"),
        ("x_12", "x_{12}"),
        ("x_\"max\"", "x_{\\text{max}}"),
        ("f'(x) + f''_i", "f'(x) + f''_i"),
        ("f'^2", "f^{\\prime 2}"),
        // As in Typst, a prime after a script belongs to the script.
        ("x_0' + x^2' + x'_0", "x_{0'} + x^{2'} + x'_0"),
        ("x_0'", "x'_0"),
        ("(a+b)^2", "(a+b)^2"),
        ("attach(Pi, t: alpha, b: beta, tl: 1, bl: 2)", "{}_{2}^{1}\\Pi_{\\beta}^{\\alpha}"),
        // Fractions and roots.
        ("a/b", "\\frac{a}{b}"),
        ("(a+b)/(c+d)", "\\frac{a+b}{c+d}"),
        ("((a+b))/2", "\\frac{(a+b)}{2}"),
        ("1/2 x", "\\frac{1}{2} x"),
        ("frac(a, b)", "\\frac{a}{b}"),
        ("(a/b)^2", "\\left( \\frac{a}{b} \\right)^2"),
        ("sqrt(x) + root(3, x) + √x + ∛(x+1)", "\\sqrt{x} + \\sqrt[3]{x} + \\sqrt{x} + \\sqrt[3]{x+1}"),
        ("binom(n, k) = n!/(k! (n-k)!)", "\\binom{n}{k} = \\frac{n!}{k! (n-k)!}"),
        // Operators.
        ("sin(x) + cos x", "\\sin(x) + \\cos x"),
        ("sin x", "\\sin x"),
        ("exp(x) log x ln x det A", "\\exp(x) \\log x \\ln x \\det A"),
        ("lim_(x -> 0) sin(x)/x", "\\lim_{x \\rightarrow 0} \\frac{\\sin(x)}{x}"),
        ("max_i a_i + min_(j) b_j", "\\max_i a_i + \\min_j b_j"),
        ("op(\"Re\") z", "\\operatorname{Re} z"),
        ("op(\"arg max\", limits: #true)_x f(x)", "\\operatorname*{arg\\,max}_x f(x)"),
        ("tr A + sinc x", "\\operatorname{tr} A + \\operatorname{sinc} x"),
        ("limits(integral)_a^b f", "\\int\\limits_a^b f"),
        ("scripts(sum)_i a_i", "\\sum\\nolimits_i a_i"),
        ("x_max^alpha", "x_{\\max}^\\alpha"),
        ("limits(A)^n", "\\mathop{A}\\limits^n"),
        // An arrow takes none by itself: LaTeX would stop.
        ("limits(arrow.r)^n", "\\mathop{\\rightarrow}\\limits^n"),
        ("scripts(arrow.r)^n", "{\\rightarrow}^n"),
        ("sum_(i=1)^n i = (n(n+1))/2", "\\sum_{i=1}^n i = \\frac{n(n+1)}{2}"),
        ("product_(k=1)^n k", "\\prod_{k=1}^n k"),
        ("integral_0^oo e^(-x^2) dif x = sqrt(pi)/2", "\\int_0^\\infty e^{-x^2} \\,\\mathrm{d} x = \\frac{\\sqrt{\\pi}}{2}"),
        ("integral.double f dif x dif y", "\\iint f \\,\\mathrm{d} x \\,\\mathrm{d} y"),
        ("integral.cont_C bold(F) dot dif bold(r)", "\\oint_C \\bm{F} \\cdot \\mathrm{d} \\bm{r}"),
        ("(dif u)/(dif t) + (dif^2 y)/(dif x^2)", "\\frac{\\mathrm{d} u}{\\mathrm{d} t} + \\frac{\\mathrm{d}^2 y}{\\mathrm{d} x^2}"),
        // Accents and styles.
        ("hat(x) tilde(x) macron(x) dot(x)", "\\hat{x} \\tilde{x} \\bar{x} \\dot{x}"),
        ("dot.double(x) diaer(x) arrow(x)", "\\ddot{x} \\ddot{x} \\vec{x}"),
        ("hat(x y) tilde(a + b) arrow(A B) macron(z w)", "\\widehat{x y} \\widetilde{a + b} \\overrightarrow{A B} \\overline{z w}"),
        ("hat(alpha) arrow(bold(u))", "\\hat{\\alpha} \\vec{\\bm{u}}"),
        ("accent(x, hat) accent(x, \"~\")", "\\hat{x} \\tilde{x}"),
        ("overline(x + y) underline(x)", "\\overline{x + y} \\underline{x}"),
        ("bold(u) upright(d) italic(x)", "\\bm{u} \\mathrm{d} \\mathit{x}"),
        ("cal(L) bb(R) frak(g) mono(x) sans(A)", "\\mathcal{L} \\mathbb{R} \\mathfrak{g} \\mathtt{x} \\mathsf{A}"),
        ("bold(upright(A)) upright(\"Re\") bold(\"text\")", "\\bm{\\mathrm{A}} \\textup{Re} \\textbf{text}"),
        ("display(sum_i x) sscript(x)", "{\\displaystyle \\sum_i x} {\\scriptscriptstyle x}"),
        ("class(\"relation\", plus)", "\\mathrel{+}"),
        // Texts.
        ("x \"if\" y", "x \\text{ if } y"),
        ("a + \"for all \" x", "a + \\text{for all } x"),
        ("a = b quad \"and\" quad c = d", "a = b \\quad \\text{and} \\quad c = d"),
        ("sin \"x\"", "\\sin \\text{ x}"),
        ("\"50% of a_b & more\"", "\\text{50\\% of a\\_b \\& more}"),
        // Delimiters.
        ("(a + b) [a, b) {a}", "(a + b) [a, b) \\{a\\}"),
        ("(x^2) (sqrt(x))", "(x^2) (\\sqrt{x})"),
        ("(a/b) [a/b]", "\\left( \\frac{a}{b} \\right) \\left[ \\frac{a}{b} \\right]"),
        ("(sum_i a_i) (lim_(n -> oo) a_n)", "\\left( \\sum_i a_i \\right) \\left( \\lim_{n \\rightarrow \\infty} a_n \\right)"),
        ("f(a/b) sin(x/2)", "f\\left( \\frac{a}{b} \\right) \\sin\\left( \\frac{x}{2} \\right)"),
        ("lr((a + b)) lr([sum_i a_i])", "\\left( a + b \\right) \\left[ \\sum_i a_i \\right]"),
        ("abs(x) abs(a/b)", "|x| \\left| \\frac{a}{b} \\right|"),
        ("norm(x) norm(mat(a; b))", "\\|x\\| \\left\\| \\begin{pmatrix} a \\\\ b \\end{pmatrix} \\right\\|"),
        ("floor(x) ceil(x/2) round(x)", "\\lfloor x \\rfloor \\left\\lceil \\frac{x}{2} \\right\\rceil \\lfloor x \\rceil"),
        ("|x| ||x||", "|x| \\|x\\|"),
        ("chevron.l a, b chevron.r", "\\langle a, b \\rangle"),
        ("lr(chevron.l a mid(|) b/c chevron.r)", "\\left\\langle a \\middle| \\frac{b}{c} \\right\\rangle"),
        ("{ x mid(|) x/2 > 0 }", "\\left\\{ x \\middle| \\frac{x}{2} > 0 \\right\\}"),
        ("{ x mid(|) x > 0 }", "\\left\\{ x \\middle| x > 0 \\right\\}"),
        ("Gamma(z) f(x, y; z)", "\\Gamma(z) f(x, y; z)"),
        // Matrices, vectors and cases.
        ("mat(a, b; c, d)", "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}"),
        ("mat(1, 2; 3, 4; delim: \"[\")", "\\begin{bmatrix} 1 & 2 \\\\ 3 & 4 \\end{bmatrix}"),
        ("mat(delim: \"|\", a, b; c, d)", "\\begin{vmatrix} a & b \\\\ c & d \\end{vmatrix}"),
        ("mat(a, b; c, d; delim: #none)", "\\begin{matrix} a & b \\\\ c & d \\end{matrix}"),
        ("mat(1, 2, 3)", "\\begin{pmatrix} 1 & 2 & 3 \\end{pmatrix}"),
        ("mat(1, ; , 1)", "\\begin{pmatrix} 1 &  \\\\  & 1 \\end{pmatrix}"),
        ("vec(a, b, c)", "\\begin{pmatrix} a \\\\ b \\\\ c \\end{pmatrix}"),
        ("vec(1, 2, delim: \"[\")", "\\begin{bmatrix} 1 \\\\ 2 \\end{bmatrix}"),
        (
            "f(x) = cases(1 &\"if\" x > 0, 0 &\"otherwise\")",
            "f(x) = \\begin{cases} 1 &\\text{if } x > 0 \\\\ 0 &\\text{otherwise} \\end{cases}",
        ),
        (
            "abs(x) = cases(x \"if\" x >= 0, -x \"otherwise\")",
            "|x| = \\begin{cases} x \\text{ if } x \\geq 0 \\\\ -x \\text{ otherwise} \\end{cases}",
        ),
        // Spaces, braces and cancellations.
        ("a thin b med c thick d quad e wide f", "a \\, b \\: c \\; d \\quad e \\qquad f"),
        ("underbrace(a + b, \"sum\")", "\\underbrace{a + b}_{\\text{sum}}"),
        ("overbrace(a + b, n) + underbrace(x)", "\\overbrace{a + b}^{n} + \\underbrace{x}"),
        ("cancel(x) + cancel(y, cross: #true)", "\\cancel{x} + \\xcancel{y}"),
        ("scr(L)", "\\mathscr{L}"),
        // Lines.
        ("a &= b + c \\ &= d", "a &= b + c \\\\\n&= d"),
        ("x + y \\ z", "x + y \\\\\nz"),
        // Formulas.
        ("omega^2 = g k tanh(k h)", "\\omega^2 = g k \\tanh(k h)"),
        (
            "rho ((partial bold(u))/(partial t) + bold(u) dot nabla bold(u)) = -nabla p + mu nabla^2 bold(u) + rho bold(g)",
            "\\rho \\left( \\frac{\\partial \\bm{u}}{\\partial t} + \\bm{u} \\cdot \\nabla \\bm{u} \\right) = -\\nabla p + \\mu \\nabla^2 \\bm{u} + \\rho \\bm{g}",
        ),
        ("nabla dot bold(u) = 0", "\\nabla \\cdot \\bm{u} = 0"),
        (
            "(partial u_i)/(partial t) + u_j (partial u_i)/(partial x_j) = -1/rho (partial p)/(partial x_i) + nu (partial^2 u_i)/(partial x_j partial x_j)",
            "\\frac{\\partial u_i}{\\partial t} + u_j \\frac{\\partial u_i}{\\partial x_j} = -\\frac{1}{\\rho} \\frac{\\partial p}{\\partial x_i} + \\nu \\frac{\\partial^2 u_i}{\\partial x_j \\partial x_j}",
        ),
        (
            "integral_(-oo)^(+oo) hat(f)(k) e^(i k x) dif k",
            "\\int_{-\\infty}^{+\\infty} \\hat{f}(k) e^{i k x} \\,\\mathrm{d} k",
        ),
        (
            "E = 1/2 rho g integral_0^lambda eta^2 dif x",
            "E = \\frac{1}{2} \\rho g \\int_0^\\lambda \\eta^2 \\,\\mathrm{d} x",
        ),
        (
            "(a + b)^2 &= (a + b)(a + b) \\ &= a^2 + 2 a b + b^2",
            "(a + b)^2 &= (a + b)(a + b) \\\\\n&= a^2 + 2 a b + b^2",
        ),
        (
            "bold(A) bold(x) = mat(a_(1 1), dots.c, a_(1 n); dots.v, dots.down, dots.v; a_(n 1), dots.c, a_(n n)) vec(x_1, dots.v, x_n)",
            "\\bm{A} \\bm{x} = \\begin{pmatrix} a_{1 1} & \\cdots & a_{1 n} \\\\ \\vdots & \\ddots & \\vdots \\\\ a_{n 1} & \\cdots & a_{n n} \\end{pmatrix} \\begin{pmatrix} x_1 \\\\ \\vdots \\\\ x_n \\end{pmatrix}",
        ),
        ("c = sqrt(g/k tanh(k h))", "c = \\sqrt{\\frac{g}{k} \\tanh(k h)}"),
        ("x = (-b plus.minus sqrt(b^2 - 4 a c))/(2 a)", "x = \\frac{-b \\pm \\sqrt{b^2 - 4 a c}}{2 a}"),
    ];

/// Formulas with the notations of [`notation`]: Typst, then LaTeX.
const NOTATION_CASES: &[(&str, &str)] = &[
    ("velocity", "\\velocity"),
    ("blq.thickness", "\\blqthickness"),
    ("velocity x + 2 velocity", "\\velocity x + 2 \\velocity"),
    ("velocity_i + blq.thickness^2", "{\\velocity}_i + {\\blqthickness}^2"),
    ("x_velocity + x^(velocity)", "x_{\\velocity} + x^{\\velocity}"),
    ("re(x) + blq.re(x/2)", "\\re{x} + \\blqre{\\frac{x}{2}}"),
    ("dd(f, x)", "\\dd{f}{x}"),
    ("(partial velocity)/(partial t)", "\\frac{\\partial \\velocity}{\\partial t}"),
    ("bold(velocity) dot nabla velocity", "\\bm{\\velocity} \\cdot \\nabla \\velocity"),
];

/// The notations of the tests, with their number of arguments.
fn notation(name: &str) -> Option<usize> {
    match name {
        "velocity" | "blq.thickness" => Some(0),
        "re" | "blq.re" => Some(1),
        "dd" => Some(2),
        _ => None,
    }
}

/// The message of the error of a conversion that must fail.
fn error(result: Result<String, super::MathError>) -> String {
    result.expect_err("the conversion should fail").to_string()
}

#[test]
fn formulas_convert_to_the_expected_latex() {
    let mut failures = String::new();
    for (source, expected) in CASES {
        let latex = to_latex(source);
        if latex.as_deref() != Ok(*expected) {
            failures.push_str(&format!("{source}\n  expected {expected}\n  found    {latex:?}\n"));
        }
    }
    assert!(failures.is_empty(), "{failures}");
}

#[test]
fn notations_become_the_commands_of_their_name() {
    for (source, expected) in NOTATION_CASES {
        let latex = to_latex_with(source, &|name| notation(name).is_some());
        assert_eq!(latex.as_deref(), Ok(*expected), "{source}");
        assert_eq!(convert(source, &notation).map(|converted| converted.latex).as_deref(), Ok(*expected), "{source}");
    }
}

#[test]
fn a_notation_shadows_a_name_of_typst() {
    assert_eq!(to_latex_with("Re z", &|name| name == "Re").expect("valid math"), "\\Re z");
    assert_eq!(to_latex_with("sum(x)", &|name| name == "sum").expect("valid math"), "\\sum{x}");
}

#[test]
fn the_number_of_arguments_of_a_notation_decides_its_call() {
    let latex = |source: &str| convert(source, &notation).map(|converted| converted.latex);
    // Without arguments, the parentheses are those of the formula.
    assert_eq!(latex("velocity(x, t)").expect("valid math"), "\\velocity(x, t)");
    assert_eq!(latex("velocity(x/2)").expect("valid math"), "\\velocity\\left( \\frac{x}{2} \\right)");
    assert_eq!(latex("re(x) dd(f, x)").expect("valid math"), "\\re{x} \\dd{f}{x}");
    assert_eq!(error(latex("re(x, y)")), "the notation re takes 1 argument(s)");
    assert_eq!(error(latex("re + 1")), "the notation re takes 1 argument(s)");
    // Without their number, every argument is a group.
    assert_eq!(to_latex_with("velocity(x, t)", &|name| name == "velocity").expect("valid math"), "\\velocity{x}{t}");
}

#[test]
fn unknown_names_are_errors_naming_them_all() {
    assert_eq!(error(to_latex("velocity")), "unknown names, neither Typst's nor notations: velocity");
    assert_eq!(
        error(to_latex("velocity + foo(x) + blq.thickness + velocity")),
        "unknown names, neither Typst's nor notations: velocity, foo, blq.thickness"
    );
    assert_eq!(
        error(to_latex_with("velocity + pressure", &|name| name == "velocity")),
        "unknown names, neither Typst's nor notations: pressure"
    );
}

#[test]
fn what_latex_cannot_say_is_an_error() {
    for (source, message) in [
        ("#h(1em) x", "embedded code (#…) cannot be converted to LaTeX"),
        ("a + #text(red)[b]", "embedded code (#…) cannot be converted to LaTeX"),
        ("sqrt", "sqrt is a function: it needs its arguments"),
        ("sqrt(a, b)", "sqrt takes 1 argument(s)"),
        ("frac(a)", "frac takes 2 arguments"),
        ("mat(a, b; augment: #1)", "mat: the argument `augment` cannot be converted"),
        ("cases(a, b, reverse: #true)", "cases: the argument `reverse` cannot be converted"),
        ("underbracket(x)", "underbracket has no LaTeX equivalent in amsmath"),
        ("integral.surf", "the symbol integral.surf (∯) has no LaTeX equivalent"),
        ("[| a |]", "the character ⟦ has no LaTeX equivalent"),
        ("x é", "the character é has no LaTeX equivalent"),
    ] {
        assert_eq!(error(to_latex(source)), message, "{source}");
    }
    assert!(error(to_latex("vec(a, b")).starts_with("the formula is not valid Typst: "));
}

#[test]
fn a_converted_formula_says_what_it_needs() {
    let none = |_: &str| None;
    let converted = convert("a = b", &none).expect("valid math");
    assert_eq!((converted.multiline, converted.aligned), (false, false));
    assert_eq!(converted.packages, ["amsmath", "amssymb", "bm"]);
    let converted = convert("a &= b \\ &= cancel(c) + scr(L)", &none).expect("valid math");
    assert_eq!((converted.multiline, converted.aligned), (true, true));
    assert_eq!(converted.packages, ["amsmath", "amssymb", "bm", "cancel", "mathrsfs"]);
    let converted = convert("a + b \\ c", &none).expect("valid math");
    assert_eq!((converted.multiline, converted.aligned), (true, false));
    // The lines of a matrix are not those of the formula.
    let converted = convert("mat(a; b) cases(a &b, c &d)", &none).expect("valid math");
    assert_eq!((converted.multiline, converted.aligned), (false, false));
}

#[test]
fn every_symbol_of_the_table_is_one_of_typst() {
    let missing: Vec<&str> = SYMBOLS.iter().map(|(name, _)| *name).filter(|name| resolve(name).is_none()).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn every_shorthand_has_its_latex_but_a_few() {
    let missing: Vec<&str> = ast::MathShorthand::LIST
        .iter()
        .filter(|(_, c)| !symbols().contains_key(c.to_string().as_str()))
        .map(|(shorthand, _)| *shorthand)
        .collect();
    // The white brackets and the long squiggly arrows are not in amssymb.
    assert_eq!(missing, ["~~>", "<~", "<~~", "|=>", "[|", "|]"]);
}

/// The LaTeX document that holds every expected formula and every symbol of the
/// tables, for pdflatex.
fn every_formula_in_one_document() -> String {
    let mut document = String::from(
        "\\documentclass{article}\n\\usepackage[utf8]{inputenc}\n\\usepackage{amsmath,amssymb,bm,cancel,mathrsfs}\n\
         \\newcommand{\\velocity}{\\ensuremath{u_0}}\n\\newcommand{\\blqthickness}{\\ensuremath{\\delta}}\n\
         \\newcommand{\\re}[1]{\\ensuremath{R_{#1}}}\n\\newcommand{\\blqre}[1]{\\ensuremath{R_{#1}}}\n\
         \\newcommand{\\dd}[2]{\\ensuremath{\\frac{\\mathrm{d} #1}{\\mathrm{d} #2}}}\n\\begin{document}\n",
    );
    for (_, latex) in CASES.iter().chain(NOTATION_CASES) {
        document.push_str(&format!("\\[\\begin{{aligned}}\n{latex}\n\\end{{aligned}}\\]\n"));
        document.push_str(&format!("\\begin{{align}}\n{latex}\n\\end{{align}}\n"));
        if !latex.contains('&') && !latex.contains("\\\\\n") {
            document.push_str(&format!("Inline ${latex}$ and \\begin{{equation}}\n{latex}\n\\end{{equation}}\n"));
        }
    }
    for (name, latex) in SYMBOLS {
        let delimiters =
            if is_delimiter(latex) { format!("\\left{latex} \\frac{{a}}{{b}} \\right{latex}") } else { String::new() };
        document.push_str(&format!("% {name}\n\\[ a {latex} b {delimiters} \\]\n"));
    }
    for name in
        ["thin", "med", "thick", "quad", "wide", "dif", "Dif", "sin", "csch", "lcm", "liminf", "mod", "tr", "Pr"]
    {
        document.push_str(&format!("\\[ a {} b \\]\n", builtin(name).expect("a builtin")));
    }
    for accent in ["^", "~", "¯", "–", "⋅", "¨", "\u{20db}", "\u{20dc}", "´", "`", "˘", "ˇ", "○", "→", "←", "↔"]
    {
        let (narrow, wide) = accent_commands(accent).expect("an accent");
        document.push_str(&format!("\\[ {narrow}{{x}} {wide}{{x + y}} \\]\n"));
    }
    document.push_str("\\end{document}\n");
    document
}

/// Compiles every expected formula, and every symbol of the tables, in one document.
/// Skipped without pdflatex.
#[test]
fn the_latex_compiles_with_pdflatex() {
    use std::process::{Command, Stdio};
    let found = Command::new("pdflatex").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status();
    if !found.is_ok_and(|status| status.success()) {
        eprintln!("pdflatex not found: test skipped");
        return;
    }
    let directory = tempfile::tempdir().expect("a temporary folder");
    std::fs::write(directory.path().join("formulas.tex"), every_formula_in_one_document()).expect("written");
    let output = Command::new("pdflatex")
        .args(["-interaction=nonstopmode", "-halt-on-error", "formulas.tex"])
        .current_dir(directory.path())
        .output()
        .expect("pdflatex runs");
    let log = String::from_utf8_lossy(&output.stdout).to_string();
    let compiled = output.status.success() && directory.path().join("formulas.pdf").exists();
    let warnings: Vec<&str> = log.lines().filter(|line| line.starts_with('!') || line.contains("Undefined")).collect();
    let end: Vec<&str> = log.lines().rev().take(40).collect();
    assert!(compiled, "{}", end.into_iter().rev().collect::<Vec<_>>().join("\n"));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(log.contains("Output written on formulas.pdf"), "{log}");
}

#[test]
fn brackets_that_a_line_break_parts_have_a_size_of_their_own() {
    let done = convert("a & = {(b/c) + d \\\n& + e/f}", &|_| None).expect("a formula");
    assert!(done.multiline && done.aligned);
    assert!(done.latex.contains("\\biggl\\{ \\left( \\frac{b}{c} \\right)"), "{}", done.latex);
    assert!(done.latex.ends_with("\\biggr\\}"), "{}", done.latex);
    // The lines of a matrix are its own.
    let matrix = convert("(mat(a, b; c, d))", &|_| None).expect("a formula");
    assert!(!matrix.multiline && !matrix.aligned && matrix.latex.contains("\\left("), "{}", matrix.latex);
}
